//! Cover decision validation and optimistic concurrency rules (feature 004 US2 T069; research R9).

use uuid::Uuid;

use crate::absence::{MAX_TEXT_CHARS, MIN_REASON_CHARS};
use crate::cover::{DecisionKind, Eligibility, OverrideFlag};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverError {
    CoverConflict,
    NoteRequired,
    ReasonRequired,
    OverrideReasonRequired,
    SubstituteRequired,
    SubstituteUnavailable,
    TextTooLong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedDecision {
    pub note: Option<String>,
    pub change_reason: Option<String>,
    pub override_flags: Vec<OverrideFlag>,
    pub override_reason: Option<String>,
}

pub fn check_expected_decision(
    expected: Option<Uuid>,
    current: Option<Uuid>,
) -> Result<(), CoverError> {
    if expected == current {
        Ok(())
    } else {
        Err(CoverError::CoverConflict)
    }
}

fn clean_opt(raw: Option<&str>) -> Result<Option<String>, CoverError> {
    let Some(s) = raw else { return Ok(None) };
    let t = s.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.chars().count() > MAX_TEXT_CHARS {
        return Err(CoverError::TextTooLong);
    }
    Ok(Some(t.to_string()))
}

fn require_reason(raw: Option<&str>, missing_err: CoverError) -> Result<String, CoverError> {
    let t = raw.map(str::trim).unwrap_or_default();
    let len = t.chars().count();
    if len < MIN_REASON_CHARS {
        return Err(missing_err);
    }
    if len > MAX_TEXT_CHARS {
        return Err(CoverError::TextTooLong);
    }
    Ok(t.to_string())
}

/// Validates a cover decision's fields, reason rules and candidate eligibility.
#[allow(clippy::too_many_arguments)]
pub fn validate_decision(
    kind: DecisionKind,
    is_change: bool,
    late: bool,
    note: Option<&str>,
    change_reason: Option<&str>,
    substitute_staff_id: Option<Uuid>,
    eligibility: Option<&Eligibility>,
    override_reason: Option<&str>,
) -> Result<ValidatedDecision, CoverError> {
    let clean_note = match kind {
        DecisionKind::Uncovered => Some(require_reason(note, CoverError::NoteRequired)?),
        _ => clean_opt(note)?,
    };

    let clean_change = if is_change || late {
        Some(require_reason(change_reason, CoverError::ReasonRequired)?)
    } else {
        clean_opt(change_reason)?
    };

    let (override_flags, clean_override) = match kind {
        DecisionKind::Assigned => {
            if substitute_staff_id.is_none() {
                return Err(CoverError::SubstituteRequired);
            }
            match eligibility {
                Some(Eligibility::Suggested) => (Vec::new(), clean_opt(override_reason)?),
                Some(Eligibility::NeedsOverride(flags)) => {
                    let r = require_reason(override_reason, CoverError::OverrideReasonRequired)?;
                    (flags.clone(), Some(r))
                }
                Some(Eligibility::Blocked(_)) | None => {
                    return Err(CoverError::SubstituteUnavailable);
                }
            }
        }
        DecisionKind::Cancelled | DecisionKind::Uncovered => (Vec::new(), None),
    };

    Ok(ValidatedDecision {
        note: clean_note,
        change_reason: clean_change,
        override_flags,
        override_reason: clean_override,
    })
}
