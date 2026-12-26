//! Ending a role and ending a person's sessions (feature 001 T071, T072; FR-010, FR-018, FR-019,
//! FR-020; data-model.md `Membership.status`, `Membership.ends_on`, `Membership.ended_reason`).
//!
//! Both run inside the request's transaction and write their audit event in it, so a change and
//! its record stand or fall together. Revocation needs nothing more: `app.begin_request` reads the
//! membership's status and window on every request, so the next request of the person is refused.

use chrono::NaiveDate;
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::Error;

/// The audit action of an ended role.
pub const MEMBERSHIP_ENDED: &str = "membership.ended";

/// Shortest reason, as in `contracts/openapi.yaml` (`Reason`, `EndMembership`).
pub const MIN_REASON_CHARS: usize = 3;

/// Why a role could not be ended.
#[derive(Debug)]
pub enum EndError {
    /// No such membership in this school (another school's is invisible, row-level security).
    NotFound,
    /// Only an `active` membership can be ended (an invited one is withdrawn by revoking its
    /// invitation).
    NotActive,
    /// The reason is missing or shorter than [`MIN_REASON_CHARS`].
    ReasonRequired,
    /// The end date is before the membership began or after today. A later date would need a job
    /// to flip the status, so it is refused rather than half-done.
    DateInvalid,
    /// It would leave the school with no active membership holding `manage_roles` (FR-019).
    LastManager,
    Db(Error),
}

impl From<Error> for EndError {
    fn from(e: Error) -> Self {
        EndError::Db(e)
    }
}

impl From<tokio_postgres::Error> for EndError {
    fn from(e: tokio_postgres::Error) -> Self {
        EndError::Db(Error::from(e))
    }
}

impl std::fmt::Display for EndError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EndError::NotFound => f.write_str("no such membership"),
            EndError::NotActive => f.write_str("the membership is not active"),
            EndError::ReasonRequired => f.write_str("a reason is required"),
            EndError::DateInvalid => f.write_str("the end date is not valid"),
            EndError::LastManager => f.write_str("the school would be left without a manager"),
            EndError::Db(e) => write!(f, "{e}"),
        }
    }
}

/// Whether a failure is the deferred guard of FR-019 (`school_has_manager`), which fires at commit
/// when two requests race past the pre-check in [`end`].
pub fn is_last_manager(error: &Error) -> bool {
    match error {
        Error::Postgres(e) => e
            .as_db_error()
            .is_some_and(|d| d.constraint() == Some("school_has_manager")),
        Error::Data(_) => false,
    }
}

/// A role that was ended.
#[derive(Clone, Debug)]
pub struct EndedMembership {
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub role: String,
    pub ends_on: NaiveDate,
}

/// Ends the `active` membership `membership_id` of the actor's school on `ends_on` (today when `None`; the first day
/// without the role; today or earlier, not before it began) for `reason`, and audits it as
/// `membership.ended` with the actor, the time and the reason.
///
/// Refused with [`EndError::LastManager`] when no other active membership would hold `manage_roles`
/// (FR-019); the deferred constraint trigger of migration 0003 remains the safety net for a race.
pub async fn end(
    req: &Request<'_>,
    membership_id: Uuid,
    ends_on: Option<NaiveDate>,
    reason: &str,
) -> std::result::Result<EndedMembership, EndError> {
    let reason = reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(EndError::ReasonRequired);
    }
    let timezone = req.actor.school.timezone.as_str();
    let rows = req
        .tx
        .query_typed(
            "SELECT m.person_id, m.role::text, m.status::text, m.starts_on, (now() AT TIME ZONE $2)::date \
               FROM memberships m WHERE m.id = $1 FOR UPDATE",
            &[(&membership_id, Type::UUID), (&timezone, Type::TEXT)],
        )
        .await?;
    let row = rows.first().ok_or(EndError::NotFound)?;
    let person_id: Uuid = row.try_get(0).map_err(Error::from)?;
    let role: String = row.try_get(1).map_err(Error::from)?;
    let status: String = row.try_get(2).map_err(Error::from)?;
    let starts_on: NaiveDate = row.try_get(3).map_err(Error::from)?;
    let today: NaiveDate = row.try_get(4).map_err(Error::from)?;
    if status != "active" {
        return Err(EndError::NotActive);
    }
    let ends_on = ends_on.unwrap_or(today);
    if ends_on < starts_on || ends_on > today {
        return Err(EndError::DateInvalid);
    }

    if req.actor.school.status == "active" {
        let left = req
            .tx
            .query_typed(
                "SELECT EXISTS (SELECT 1 FROM memberships m \
                                  JOIN permission_grants g ON g.school_id = m.school_id AND g.membership_id = m.id \
                                 WHERE m.status = 'active' AND m.role <> 'support' AND m.id <> $1 \
                                   AND g.permission = 'manage_roles' AND g.revoked_at IS NULL \
                                   AND (g.ends_at IS NULL OR g.ends_at > now()))",
                &[(&membership_id, Type::UUID)],
            )
            .await?;
        let another_manager: bool = left[0].try_get(0).map_err(Error::from)?;
        if !another_manager {
            return Err(EndError::LastManager);
        }
    }

    req.tx
        .query_typed(
            "UPDATE memberships SET status = 'ended', ends_on = $2, ended_reason = $3 WHERE id = $1",
            &[(&membership_id, Type::UUID), (&ends_on, Type::DATE), (&reason, Type::TEXT)],
        )
        .await?;
    let _ = crate::conversations::access::mark_membership_revoked(&req.tx, membership_id).await;
    let event = AuditEvent::new(MEMBERSHIP_ENDED, "membership", membership_id)
        .reason(reason)
        .change("status", json!("active"), json!("ended"))
        .change("ends_on", serde_json::Value::Null, json!(ends_on.to_string()))
        .change("role", json!(role), serde_json::Value::Null);
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(EndedMembership { membership_id, person_id, role, ends_on })
}

/// Why a person's sessions could not be ended.
#[derive(Debug)]
pub enum EndSessionsError {
    /// No such membership in this school, or one with no account yet (an invitation not accepted
    /// has no session to end).
    NotFound,
    ReasonRequired,
    Db(Error),
}

impl From<Error> for EndSessionsError {
    fn from(e: Error) -> Self {
        EndSessionsError::Db(e)
    }
}

impl From<tokio_postgres::Error> for EndSessionsError {
    fn from(e: tokio_postgres::Error) -> Self {
        EndSessionsError::Db(Error::from(e))
    }
}

impl std::fmt::Display for EndSessionsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EndSessionsError::NotFound => f.write_str("no such membership with an account"),
            EndSessionsError::ReasonRequired => f.write_str("a reason is required"),
            EndSessionsError::Db(e) => write!(f, "{e}"),
        }
    }
}

/// Ends every live session of the account behind the membership `target_membership_id`
/// (`app.revoke_sessions`, which refuses a caller who is not the account itself, a director or an
/// administrator of the school, and writes the `sessions.revoked` audit event with the reason).
/// Sessions belong to the account, not to a school, so the person is signed out on every device.
/// Returns how many sessions ended.
pub async fn end_sessions(
    req: &Request<'_>,
    target_membership_id: Uuid,
    reason: &str,
) -> std::result::Result<u32, EndSessionsError> {
    let reason = reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(EndSessionsError::ReasonRequired);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT m.account_id FROM memberships m WHERE m.id = $1",
            &[(&target_membership_id, Type::UUID)],
        )
        .await?;
    let account_id: Option<Uuid> = rows
        .first()
        .ok_or(EndSessionsError::NotFound)?
        .try_get(0)
        .map_err(Error::from)?;
    let account_id = account_id.ok_or(EndSessionsError::NotFound)?;
    Ok(crate::auth::revoke_sessions(&req.tx, account_id, reason).await?)
}
