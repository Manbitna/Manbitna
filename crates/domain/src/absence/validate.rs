//! Validation of teacher absence reports, edits, withdrawals and amendments
//! (feature 004 T048; data-model.md `Teacher absence`; FR-001, FR-011).

use chrono::{DateTime, Duration, Utc};

/// Maximum duration of a single absence (data-model.md `Teacher absence.ends_at`).
pub const MAX_ABSENCE_DAYS: i64 = 60;
/// Maximum characters for `reason`, `late_reason` and `withdrawn_reason`.
pub const MAX_TEXT_CHARS: usize = 280;
/// Minimum trimmed characters for any mandatory reason (`late_reason`, `withdrawn_reason`, `change_reason`).
pub const MIN_REASON_CHARS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbsenceError {
    RangeInvalid,
    TooLong,
    ReasonTooLong,
    LateReasonRequired,
    LateReasonTooLong,
    ReasonRequired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedReport {
    pub on_behalf: bool,
    pub entered_after_start: bool,
    pub reason: Option<String>,
    pub late_reason: Option<String>,
}

pub fn clean_optional_reason(raw: Option<&str>) -> Result<Option<String>, AbsenceError> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_TEXT_CHARS {
        return Err(AbsenceError::ReasonTooLong);
    }
    Ok(Some(trimmed.to_string()))
}

pub fn validate_required_reason(raw: Option<&str>) -> Result<String, AbsenceError> {
    let trimmed = raw.map(str::trim).unwrap_or_default();
    let len = trimmed.chars().count();
    if len < MIN_REASON_CHARS {
        return Err(AbsenceError::ReasonRequired);
    }
    if len > MAX_TEXT_CHARS {
        return Err(AbsenceError::ReasonTooLong);
    }
    Ok(trimmed.to_string())
}

pub fn validate_range(starts_at: DateTime<Utc>, ends_at: DateTime<Utc>) -> Result<(), AbsenceError> {
    if ends_at <= starts_at {
        return Err(AbsenceError::RangeInvalid);
    }
    if ends_at - starts_at > Duration::days(MAX_ABSENCE_DAYS) {
        return Err(AbsenceError::TooLong);
    }
    Ok(())
}

/// Validates a new absence report and derives `entered_after_start` + the FR-011 late-reason rule: someone else
/// enters it and `session_started`, one of the sessions it affects has already begun.
#[allow(clippy::too_many_arguments)]
pub fn validate_report(
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    reason: Option<&str>,
    on_behalf: bool,
    reported_at: DateTime<Utc>,
    late_reason: Option<&str>,
    session_started: bool,
) -> Result<ValidatedReport, AbsenceError> {
    validate_range(starts_at, ends_at)?;
    let reason = clean_optional_reason(reason)?;
    let entered_after_start = reported_at > starts_at;
    let cleaned_late = match late_reason.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > MAX_TEXT_CHARS => return Err(AbsenceError::LateReasonTooLong),
        Some(s) => Some(s.to_string()),
        None => None,
    };
    if on_behalf && session_started {
        match cleaned_late.as_deref() {
            Some(s) if s.chars().count() >= MIN_REASON_CHARS => {}
            _ => return Err(AbsenceError::LateReasonRequired),
        }
    }
    Ok(ValidatedReport {
        on_behalf,
        entered_after_start,
        reason,
        late_reason: cleaned_late,
    })
}

/// Validates an edit to a still-`reported` absence.
pub fn validate_edit(
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    reason: Option<&str>,
) -> Result<Option<String>, AbsenceError> {
    validate_range(starts_at, ends_at)?;
    clean_optional_reason(reason)
}
