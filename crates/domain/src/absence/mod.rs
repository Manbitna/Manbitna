//! Teacher absence rules (feature 004 US1; data-model.md `Teacher absence`; research R8). A skeleton for
//! now: the states of an absence and the transitions the database guard also enforces
//! (`app.teacher_absences_guard`). Validation of a report, the overlap rule and the derivation of affected
//! sessions arrive with User Story 1. No I/O.

/// The state of an absence (`absence_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbsenceStatus {
    Reported,
    Confirmed,
    Withdrawn,
}

impl AbsenceStatus {
    pub const ALL: [AbsenceStatus; 3] = [AbsenceStatus::Reported, AbsenceStatus::Confirmed, AbsenceStatus::Withdrawn];

    pub fn as_str(self) -> &'static str {
        match self {
            AbsenceStatus::Reported => "reported",
            AbsenceStatus::Confirmed => "confirmed",
            AbsenceStatus::Withdrawn => "withdrawn",
        }
    }

    pub fn parse(text: &str) -> Option<AbsenceStatus> {
        AbsenceStatus::ALL.into_iter().find(|s| s.as_str() == text)
    }

    /// Whether an absence may go from this state to `next`: reported to confirmed or withdrawn, confirmed
    /// to withdrawn. A withdrawn absence is final, and a confirmed one is changed only by an amendment (a
    /// linked replacement), never by going back.
    pub fn can_become(self, next: AbsenceStatus) -> bool {
        matches!(
            (self, next),
            (AbsenceStatus::Reported, AbsenceStatus::Confirmed | AbsenceStatus::Withdrawn)
                | (AbsenceStatus::Confirmed, AbsenceStatus::Withdrawn)
        )
    }
}
