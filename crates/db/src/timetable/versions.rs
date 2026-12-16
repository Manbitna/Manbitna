//! Timetable versions (feature 003 US4 T077; data-model.md `Timetable`; FR-011, FR-014; research R2,
//! R6, R16): list, create (blank, or cloned with every `slot_key` kept), change the label and dates of
//! a draft, and discard a draft. Publishing and withdrawing a published version are in `publish.rs`.
//!
//! One draft regular version at a time (`draft_exists`); a special version needs its last day; the
//! first day is never before today (`effective_date_in_past`). A clone is audited
//! (`timetable.cloned`), a discard too; a blank draft and the edits inside a draft are scratch work and
//! are not (research R16).

use chrono::{DateTime, NaiveDate, Utc};
use domain::timetable::{Kind, check_range};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::{Outcome, Refusal, actions, clone, constraint_of};
use crate::Result;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;

/// A version with its slot count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimetableRow {
    pub id: Uuid,
    /// `regular` or `special`.
    pub kind: String,
    pub label: String,
    /// `draft`, `published`, `superseded`, `discarded` or `withdrawn`.
    pub status: String,
    pub effective_from: NaiveDate,
    /// Exclusive.
    pub effective_to: Option<NaiveDate>,
    pub based_on_id: Option<Uuid>,
    pub replaces_id: Option<Uuid>,
    pub publication_id: Option<Uuid>,
    pub published_at: Option<DateTime<Utc>>,
    pub closed_reason: Option<String>,
    pub slot_count: i64,
}

pub(crate) const SELECT: &str = "SELECT t.id, t.kind::text, t.label, t.status::text, t.effective_from, t.effective_to, t.based_on_id, t.replaces_id, \
            t.publication_id, t.published_at, t.closed_reason, \
            (SELECT count(*) FROM timetable_slots sl WHERE sl.timetable_id = t.id AND sl.removed_at IS NULL) \
       FROM timetables t";

pub(crate) fn row_of(r: &tokio_postgres::Row) -> Result<TimetableRow> {
    Ok(TimetableRow {
        id: r.try_get(0)?,
        kind: r.try_get(1)?,
        label: r.try_get(2)?,
        status: r.try_get(3)?,
        effective_from: r.try_get(4)?,
        effective_to: r.try_get(5)?,
        based_on_id: r.try_get(6)?,
        replaces_id: r.try_get(7)?,
        publication_id: r.try_get(8)?,
        published_at: r.try_get(9)?,
        closed_reason: r.try_get(10)?,
        slot_count: r.try_get(11)?,
    })
}

/// The versions, newest first (drafts, then by first day), optionally of one kind or one status.
pub async fn list(
    tx: &impl GenericClient,
    kind: Option<&str>,
    status: Option<&str>,
) -> Result<Vec<TimetableRow>> {
    let rows = tx
        .query_typed(
            &format!(
                "{SELECT} WHERE ($1::text IS NULL OR t.kind::text = $1) AND ($2::text IS NULL OR t.status::text = $2) \
                  ORDER BY (t.status = 'draft') DESC, t.effective_from DESC, t.created_at DESC, t.id"
            ),
            &[(&kind, Type::TEXT), (&status, Type::TEXT)],
        )
        .await?;
    rows.iter().map(row_of).collect()
}

/// One version.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<TimetableRow>> {
    let rows = tx
        .query_typed(&format!("{SELECT} WHERE t.id = $1"), &[(&id, Type::UUID)])
        .await?;
    rows.first().map(row_of).transpose()
}

/// A version to create.
#[derive(Clone, Debug)]
pub struct NewTimetable {
    pub id: Uuid,
    pub kind: Kind,
    pub label: String,
    pub effective_from: NaiveDate,
    /// Exclusive; required for a special version, none for a regular one.
    pub effective_to: Option<NaiveDate>,
    /// Copy every slot, keeping each `slot_key`, from this version.
    pub clone_from: Option<Uuid>,
}

fn range_refusal((field, key): (&'static str, &'static str)) -> Refusal {
    if key == "effective_date_in_past" {
        Refusal::EffectiveDateInPast
    } else {
        Refusal::Invalid(field, key)
    }
}

/// Creates a draft, blank or cloned.
pub async fn create(
    req: &Request<'_>,
    today: NaiveDate,
    new: &NewTimetable,
) -> Outcome<TimetableRow> {
    check_range(new.kind, new.effective_from, new.effective_to, today).map_err(range_refusal)?;
    let by = req.actor.membership_id;
    if let Some(source) = new.clone_from {
        let found = req
            .tx
            .query_typed(
                "SELECT status::text FROM timetables WHERE id = $1",
                &[(&source, Type::UUID)],
            )
            .await?;
        match found.first() {
            None => return Err(Refusal::UnknownReference("clone_from_id")),
            Some(r) if r.try_get::<_, String>(0)? == "discarded" => {
                return Err(Refusal::UnknownReference("clone_from_id"));
            }
            Some(_) => {}
        }
    }
    let kind = new.kind.as_str();
    req.tx
        .execute_typed(
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, effective_to, based_on_id, created_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2::text::timetable_kind, $3, $4, $5, $6, $7)",
            &[
                (&new.id, Type::UUID),
                (&kind, Type::TEXT),
                (&new.label, Type::TEXT),
                (&new.effective_from, Type::DATE),
                (&new.effective_to, Type::DATE),
                (&new.clone_from, Type::UUID),
                (&by, Type::UUID),
            ],
        )
        .await
        .map_err(|e| match constraint_of(&e) {
            Some(("23505", "timetables_one_draft_regular")) => Refusal::DraftExists,
            _ => Refusal::Db(crate::Error::Postgres(e)),
        })?;
    if let Some(source) = new.clone_from {
        let copied = clone::clone_slots(&req.tx, source, new.id, by).await?;
        let event = AuditEvent::new(actions::CLONED, "timetable", new.id)
            .change("based_on_id", json!(null), json!(source.to_string()))
            .change("slots", json!(null), json!(copied))
            .change("kind", json!(null), json!(kind))
            .change(
                "effective_from",
                json!(null),
                json!(new.effective_from.to_string()),
            );
        audit(&req.tx, req, req.request_id, &event).await?;
    }
    get(&req.tx, new.id).await?.ok_or(Refusal::NotFound)
}

/// What a draft's label and dates can change to; `None` keeps the value.
#[derive(Clone, Debug, Default)]
pub struct TimetableChange {
    pub label: Option<String>,
    pub effective_from: Option<NaiveDate>,
    /// `Some(None)` clears the end (a regular version has none).
    pub effective_to: Option<Option<NaiveDate>>,
}

/// Changes the label or dates of a draft.
pub async fn update(
    req: &Request<'_>,
    today: NaiveDate,
    id: Uuid,
    change: &TimetableChange,
) -> Outcome<TimetableRow> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if old.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    let kind = Kind::parse(&old.kind).ok_or(Refusal::NotFound)?;
    let label = change.label.clone().unwrap_or_else(|| old.label.clone());
    let from = change.effective_from.unwrap_or(old.effective_from);
    let to = change.effective_to.unwrap_or(old.effective_to);
    // An unchanged first day that has passed since the draft was made is not a new past date: only a
    // change of the first day is held to today. (Publishing holds it again.)
    if change.effective_from.is_some() || change.effective_to.is_some() {
        let floor = if change.effective_from.is_some() {
            today
        } else {
            from
        };
        check_range(kind, from, to, floor).map_err(range_refusal)?;
    }
    req.tx
        .execute_typed(
            "UPDATE timetables SET label = $2, effective_from = $3, effective_to = $4 WHERE id = $1",
            &[(&id, Type::UUID), (&label, Type::TEXT), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await
        .map_err(|e| match constraint_of(&e) {
            Some(("23514", "timetables_frozen")) => Refusal::NotADraft,
            _ => Refusal::Db(crate::Error::Postgres(e)),
        })?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Discards a draft (`timetable.discarded`).
pub async fn discard(req: &Request<'_>, id: Uuid, reason: Option<&str>) -> Outcome<TimetableRow> {
    let old = get(&req.tx, id).await?.ok_or(Refusal::NotFound)?;
    if old.status != "draft" {
        return Err(Refusal::NotADraft);
    }
    req.tx
        .execute_typed(
            "UPDATE timetables SET status = 'discarded' WHERE id = $1 AND status = 'draft'",
            &[(&id, Type::UUID)],
        )
        .await?;
    let mut event = AuditEvent::new(actions::DISCARDED, "timetable", id).change(
        "status",
        json!("draft"),
        json!("discarded"),
    );
    if let Some(reason) = reason.filter(|r| !r.trim().is_empty()) {
        event = event.reason(reason);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}
