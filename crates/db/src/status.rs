//! Student status changes (feature 002; research R9): the append-only history and the status of
//! today, written in one transaction.
//!
//! Every arrow of the state diagram (`domain::students::can_move`) writes one row of
//! `student_status_changes` (actor, effective date, mandatory reason) and updates `students.status`
//! and `status_since` in the same transaction, so the stored status is always the status today. A
//! mistaken change is corrected by a new row, never by an edit. Ending a student's group
//! enrolments on a withdrawal is feature 003's, through `domain::ports::EnrolmentPort`: the port the
//! caller hands in is called in this transaction, after the status row and before the audit event, so
//! the memberships end or the whole change rolls back. This module writes no membership.

use chrono::NaiveDate;
use domain::ports::{EnrolmentPort, PortError};
use domain::students::{self, StatusError, StudentStatus};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit};
use crate::context::Actor;
use crate::Error;

/// Why a status change was refused.
#[derive(Debug)]
pub enum StatusFailure {
    /// No such student in this school.
    NotFound,
    /// A rule of the state diagram: `invalid_status_transition`, `status_date_invalid` or
    /// `guardian_required`.
    Rule(StatusError),
    /// The reason is shorter than 3 characters.
    ReasonRequired,
    /// The enrolment port failed: the transaction is unusable and the request answers an internal error.
    Port(PortError),
    Db(Error),
}

impl From<Error> for StatusFailure {
    fn from(e: Error) -> Self {
        StatusFailure::Db(e)
    }
}

impl From<tokio_postgres::Error> for StatusFailure {
    fn from(e: tokio_postgres::Error) -> Self {
        StatusFailure::Db(Error::Postgres(e))
    }
}

/// What a change did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusChanged {
    pub from: StudentStatus,
    pub to: StudentStatus,
    pub effective_on: NaiveDate,
    pub change_id: Uuid,
}

/// The reason of a first status row, and of an approval with none typed.
pub const REASON_ENROLMENT: &str = "enrolment";

/// Moves a student along the state diagram, in the request's transaction. `today` is the
/// school-local date: a change may not be dated after it, nor before the previous change.
/// Activating (an applicant, or re-enrolling) needs a current guardian link unless the student is
/// an adult learner. Moving to an archived status (withdrawn or graduated) ends the student's open
/// group enrolments through `enrolments`, in this transaction (research R9).
#[allow(clippy::too_many_arguments)]
pub async fn change_status(
    tx: &impl GenericClient,
    enrolments: &impl EnrolmentPort,
    actor: &Actor,
    request_id: Uuid,
    student_id: Uuid,
    to: StudentStatus,
    effective_on: NaiveDate,
    reason: &str,
    today: NaiveDate,
    change_id: Uuid,
) -> std::result::Result<StatusChanged, StatusFailure> {
    let rows = tx
        .query_typed(
            "SELECT s.status::text, s.adult_learner, \
                    (SELECT max(c.effective_on) FROM public.student_status_changes c \
                      WHERE c.school_id = s.school_id AND c.student_id = s.id), \
                    (SELECT count(*) FROM public.guardian_links l \
                      WHERE l.school_id = s.school_id AND l.student_id = s.id \
                        AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)) \
               FROM public.students s \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 FOR UPDATE OF s",
            &[(&student_id, Type::UUID), (&today, Type::DATE)],
        )
        .await?;
    let Some(row) = rows.first() else { return Err(StatusFailure::NotFound) };
    let status: String = row.try_get(0)?;
    let from = StudentStatus::parse(&status).ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?;
    let adult: bool = row.try_get(1)?;
    let previous: Option<NaiveDate> = row.try_get(2)?;
    let guardians = usize::try_from(row.try_get::<_, i64>(3)?).unwrap_or(0);

    students::check_status_change(from, to, effective_on, previous, today, adult, guardians).map_err(StatusFailure::Rule)?;
    let reason = match reason.trim() {
        // Approving an applicant needs no words (FR-029): the history says why the pupil is here.
        "" if (from, to) == (StudentStatus::Applicant, StudentStatus::Enrolled) => REASON_ENROLMENT,
        typed => typed,
    };
    if reason.chars().count() < 3 {
        return Err(StatusFailure::ReasonRequired);
    }

    let to_text = to.as_str();
    let from_text = from.as_str();
    tx.execute_typed(
        "INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
         VALUES ($1, $2, $3, $4::text::student_status, $5::text::student_status, $6, $7, $8)",
        &[
            (&change_id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&student_id, Type::UUID),
            (&from_text, Type::TEXT),
            (&to_text, Type::TEXT),
            (&effective_on, Type::DATE),
            (&reason, Type::TEXT),
            (&actor.membership_id, Type::UUID),
        ],
    )
    .await?;
    tx.execute_typed(
        "UPDATE public.students SET status = $2::text::student_status, status_since = $3, updated_at = now() WHERE id = $1",
        &[(&student_id, Type::UUID), (&to_text, Type::TEXT), (&effective_on, Type::DATE)],
    )
    .await?;
    if to.is_archived() {
        enrolments.end_enrolments_for_student(student_id, effective_on, reason).await.map_err(StatusFailure::Port)?;
    }
    audit(
        tx,
        actor,
        request_id,
        &AuditEvent::new(actions::STUDENT_STATUS_CHANGED, "student", student_id)
            .reason(reason)
            .change("status", json!(from_text), json!(to_text))
            .change("effective_on", Value::Null, json!(effective_on.to_string())),
    )
    .await?;
    Ok(StatusChanged { from, to, effective_on, change_id })
}
