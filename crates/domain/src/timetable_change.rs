//! What fits where when a lesson is changed from the week (066; research R3, R6). The drag label, the windows,
//! the phones' list of times, the assistant and the final check all ask these functions.
//!
//! Every date and time is the school's local one.

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use uuid::Uuid;

use crate::timetable::times_overlap;

/// How far outside the lesson hours a time may go before it is pointed out (FR-022).
pub const HOURS_MARGIN: i64 = 15;

/// Why a place is refused or pointed out (contracts/openapi.yaml `Finding.code`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    GroupBusy,
    TeacherBusy,
    RoomTaken,
    DayOff,
    OutsidePeriod,
    OutsideHours,
    OutsideAvailability,
    RestDay,
    ProgrammeDayOff,
    PupilOverlap,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::GroupBusy => "group_busy",
            Code::TeacherBusy => "teacher_busy",
            Code::RoomTaken => "room_taken",
            Code::DayOff => "day_off",
            Code::OutsidePeriod => "outside_period",
            Code::OutsideHours => "outside_hours",
            Code::OutsideAvailability => "outside_availability",
            Code::RestDay => "rest_day",
            Code::ProgrammeDayOff => "programme_day_off",
            Code::PupilOverlap => "pupil_overlap",
        }
    }

    /// Whether the place is refused (FR-021); the rest can be passed (FR-022).
    pub fn blocks(self) -> bool {
        matches!(self, Code::GroupBusy | Code::TeacherBusy | Code::RoomTaken | Code::DayOff | Code::OutsidePeriod)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub code: Code,
    /// The lesson in the way, when one is.
    pub session_id: Option<Uuid>,
}

/// A lesson, or the place one would take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lesson {
    pub id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

/// What the rules need to know about the date and the people of one lesson.
#[derive(Clone, Debug)]
pub struct Facts<'a> {
    /// The lessons that take place on the date; cancelled ones are not among them.
    pub lessons: &'a [Lesson],
    /// A published holiday or closure covers the date for the group's programme.
    pub day_off: bool,
    /// The group's activity period; `active_until` is exclusive.
    pub active_from: NaiveDate,
    pub active_until: NaiveDate,
    /// The school's weekly rest days (ISO).
    pub rest_days: &'a [i16],
    /// The days the group's programme teaches (ISO).
    pub teaching_days: &'a [i16],
    /// The lesson hours of the timetable shown.
    pub hours: &'a [(NaiveTime, NaiveTime)],
    /// The recorded times of the lesson's teacher as `(weekday, start, end)`; empty when none is recorded.
    pub availability: &'a [(i16, NaiveTime, NaiveTime)],
    /// Lessons that share pupils with this one's group.
    pub share_pupils: &'a [Uuid],
}

fn weekday(date: NaiveDate) -> i16 {
    date.weekday().number_from_monday() as i16
}

/// Whether the time stays within the lesson hours, hours that touch counting as one.
fn within_hours(start: NaiveTime, end: NaiveTime, hours: &[(NaiveTime, NaiveTime)]) -> bool {
    let minutes = |t: NaiveTime| (t - NaiveTime::MIN).num_minutes();
    let mut ranges: Vec<(i64, i64)> = hours.iter().map(|(a, b)| (minutes(*a) - HOURS_MARGIN, minutes(*b) + HOURS_MARGIN)).collect();
    ranges.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (a, b) in ranges {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    merged.is_empty() || merged.iter().any(|(a, b)| *a <= minutes(start) && minutes(end) <= *b)
}

/// Everything to say about putting `place` where it is, the lessons of `ignore` having left (the one that
/// moves, and its partner in a swap). Sorted, blocking codes first.
pub fn findings(place: &Lesson, ignore: &[Uuid], facts: &Facts<'_>) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut note = |code, session_id| out.push(Finding { code, session_id });
    for other in facts.lessons.iter().filter(|o| o.date == place.date && !ignore.contains(&o.id)) {
        if !times_overlap(place.start, place.end, other.start, other.end) {
            continue;
        }
        let id = Some(other.id);
        if other.group_id == place.group_id {
            note(Code::GroupBusy, id);
        }
        if place.teacher_id.is_some() && other.teacher_id == place.teacher_id {
            note(Code::TeacherBusy, id);
        }
        if place.room_id.is_some() && other.room_id == place.room_id {
            note(Code::RoomTaken, id);
        }
        if other.group_id != place.group_id && facts.share_pupils.contains(&other.id) {
            note(Code::PupilOverlap, id);
        }
    }
    if facts.day_off {
        note(Code::DayOff, None);
    }
    if place.date < facts.active_from || place.date >= facts.active_until {
        note(Code::OutsidePeriod, None);
    }
    if !within_hours(place.start, place.end, facts.hours) {
        note(Code::OutsideHours, None);
    }
    let day = weekday(place.date);
    if place.teacher_id.is_some()
        && !facts.availability.is_empty()
        && !facts.availability.iter().any(|(d, from, to)| *d == day && *from <= place.start && place.end <= *to)
    {
        note(Code::OutsideAvailability, None);
    }
    if facts.rest_days.contains(&day) {
        note(Code::RestDay, None);
    } else if !facts.teaching_days.contains(&day) {
        note(Code::ProgrammeDayOff, None);
    }
    out.sort_unstable();
    out
}

/// The one lesson a refused place could swap with (FR-024): every refusal comes from it. Whether each fits in
/// the other's place is then asked with [`findings`], both ignored.
pub fn swap_partner(found: &[Finding]) -> Option<Uuid> {
    let mut blocking = found.iter().filter(|f| f.code.blocks());
    let first = blocking.next()?.session_id?;
    blocking.all(|f| f.session_id == Some(first)).then_some(first)
}

/// The first date a weekly change applies from (R3, FR-016): in the first week where neither the old nor the
/// new time has started, the earlier of the two dates. Weeks start on `week_start` (ISO).
pub fn first_date(now: NaiveDateTime, week_start: i16, old: (i16, NaiveTime), new: (i16, NaiveTime)) -> NaiveDate {
    let back = (weekday(now.date()) - week_start).rem_euclid(7) as u64;
    let mut week = now.date() - Days::new(back);
    loop {
        let on = |day: i16| week + Days::new((day - week_start).rem_euclid(7) as u64);
        let (a, b) = (on(old.0), on(new.0));
        // At most one week is skipped: every time of the next week is still ahead.
        if a.and_time(old.1) > now && b.and_time(new.1) > now {
            return a.min(b);
        }
        week = week + Days::new(7);
    }
}

/// Why a change can no longer be undone (data-model.md "State of a lesson for undo").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoRefusal {
    AlreadyUndone,
    RegisterMarked,
    LessonStarted,
    PlaceTaken,
}

impl UndoRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            UndoRefusal::AlreadyUndone => "already_undone",
            UndoRefusal::RegisterMarked => "register_marked",
            UndoRefusal::LessonStarted => "lesson_started",
            UndoRefusal::PlaceTaken => "place_taken",
        }
    }
}

/// What is true of a change's lessons now.
#[derive(Clone, Copy, Debug, Default)]
pub struct UndoState {
    pub undone: bool,
    pub register_marked: bool,
    /// The first lesson at the new time has started.
    pub new_time_started: bool,
    /// The old time of that lesson has passed: it cannot go back into the past.
    pub old_time_passed: bool,
    pub place_taken: bool,
}

pub fn undo_refusal(state: UndoState) -> Option<UndoRefusal> {
    if state.undone {
        Some(UndoRefusal::AlreadyUndone)
    } else if state.register_marked {
        Some(UndoRefusal::RegisterMarked)
    } else if state.new_time_started || state.old_time_passed {
        Some(UndoRefusal::LessonStarted)
    } else if state.place_taken {
        Some(UndoRefusal::PlaceTaken)
    } else {
        None
    }
}

/// Whether the family card of a change is on Home (FR-032a): from the notice, for two days, and again from the
/// day before the lesson until it ends.
pub fn card_visible(now: NaiveDateTime, told_at: NaiveDateTime, starts: NaiveDateTime, ends: NaiveDateTime) -> bool {
    let day_before = starts.date() - Days::new(1);
    now >= told_at && now < ends && (now < told_at + TimeDelta::days(2) || now.date() >= day_before)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        // January 2027: the 3rd is a Sunday.
        NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
    }
    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }
    fn lesson(n: u128, group: u128, teacher: u128, room: u128, start: (u32, u32), end: (u32, u32)) -> Lesson {
        Lesson { id: id(n), group_id: id(group), date: d(5), start: t(start.0, start.1), end: t(end.0, end.1), teacher_id: Some(id(teacher)), room_id: Some(id(room)) }
    }
    fn facts(lessons: &[Lesson]) -> Facts<'_> {
        Facts {
            lessons,
            day_off: false,
            active_from: d(1),
            active_until: d(31),
            rest_days: &[5, 6],
            teaching_days: &[7, 1, 2, 3, 4],
            hours: &[],
            availability: &[],
            share_pupils: &[],
        }
    }
    fn codes(found: &[Finding]) -> Vec<Code> {
        found.iter().map(|f| f.code).collect()
    }

    #[test]
    fn a_booked_group_teacher_or_room_refuses_the_place_and_touching_times_do_not() {
        let others = [lesson(2, 10, 20, 30, (8, 0), (9, 0))];
        let place = lesson(1, 10, 20, 30, (8, 30), (9, 30));
        assert_eq!(codes(&findings(&place, &[place.id], &facts(&others))), [Code::GroupBusy, Code::TeacherBusy, Code::RoomTaken]);
        assert!(findings(&lesson(1, 10, 20, 30, (9, 0), (10, 0)), &[], &facts(&others)).is_empty());
        assert!(findings(&place, &[id(2)], &facts(&others)).is_empty());
    }

    #[test]
    fn days_periods_hours_availability_and_shared_pupils() {
        let others = [lesson(2, 11, 21, 31, (8, 0), (9, 0))];
        let place = lesson(1, 10, 20, 30, (8, 0), (9, 0));
        let share = [id(2)];
        let hours = [(t(9, 15), t(10, 0))];
        let availability = [(2, t(10, 0), t(12, 0))];
        let f = Facts { day_off: true, active_from: d(6), hours: &hours, availability: &availability, share_pupils: &share, ..facts(&others) };
        let found = findings(&place, &[], &f);
        assert_eq!(codes(&found), [Code::DayOff, Code::OutsidePeriod, Code::OutsideHours, Code::OutsideAvailability, Code::PupilOverlap]);
        assert!(found.iter().filter(|x| x.code.blocks()).count() == 2);
        // The 8th is a Friday, the 7th a Thursday the programme does not teach.
        let friday = Lesson { date: d(8), ..place };
        assert_eq!(codes(&findings(&friday, &[], &facts(&[]))), [Code::RestDay]);
        let thursday = Lesson { date: d(7), ..place };
        assert_eq!(codes(&findings(&thursday, &[], &Facts { teaching_days: &[7, 1], ..facts(&[]) })), [Code::ProgrammeDayOff]);
    }

    #[test]
    fn fifteen_minutes_outside_the_hours_is_not_pointed_out_and_hours_that_touch_count_as_one() {
        let hours = [(t(8, 0), t(9, 0)), (t(9, 0), t(10, 0))];
        assert!(within_hours(t(7, 45), t(10, 15), &hours));
        assert!(!within_hours(t(7, 40), t(8, 40), &hours));
        assert!(within_hours(t(3, 0), t(4, 0), &[]));
    }

    #[test]
    fn a_swap_is_proposed_only_when_one_lesson_is_in_the_way() {
        let others = [lesson(2, 10, 20, 30, (8, 0), (9, 0)), lesson(3, 11, 21, 30, (9, 0), (10, 0))];
        let one = findings(&lesson(1, 10, 22, 32, (8, 0), (9, 0)), &[id(1)], &facts(&others));
        assert_eq!(swap_partner(&one), Some(id(2)));
        let two = findings(&lesson(1, 10, 22, 30, (8, 30), (9, 30)), &[id(1)], &facts(&others));
        assert_eq!(swap_partner(&two), None);
        assert_eq!(swap_partner(&[Finding { code: Code::DayOff, session_id: None }]), None);
    }

    #[test]
    fn a_weekly_change_starts_in_the_first_week_where_neither_time_has_passed() {
        let at = |day: u32, h: u32| d(day).and_time(t(h, 0));
        // Weeks start on Sunday. Wednesday the 6th, Thursday's lesson moved to Monday: next Monday.
        assert_eq!(first_date(at(6, 12), 7, (4, t(8, 0)), (1, t(8, 0))), d(11));
        // Sunday the 3rd, Thursday's lesson moved to Tuesday: this Tuesday.
        assert_eq!(first_date(at(3, 7), 7, (4, t(8, 0)), (2, t(8, 0))), d(5));
        // The same day, the old time already started: next week.
        assert_eq!(first_date(at(5, 9), 7, (2, t(8, 0)), (2, t(10, 0))), d(12));
    }

    #[test]
    fn undo_refusals_are_told_in_one_order() {
        assert_eq!(undo_refusal(UndoState::default()), None);
        let all = UndoState { undone: true, register_marked: true, new_time_started: true, old_time_passed: true, place_taken: true };
        assert_eq!(undo_refusal(all), Some(UndoRefusal::AlreadyUndone));
        assert_eq!(undo_refusal(UndoState { undone: false, ..all }), Some(UndoRefusal::RegisterMarked));
        assert_eq!(undo_refusal(UndoState { old_time_passed: true, ..Default::default() }), Some(UndoRefusal::LessonStarted));
        assert_eq!(undo_refusal(UndoState { place_taken: true, ..Default::default() }), Some(UndoRefusal::PlaceTaken));
    }

    #[test]
    fn the_card_shows_for_two_days_and_again_from_the_day_before() {
        let at = |day: u32, h: u32| d(day).and_time(t(h, 0));
        let (told, starts, ends) = (at(3, 9), at(14, 10), at(14, 11));
        let visible = |now| card_visible(now, told, starts, ends);
        assert!(!visible(at(3, 8)) && visible(at(3, 9)) && visible(at(5, 8)));
        assert!(!visible(at(5, 9)) && !visible(at(12, 23)));
        assert!(visible(at(13, 0)) && visible(at(14, 10)));
        assert!(!visible(at(14, 11)));
    }
}
