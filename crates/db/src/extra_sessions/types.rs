//! The school's session types (FR-005, FR-005a; research R7): list, add, rename, hide, show. Changes are
//! the direction's (the caller checks the role) and audited. The 1 to 12 active rule is checked here
//! first and again by the deferred constraint trigger, settled before the call returns.

use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::timetable::constraint_of;

/// A session type as stored. The label of an unrenamed default is `None`: the reader's language decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeRow {
    pub id: Uuid,
    pub default_key: Option<String>,
    pub label: Option<String>,
    pub active: bool,
    pub position: i16,
}

const SELECT: &str = "SELECT id, default_key::text, label, active, position FROM extra_session_types";

fn row_of(r: &tokio_postgres::Row) -> crate::Result<TypeRow> {
    Ok(TypeRow { id: r.try_get(0)?, default_key: r.try_get(1)?, label: r.try_get(2)?, active: r.try_get(3)?, position: r.try_get(4)? })
}

/// The school's types in display order; hidden ones only when `all`.
pub async fn list(tx: &impl GenericClient, all: bool) -> crate::Result<Vec<TypeRow>> {
    let rows = tx.query_typed(&format!("{SELECT} WHERE ($1 OR active) ORDER BY position, created_at, id"), &[(&all, Type::BOOL)]).await?;
    rows.iter().map(row_of).collect()
}

/// One type.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> crate::Result<Option<TypeRow>> {
    let rows = tx.query_typed(&format!("{SELECT} WHERE id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(row_of).transpose()
}

/// Types are school settings: the director's and the administrators' (FR-005a, 001).
fn office(req: &Request<'_>) -> Outcome<()> {
    if super::is_office(req) { Ok(()) } else { Err(Refusal::NotReachable) }
}

async fn active_count(tx: &impl GenericClient) -> crate::Result<i64> {
    Ok(tx.query_typed("SELECT count(*) FROM extra_session_types WHERE active", &[]).await?[0].try_get(0)?)
}

/// Settles the deferred 1..12 trigger now, so a refusal is this call's and not the commit's.
async fn settle(req: &Request<'_>) -> Outcome<()> {
    req.tx.batch_execute("SET CONSTRAINTS extra_session_types_guard IMMEDIATE").await.map_err(|e| match constraint_of(&e) {
        Some((_, "extra_session_types_active_count")) => Refusal::TypesLimit,
        _ => Refusal::Db(crate::Error::Postgres(e)),
    })?;
    req.tx.batch_execute("SET CONSTRAINTS extra_session_types_guard DEFERRED").await?;
    Ok(())
}

/// Adds an active type with the school's label (already checked by `domain::extra_sessions::types::label`).
pub async fn add(req: &Request<'_>, label: &str) -> Outcome<TypeRow> {
    office(req)?;
    if !domain::extra_sessions::types::active_count_ok(active_count(&req.tx).await? + 1) {
        return Err(Refusal::TypesLimit);
    }
    let rows = req
        .tx
        .query_typed(
            "INSERT INTO extra_session_types (id, school_id, label, position) \
             VALUES (app.uuid_v7(), (SELECT app.current_school_id()), $1, \
                     (SELECT coalesce(max(position), 0) + 1 FROM extra_session_types)) RETURNING id",
            &[(&label, Type::TEXT)],
        )
        .await?;
    let id: Uuid = rows[0].try_get(0)?;
    settle(req).await?;
    let event = AuditEvent::new(actions::TYPE_ADDED, "extra_session_type", id).change("label", json!(null), json!(label));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Renames a type (the default's catalogue label is replaced by the school's words).
pub async fn rename(req: &Request<'_>, id: Uuid, label: &str) -> Outcome<TypeRow> {
    office(req)?;
    let before = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    req.tx
        .execute_typed("UPDATE extra_session_types SET label = $2, updated_at = now() WHERE id = $1", &[(&id, Type::UUID), (&label, Type::TEXT)])
        .await?;
    let event = AuditEvent::new(actions::TYPE_CHANGED, "extra_session_type", id).change("label", json!(before.label), json!(label));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Hides (`false`) or shows (`true`) a type. Sessions that use a hidden type keep it.
pub async fn set_active(req: &Request<'_>, id: Uuid, active: bool) -> Outcome<TypeRow> {
    office(req)?;
    let before = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if before.active == active {
        return Ok(before);
    }
    let after_count = active_count(&req.tx).await? + if active { 1 } else { -1 };
    if !domain::extra_sessions::types::active_count_ok(after_count) {
        return Err(Refusal::TypesLimit);
    }
    req.tx
        .execute_typed("UPDATE extra_session_types SET active = $2, updated_at = now() WHERE id = $1", &[(&id, Type::UUID), (&active, Type::BOOL)])
        .await?;
    settle(req).await?;
    let event = AuditEvent::new(actions::TYPE_CHANGED, "extra_session_type", id).change("active", json!(before.active), json!(active));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}
