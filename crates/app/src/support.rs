//! Support grants, the part web and API share (feature 001 T081; US7; FR-020, FR-022, FR-025).
//!
//! A director, or an administrator holding `manage_roles`, lets one platform operator read the school's
//! records for a stated purpose and a limited time (at most 7 days). Both surfaces call
//! [`create_support_grant`] and [`revoke_support_grant`], which check the policy (`ManageSupportGrants`),
//! the purpose, the operator and the window, and write their audit event in the request's transaction
//! (`db::support`). The web form offers a few durations starting now ([`DURATIONS`]); the API takes
//! `starts_at` and `ends_at`.

use chrono::{DateTime, Duration, Utc};
use db::context::Request;
use db::support::{SupportError, SupportGrantRow};
use domain::Action;
use uuid::Uuid;

use crate::http::uuid_v7;
use crate::page::may;

/// The durations the web form offers, from the moment of the grant: the value of the form field,
/// its length and the message key of its label.
pub const DURATIONS: [(&str, i64, &str); 6] = [
    ("1h", 60, "support-duration-1h"),
    ("2h", 120, "support-duration-2h"),
    ("4h", 240, "support-duration-4h"),
    ("1d", 24 * 60, "support-duration-1d"),
    ("3d", 3 * 24 * 60, "support-duration-3d"),
    ("7d", 7 * 24 * 60, "support-duration-7d"),
];

/// The length of a duration of the form, in minutes.
pub fn duration_minutes(value: &str) -> Option<i64> {
    DURATIONS
        .iter()
        .find(|(v, _, _)| *v == value)
        .map(|(_, minutes, _)| *minutes)
}

/// A support grant as submitted.
#[derive(Clone, Debug)]
pub struct SupportInput {
    pub operator_account_id: Uuid,
    pub purpose: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

impl SupportInput {
    /// A grant that starts now and lasts `minutes`.
    pub fn from_now(
        operator_account_id: Uuid,
        purpose: String,
        now_ms: u64,
        minutes: i64,
    ) -> SupportInput {
        let starts_at =
            DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default();
        SupportInput {
            operator_account_id,
            purpose,
            starts_at,
            ends_at: starts_at + Duration::minutes(minutes),
        }
    }
}

/// How a refused support grant or revocation is explained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportRefusal {
    /// The actor may not do this (403).
    Forbidden,
    /// A field is wrong: the field name and the message key (422).
    Field(&'static str, &'static str),
    /// No such support grant in this school (404).
    NotFound,
    /// The grant has already ended or been revoked: the message key (422).
    State(&'static str),
}

/// A refusal, or a database failure.
#[derive(Debug)]
pub enum SupportFailure {
    Refused(SupportRefusal),
    Db(db::Error),
}

fn refusal(error: SupportError, purpose_field: &'static str) -> SupportFailure {
    SupportFailure::Refused(match error {
        SupportError::PurposeRequired => {
            SupportRefusal::Field(purpose_field, "validation-reason-required")
        }
        SupportError::OperatorUnknown => {
            SupportRefusal::Field("operator", "support-error-operator")
        }
        SupportError::WindowInvalid => SupportRefusal::Field("ends_at", "support-error-window"),
        SupportError::TooLong => SupportRefusal::Field("ends_at", "validation-support-max-days"),
        SupportError::EndsInPast => SupportRefusal::Field("ends_at", "grant-error-ends-past"),
        SupportError::NotFound => SupportRefusal::NotFound,
        SupportError::NotOpen => SupportRefusal::State("support-error-not-open"),
        SupportError::Db(e) => return SupportFailure::Db(e),
    })
}

/// The active operator with this address, if any. Only for a member who manages the school (the
/// database refuses anyone else).
pub async fn operator_for_email(req: &Request<'_>, email: &str) -> Result<Option<Uuid>, db::Error> {
    let wanted = email.trim().to_lowercase();
    Ok(db::support::operators(&req.tx)
        .await?
        .into_iter()
        .find(|o| o.active && o.email.to_lowercase() == wanted)
        .map(|o| o.account_id))
}

/// Creates the support grant if the actor may, and audits it.
pub async fn create_support_grant(
    req: &Request<'_>,
    input: &SupportInput,
    now_ms: u64,
) -> Result<SupportGrantRow, SupportFailure> {
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(SupportFailure::Refused(SupportRefusal::Forbidden));
    }
    db::support::create(
        req,
        &db::support::NewSupportGrant {
            id: uuid_v7(now_ms),
            operator_account_id: input.operator_account_id,
            purpose: &input.purpose,
            starts_at: input.starts_at,
            ends_at: input.ends_at,
        },
    )
    .await
    .map_err(|e| refusal(e, "purpose"))
}

/// Revokes a support grant that has not ended, with a reason, if the actor may; audited.
pub async fn revoke_support_grant(
    req: &Request<'_>,
    id: Uuid,
    reason: &str,
) -> Result<SupportGrantRow, SupportFailure> {
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(SupportFailure::Refused(SupportRefusal::Forbidden));
    }
    db::support::revoke(req, id, reason)
        .await
        .map_err(|e| refusal(e, "reason"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_durations_are_all_within_the_limit() {
        for (value, minutes, _) in DURATIONS {
            assert!(
                minutes > 0 && minutes <= db::support::MAX_DAYS * 24 * 60,
                "{value}"
            );
            assert_eq!(duration_minutes(value), Some(minutes));
        }
        assert_eq!(duration_minutes("8d"), None);
        assert_eq!(duration_minutes(""), None);
    }

    #[test]
    fn a_grant_from_now_ends_after_its_duration() {
        let input = SupportInput::from_now(Uuid::nil(), "x".into(), 1_700_000_000_000, 120);
        assert_eq!(input.ends_at - input.starts_at, Duration::minutes(120));
    }
}
