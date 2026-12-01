//! Sessions: cancel and reinstate, and the injection point of the register-marks check (feature
//! 003 US5 T095, T096, T102; data-model.md `Session`; research R5, R7, R16).
//!
//! [`cancel`] and [`reinstate`] are the only code paths of the application that set or clear
//! `status = 'cancelled'` for the office (`office`) and for an absence (`teacher_absence`, feature 004).
//! The holiday and closure cancellations are written by reconcile (`timetable::reconcile`), the one
//! statement that applies `app.desired_sessions`, and are lifted by withdrawing the exception.
//!
//! [`cancel`] refuses a session that is not editable (research R7: taught, locked, or no longer
//! scheduled or changed) with `session_not_editable`, and one with register marks with
//! `session_has_marks`; the second goes through `RegisterMarksPort`, taken as a parameter. What exists
//! until feature 004 is [`NoRegisterMarks`], the always-false stub: it is the single place that decides,
//! and 004 swaps it for `db::registers::has_marks` (004 T071) and nowhere else.
//!
//! A cancel of a session whose date has passed is allowed when it was never taught or locked, so the
//! office can clear an outstanding register for a session that did not happen (FR-015).

use chrono::{NaiveDate, NaiveTime};
use domain::ports::{PortError, RegisterMarksPort};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::timetable::{Outcome, Refusal};

/// Audit actions of the sessions (research R16).
pub mod actions {
    pub const CANCELLED: &str = "session.cancelled";
    pub const REINSTATED: &str = "session.reinstated";
}

/// Why a session is cancelled by a person: `office` (003) or `teacher_absence` (004's cover decision).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelReason {
    Office,
    TeacherAbsence,
}

impl CancelReason {
    pub fn as_str(self) -> &'static str {
        match self {
            CancelReason::Office => "office",
            CancelReason::TeacherAbsence => "teacher_absence",
        }
    }
}

/// The state of a session as a change needs it.
#[derive(Clone, Debug)]
pub struct SessionState {
    pub status: String,
    pub locked: bool,
    pub taught: bool,
    pub cancel_reason: Option<String>,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub room_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
    pub group_id: Uuid,
    /// Whether the session's start is still ahead, in the school's clock.
    pub not_started: bool,
}

impl SessionState {
    /// Scheduled or changed, never locked, never taught (research R7).
    pub fn editable(&self) -> bool {
        matches!(self.status.as_str(), "scheduled" | "changed") && !self.locked && !self.taught
    }
}

/// Reads a session, locking its row when `lock` (the writes of a publish do).
pub async fn state(tx: &impl GenericClient, id: Uuid, lock: bool) -> crate::Result<Option<SessionState>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT s.status::text, s.locked_at IS NOT NULL, s.taught_at IS NOT NULL, s.cancel_reason::text, s.session_date, \
                        s.start_time, s.end_time, s.room_id, s.teacher_id, s.group_id, \
                        (s.session_date + s.start_time) > (now() AT TIME ZONE sc.timezone) \
                   FROM sessions s JOIN schools sc ON sc.id = s.school_id WHERE s.id = $1{}",
                if lock { " FOR UPDATE OF s" } else { "" }
            ),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(SessionState {
                status: r.try_get(0)?,
                locked: r.try_get(1)?,
                taught: r.try_get(2)?,
                cancel_reason: r.try_get(3)?,
                session_date: r.try_get(4)?,
                start_time: r.try_get(5)?,
                end_time: r.try_get(6)?,
                room_id: r.try_get(7)?,
                teacher_id: r.try_get(8)?,
                group_id: r.try_get(9)?,
                not_started: r.try_get(10)?,
            })
        })
        .transpose()
}

/// Cancels a session for `reason` (`session.cancelled`, with the note as the audit reason). Refuses a
/// session that is not editable (`session_not_editable`) or that has register marks (`session_has_marks`).
pub async fn cancel(req: &Request<'_>, marks: &impl RegisterMarksPort, session_id: Uuid, reason: CancelReason, note: Option<&str>) -> Outcome<()> {
    let before = state(&req.tx, session_id, true).await?.ok_or(Refusal::NotFound)?;
    if !before.editable() {
        return Err(Refusal::SessionNotEditable);
    }
    match marks.has_marks(session_id).await {
        Ok(false) => {}
        Ok(true) => return Err(Refusal::SessionHasMarks),
        Err(e) => return Err(Refusal::Db(crate::Error::Data(format!("{e:?}")))),
    }
    let reason_text = reason.as_str();
    req.tx
        .execute_typed(
            "UPDATE sessions SET status = 'cancelled', cancel_reason = $2::text::cancel_reason, cancel_note = $3, updated_at = now() WHERE id = $1",
            &[(&session_id, Type::UUID), (&reason_text, Type::TEXT), (&note, Type::TEXT)],
        )
        .await?;
    let mut event = AuditEvent::new(actions::CANCELLED, "session", session_id)
        .change("status", json!(before.status), json!("cancelled"))
        .change("cancel_reason", json!(null), json!(reason_text))
        .change("session_date", json!(null), json!(before.session_date.to_string()));
    if let Some(note) = note {
        event = event.reason(note);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// Lifts a cancel of the reason given (`session.reinstated`): only a session cancelled for
/// `expected` returns, to `changed` when a published change pinned a field and to `scheduled` otherwise.
/// A holiday or closure cancel is lifted by withdrawing the exception, never here.
pub async fn reinstate(req: &Request<'_>, session_id: Uuid, expected: CancelReason) -> Outcome<()> {
    let before = state(&req.tx, session_id, true).await?.ok_or(Refusal::NotFound)?;
    if before.status != "cancelled" || before.locked || before.taught || before.cancel_reason.as_deref() != Some(expected.as_str()) {
        return Err(Refusal::SessionNotEditable);
    }
    req.tx
        .execute_typed(
            "UPDATE sessions SET status = CASE WHEN overridden <> '{}' THEN 'changed'::session_status ELSE 'scheduled'::session_status END, \
                    cancel_reason = NULL, cancel_note = NULL, updated_at = now() WHERE id = $1",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    let event = AuditEvent::new(actions::REINSTATED, "session", session_id)
        .change("status", json!("cancelled"), json!("scheduled"))
        .change("cancel_reason", json!(expected.as_str()), json!(null));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// The register-marks port until feature 004 exists: no session has marks, so nothing is refused
/// with `session_has_marks`. 004 replaces it with `db::registers::has_marks` here and nowhere else.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRegisterMarks;

impl RegisterMarksPort for NoRegisterMarks {
    async fn has_marks(&self, _session_id: Uuid) -> Result<bool, PortError> {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(f: F) -> F::Output {
        let mut f = pin!(f);
        let mut cx = Context::from_waker(Waker::noop());
        loop {
            if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }

    #[test]
    fn the_stub_says_no_session_has_marks() {
        let port = NoRegisterMarks;
        for n in [0u128, 1, u128::MAX] {
            assert_eq!(block_on(port.has_marks(Uuid::from_u128(n))), Ok(false));
        }
    }

    #[test]
    fn only_scheduled_or_changed_unlocked_sessions_are_editable() {
        let base = SessionState {
            status: "scheduled".into(),
            locked: false,
            taught: false,
            cancel_reason: None,
            session_date: NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
            start_time: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            room_id: None,
            teacher_id: None,
            group_id: Uuid::nil(),
            not_started: true,
        };
        assert!(base.editable());
        assert!(SessionState { status: "changed".into(), ..base.clone() }.editable());
        for status in ["cancelled", "taught", "withdrawn"] {
            assert!(!SessionState { status: status.into(), ..base.clone() }.editable(), "{status}");
        }
        assert!(!SessionState { locked: true, ..base.clone() }.editable());
        assert!(!SessionState { taught: true, ..base }.editable());
    }
}
