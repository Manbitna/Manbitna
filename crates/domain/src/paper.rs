//! Teachers on paper (059; data-model.md "Rules"): what a sheet is waiting for and what its marks mean.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Attendance,
    Recitation,
    Start,
    Exercises,
    Term,
    Availability,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Attendance, Kind::Recitation, Kind::Start, Kind::Exercises, Kind::Term, Kind::Availability];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Attendance => "attendance",
            Kind::Recitation => "recitation",
            Kind::Start => "start",
            Kind::Exercises => "exercises",
            Kind::Term => "term",
            Kind::Availability => "availability",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// The version of the printed layout. Moving a circle or a corner mark needs a new one (research R3).
pub const LAYOUT: u8 = 1;

/// Pupils on one page of a sheet of this kind.
pub fn rows_per_page(kind: Kind) -> usize {
    match kind {
        Kind::Attendance | Kind::Start => 20,
        Kind::Recitation | Kind::Exercises => 12,
        Kind::Term => 6,
        Kind::Availability => 1,
    }
}

pub fn pages(kind: Kind, pupils: usize) -> u8 {
    u8::try_from(pupils.max(1).div_ceil(rows_per_page(kind))).unwrap_or(u8::MAX)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unprinted,
    WithTeacher,
    NotReturned,
    Returned,
    Entered,
    Replaced,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Unprinted => "unprinted",
            State::WithTeacher => "with_teacher",
            State::NotReturned => "not_returned",
            State::Returned => "returned",
            State::Entered => "entered",
            State::Replaced => "replaced",
        }
    }

    /// On the list's first view and on the home card (FR-005, FR-006).
    pub fn waiting(self) -> bool {
        matches!(self, State::NotReturned | State::Returned)
    }
}

/// What happened to a sheet, in order of time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Printed,
    Returned(u8),
    ReturnUndone,
    Entered,
    Finished,
}

/// The pages checked in since the last print, entry or undo (research R18).
pub fn returned_pages(events: &[Event]) -> BTreeSet<u8> {
    let mut back = BTreeSet::new();
    for event in events {
        match event {
            Event::Returned(page) => {
                back.insert(*page);
            }
            Event::Printed | Event::Entered | Event::ReturnUndone | Event::Finished => back.clear(),
        }
    }
    back
}

/// The pages not checked in yet (FR-048).
pub fn missing_pages(events: &[Event], pages: u8) -> Vec<u8> {
    let back = returned_pages(events);
    (1..=pages).filter(|p| !back.contains(p)).collect()
}

/// The session a scanned sheet opens on (FR-047): today's if it is still to send, else the first
/// missing one. `sessions` are `(date, still to send)` in order.
pub fn landing(sessions: &[(chrono::NaiveDate, bool)], today: chrono::NaiveDate) -> Option<usize> {
    let open = |day_is: fn(chrono::NaiveDate, chrono::NaiveDate) -> bool| {
        sessions.iter().position(|(date, left)| *left && day_is(*date, today))
    };
    open(|d, t| d == t).or_else(|| open(|d, t| d < t)).or_else(|| open(|_, _| true))
}

/// `left`: what could still be entered; `due`: how much of that the teacher should already have filled.
pub fn state(events: &[Event], pages: u8, replaced: bool, left: usize, due: usize) -> State {
    if replaced {
        return State::Replaced;
    }
    let printed = events.contains(&Event::Printed);
    let entered = events.iter().any(|e| matches!(e, Event::Entered | Event::Finished));
    if events.contains(&Event::Finished) || left == 0 {
        return State::Entered;
    }
    let back = returned_pages(events);
    if (1..=pages).all(|p| back.contains(&p)) {
        return State::Returned;
    }
    if !printed && !entered {
        return State::Unprinted;
    }
    if due > 0 { State::NotReturned } else { State::WithTeacher }
}

/// The three words a passage is graded with on paper (FR-023).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Mastered,
    Memorized,
    Revision,
}

impl Word {
    pub const ALL: [Word; 3] = [Word::Mastered, Word::Memorized, Word::Revision];

    pub fn as_str(self) -> &'static str {
        match self {
            Word::Mastered => "mastered",
            Word::Memorized => "memorized",
            Word::Revision => "revision",
        }
    }

    pub fn parse(s: &str) -> Option<Word> {
        Word::ALL.into_iter().find(|w| w.as_str() == s)
    }

    /// The mark saved for the word, the same in every school (FR-024).
    pub fn mark(self) -> u8 {
        match self {
            Word::Mastered => 20,
            Word::Memorized => 16,
            Word::Revision => 10,
        }
    }
}

/// «كلّها» or «نصفها» of what was asked (FR-027).
pub fn repeated(asked: u32, all: bool) -> u32 {
    if all { asked } else { asked / 2 }
}

/// The end-of-term note as the family reads it (FR-028, FR-029): the chosen phrases, then what was
/// typed. `None` when it passes the 280 characters of 029 FR-028.
pub fn compose(chosen: &[&str], typed: &str) -> Option<String> {
    let mut text = chosen.join("، ");
    let typed = typed.trim();
    if !typed.is_empty() {
        if !text.is_empty() {
            text.push_str(". ");
        }
        text.push_str(typed);
    }
    (text.chars().count() <= 280).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_returned_sheet_goes_back_out_after_an_entry() {
        use Event::*;
        assert_eq!(state(&[], 1, false, 5, 0), State::Unprinted);
        assert_eq!(state(&[Printed], 1, false, 5, 0), State::WithTeacher);
        assert_eq!(state(&[Printed], 1, false, 5, 1), State::NotReturned);
        assert_eq!(state(&[Printed, Returned(1)], 1, false, 5, 1), State::Returned);
        assert_eq!(state(&[Printed, Returned(1), Entered], 1, false, 4, 0), State::WithTeacher);
        assert_eq!(state(&[Printed, Returned(1), ReturnUndone], 1, false, 5, 1), State::NotReturned);
        assert_eq!(state(&[Printed, Returned(1)], 2, false, 5, 1), State::NotReturned, "a page is missing");
        assert_eq!(state(&[Printed, Returned(2), Returned(1)], 2, false, 5, 1), State::Returned);
        assert_eq!(state(&[Printed, Finished], 1, false, 5, 1), State::Entered);
        assert_eq!(state(&[Printed], 1, true, 5, 1), State::Replaced);
    }

    #[test]
    fn a_scan_lands_on_what_is_left_and_names_missing_pages() {
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let week = [(day(6), false), (day(7), true), (day(8), true)];
        assert_eq!(landing(&week, day(8)), Some(2), "today first");
        assert_eq!(landing(&week, day(9)), Some(1), "then the oldest missing");
        assert_eq!(landing(&week, day(6)), Some(1), "then the next to come");
        assert_eq!(landing(&[(day(6), false)], day(6)), None);
        assert_eq!(missing_pages(&[Event::Printed, Event::Returned(2)], 3), [1, 3]);
    }

    #[test]
    fn words_stay_inside_the_states_families_see() {
        assert_eq!(Word::ALL.map(Word::mark), [20, 16, 10]);
        assert_eq!(repeated(11, false), 5);
        assert_eq!(pages(Kind::Recitation, 13), 2);
        assert_eq!(pages(Kind::Availability, 0), 1);
    }

    #[test]
    fn a_long_note_is_refused_not_cut() {
        assert_eq!(compose(&["أ", "ب"], " ج ").as_deref(), Some("أ، ب. ج"));
        assert_eq!(compose(&[], &"م".repeat(281)), None);
    }
}
