//! Guardian presence requests (038): reasons, answers, states, who handles a request, who an
//! escalation reaches and which pupils a group request leaves out. Pure rules; storage is in
//! `db::presence`.

use chrono::{Datelike, NaiveDate};

use crate::Role;

/// Item type of the 005 child-specific item (005 FR-032).
pub const ITEM_TYPE: &str = "presence_request";

/// Arrival times a guardian may give (FR-013).
pub const ETA_MINUTES: [i16; 3] = [15, 30, 60];

/// The escalation delay bounds and default (FR-027).
pub const ESCALATION_DEFAULT: i16 = 10;
pub const ESCALATION_MIN: i16 = 5;
pub const ESCALATION_MAX: i16 = 30;

/// At most five proposed slots (FR-004).
pub const MAX_SLOTS: usize = 5;
pub const NOTE_MAX: usize = 280;
pub const PLACE_MAX: usize = 80;
pub const NAME_MAX: usize = 80;
pub const RELATIONSHIP_MAX: usize = 40;
pub const SUBJECT_MAX: usize = 120;
pub const MESSAGE_MAX: usize = 2000;

/// R4: days after a request leaves `open` before the medical label is removed. Proposed, gated on G2.
pub const MEDICAL_LABEL_DAYS: i32 = 90;

macro_rules! codes {
    ($name:ident { $($variant:ident => $code:literal, $json:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            /// The stored code.
            pub const fn code(self) -> &'static str { match self { $(Self::$variant => $code),+ } }
            /// The JSON value (camelCase).
            pub const fn json(self) -> &'static str { match self { $(Self::$variant => $json),+ } }
            pub fn parse(code: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.code() == code || v.json() == code)
            }
        }
    };
}

codes!(Reason {
    TeacherAbsent => "teacher_absent", "teacherAbsent",
    SessionCancelled => "session_cancelled", "sessionCancelled",
    MedicalEmergency => "medical_emergency", "medicalEmergency",
    ProgrammeFinished => "programme_finished", "programmeFinished",
    Removed => "urgent_reason_removed", "urgentReasonRemoved",
});

impl Reason {
    /// The three a sender may choose (FR-002); `SessionCancelled` only comes with a cancelled session
    /// (FR-054) and `Removed` only from retention.
    pub const CHOOSABLE: [Self; 3] = [Self::TeacherAbsent, Self::MedicalEmergency, Self::ProgrammeFinished];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::TeacherAbsent => "presence-reason-teacher-absent",
            Self::SessionCancelled => "presence-reason-session-cancelled",
            Self::MedicalEmergency => "presence-reason-medical-emergency",
            Self::ProgrammeFinished => "presence-reason-programme-finished",
            Self::Removed => "presence-reason-removed",
        }
    }
}

codes!(AnswerKind {
    Coming => "coming", "coming",
    SomeoneElse => "someone_else", "someoneElse",
    CallMe => "call_me", "callMe",
    Slot => "slot", "slot",
    Propose => "propose", "propose",
});

impl AnswerKind {
    /// FR-013 (urgent) and FR-014 (non-urgent).
    pub fn fits(self, urgent: bool) -> bool {
        matches!(self, Self::Coming | Self::SomeoneElse | Self::CallMe) == urgent
    }
}

codes!(Source {
    App => "app", "app",
    LockScreen => "lock_screen", "lockScreen",
    Web => "web", "web",
});

codes!(SlotPolicy {
    Slots => "slots", "slots",
    SlotsOrPropose => "slots_or_propose", "slotsOrPropose",
    GuardianProposes => "guardian_proposes", "guardianProposes",
});

impl SlotPolicy {
    pub fn allows_proposal(self) -> bool {
        !matches!(self, Self::Slots)
    }
    pub fn needs_slots(self) -> bool {
        !matches!(self, Self::GuardianProposes)
    }
}

codes!(State {
    Open => "open", "open",
    HandedOver => "handed_over", "handedOver",
    Closed => "closed", "closed",
    Cancelled => "cancelled", "cancelled",
});

codes!(CollectorKind {
    Guardian => "guardian", "guardian",
    NamedPerson => "named_person", "namedPerson",
    Other => "other", "other",
});

/// What closes a request (data-model.md State transitions).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Transition {
    HandOver,
    Close,
    Cancel,
}

/// The state a transition leads to, or `None` when it is not allowed from `from`.
pub fn transition(from: State, urgent: bool, t: Transition) -> Option<State> {
    match (from, t) {
        (State::Open, Transition::HandOver) if urgent => Some(State::HandedOver),
        (State::Open, Transition::Close) if !urgent => Some(State::Closed),
        (State::Open, Transition::Cancel) => Some(State::Cancelled),
        _ => None,
    }
}

/// FR-005: only the director and administrators send, see and handle requests.
pub fn is_request_handler(role: Role) -> bool {
    role.is_office()
}

/// A staff member the escalation may reach: their membership and role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Staff<T> {
    pub id: T,
    pub role: Role,
}

/// FR-027: level 1 alerts the urgent follow-up owner, level 2 the backup. An owner or backup who is
/// not a request handler is replaced by an administrator, then the director (the first one given).
pub fn escalation_target<T: Copy + PartialEq>(
    level: u8,
    owner: Option<Staff<T>>,
    backup: Option<Staff<T>>,
    administrator: Option<T>,
    director: Option<T>,
) -> Option<T> {
    let handler = |s: Option<Staff<T>>| s.filter(|s| is_request_handler(s.role)).map(|s| s.id);
    let first = handler(owner).or(administrator).or(director);
    if level <= 1 {
        return first;
    }
    // Level 2 reaches someone other than level 1's person when there is anyone else.
    handler(backup)
        .or(administrator.filter(|a| Some(*a) != first))
        .or(director.filter(|d| Some(*d) != first))
        .or(first)
}

/// Why a pupil is left out of a group request (FR-012).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Exclusion {
    OtherSession,
    AdultLearner,
    Age18,
}

impl Exclusion {
    pub const fn code(self) -> &'static str {
        match self {
            Self::OtherSession => "other_session",
            Self::AdultLearner => "adult_learner",
            Self::Age18 => "age_18",
        }
    }
    pub const fn json(self) -> &'static str {
        match self {
            Self::OtherSession => "otherSession",
            Self::AdultLearner => "adultLearner",
            Self::Age18 => "age18",
        }
    }
    pub fn parse(code: &str) -> Option<Self> {
        [Self::OtherSession, Self::AdultLearner, Self::Age18]
            .into_iter()
            .find(|e| e.code() == code)
    }
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::OtherSession => "presence-excluded-other-session",
            Self::AdultLearner => "presence-excluded-adult-learner",
            Self::Age18 => "presence-excluded-age-18",
        }
    }
}

/// 18 or over on `day` (school-local date), from the date of birth; 29 February counts as 1 March in a
/// common year.
pub fn is_18_on(birth: NaiveDate, day: NaiveDate) -> bool {
    let years = day.year() - birth.year();
    years > 18 || (years == 18 && (day.month(), day.day()) >= (birth.month(), birth.day()))
}

/// FR-012: the cause a pupil is left out of the group request, if any. The adult-learner indicator comes
/// first; a missing date of birth leaves only the indicator.
pub fn exclusion(
    adult_learner: bool,
    birth: Option<NaiveDate>,
    day: NaiveDate,
    other_session_later: bool,
) -> Option<Exclusion> {
    if adult_learner {
        Some(Exclusion::AdultLearner)
    } else if birth.is_some_and(|b| is_18_on(b, day)) {
        Some(Exclusion::Age18)
    } else if other_session_later {
        Some(Exclusion::OtherSession)
    } else {
        None
    }
}

/// Trims text input; empty is none, too long is an error.
pub fn clean(text: Option<&str>, max: usize) -> Result<Option<String>, ()> {
    match text.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) if s.chars().count() > max => Err(()),
        other => Ok(other.map(str::to_string)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn codes_round_trip_in_both_spellings() {
        for r in Reason::ALL {
            assert_eq!(Reason::parse(r.code()), Some(*r));
            assert_eq!(Reason::parse(r.json()), Some(*r));
        }
        assert_eq!(AnswerKind::parse("someoneElse"), Some(AnswerKind::SomeoneElse));
        assert_eq!(Source::parse("lockScreen"), Some(Source::LockScreen));
        assert_eq!(Reason::parse("free text"), None);
        assert!(!Reason::CHOOSABLE.contains(&Reason::Removed));
    }

    #[test]
    fn answers_fit_their_urgency() {
        assert!(AnswerKind::Coming.fits(true));
        assert!(AnswerKind::CallMe.fits(true));
        assert!(!AnswerKind::Slot.fits(true));
        assert!(AnswerKind::Propose.fits(false));
        assert!(!AnswerKind::SomeoneElse.fits(false));
    }

    #[test]
    fn transitions_leave_open_once() {
        assert_eq!(transition(State::Open, true, Transition::HandOver), Some(State::HandedOver));
        assert_eq!(transition(State::Open, false, Transition::HandOver), None);
        assert_eq!(transition(State::Open, false, Transition::Close), Some(State::Closed));
        assert_eq!(transition(State::Open, true, Transition::Close), None);
        assert_eq!(transition(State::Open, true, Transition::Cancel), Some(State::Cancelled));
        for from in [State::HandedOver, State::Closed, State::Cancelled] {
            for t in [Transition::HandOver, Transition::Close, Transition::Cancel] {
                assert_eq!(transition(from, true, t), None);
                assert_eq!(transition(from, false, t), None);
            }
        }
    }

    #[test]
    fn only_office_roles_handle_requests() {
        assert!(is_request_handler(Role::Director));
        assert!(is_request_handler(Role::Administrator));
        for r in [Role::Teacher, Role::FinanceOfficer, Role::Guardian, Role::Student] {
            assert!(!is_request_handler(r));
        }
    }

    #[test]
    fn escalation_falls_back_to_an_administrator_then_the_director() {
        let owner = Some(Staff { id: 1, role: Role::Administrator });
        let backup = Some(Staff { id: 2, role: Role::Director });
        assert_eq!(escalation_target(1, owner, backup, Some(9), Some(8)), Some(1));
        assert_eq!(escalation_target(2, owner, backup, Some(9), Some(8)), Some(2));
        // A teacher owner is not a request handler (FR-005).
        let teacher = Some(Staff { id: 3, role: Role::Teacher });
        assert_eq!(escalation_target(1, teacher, backup, Some(9), Some(8)), Some(9));
        assert_eq!(escalation_target(1, teacher, None, None, Some(8)), Some(8));
        // No backup: the next person, not the one already alerted.
        assert_eq!(escalation_target(2, owner, None, Some(9), Some(8)), Some(9));
        assert_eq!(escalation_target(2, teacher, None, Some(9), Some(8)), Some(8));
        assert_eq!(escalation_target(1, None, None, None, None), None::<i32>);
    }

    #[test]
    fn eighteenth_birthday_counts_on_the_day() {
        assert!(is_18_on(d(2008, 12, 20), d(2026, 12, 20)));
        assert!(!is_18_on(d(2008, 12, 21), d(2026, 12, 20)));
        assert!(is_18_on(d(1990, 1, 1), d(2026, 12, 20)));
        assert!(!is_18_on(d(2015, 3, 1), d(2026, 12, 20)));
        // Born on 29 February: 18 on 1 March of a common year.
        assert!(!is_18_on(d(2008, 2, 29), d(2026, 2, 28)));
        assert!(is_18_on(d(2008, 2, 29), d(2026, 3, 1)));
    }

    #[test]
    fn exclusions_by_cause() {
        let day = d(2026, 12, 20);
        assert_eq!(exclusion(true, Some(d(2015, 1, 1)), day, false), Some(Exclusion::AdultLearner));
        assert_eq!(exclusion(false, Some(d(2000, 1, 1)), day, true), Some(Exclusion::Age18));
        assert_eq!(exclusion(false, Some(d(2015, 1, 1)), day, true), Some(Exclusion::OtherSession));
        assert_eq!(exclusion(false, None, day, false), None);
        assert_eq!(exclusion(false, Some(d(2015, 1, 1)), day, false), None);
    }

    #[test]
    fn clean_trims_and_bounds() {
        assert_eq!(clean(Some("  "), 5), Ok(None));
        assert_eq!(clean(Some(" ab "), 5), Ok(Some("ab".into())));
        assert_eq!(clean(Some("abcdef"), 5), Err(()));
        assert_eq!(clean(None, 5), Ok(None));
    }
}
