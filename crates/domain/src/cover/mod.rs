//! Cover rules (feature 004 User Story 2; data-model.md `Cover decision`, `Cover assignment`; research
//! R7 to R9). No I/O.

pub mod decision;
pub mod eligibility;

pub use decision::{CoverError, ValidatedDecision, check_expected_decision, validate_decision};
pub use eligibility::{BlockedReason, CandidateInput, Eligibility, classify};

/// What a cover decision says about a session (`cover_decision_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DecisionKind {
    Assigned,
    Cancelled,
    /// Decided, with a note: nobody covers it, and it stays on the desk as still needing cover.
    Uncovered,
}

impl DecisionKind {
    pub const ALL: [DecisionKind; 3] = [
        DecisionKind::Assigned,
        DecisionKind::Cancelled,
        DecisionKind::Uncovered,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DecisionKind::Assigned => "assigned",
            DecisionKind::Cancelled => "cancelled",
            DecisionKind::Uncovered => "uncovered",
        }
    }

    pub fn parse(text: &str) -> Option<DecisionKind> {
        DecisionKind::ALL.into_iter().find(|k| k.as_str() == text)
    }
}

/// Why an assignment ended (`cover_end_cause`). Removing a substitute is a new decision, so it ends the
/// old assignment as `Replaced`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EndCause {
    Replaced,
    AbsenceWithdrawn,
    AbsenceAmended,
}

impl EndCause {
    pub const ALL: [EndCause; 3] = [
        EndCause::Replaced,
        EndCause::AbsenceWithdrawn,
        EndCause::AbsenceAmended,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            EndCause::Replaced => "replaced",
            EndCause::AbsenceWithdrawn => "absence_withdrawn",
            EndCause::AbsenceAmended => "absence_amended",
        }
    }

    pub fn parse(text: &str) -> Option<EndCause> {
        EndCause::ALL.into_iter().find(|c| c.as_str() == text)
    }
}

/// What a substitute was chosen despite (`override_flag`): each needs a reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverrideFlag {
    Busy,
    OutsideAvailability,
}

impl OverrideFlag {
    pub const ALL: [OverrideFlag; 2] = [OverrideFlag::Busy, OverrideFlag::OutsideAvailability];

    pub fn as_str(self) -> &'static str {
        match self {
            OverrideFlag::Busy => "busy",
            OverrideFlag::OutsideAvailability => "outside_availability",
        }
    }

    pub fn parse(text: &str) -> Option<OverrideFlag> {
        OverrideFlag::ALL.into_iter().find(|f| f.as_str() == text)
    }
}
