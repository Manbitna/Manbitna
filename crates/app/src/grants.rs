//! Sensitive permission grants, the part web and API share (feature 001 T076, T077; US6; FR-017,
//! FR-020, FR-025).
//!
//! Both surfaces call [`create_grant`] and [`revoke_grant`], so they apply the same rules and write
//! the same audit trail (`db::grants`, in the request's transaction). The rules:
//!
//! - every grant needs the creator to hold `manage_roles` (director, or administrator);
//! - the **cover-desk exception**: a `cover_announcements` grant scoped to one group with an end may
//!   be created by the director, an administrator or the current cover coordinator without
//!   `manage_roles`, through feature 004's cover decision. 004 calls [`create_grant`] with the
//!   cover decision's group and end; the creator is still audited, with `route = cover_desk`;
//! - every grant and every revocation needs its reason, kept apart (`reason`, `revoked_reason`).
//!
//! Who counts as the cover coordinator is feature 004's fact (`RelationshipProvider::is_cover_coordinator`);
//! until it exists the answer is no, so only the director and administrators use the exception.

use chrono::{DateTime, Utc};
use db::context::Request;
use db::grants::{GrantError, GrantRow, NewGrant};
use domain::{Actor, GrantRequest, Permission, RelationshipProvider, grant_route};
use uuid::Uuid;

use crate::http::uuid_v7;
use crate::page::member;

/// A grant as submitted by the web form or the API.
#[derive(Clone, Debug)]
pub struct GrantInput {
    pub membership_id: Uuid,
    pub permission: Permission,
    /// Only for `cover_announcements`: the one group the grant is scoped to.
    pub group_id: Option<Uuid>,
    pub ends_at: Option<DateTime<Utc>>,
    pub reason: String,
}

/// How a refused grant or revocation is explained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantRefusal {
    /// The actor may not do this (403).
    Forbidden,
    /// A field is wrong: the field name and the message key (422).
    Field(&'static str, &'static str),
    /// The grant is not in a state to be revoked: the message key (422).
    State(&'static str),
    /// It would leave the school with nobody able to manage roles (409, `last_manager`).
    LastManager,
    /// No such grant in this school (404).
    NotFound,
}

/// A refusal, or a database failure.
#[derive(Debug)]
pub enum GrantFailure {
    Refused(GrantRefusal),
    Db(db::Error),
}

impl From<db::Error> for GrantFailure {
    fn from(e: db::Error) -> Self {
        GrantFailure::Db(e)
    }
}

fn refusal(error: GrantError) -> GrantFailure {
    GrantFailure::Refused(match error {
        GrantError::ReasonRequired => GrantRefusal::Field("reason", "validation-reason-required"),
        GrantError::NotFound => GrantRefusal::Field("membership_id", "validation-required"),
        GrantError::MembershipEnded => GrantRefusal::Field("membership_id", "grant-error-membership-ended"),
        GrantError::NotApplicable => GrantRefusal::Field("permission", "grant-error-not-applicable"),
        GrantError::EndsInPast => GrantRefusal::Field("ends_at", "grant-error-ends-past"),
        GrantError::AlreadyGranted => GrantRefusal::Field("permission", "grant-error-already-granted"),
        GrantError::NotActive => GrantRefusal::State("grant-error-not-active"),
        GrantError::LastManager => GrantRefusal::LastManager,
        GrantError::Db(e) => return GrantFailure::Db(e),
    })
}

/// The UTC day of `now_ms`, for the cover coordinator's date.
fn today(now_ms: u64) -> chrono::NaiveDate {
    DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default().date_naive()
}

/// Creates a grant for a membership of the actor's school if the policy lets the actor, by one of its
/// two routes (see the module docs), and audits it. `coordinator` answers whether the actor is the
/// current cover coordinator; the caller supplies feature 004's provider (until then
/// [`crate::Relationships`], which says no).
pub async fn create_grant_with(
    req: &Request<'_>,
    input: &GrantInput,
    coordinator: &impl RelationshipProvider,
    now_ms: u64,
) -> Result<GrantRow, GrantFailure> {
    let actor = Actor::Member(member(&req.actor));
    let request = GrantRequest {
        permission: input.permission,
        scoped_to_group: input.group_id.is_some(),
        has_end: input.ends_at.is_some(),
    };
    // The coordinator fact is read only when the answer can matter: not for a manager.
    let is_coordinator = if grant_route(&actor, &request, false).is_ok() {
        false
    } else {
        coordinator.is_cover_coordinator(req.actor.membership_id, today(now_ms)).await
    };
    let route = grant_route(&actor, &request, is_coordinator).map_err(|_| GrantFailure::Refused(GrantRefusal::Forbidden))?;
    db::grants::create(
        req,
        &NewGrant {
            grant_id: uuid_v7(now_ms),
            membership_id: input.membership_id,
            permission: input.permission,
            group_id: input.group_id,
            ends_at: input.ends_at,
            reason: &input.reason,
            route,
        },
    )
    .await
    .map_err(refusal)
}

/// [`create_grant_with`] against the application's relationships ([`crate::Relationships`]).
pub async fn create_grant(req: &Request<'_>, input: &GrantInput, now_ms: u64) -> Result<GrantRow, GrantFailure> {
    create_grant_with(req, input, &crate::Relationships::new(&req.tx), now_ms).await
}

/// Revokes a grant in force. Needs `manage_roles` (the director, or an administrator holding it);
/// the cover-desk exception covers creation only, so a cover grant is ended by its `ends_at` or by a
/// manager.
pub async fn revoke_grant(req: &Request<'_>, grant_id: Uuid, reason: &str) -> Result<GrantRow, GrantFailure> {
    if !crate::page::may(&req.actor, domain::Action::ManageGrants) {
        return Err(GrantFailure::Refused(GrantRefusal::Forbidden));
    }
    db::grants::revoke(req, grant_id, reason).await.map_err(|e| match e {
        GrantError::NotFound => GrantFailure::Refused(GrantRefusal::NotFound),
        other => refusal(other),
    })
}

/// Whether a commit failure is the deferred guard of FR-019 (two requests raced past the pre-check).
pub fn is_last_manager(error: &db::Error) -> bool {
    db::memberships::is_last_manager(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_of_the_database_has_a_message_or_is_a_failure() {
        assert_eq!(
            match refusal(GrantError::ReasonRequired) {
                GrantFailure::Refused(r) => r,
                GrantFailure::Db(_) => unreachable!(),
            },
            GrantRefusal::Field("reason", "validation-reason-required")
        );
        assert!(matches!(
            refusal(GrantError::LastManager),
            GrantFailure::Refused(GrantRefusal::LastManager)
        ));
        assert!(matches!(
            refusal(GrantError::Db(db::Error::Data("x".into()))),
            GrantFailure::Db(_)
        ));
    }
}

/// A permission's stored reason in the reader's language (046 FR-030). The role defaults are stored
/// in English; a reason someone typed is shown as typed.
pub(crate) fn reason_text(tr: i18n::Translator, stored: &str) -> String {
    if stored == "role default" { tr.t("grant-reason-role-default") } else { stored.to_string() }
}
