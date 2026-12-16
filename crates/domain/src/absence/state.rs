//! Absence state machine (feature 004 T048; data-model.md `Teacher absence.status`).

/// The state of an absence (`absence_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AbsenceStatus {
    Reported,
    Confirmed,
    Withdrawn,
}

impl AbsenceStatus {
    pub const ALL: [AbsenceStatus; 3] = [
        AbsenceStatus::Reported,
        AbsenceStatus::Confirmed,
        AbsenceStatus::Withdrawn,
    ];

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

    /// Reported -> confirmed or withdrawn; confirmed -> withdrawn. Withdrawn is final.
    pub fn can_become(self, next: AbsenceStatus) -> bool {
        matches!(
            (self, next),
            (
                AbsenceStatus::Reported,
                AbsenceStatus::Confirmed | AbsenceStatus::Withdrawn
            ) | (AbsenceStatus::Confirmed, AbsenceStatus::Withdrawn)
        )
    }

    /// Times and reason may be edited in place only while `reported`.
    pub fn can_edit(self) -> bool {
        self == AbsenceStatus::Reported
    }

    pub fn can_confirm(self) -> bool {
        self == AbsenceStatus::Reported
    }

    pub fn can_withdraw(self) -> bool {
        matches!(self, AbsenceStatus::Reported | AbsenceStatus::Confirmed)
    }

    /// An amendment replaces a confirmed absence with a new confirmed one.
    pub fn can_amend(self) -> bool {
        self == AbsenceStatus::Confirmed
    }
}
