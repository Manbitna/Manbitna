//! Ending a role and ending a person's sessions, the part web and API share (feature 001 T071,
//! T072; FR-010, FR-018, FR-019, FR-020).
//!
//! Both surfaces call `db::memberships` (which writes the `membership.ended` and `sessions.revoked`
//! audit events in the request's transaction) and turn its refusals into the same message keys, so
//! the Arabic explanation a person reads on the web is the one the Android app shows from the
//! problem details.

use chrono::NaiveDate;
use db::memberships::{EndError, EndSessionsError};

/// How a refused end is explained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndRefusal {
    /// A field is wrong: the field name and the message key.
    Field(&'static str, &'static str),
    /// The role cannot be ended in its state: the message key.
    State(&'static str),
    /// It would leave the school with nobody able to manage roles (FR-019): problem `last_manager`.
    LastManager,
    /// No such membership in this school.
    NotFound,
}

/// What to tell the person about a refused end, or `None` for a database failure.
pub fn end_refusal(error: &EndError) -> Option<EndRefusal> {
    match error {
        EndError::ReasonRequired => Some(EndRefusal::Field("reason", "validation-reason-required")),
        EndError::DateInvalid => Some(EndRefusal::Field("ends_on", "validation-end-date-invalid")),
        EndError::NotActive => Some(EndRefusal::State("membership-end-not-active")),
        EndError::LastManager => Some(EndRefusal::LastManager),
        EndError::NotFound => Some(EndRefusal::NotFound),
        EndError::Db(_) => None,
    }
}

/// What to tell the person about refused end-of-sessions, or `None` for a database failure.
pub fn end_sessions_refusal(error: &EndSessionsError) -> Option<EndRefusal> {
    match error {
        EndSessionsError::ReasonRequired => {
            Some(EndRefusal::Field("reason", "validation-reason-required"))
        }
        EndSessionsError::NotFound => Some(EndRefusal::NotFound),
        EndSessionsError::Db(_) => None,
    }
}

/// A date field that is not a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDay;

/// A day typed as `YYYY-MM-DD` (Arabic-Indic digits accepted); `Ok(None)` when blank.
pub fn parse_day(text: &str) -> Result<Option<NaiveDate>, InvalidDay> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(&arabic::digits::fold_digits(text), "%Y-%m-%d")
        .map(Some)
        .map_err(|_| InvalidDay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_has_its_explanation() {
        assert_eq!(
            end_refusal(&EndError::LastManager),
            Some(EndRefusal::LastManager)
        );
        assert_eq!(
            end_refusal(&EndError::ReasonRequired),
            Some(EndRefusal::Field("reason", "validation-reason-required"))
        );
        assert_eq!(
            end_refusal(&EndError::NotActive),
            Some(EndRefusal::State("membership-end-not-active"))
        );
        assert_eq!(
            end_sessions_refusal(&EndSessionsError::NotFound),
            Some(EndRefusal::NotFound)
        );
        assert!(end_refusal(&EndError::Db(db::Error::Data("x".into()))).is_none());
    }

    #[test]
    fn days_accept_arabic_indic_digits_and_blank() {
        assert_eq!(parse_day(""), Ok(None));
        assert_eq!(
            parse_day("2026-11-30"),
            Ok(NaiveDate::from_ymd_opt(2026, 11, 30))
        );
        assert_eq!(
            parse_day("٢٠٢٦-١١-٣٠"),
            Ok(NaiveDate::from_ymd_opt(2026, 11, 30))
        );
        assert!(parse_day("30/11/2026").is_err());
    }
}
