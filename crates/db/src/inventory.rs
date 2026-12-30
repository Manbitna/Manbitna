//! The school inventory (feature 021; data-model.md `inventory_items`). Every write runs in the
//! request's transaction and audits in it; the item's history is that trail. After a [`Refusal`] the
//! transaction may be aborted: the caller drops it and begins another one.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit, audit_many};
use crate::context::Request;
use crate::{Error, Result};

const ENTITY: &str = "inventory_item";

pub mod actions {
    pub const CREATED: &str = "inventory_item.created";
    pub const UPDATED: &str = "inventory_item.updated";
    /// Needs a reason (`audit::REASON_REQUIRED`).
    pub const RETIRED: &str = "inventory_item.retired";
    /// Needs a reason.
    pub const RESTORED: &str = "inventory_item.restored";
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: Uuid,
    pub number: i32,
    pub kind: String,
    pub room_id: Option<Uuid>,
    pub room: Option<String>,
    pub campus: Option<String>,
    pub needs_repair: bool,
    pub note: Option<String>,
    pub retired: bool,
}

#[derive(Clone, Debug)]
pub struct ItemInput {
    pub kind: String,
    pub room_id: Option<Uuid>,
    pub needs_repair: bool,
    pub note: Option<String>,
}

#[derive(Debug)]
pub enum Refusal {
    NumberTaken,
    /// The numbers would go past the highest allowed one.
    NumberOutOfRange,
    /// Not a room of the school, or an archived one.
    Room,
    NotFound,
    Retired,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        match e.as_db_error().map(|d| d.code().code()) {
            Some("23505") => Refusal::NumberTaken,
            Some("23514") => Refusal::NumberOutOfRange,
            Some("23503") => Refusal::Room,
            _ => Refusal::Db(Error::Postgres(e)),
        }
    }
}

/// Which items a list holds. The default is everything in service.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub number: Option<i32>,
    pub room_id: Option<Uuid>,
    pub no_room: bool,
    pub kind: Option<String>,
    pub needs_repair: Option<bool>,
    pub retired: bool,
}

const SELECT: &str = "SELECT i.id, i.number, i.kind, i.room_id, r.name, c.name, i.needs_repair, i.note, i.retired_at IS NOT NULL";
const FROM: &str = " FROM inventory_items i \
    LEFT JOIN rooms r ON r.school_id = i.school_id AND r.id = i.room_id \
    LEFT JOIN campuses c ON c.school_id = r.school_id AND c.id = r.campus_id";

fn from_row(r: &tokio_postgres::Row) -> Result<Item> {
    Ok(Item {
        id: r.try_get(0)?,
        number: r.try_get(1)?,
        kind: r.try_get(2)?,
        room_id: r.try_get(3)?,
        room: r.try_get(4)?,
        campus: r.try_get(5)?,
        needs_repair: r.try_get(6)?,
        note: r.try_get(7)?,
        retired: r.try_get(8)?,
    })
}

/// A page of matching items by number, and how many match in all (0 past the last page).
pub async fn list(tx: &impl GenericClient, f: &Filter, limit: i64, offset: i64) -> Result<(Vec<Item>, i64)> {
    let rows = tx
        .query_typed(
            &format!(
                "{SELECT}, count(*) OVER () {FROM} \
                  WHERE ($1::int IS NULL OR i.number = $1) \
                    AND ($2::uuid IS NULL OR i.room_id = $2) \
                    AND (NOT $3 OR i.room_id IS NULL) \
                    AND ($4::text IS NULL OR i.kind = $4) \
                    AND ($5::bool IS NULL OR i.needs_repair = $5) \
                    AND (i.retired_at IS NOT NULL) = $6 \
                  ORDER BY i.number LIMIT $7 OFFSET $8"
            ),
            &[
                (&f.number, Type::INT4),
                (&f.room_id, Type::UUID),
                (&f.no_room, Type::BOOL),
                (&f.kind, Type::TEXT),
                (&f.needs_repair, Type::BOOL),
                (&f.retired, Type::BOOL),
                (&limit, Type::INT8),
                (&offset, Type::INT8),
            ],
        )
        .await?;
    let total = rows.first().map(|r| r.try_get(9)).transpose()?.unwrap_or(0);
    Ok((rows.iter().map(from_row).collect::<Result<_>>()?, total))
}

pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<Item>> {
    let rows = tx.query_typed(&format!("{SELECT}{FROM} WHERE i.id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(from_row).transpose()
}

/// The number proposed for the next item.
pub async fn next_number(tx: &impl GenericClient) -> Result<i32> {
    let rows = tx.query_typed("SELECT coalesce(max(number), 0) + 1 FROM inventory_items", &[]).await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.unwrap_or(1))
}

/// The types already in use, to offer while typing and to filter by.
pub async fn kinds(tx: &impl GenericClient) -> Result<Vec<String>> {
    let rows = tx.query_typed("SELECT DISTINCT kind FROM inventory_items ORDER BY kind LIMIT 200", &[]).await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

#[derive(Clone, Debug)]
pub struct RoomOption {
    pub id: Uuid,
    pub name: String,
    pub campus: Option<String>,
    pub archived: bool,
    /// Some item is in it, so an archived one is still worth filtering by.
    pub holds_items: bool,
}

pub async fn rooms(tx: &impl GenericClient) -> Result<Vec<RoomOption>> {
    let rows = tx
        .query_typed(
            "SELECT r.id, r.name, c.name, r.archived_at IS NOT NULL, \
                    EXISTS (SELECT 1 FROM inventory_items i WHERE i.school_id = r.school_id AND i.room_id = r.id) \
               FROM rooms r LEFT JOIN campuses c ON c.school_id = r.school_id AND c.id = r.campus_id \
              ORDER BY c.name NULLS FIRST, r.name, r.id",
            &[],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(RoomOption { id: r.try_get(0)?, name: r.try_get(1)?, campus: r.try_get(2)?, archived: r.try_get(3)?, holds_items: r.try_get(4)? })
        })
        .collect()
}

/// The name of a room items can be put in now.
async fn open_room(tx: &impl GenericClient, id: Option<Uuid>) -> std::result::Result<Option<String>, Refusal> {
    let Some(id) = id else { return Ok(None) };
    let rows = tx.query_typed("SELECT name FROM rooms WHERE id = $1 AND archived_at IS NULL", &[(&id, Type::UUID)]).await?;
    Ok(Some(rows.first().ok_or(Refusal::Room)?.try_get(0)?))
}

/// Adds one item per id, numbered consecutively from `first` or from the highest number plus one,
/// all or none. Returns the first number.
pub async fn add(req: &Request<'_>, ids: &[Uuid], first: Option<i32>, input: &ItemInput) -> std::result::Result<i32, Refusal> {
    let room = open_room(&req.tx, input.room_id).await?;
    let rows = req
        .tx
        .query_typed(
            "WITH base AS (SELECT coalesce($1::int, coalesce(max(number), 0) + 1) AS first FROM inventory_items) \
             INSERT INTO inventory_items (id, school_id, number, kind, room_id, needs_repair, note) \
             SELECT n.id, $2, base.first + n.ord::int - 1, $3, $4, $5, $6 \
               FROM base, unnest($7::uuid[]) WITH ORDINALITY AS n(id, ord) \
             RETURNING id, number",
            &[
                (&first, Type::INT4),
                (&req.actor.school_id, Type::UUID),
                (&input.kind, Type::TEXT),
                (&input.room_id, Type::UUID),
                (&input.needs_repair, Type::BOOL),
                (&input.note, Type::TEXT),
                (&ids, Type::UUID_ARRAY),
            ],
        )
        .await?;
    let mut events = Vec::with_capacity(rows.len());
    let mut lowest = i32::MAX;
    for row in &rows {
        let (id, number): (Uuid, i32) = (row.try_get(0)?, row.try_get(1)?);
        lowest = lowest.min(number);
        events.push(
            AuditEvent::new(actions::CREATED, ENTITY, id)
                .change("item_number", Value::Null, json!(number))
                .change("type", Value::Null, json!(input.kind))
                .change("room", Value::Null, json!(room))
                .change("needs_repair", Value::Null, json!(input.needs_repair))
                .change("note", Value::Null, json!(input.note)),
        );
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(lowest)
}

/// The item, locked, if it is in the expected state: in service, or retired.
async fn locked(req: &Request<'_>, id: Uuid, retired: bool) -> std::result::Result<Item, Refusal> {
    let rows = req.tx.query_typed(&format!("{SELECT}{FROM} WHERE i.id = $1 FOR UPDATE OF i"), &[(&id, Type::UUID)]).await?;
    let item = rows.first().map(from_row).transpose()?.ok_or(Refusal::NotFound)?;
    if item.retired != retired {
        return Err(if item.retired { Refusal::Retired } else { Refusal::NotFound });
    }
    Ok(item)
}

/// Changes an item in service, a move included. An archived room may be kept, never chosen.
pub async fn update(req: &Request<'_>, id: Uuid, number: i32, input: &ItemInput) -> std::result::Result<(), Refusal> {
    let old = locked(req, id, false).await?;
    let room = if old.room_id == input.room_id { old.room.clone() } else { open_room(&req.tx, input.room_id).await? };
    let mut event = AuditEvent::new(actions::UPDATED, ENTITY, id);
    if old.number != number {
        event = event.change("item_number", json!(old.number), json!(number));
    }
    if old.kind != input.kind {
        event = event.change("type", json!(old.kind), json!(input.kind));
    }
    if old.room_id != input.room_id {
        event = event.change("room", json!(old.room), json!(room));
    }
    if old.needs_repair != input.needs_repair {
        event = event.change("needs_repair", json!(old.needs_repair), json!(input.needs_repair));
    }
    if old.note != input.note {
        event = event.change("note", json!(old.note), json!(input.note));
    }
    if event.changes.as_object().is_some_and(serde_json::Map::is_empty) {
        return Ok(());
    }
    req.tx
        .query_typed(
            "UPDATE inventory_items SET number = $2, kind = $3, room_id = $4, needs_repair = $5, note = $6 WHERE id = $1",
            &[
                (&id, Type::UUID),
                (&number, Type::INT4),
                (&input.kind, Type::TEXT),
                (&input.room_id, Type::UUID),
                (&input.needs_repair, Type::BOOL),
                (&input.note, Type::TEXT),
            ],
        )
        .await?;
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// Retires an item (`retire`) or brings a retired one back, with a reason.
pub async fn set_retired(req: &Request<'_>, id: Uuid, retire: bool, reason: &str) -> std::result::Result<(), Refusal> {
    locked(req, id, !retire).await?;
    req.tx
        .query_typed(
            "UPDATE inventory_items SET retired_at = CASE WHEN $2 THEN now() END WHERE id = $1",
            &[(&id, Type::UUID), (&retire, Type::BOOL)],
        )
        .await?;
    let action = if retire { actions::RETIRED } else { actions::RESTORED };
    audit(&req.tx, req, req.request_id, &AuditEvent::new(action, ENTITY, id).reason(reason)).await?;
    Ok(())
}

/// One change to many items (FR-013).
#[derive(Clone, Copy, Debug)]
pub enum Many<'a> {
    /// To a room, or to none.
    Move(Option<Uuid>),
    /// Whether they need a repair.
    Condition(bool),
    /// With one reason for all.
    Retire(&'a str),
}

/// Applies `change` to the items of `ids`, all or none, with one history entry each, in a fixed number of
/// statements. Items already retired, and those the change does not alter, are left as they are. An id
/// that is not an item of the school refuses everything. Returns how many changed.
pub async fn change_many(req: &Request<'_>, ids: &[Uuid], change: Many<'_>) -> std::result::Result<usize, Refusal> {
    let ids: Vec<Uuid> = ids.iter().copied().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let rows = req.tx.query_typed(&format!("{SELECT}{FROM} WHERE i.id = ANY($1) ORDER BY i.id FOR UPDATE OF i"), &[(&ids, Type::UUID_ARRAY)]).await?;
    if rows.len() != ids.len() {
        return Err(Refusal::NotFound);
    }
    let mut items = rows.iter().map(from_row).collect::<Result<Vec<_>>>()?;
    items.retain(|i| {
        !i.retired
            && match change {
                Many::Move(room) => i.room_id != room,
                Many::Condition(repair) => i.needs_repair != repair,
                Many::Retire(_) => true,
            }
    });
    let room = if let Many::Move(room) = change { open_room(&req.tx, room).await? } else { None };
    let changed: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    if changed.is_empty() {
        return Ok(0);
    }
    match change {
        Many::Move(room) => {
            req.tx.execute_typed("UPDATE inventory_items SET room_id = $2 WHERE id = ANY($1)", &[(&changed, Type::UUID_ARRAY), (&room, Type::UUID)]).await?
        }
        Many::Condition(repair) => {
            req.tx.execute_typed("UPDATE inventory_items SET needs_repair = $2 WHERE id = ANY($1)", &[(&changed, Type::UUID_ARRAY), (&repair, Type::BOOL)]).await?
        }
        Many::Retire(_) => req.tx.execute_typed("UPDATE inventory_items SET retired_at = now() WHERE id = ANY($1)", &[(&changed, Type::UUID_ARRAY)]).await?,
    };
    let events: Vec<AuditEvent> = items
        .iter()
        .map(|i| match change {
            Many::Move(_) => AuditEvent::new(actions::UPDATED, ENTITY, i.id).change("room", json!(i.room), json!(room)),
            Many::Condition(repair) => AuditEvent::new(actions::UPDATED, ENTITY, i.id).change("needs_repair", json!(i.needs_repair), json!(repair)),
            Many::Retire(reason) => AuditEvent::new(actions::RETIRED, ENTITY, i.id).reason(reason),
        })
        .collect();
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(changed.len())
}

/// One entry of an item's history.
#[derive(Clone, Debug)]
pub struct HistoryRow {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub actor_name_ar: Option<String>,
    pub actor_name_latin: Option<String>,
    pub action: String,
    pub reason: Option<String>,
    pub changes: Value,
}

/// Newest first.
pub async fn history(tx: &impl GenericClient, id: Uuid) -> Result<Vec<HistoryRow>> {
    let rows = tx
        .query_typed(
            "SELECT a.occurred_at, p.name_ar, p.name_latin, a.action, a.reason, a.changes, a.id \
               FROM audit_events a \
               LEFT JOIN memberships m ON m.school_id = a.school_id AND m.id = a.actor_membership_id \
               LEFT JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
              WHERE a.entity_type = 'inventory_item' AND a.entity_id = $1 \
              ORDER BY a.occurred_at DESC, a.id DESC LIMIT 100",
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(HistoryRow {
                id: r.try_get(6)?,
                at: r.try_get(0)?,
                actor_name_ar: r.try_get(1)?,
                actor_name_latin: r.try_get(2)?,
                action: r.try_get(3)?,
                reason: r.try_get(4)?,
                changes: r.try_get(5)?,
            })
        })
        .collect()
}
