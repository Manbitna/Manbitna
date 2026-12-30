//! Rooms (feature 003 T027; data-model.md `Room`, FR-003).
//!
//! A room belongs to a campus when the school has campuses. Its name is unique per campus among
//! non-archived rooms: the same name on two campuses is allowed. An archived room is not offered for
//! new slots; sessions that used it keep it.

use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub id: Uuid,
    pub campus_id: Option<Uuid>,
    pub name: String,
    pub archived: bool,
}

/// What a person typed for a room, already checked by `domain::calendar`.
#[derive(Clone, Debug)]
pub struct RoomInput {
    pub name: String,
    pub campus_id: Option<Uuid>,
}

const COLUMNS: &str = "id, campus_id, name, archived_at IS NOT NULL";

fn from_row(r: &tokio_postgres::Row) -> Result<Room> {
    Ok(Room { id: r.try_get(0)?, campus_id: r.try_get(1)?, name: r.try_get(2)?, archived: r.try_get(3)? })
}

fn campus_json(c: &Option<Uuid>) -> Value {
    c.map_or(Value::Null, |c| json!(c.to_string()))
}

/// The rooms, active ones first, by name; one campus when `campus_id` is given.
pub async fn list(tx: &impl GenericClient, campus_id: Option<Uuid>, include_archived: bool) -> Result<Vec<Room>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS} FROM rooms WHERE ($1::uuid IS NULL OR campus_id = $1) \
                   AND (archived_at IS NULL OR $2) ORDER BY archived_at IS NOT NULL, name, id"
            ),
            &[(&campus_id, Type::UUID), (&include_archived, Type::BOOL)],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// How many sessions still to come use each room, for what archiving it leaves (003 FR-027).
pub async fn future_sessions(tx: &impl GenericClient) -> Result<std::collections::HashMap<Uuid, i64>> {
    let rows = tx
        .query_typed(
            "SELECT s.room_id, count(*) FROM sessions s JOIN schools sc ON sc.id = s.school_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.room_id IS NOT NULL AND s.status IN ('scheduled', 'changed') \
                AND (s.session_date + s.start_time) AT TIME ZONE sc.timezone > now() GROUP BY s.room_id",
            &[],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}

/// One room.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<Room>> {
    let rows = tx.query_typed(&format!("SELECT {COLUMNS} FROM rooms WHERE id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(from_row).transpose()
}

/// Adds a room (`room.created`). `campus_id` must be a campus of the school.
pub async fn create(req: &Request<'_>, id: Uuid, input: &RoomInput) -> Outcome<Room> {
    let rows = req
        .tx
        .query_typed(
            &format!("INSERT INTO rooms (id, school_id, campus_id, name) VALUES ($1, $2, $3, $4) RETURNING {COLUMNS}"),
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&input.campus_id, Type::UUID),
                (&input.name, Type::TEXT),
            ],
        )
        .await
        .map_err(|e| classify(e, "name", "campus_id"))?;
    let room = from_row(&rows[0])?;
    let event = AuditEvent::new(actions::ROOM_CREATED, "room", id)
        .change("name", Value::Null, json!(room.name))
        .change("campus_id", Value::Null, campus_json(&room.campus_id));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(room)
}

/// Renames a room or moves it to another campus (`room.updated`). An archived room cannot change.
pub async fn update(req: &Request<'_>, id: Uuid, input: &RoomInput) -> Outcome<Room> {
    let old = get(&req.tx, id).await?.filter(|r| !r.archived).ok_or(Refusal::NotFound)?;
    if old.name == input.name && old.campus_id == input.campus_id {
        return Ok(old);
    }
    let rows = req
        .tx
        .query_typed(
            &format!("UPDATE rooms SET name = $2, campus_id = $3 WHERE id = $1 AND archived_at IS NULL RETURNING {COLUMNS}"),
            &[(&id, Type::UUID), (&input.name, Type::TEXT), (&input.campus_id, Type::UUID)],
        )
        .await
        .map_err(|e| classify(e, "name", "campus_id"))?;
    let room = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    let mut event = AuditEvent::new(actions::ROOM_UPDATED, "room", id);
    if old.name != room.name {
        event = event.change("name", json!(old.name), json!(room.name));
    }
    if old.campus_id != room.campus_id {
        event = event.change("campus_id", campus_json(&old.campus_id), campus_json(&room.campus_id));
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(room)
}

/// Archives a room (`room.archived`). Its name becomes free again; sessions keep the room.
pub async fn archive(req: &Request<'_>, id: Uuid) -> Outcome<Room> {
    let rows = req
        .tx
        .query_typed(
            &format!("UPDATE rooms SET archived_at = now() WHERE id = $1 AND archived_at IS NULL RETURNING {COLUMNS}"),
            &[(&id, Type::UUID)],
        )
        .await?;
    let room = from_row(rows.first().ok_or(Refusal::NotFound)?)?;
    let event = AuditEvent::new(actions::ROOM_ARCHIVED, "room", id).change("name", json!(room.name), Value::Null);
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(room)
}
