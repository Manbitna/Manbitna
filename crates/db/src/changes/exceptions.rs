//! Withdrawing a published holiday or closure (feature 003 US5 T098, T102; FR-014; data-model.md `Calendar
//! exception`; research R5, R16).
//!
//! Publishing an exception is part of [`super::publish`] (any mix of drafts, one publication). Withdrawing one
//! takes it back with a reason: the exception becomes `withdrawn`, and `reconcile_window` runs over the dates it
//! covered, so the sessions it cancelled (cancel reason `holiday` or `closure`, never one the office cancelled)
//! return when they are still editable. The past is never touched: a session that has started, or is locked or
//! taught, keeps what it had (research R7). The first 14 days are reconciled at once, the rest is returned for
//! the queue; a publication of kind `changes` records it, so the progress is visible.

use chrono::NaiveDate;
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::actions;
use super::publish::{concerned_by_range, write_publication};
use super::split_windows;
use crate::audit::{AuditEvent, audit};
use crate::calendar::CalendarException;
use crate::context::Request;
use crate::timetable::preview::{Named, audience_counts};
use crate::timetable::publish::{PublicationRow, get_publication};
use crate::timetable::reconcile::{self, Counts};
use crate::timetable::{Outcome, Refusal, name_of};

/// A withdrawal that has been applied in the transaction.
#[derive(Clone, Debug)]
pub struct Withdrawn {
    pub exception: CalendarException,
    pub publication: PublicationRow,
    pub sessions: Counts,
    /// The windows left for the queue after the first 14 days.
    pub windows: Vec<(NaiveDate, NaiveDate)>,
}

/// Withdraws a published exception (`calendar_exception.withdrawn`, reason required).
pub async fn withdraw(
    req: &Request<'_>,
    id: Uuid,
    publication_id: Uuid,
    today: NaiveDate,
    reason: &str,
) -> Outcome<Withdrawn> {
    let tx = &req.tx;
    tx.query_typed(
        "SELECT 1 FROM calendar_exceptions WHERE id = $1 FOR UPDATE",
        &[(&id, Type::UUID)],
    )
    .await?;
    let e = crate::calendar::exceptions::get(tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    if e.status != "published" {
        return Err(Refusal::NotPublished);
    }
    tx.execute_typed(
        "UPDATE calendar_exceptions SET status = 'withdrawn', reason = $2, updated_at = now() WHERE id = $1 AND status = 'published'",
        &[(&id, Type::UUID), (&reason, Type::TEXT)],
    )
    .await?;
    // The dates that have not started: the past keeps what it had.
    let from = e.starts_on.max(today);
    let to = e.ends_on.max(from);
    let (counts, windows, until) = match split_windows(from, to) {
        Some(((a, b), rest)) => (reconcile::reconcile_window(tx, a, b).await?, rest, b),
        None => (Counts::default(), Vec::new(), to),
    };
    let (groups, teachers) = concerned_by_range(tx, from, to.max(from), e.programme_id).await?;
    let group_ids: Vec<Uuid> = groups.into_iter().collect();
    let staff_ids: Vec<Uuid> = teachers.into_iter().collect();
    let group_names = names(
        tx,
        "SELECT id, label, NULL::text FROM groups WHERE id = ANY ($1) ORDER BY label, id",
        &group_ids,
    )
    .await?;
    let teacher_names = names(
        tx,
        "SELECT st.id, p.name_ar, p.name_latin FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = ANY ($1) ORDER BY p.name_ar, st.id",
        &staff_ids,
    )
    .await?;
    let (students, guardians) = audience_counts(
        tx,
        &group_ids,
        from,
        to.max(from.succ_opt().unwrap_or(from)),
    )
    .await?;
    let affected_to = to.max(from.succ_opt().unwrap_or(from));
    write_publication(
        req,
        publication_id,
        from,
        affected_to,
        &group_names,
        &teacher_names,
        students,
        guardians,
        counts,
        if windows.is_empty() {
            affected_to
        } else {
            until
        },
    )
    .await?;
    super::publish::settle(req).await?;
    let event = AuditEvent::new(actions::EXCEPTION_WITHDRAWN, "calendar_exception", id)
        .reason(reason)
        .change("status", json!("published"), json!("withdrawn"))
        .change("sessions_returned", json!(null), json!(counts.updated))
        .change(
            "publication_id",
            json!(null),
            json!(publication_id.to_string()),
        );
    audit(tx, req, req.request_id, &event).await?;
    let exception = crate::calendar::exceptions::get(tx, id)
        .await?
        .ok_or(Refusal::NotFound)?;
    let publication = get_publication(tx, publication_id)
        .await?
        .ok_or(Refusal::NotFound)?;
    Ok(Withdrawn {
        exception,
        publication,
        sessions: counts,
        windows,
    })
}

async fn names(
    tx: &impl tokio_postgres::GenericClient,
    sql: &str,
    ids: &[Uuid],
) -> crate::Result<Vec<Named>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx.query_typed(sql, &[(&ids, Type::UUID_ARRAY)]).await?;
    rows.iter()
        .map(|r| {
            Ok(Named {
                id: r.try_get(0)?,
                name: name_of(r.try_get(1)?, r.try_get(2)?),
            })
        })
        .collect()
}
