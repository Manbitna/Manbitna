//! Calendar exceptions: holidays and closures, as drafts (feature 003 T028; data-model.md `Calendar
//! exception`, FR-001, FR-014).
//!
//! A draft is drafted, changed and discarded here (`draft -> withdrawn`). It never touches a session:
//! publishing it, and withdrawing a published one, belong to the changes story. A draft cannot start
//! before today (research R6), evaluated in the school's time zone.

use chrono::NaiveDate;
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, classify, today};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarException {
    pub id: Uuid,
    /// `holiday` or `closure`.
    pub kind: String,
    pub label: String,
    pub starts_on: NaiveDate,
    /// Exclusive.
    pub ends_on: NaiveDate,
    /// `None`: all programmes.
    pub programme_id: Option<Uuid>,
    /// `draft`, `published` or `withdrawn`.
    pub status: String,
    pub publication_id: Option<Uuid>,
}

/// What a person typed for an exception, already checked by `domain::calendar`.
#[derive(Clone, Debug)]
pub struct ExceptionInput {
    pub kind: String,
    pub label: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub programme_id: Option<Uuid>,
}

/// The kinds an exception can have.
pub const KINDS: [&str; 2] = ["holiday", "closure"];

const COLUMNS: &str =
    "id, kind::text, label, starts_on, ends_on, programme_id, status::text, publication_id";

fn from_row(r: &tokio_postgres::Row) -> Result<CalendarException> {
    Ok(CalendarException {
        id: r.try_get(0)?,
        kind: r.try_get(1)?,
        label: r.try_get(2)?,
        starts_on: r.try_get(3)?,
        ends_on: r.try_get(4)?,
        programme_id: r.try_get(5)?,
        status: r.try_get(6)?,
        publication_id: r.try_get(7)?,
    })
}

fn programme_json(p: &Option<Uuid>) -> Value {
    p.map_or(Value::Null, |p| json!(p.to_string()))
}

/// Exceptions by start date. `status` narrows to one status (`None`: every status but `withdrawn`);
/// `from` and `to` narrow to those that touch the half-open window `[from, to)`.
pub async fn list(
    tx: &impl GenericClient,
    status: Option<&str>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> Result<Vec<CalendarException>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS} FROM calendar_exceptions \
                  WHERE (CASE WHEN $1::text IS NULL THEN status <> 'withdrawn' ELSE status::text = $1 END) \
                    AND ($2::date IS NULL OR ends_on > $2) AND ($3::date IS NULL OR starts_on < $3) \
                  ORDER BY starts_on, label, id"
            ),
            &[(&status, Type::TEXT), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// One exception.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<CalendarException>> {
    let rows = tx
        .query_typed(
            &format!("SELECT {COLUMNS} FROM calendar_exceptions WHERE id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// Drafts a holiday or closure (`calendar_exception.drafted`). The start date is today or later.
pub async fn draft(
    req: &Request<'_>,
    id: Uuid,
    input: &ExceptionInput,
) -> Outcome<CalendarException> {
    let today = today(req).await?;
    if domain::calendar::check_effective_date(input.starts_on, today).is_err() {
        return Err(Refusal::EffectiveDateInPast);
    }
    let rows = req
        .tx
        .query_typed(
            &format!(
                "INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, programme_id, created_by) \
                 VALUES ($1, $2, $3::text::exception_kind, $4, $5, $6, $7, $8) RETURNING {COLUMNS}"
            ),
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&input.kind, Type::TEXT),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
                (&input.programme_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "programme_id"))?;
    let e = from_row(&rows[0])?;
    let event = AuditEvent::new(actions::EXCEPTION_DRAFTED, "calendar_exception", id)
        .change("kind", Value::Null, json!(e.kind))
        .change("label", Value::Null, json!(e.label))
        .change("starts_on", Value::Null, json!(e.starts_on.to_string()))
        .change("ends_on", Value::Null, json!(e.ends_on.to_string()))
        .change("programme_id", Value::Null, programme_json(&e.programme_id));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(e)
}

/// Changes a draft (`calendar_exception.updated`, with the fields that changed). Only a draft
/// changes: anything else is `NotADraft`. The start date is today or later.
pub async fn update(
    req: &Request<'_>,
    id: Uuid,
    input: &ExceptionInput,
) -> Outcome<CalendarException> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if old.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    let today = today(req).await?;
    if domain::calendar::check_effective_date(input.starts_on, today).is_err() {
        return Err(Refusal::EffectiveDateInPast);
    }
    if old.kind == input.kind
        && old.label == input.label
        && old.starts_on == input.starts_on
        && old.ends_on == input.ends_on
        && old.programme_id == input.programme_id
    {
        return Ok(old);
    }
    let rows = req
        .tx
        .query_typed(
            &format!(
                "UPDATE calendar_exceptions SET kind = $2::text::exception_kind, label = $3, starts_on = $4, \
                        ends_on = $5, programme_id = $6, updated_at = now() \
                  WHERE id = $1 AND status = 'draft' RETURNING {COLUMNS}"
            ),
            &[
                (&id, Type::UUID),
                (&input.kind, Type::TEXT),
                (&input.label, Type::TEXT),
                (&input.starts_on, Type::DATE),
                (&input.ends_on, Type::DATE),
                (&input.programme_id, Type::UUID),
            ],
        )
        .await
        .map_err(|e| classify(e, "label", "programme_id"))?;
    let e = from_row(rows.first().ok_or(Refusal::NotADraft)?)?;
    let mut event = AuditEvent::new(actions::EXCEPTION_UPDATED, "calendar_exception", id);
    if old.kind != e.kind {
        event = event.change("kind", json!(old.kind), json!(e.kind));
    }
    if old.label != e.label {
        event = event.change("label", json!(old.label), json!(e.label));
    }
    if old.starts_on != e.starts_on {
        event = event.change(
            "starts_on",
            json!(old.starts_on.to_string()),
            json!(e.starts_on.to_string()),
        );
    }
    if old.ends_on != e.ends_on {
        event = event.change(
            "ends_on",
            json!(old.ends_on.to_string()),
            json!(e.ends_on.to_string()),
        );
    }
    if old.programme_id != e.programme_id {
        event = event.change(
            "programme_id",
            programme_json(&old.programme_id),
            programme_json(&e.programme_id),
        );
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(e)
}

/// Throws a draft away (`calendar_exception.discarded`, `draft -> withdrawn`), with the reason.
pub async fn discard(req: &Request<'_>, id: Uuid, reason: &str) -> Outcome<CalendarException> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if old.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    let rows = req
        .tx
        .query_typed(
            &format!(
                "UPDATE calendar_exceptions SET status = 'withdrawn', reason = $2, updated_at = now() \
                  WHERE id = $1 AND status = 'draft' RETURNING {COLUMNS}"
            ),
            &[(&id, Type::UUID), (&reason, Type::TEXT)],
        )
        .await?;
    let e = from_row(rows.first().ok_or(Refusal::NotADraft)?)?;
    let event = AuditEvent::new(actions::EXCEPTION_DISCARDED, "calendar_exception", id)
        .reason(reason)
        .change("status", json!("draft"), json!("withdrawn"));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(e)
}
