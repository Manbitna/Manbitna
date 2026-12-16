//! Student and family rules (feature 002; data-model.md Student, Guardian, Guardian link).
//!
//! Pure rules, no I/O: the name rule, the school-ID pattern and digit folding, the date-of-birth
//! range and age warning, the status state diagram, the guardian-required rule, the half-open
//! link-period operations (add, change, end, reorder), the `self` rule and the duplicate keys.
//! Written by the tasks of User Story 1 (T034); the db and app layers call them and decide nothing
//! on their own, so a rule exists once (research R2, R7, R9).
//!
//! Dates are school-local dates the caller computes; date ranges are half-open
//! `[starts_on, ends_on)` and an empty range (`ends_on == starts_on`) is a period replaced on the
//! day it began.

use chrono::{Datelike, NaiveDate};
use uuid::Uuid;

// ---------------------------------------------------------------------------------------------
// Enumerations (data-model.md Enumerations)

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The database value and the JSON value.
            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }

            pub fn parse(text: &str) -> Option<$name> {
                match text {
                    $($text => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

text_enum! {
    /// Used only for Arabic wording and group organisation (FR-002).
    Sex { Male => "male", Female => "female" }
}

text_enum! {
    /// `withdrawn` and `graduated` mean archived.
    StudentStatus {
        Applicant => "applicant",
        Enrolled => "enrolled",
        Withdrawn => "withdrawn",
        Graduated => "graduated",
    }
}

text_enum! {
    Relationship {
        Mother => "mother",
        Father => "father",
        Grandmother => "grandmother",
        Grandfather => "grandfather",
        Aunt => "aunt",
        Uncle => "uncle",
        Sibling => "sibling",
        LegalGuardian => "legal_guardian",
        Other => "other",
        SelfLearner => "self",
    }
}

text_enum! {
    ContactLanguage { Ar => "ar", Fr => "fr", En => "en" }
}

text_enum! {
    /// The kind of document seen at the desk. The document number is never stored (research R4).
    VerificationDocument { IdCard => "id_card", FamilyBooklet => "family_booklet" }
}

impl Sex {
    /// The grammatical gender the interface uses for wording (FR-002).
    pub fn is_female(self) -> bool {
        self == Sex::Female
    }
}

impl StudentStatus {
    /// Archived: leaves rosters, directories and work lists by default.
    pub fn is_archived(self) -> bool {
        matches!(self, StudentStatus::Withdrawn | StudentStatus::Graduated)
    }
}

impl Relationship {
    /// The relationships an office may choose for a guardian: `self` belongs to the adult learner.
    pub fn is_for_a_guardian(self) -> bool {
        self != Relationship::SelfLearner
    }

    /// Fluent message id of the word.
    pub fn message_key(self) -> &'static str {
        match self {
            Relationship::Mother => "relationship-mother",
            Relationship::Father => "relationship-father",
            Relationship::Grandmother => "relationship-grandmother",
            Relationship::Grandfather => "relationship-grandfather",
            Relationship::Aunt => "relationship-aunt",
            Relationship::Uncle => "relationship-uncle",
            Relationship::Sibling => "relationship-sibling",
            Relationship::LegalGuardian => "relationship-legal-guardian",
            Relationship::Other => "relationship-other",
            Relationship::SelfLearner => "relationship-self",
        }
    }
}

impl VerificationDocument {
    pub fn message_key(self) -> &'static str {
        match self {
            VerificationDocument::IdCard => "verification-document-id-card",
            VerificationDocument::FamilyBooklet => "verification-document-family-booklet",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Names (data-model.md Student: Name rule)

/// A name as it is stored: trimmed, never normalised (FR-003; diacritics survive).
fn clean(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// The name rule: at least one of the Arabic or the Latin name. Returns both, trimmed, otherwise
/// exactly as entered. A Latin-only name is accepted (the Arabic name is completed later).
pub fn check_name(
    name_ar: Option<&str>,
    name_latin: Option<&str>,
) -> Result<(Option<String>, Option<String>), NameError> {
    let ar = clean(name_ar);
    let latin = clean(name_latin);
    if ar.is_none() && latin.is_none() {
        return Err(NameError::Missing);
    }
    Ok((ar, latin))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Missing,
}

/// The key two students' names are compared by for duplicates (research R7): the same text the
/// database holds in `persons.name_search`, `normalise(name_ar) ‖ ' ' ‖ lower(name_latin)`.
pub fn duplicate_name_key(name_ar: Option<&str>, name_latin: Option<&str>) -> String {
    let ar = name_ar.map(arabic::normalise).unwrap_or_default();
    let latin = name_latin.map(str::to_lowercase).unwrap_or_default();
    format!("{ar} {latin}").trim().to_string()
}

/// The pair `(a, b)` ordered as `duplicate_candidates` stores it (`student_a_id < student_b_id`).
pub fn ordered_pair(x: Uuid, y: Uuid) -> (Uuid, Uuid) {
    if x < y { (x, y) } else { (y, x) }
}

// ---------------------------------------------------------------------------------------------
// School ID (data-model.md Student.school_number)

/// Why a school ID was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchoolNumberError {
    /// Not 1 to 20 characters of `A-Z a-z 0-9 . _ / -`.
    Pattern,
}

/// A typed school ID, ready to store: trimmed, Arabic-Indic digits folded to Western ones, and
/// checked against `^[A-Za-z0-9._/-]{1,20}$`. A blank value is `Ok(None)`: the database
/// generates one (`app.next_school_number`).
pub fn check_school_number(input: Option<&str>) -> Result<Option<String>, SchoolNumberError> {
    let Some(text) = input.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let folded = arabic::digits::fold_digits(text);
    let ok = (1..=20).contains(&folded.chars().count())
        && folded
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'));
    if ok {
        Ok(Some(folded))
    } else {
        Err(SchoolNumberError::Pattern)
    }
}

// ---------------------------------------------------------------------------------------------
// Date of birth (data-model.md Student.date_of_birth)

/// The earliest accepted date of birth (the database CHECK).
pub fn earliest_date_of_birth() -> NaiveDate {
    NaiveDate::from_ymd_opt(1930, 1, 1).unwrap_or(NaiveDate::MIN)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOfBirthError {
    /// After today, or before 1930-01-01.
    OutOfRange,
}

/// A warning that does not stop the save (`dob_implausible`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateOfBirthWarning {
    /// Under 2 or over 25 years old for a learner who is not an adult learner.
    Implausible,
}

impl DateOfBirthWarning {
    /// The stable code of `StudentDetail.warnings`.
    pub fn code(self) -> &'static str {
        match self {
            DateOfBirthWarning::Implausible => "dob_implausible",
        }
    }
}

/// Completed years between `born` and `on`.
pub fn age_on(born: NaiveDate, on: NaiveDate) -> i32 {
    let mut years = on.year() - born.year();
    if (on.month(), on.day()) < (born.month(), born.day()) {
        years -= 1;
    }
    years
}

/// Between 1930-01-01 and today is an error outside, and an implausible age (under 2 or over 25
/// for a non-adult learner) only a warning.
pub fn check_date_of_birth(
    born: NaiveDate,
    today: NaiveDate,
    adult_learner: bool,
) -> Result<Option<DateOfBirthWarning>, DateOfBirthError> {
    if born < earliest_date_of_birth() || born > today {
        return Err(DateOfBirthError::OutOfRange);
    }
    let age = age_on(born, today);
    if !adult_learner && !(2..=25).contains(&age) {
        return Ok(Some(DateOfBirthWarning::Implausible));
    }
    Ok(None)
}

// ---------------------------------------------------------------------------------------------
// Status (data-model.md Student.status; research R9)

/// Why a status change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusError {
    /// The arrow is not in the state diagram (`invalid_status_transition`).
    InvalidTransition,
    /// Dated in the future or before the previous change (`status_date_invalid`).
    DateInvalid,
    /// Activating a minor with no current guardian (`guardian_required`).
    GuardianRequired,
}

/// Whether the state diagram has an arrow from `from` to `to`:
///
/// ```text
/// applicant ──(activate)──▶ enrolled        applicant ──(declined)──▶ withdrawn
/// enrolled  ──▶ withdrawn | graduated       withdrawn | graduated ──(re-enrol)──▶ enrolled
/// ```
pub fn can_move(from: StudentStatus, to: StudentStatus) -> bool {
    use StudentStatus::*;
    matches!(
        (from, to),
        (Applicant, Enrolled)
            | (Applicant, Withdrawn)
            | (Enrolled, Withdrawn)
            | (Enrolled, Graduated)
            | (Withdrawn, Enrolled)
            | (Graduated, Enrolled)
    )
}

/// The checks of every status change, in the order a person would meet them: the arrow, then the
/// date (`effective_on` not after `today`, not before the previous change), then the guardian rule
/// for an activation. `current_guardians` is the number of links current today.
pub fn check_status_change(
    from: StudentStatus,
    to: StudentStatus,
    effective_on: NaiveDate,
    previous_effective_on: Option<NaiveDate>,
    today: NaiveDate,
    adult_learner: bool,
    current_guardians: usize,
) -> Result<(), StatusError> {
    if !can_move(from, to) {
        return Err(StatusError::InvalidTransition);
    }
    if effective_on > today || previous_effective_on.is_some_and(|p| effective_on < p) {
        return Err(StatusError::DateInvalid);
    }
    if guardian_required(to, adult_learner, current_guardians) {
        return Err(StatusError::GuardianRequired);
    }
    Ok(())
}

/// The guardian-required rule: a student who is (or becomes) enrolled needs a current guardian
/// link, unless they are an adult learner (who is their own contact).
pub fn guardian_required(
    status: StudentStatus,
    adult_learner: bool,
    current_guardians: usize,
) -> bool {
    status == StudentStatus::Enrolled && !adult_learner && current_guardians == 0
}

/// Ending the last current link of an enrolled minor asks for `leave_without_guardian`.
pub fn ending_leaves_without_guardian(
    status: StudentStatus,
    adult_learner: bool,
    current_guardians: usize,
) -> bool {
    status == StudentStatus::Enrolled && !adult_learner && current_guardians <= 1
}

// ---------------------------------------------------------------------------------------------
// Guardian links (data-model.md Guardian link; research R2)

/// One period of a link, as far as the period rules need it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub starts_on: NaiveDate,
    /// Exclusive; `None` while open.
    pub ends_on: Option<NaiveDate>,
}

impl Period {
    /// Current on `on`: `starts_on <= on AND (ends_on IS NULL OR on < ends_on)`.
    pub fn is_current_on(&self, on: NaiveDate) -> bool {
        self.starts_on <= on && self.ends_on.is_none_or(|end| on < end)
    }

    /// An empty period: replaced on the day it began. Never current, overlaps nothing.
    pub fn is_empty(&self) -> bool {
        self.ends_on == Some(self.starts_on)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    /// A change or an end dated before today (`effective_date_in_past`).
    EffectiveDateInPast,
    /// `starts_on` in the future is not an enrolment recorded late: only today or earlier.
    StartsInTheFuture,
    /// A past `starts_on` is allowed for the first period only.
    PastStartNotFirst,
    /// The period to change or end is already closed.
    NotOpen,
    /// `self` is for the student's own person only.
    SelfLinkInvalid,
}

/// *Add*: the `starts_on` of a new link. It defaults to today, may be earlier only for the first
/// period of the link (an enrolment recorded late), and never later than today.
pub fn add_period(
    starts_on: Option<NaiveDate>,
    today: NaiveDate,
    first_period: bool,
) -> Result<NaiveDate, LinkError> {
    let starts_on = starts_on.unwrap_or(today);
    if starts_on > today {
        return Err(LinkError::StartsInTheFuture);
    }
    if starts_on < today && !first_period {
        return Err(LinkError::PastStartNotFirst);
    }
    Ok(starts_on)
}

/// What to write for a change or an end: close `close` at `ends_on`, and, for a change, insert the
/// next period from `next_starts_on`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeriodPlan {
    /// The period to close.
    pub close_ends_on: NaiveDate,
    /// The period to insert (a change) or `None` (an end).
    pub next_starts_on: Option<NaiveDate>,
    /// The closed period is empty: it began on the day it is replaced (a correction at the desk,
    /// or a pending future period replaced before it starts). Kept in the history.
    pub closes_empty: bool,
}

fn plan(
    current: &Period,
    effective_on: NaiveDate,
    today: NaiveDate,
    change: bool,
) -> Result<PeriodPlan, LinkError> {
    if effective_on < today {
        return Err(LinkError::EffectiveDateInPast);
    }
    if current.ends_on.is_some() {
        return Err(LinkError::NotOpen);
    }
    // A pending future period is replaced by ending it at its own start; a period that began today
    // and is changed today is closed the same way.
    let close_ends_on = effective_on.max(current.starts_on);
    Ok(PeriodPlan {
        close_ends_on,
        next_starts_on: change.then_some(close_ends_on),
        closes_empty: close_ends_on == current.starts_on,
    })
}

/// *Change* from `effective_on >= today`: ends the current period at `effective_on` and inserts
/// the next period from the same day (no gap, no overlap).
pub fn change_period(
    current: &Period,
    effective_on: NaiveDate,
    today: NaiveDate,
) -> Result<PeriodPlan, LinkError> {
    plan(current, effective_on, today, true)
}

/// *End* at `effective_on >= today`.
pub fn end_period(
    current: &Period,
    effective_on: NaiveDate,
    today: NaiveDate,
) -> Result<PeriodPlan, LinkError> {
    plan(current, effective_on, today, false)
}

/// One stored period of a link, with its id, as [`replace_from`] needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredPeriod {
    pub id: Uuid,
    pub starts_on: NaiveDate,
    /// Exclusive; `None` while open.
    pub ends_on: Option<NaiveDate>,
}

/// What a change or an end from a date writes across **all** the periods of one guardian and one
/// student (a scheduled change leaves a pending period after the current one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    /// The period whose values the next period starts from: the one in force on the date, else the
    /// earliest pending one.
    pub base: Uuid,
    /// Periods to close, each at the date given: the one in force on the date ends there, and a
    /// pending one is replaced by closing it at its own start (an empty period, kept in the history).
    pub close: Vec<(Uuid, NaiveDate)>,
    /// A change inserts the next period from this date (the effective date); an end inserts none.
    pub next_starts_on: Option<NaiveDate>,
}

/// *Change* or *end* from `effective_on >= today` (research R2, generalising [`change_period`] and
/// [`end_period`] to a link that already has a pending period): every non-empty period that has not
/// ended by the date is touched. A period that began before the date ends on it; one that begins on
/// or after it is replaced (closed at its own start). A change then inserts the next period from the
/// date, so the new values apply from the date whatever was scheduled before.
pub fn replace_from(
    periods: &[StoredPeriod],
    effective_on: NaiveDate,
    today: NaiveDate,
    change: bool,
) -> Result<Replacement, LinkError> {
    if effective_on < today {
        return Err(LinkError::EffectiveDateInPast);
    }
    let mut affected: Vec<&StoredPeriod> = periods
        .iter()
        .filter(|p| {
            !(Period {
                starts_on: p.starts_on,
                ends_on: p.ends_on,
            })
            .is_empty()
                && p.ends_on.is_none_or(|end| end > effective_on)
        })
        .collect();
    if affected.is_empty() {
        return Err(LinkError::NotOpen);
    }
    affected.sort_by_key(|p| (p.starts_on, p.id));
    let base = affected
        .iter()
        .rev()
        .find(|p| p.starts_on <= effective_on)
        .unwrap_or(&affected[0])
        .id;
    let close = affected
        .iter()
        .map(|p| (p.id, effective_on.max(p.starts_on)))
        .collect();
    Ok(Replacement {
        base,
        close,
        next_starts_on: change.then_some(effective_on),
    })
}

/// A current link as the priority rules see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ranked {
    pub id: Uuid,
    pub priority: i16,
    pub starts_on: NaiveDate,
}

/// *Reorder*: the server keeps the current links numbered 1..n. Returns the `(id, priority)` of
/// the links whose number changes, ties broken by `starts_on` then id. `wanted` moves ids to the
/// front in the order given; links it does not name keep their relative order after them.
pub fn renumber(links: &[Ranked], wanted: &[Uuid]) -> Vec<(Uuid, i16)> {
    let mut ordered: Vec<Ranked> = links.to_vec();
    ordered.sort_by_key(|l| (l.priority, l.starts_on, l.id));
    let mut result: Vec<Ranked> = Vec::with_capacity(ordered.len());
    for id in wanted {
        if let Some(pos) = ordered.iter().position(|l| l.id == *id) {
            result.push(ordered.remove(pos));
        }
    }
    result.extend(ordered);
    result
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let n = i16::try_from(i + 1).unwrap_or(i16::MAX);
            (l.priority != n).then_some((l.id, n))
        })
        .collect()
}

/// The `self` rule (research R12): accepted only when the guardian's person is the student's.
pub fn check_self_link(
    relationship: Relationship,
    guardian_person: Uuid,
    student_person: Uuid,
) -> Result<(), LinkError> {
    if relationship == Relationship::SelfLearner && guardian_person != student_person {
        return Err(LinkError::SelfLinkInvalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn enums_round_trip_their_database_values() {
        for s in Sex::ALL {
            assert_eq!(Sex::parse(s.as_str()), Some(*s));
        }
        for s in StudentStatus::ALL {
            assert_eq!(StudentStatus::parse(s.as_str()), Some(*s));
        }
        for r in Relationship::ALL {
            assert_eq!(Relationship::parse(r.as_str()), Some(*r));
        }
        assert_eq!(Relationship::parse("self"), Some(Relationship::SelfLearner));
        assert_eq!(Relationship::parse("cousin"), None);
        assert_eq!(
            VerificationDocument::parse("id_card"),
            Some(VerificationDocument::IdCard)
        );
        assert!(StudentStatus::Withdrawn.is_archived() && StudentStatus::Graduated.is_archived());
        assert!(!StudentStatus::Enrolled.is_archived() && !StudentStatus::Applicant.is_archived());
        assert!(
            !Relationship::SelfLearner.is_for_a_guardian()
                && Relationship::Mother.is_for_a_guardian()
        );
    }

    #[test]
    fn a_name_needs_one_of_the_two_and_is_kept_as_entered() {
        assert_eq!(check_name(None, None), Err(NameError::Missing));
        assert_eq!(check_name(Some("  "), Some("")), Err(NameError::Missing));
        assert_eq!(
            check_name(Some(" مُحَمَّد أَمِين "), None),
            Ok((Some("مُحَمَّد أَمِين".to_string()), None))
        );
        assert_eq!(
            check_name(None, Some("Mohamed")),
            Ok((None, Some("Mohamed".to_string())))
        );
    }

    #[test]
    fn the_duplicate_key_is_the_search_text() {
        assert_eq!(
            duplicate_name_key(Some("نُور الدِّين"), None),
            arabic::normalise("نُور الدِّين")
        );
        assert_eq!(
            duplicate_name_key(Some("نور الدين"), None),
            duplicate_name_key(Some("نُور الدِّين"), None)
        );
        assert_eq!(duplicate_name_key(None, Some("Nour")), "nour");
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        assert_eq!(ordered_pair(b, a), (a, b));
        assert_eq!(ordered_pair(a, b), (a, b));
    }

    #[test]
    fn a_school_id_folds_digits_and_keeps_its_pattern() {
        assert_eq!(check_school_number(None), Ok(None));
        assert_eq!(check_school_number(Some("  ")), Ok(None));
        assert_eq!(
            check_school_number(Some("٢٠٢٦-٠١٢")),
            Ok(Some("2026-012".to_string()))
        );
        assert_eq!(
            check_school_number(Some("A.b_c/9-1")),
            Ok(Some("A.b_c/9-1".to_string()))
        );
        assert_eq!(
            check_school_number(Some("12 34")),
            Err(SchoolNumberError::Pattern)
        );
        assert_eq!(
            check_school_number(Some("رقم")),
            Err(SchoolNumberError::Pattern)
        );
        assert_eq!(
            check_school_number(Some(&"1".repeat(21))),
            Err(SchoolNumberError::Pattern)
        );
        assert!(check_school_number(Some(&"1".repeat(20))).is_ok());
    }

    #[test]
    fn the_date_of_birth_is_ranged_and_an_odd_age_is_only_a_warning() {
        let today = d(2026, 11, 30);
        assert_eq!(check_date_of_birth(d(2015, 3, 2), today, false), Ok(None));
        assert_eq!(
            check_date_of_birth(d(2026, 12, 1), today, false),
            Err(DateOfBirthError::OutOfRange)
        );
        assert_eq!(
            check_date_of_birth(d(1929, 12, 31), today, true),
            Err(DateOfBirthError::OutOfRange)
        );
        assert_eq!(
            check_date_of_birth(today, today, false),
            Ok(Some(DateOfBirthWarning::Implausible))
        );
        assert_eq!(
            check_date_of_birth(d(2000, 1, 1), today, false),
            Ok(Some(DateOfBirthWarning::Implausible))
        );
        assert_eq!(
            check_date_of_birth(d(2000, 1, 1), today, true),
            Ok(None),
            "an adult learner is not odd"
        );
        // The boundaries: exactly 2 and exactly 25 are plausible.
        assert_eq!(check_date_of_birth(d(2024, 11, 30), today, false), Ok(None));
        assert_eq!(
            check_date_of_birth(d(2024, 12, 1), today, false),
            Ok(Some(DateOfBirthWarning::Implausible))
        );
        assert_eq!(check_date_of_birth(d(2001, 11, 30), today, false), Ok(None));
        assert_eq!(check_date_of_birth(d(2001, 11, 29), today, false), Ok(None));
        assert_eq!(
            check_date_of_birth(d(2000, 11, 30), today, false),
            Ok(Some(DateOfBirthWarning::Implausible))
        );
        assert_eq!(DateOfBirthWarning::Implausible.code(), "dob_implausible");
    }

    #[test]
    fn the_state_diagram_has_exactly_its_six_arrows() {
        use StudentStatus::*;
        let allowed = [
            (Applicant, Enrolled),
            (Applicant, Withdrawn),
            (Enrolled, Withdrawn),
            (Enrolled, Graduated),
            (Withdrawn, Enrolled),
            (Graduated, Enrolled),
        ];
        for from in StudentStatus::ALL {
            for to in StudentStatus::ALL {
                assert_eq!(
                    can_move(*from, *to),
                    allowed.contains(&(*from, *to)),
                    "{from:?} -> {to:?}"
                );
            }
        }
    }

    #[test]
    fn a_status_change_checks_the_arrow_the_date_and_the_guardian() {
        use StudentStatus::*;
        let today = d(2026, 11, 30);
        let ok = |from, to, on, prev, adult, guardians| {
            check_status_change(from, to, on, prev, today, adult, guardians)
        };
        assert_eq!(ok(Applicant, Enrolled, today, None, false, 1), Ok(()));
        assert_eq!(
            ok(Graduated, Withdrawn, today, None, false, 1),
            Err(StatusError::InvalidTransition)
        );
        assert_eq!(
            ok(Applicant, Enrolled, d(2026, 12, 1), None, false, 1),
            Err(StatusError::DateInvalid),
            "future"
        );
        assert_eq!(
            ok(
                Enrolled,
                Withdrawn,
                d(2026, 9, 1),
                Some(d(2026, 9, 2)),
                false,
                1
            ),
            Err(StatusError::DateInvalid),
            "before the previous"
        );
        assert_eq!(
            ok(
                Enrolled,
                Withdrawn,
                d(2026, 9, 2),
                Some(d(2026, 9, 2)),
                false,
                0
            ),
            Ok(()),
            "the same day as the previous is fine"
        );
        assert_eq!(
            ok(Applicant, Enrolled, today, None, false, 0),
            Err(StatusError::GuardianRequired)
        );
        assert_eq!(
            ok(Withdrawn, Enrolled, today, None, false, 0),
            Err(StatusError::GuardianRequired),
            "re-enrolling too"
        );
        assert_eq!(
            ok(Applicant, Enrolled, today, None, true, 0),
            Ok(()),
            "an adult learner needs none"
        );
        assert_eq!(
            ok(Applicant, Withdrawn, today, None, false, 0),
            Ok(()),
            "declined needs none"
        );
    }

    #[test]
    fn the_guardian_rules() {
        use StudentStatus::*;
        assert!(guardian_required(Enrolled, false, 0));
        assert!(!guardian_required(Enrolled, false, 1));
        assert!(!guardian_required(Enrolled, true, 0));
        assert!(!guardian_required(Applicant, false, 0));
        assert!(ending_leaves_without_guardian(Enrolled, false, 1));
        assert!(!ending_leaves_without_guardian(Enrolled, false, 2));
        assert!(!ending_leaves_without_guardian(Withdrawn, false, 1));
        assert!(!ending_leaves_without_guardian(Enrolled, true, 1));
    }

    #[test]
    fn a_period_is_current_by_the_half_open_rule() {
        let p = Period {
            starts_on: d(2026, 9, 1),
            ends_on: Some(d(2027, 9, 1)),
        };
        assert!(!p.is_current_on(d(2026, 8, 31)));
        assert!(p.is_current_on(d(2026, 9, 1)), "the first day counts");
        assert!(p.is_current_on(d(2027, 8, 31)));
        assert!(
            !p.is_current_on(d(2027, 9, 1)),
            "the end date is the first day it no longer applies"
        );
        let open = Period {
            starts_on: d(2026, 9, 1),
            ends_on: None,
        };
        assert!(open.is_current_on(d(2099, 1, 1)));
        let empty = Period {
            starts_on: d(2026, 9, 1),
            ends_on: Some(d(2026, 9, 1)),
        };
        assert!(empty.is_empty());
        assert!(
            !empty.is_current_on(d(2026, 9, 1)),
            "an empty period is never current"
        );
    }

    #[test]
    fn adding_a_link_may_start_in_the_past_for_the_first_period_only() {
        let today = d(2026, 11, 30);
        assert_eq!(add_period(None, today, true), Ok(today));
        assert_eq!(
            add_period(Some(d(2026, 9, 1)), today, true),
            Ok(d(2026, 9, 1))
        );
        assert_eq!(
            add_period(Some(d(2026, 9, 1)), today, false),
            Err(LinkError::PastStartNotFirst)
        );
        assert_eq!(add_period(Some(today), today, false), Ok(today));
        assert_eq!(
            add_period(Some(d(2026, 12, 1)), today, true),
            Err(LinkError::StartsInTheFuture)
        );
    }

    #[test]
    fn a_change_ends_the_period_and_starts_the_next_without_a_gap() {
        let today = d(2026, 11, 30);
        let open = Period {
            starts_on: d(2026, 9, 1),
            ends_on: None,
        };
        let from_next_term = d(2027, 9, 1);
        let plan = change_period(&open, from_next_term, today).unwrap();
        assert_eq!(
            plan,
            PeriodPlan {
                close_ends_on: from_next_term,
                next_starts_on: Some(from_next_term),
                closes_empty: false
            }
        );
        assert_eq!(
            change_period(&open, d(2026, 11, 29), today),
            Err(LinkError::EffectiveDateInPast),
            "past dates are refused"
        );
        // A period that began today and is changed today is closed as an empty one.
        let began_today = Period {
            starts_on: today,
            ends_on: None,
        };
        let plan = change_period(&began_today, today, today).unwrap();
        assert!(plan.closes_empty);
        assert_eq!(plan.close_ends_on, today);
        assert_eq!(plan.next_starts_on, Some(today));
        // A pending future period replaced before it starts is closed at its own start.
        let pending = Period {
            starts_on: d(2027, 9, 1),
            ends_on: None,
        };
        let plan = change_period(&pending, d(2026, 12, 1), today).unwrap();
        assert!(plan.closes_empty);
        assert_eq!(plan.close_ends_on, d(2027, 9, 1));
        assert_eq!(plan.next_starts_on, Some(d(2027, 9, 1)));
    }

    #[test]
    fn an_end_closes_the_period_and_inserts_nothing() {
        let today = d(2026, 11, 30);
        let open = Period {
            starts_on: d(2026, 9, 1),
            ends_on: None,
        };
        let plan = end_period(&open, today, today).unwrap();
        assert_eq!(
            plan,
            PeriodPlan {
                close_ends_on: today,
                next_starts_on: None,
                closes_empty: false
            }
        );
        assert_eq!(
            end_period(&open, d(2026, 11, 29), today),
            Err(LinkError::EffectiveDateInPast)
        );
    }

    #[test]
    fn a_change_or_an_end_reaches_a_pending_period_too() {
        let today = d(2026, 11, 30);
        let id = |n: u128| Uuid::from_u128(n);
        let current = StoredPeriod {
            id: id(1),
            starts_on: d(2026, 9, 1),
            ends_on: Some(d(2027, 9, 1)),
        };
        let pending = StoredPeriod {
            id: id(2),
            starts_on: d(2027, 9, 1),
            ends_on: None,
        };
        // From a date after the pending start: the pending one is the one in force and ends there.
        let r = replace_from(&[current, pending], d(2027, 10, 1), today, true).unwrap();
        assert_eq!(r.base, id(2));
        assert_eq!(r.close, vec![(id(2), d(2027, 10, 1))]);
        assert_eq!(r.next_starts_on, Some(d(2027, 10, 1)));
        // From the day the pending one starts: it is replaced as an empty period.
        let r = replace_from(&[current, pending], d(2027, 9, 1), today, true).unwrap();
        assert_eq!(r.base, id(2));
        assert_eq!(r.close, vec![(id(2), d(2027, 9, 1))]);
        // From a date before it: the current one ends there, the pending one is emptied, the new
        // period starts from the date with the values in force on it.
        let r = replace_from(&[current, pending], d(2027, 1, 1), today, true).unwrap();
        assert_eq!(r.base, id(1));
        assert_eq!(
            r.close,
            vec![(id(1), d(2027, 1, 1)), (id(2), d(2027, 9, 1))]
        );
        assert_eq!(r.next_starts_on, Some(d(2027, 1, 1)));
        // An end from today ends the current one and cancels the pending one.
        let r = replace_from(&[current, pending], today, today, false).unwrap();
        assert_eq!(r.close, vec![(id(1), today), (id(2), d(2027, 9, 1))]);
        assert_eq!(r.next_starts_on, None);
        // Empty and ended periods are never touched; nothing left is not open.
        let empty = StoredPeriod {
            id: id(3),
            starts_on: d(2026, 9, 1),
            ends_on: Some(d(2026, 9, 1)),
        };
        let ended = StoredPeriod {
            id: id(4),
            starts_on: d(2026, 1, 1),
            ends_on: Some(d(2026, 9, 1)),
        };
        assert_eq!(
            replace_from(&[empty, ended], today, today, true),
            Err(LinkError::NotOpen)
        );
        assert_eq!(
            replace_from(&[current], d(2026, 11, 29), today, true),
            Err(LinkError::EffectiveDateInPast)
        );
        // A period that began today and is changed today is closed as an empty one.
        let began_today = StoredPeriod {
            id: id(5),
            starts_on: today,
            ends_on: None,
        };
        let r = replace_from(&[began_today], today, today, true).unwrap();
        assert_eq!(r.close, vec![(id(5), today)]);
    }

    #[test]
    fn reordering_numbers_the_links_one_to_n() {
        let id = |n: u128| Uuid::from_u128(n);
        let links = [
            Ranked {
                id: id(1),
                priority: 1,
                starts_on: d(2026, 9, 1),
            },
            Ranked {
                id: id(2),
                priority: 2,
                starts_on: d(2026, 9, 1),
            },
            Ranked {
                id: id(3),
                priority: 2,
                starts_on: d(2026, 9, 5),
            },
        ];
        assert_eq!(
            renumber(&links, &[]),
            vec![(id(3), 3)],
            "ties break on the start, then the id"
        );
        assert_eq!(
            renumber(&links, &[id(3), id(1), id(2)]),
            vec![(id(3), 1), (id(1), 2), (id(2), 3)]
        );
        assert_eq!(
            renumber(&links, &[id(2)]),
            vec![(id(2), 1), (id(1), 2), (id(3), 3)],
            "named ids first, the rest keep their order"
        );
        assert!(renumber(&[], &[id(1)]).is_empty());
        let gaps = [
            Ranked {
                id: id(1),
                priority: 4,
                starts_on: d(2026, 9, 1),
            },
            Ranked {
                id: id(2),
                priority: 9,
                starts_on: d(2026, 9, 1),
            },
        ];
        assert_eq!(renumber(&gaps, &[]), vec![(id(1), 1), (id(2), 2)]);
    }

    #[test]
    fn self_is_the_students_own_person() {
        let p = Uuid::from_u128(5);
        let q = Uuid::from_u128(6);
        assert_eq!(check_self_link(Relationship::SelfLearner, p, p), Ok(()));
        assert_eq!(
            check_self_link(Relationship::SelfLearner, p, q),
            Err(LinkError::SelfLinkInvalid)
        );
        assert_eq!(check_self_link(Relationship::Mother, p, q), Ok(()));
    }
}
