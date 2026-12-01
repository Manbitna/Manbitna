//! Cover candidate eligibility classification (feature 004 US2 T069; research R9).

use crate::cover::OverrideFlag;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockedReason {
    AbsentThemselves,
    ConfirmedAbsence,
    NotActive,
}

impl BlockedReason {
    pub fn as_str(self) -> &'static str {
        match self {
            BlockedReason::AbsentThemselves => "absent_themselves",
            BlockedReason::ConfirmedAbsence => "confirmed_absence",
            BlockedReason::NotActive => "not_active",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Eligibility {
    Suggested,
    NeedsOverride(Vec<OverrideFlag>),
    Blocked(Vec<BlockedReason>),
}

/// Facts gathered for one staff member against one session (research R9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandidateInput {
    pub is_absent_person: bool,
    pub has_confirmed_absence: bool,
    /// `staff.starts_on <= session_date && (staff.ends_on.is_none() || session_date < ends_on)`.
    pub active_on_date: bool,
    pub has_overlapping_session: bool,
    /// True when the session fits inside a declared availability window, OR when the staff member
    /// has no declared availability windows (research R9).
    pub within_availability: bool,
}

pub fn classify(c: &CandidateInput) -> Eligibility {
    let mut blocked = Vec::new();
    if c.is_absent_person {
        blocked.push(BlockedReason::AbsentThemselves);
    }
    if c.has_confirmed_absence {
        blocked.push(BlockedReason::ConfirmedAbsence);
    }
    if !c.active_on_date {
        blocked.push(BlockedReason::NotActive);
    }
    if !blocked.is_empty() {
        return Eligibility::Blocked(blocked);
    }

    let mut flags = Vec::new();
    if c.has_overlapping_session {
        flags.push(OverrideFlag::Busy);
    }
    if !c.within_availability {
        flags.push(OverrideFlag::OutsideAvailability);
    }
    if !flags.is_empty() {
        return Eligibility::NeedsOverride(flags);
    }

    Eligibility::Suggested
}
