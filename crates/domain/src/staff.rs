//! Staff rules (feature 003 US2, T040): active on a date, availability containment and the rules of
//! a stint (data-model.md `Staff member`, `Staff availability`; FR-004, FR-006). There is no
//! compensation rule here: pay belongs to feature 007 (FR-007).
//!
//! Pure, no I/O. Date ranges are half-open, `[starts_on, ends_on)`, like everywhere in the project,
//! and times are school-local `time` values that are never converted.

use chrono::{NaiveDate, NaiveTime};

use crate::calendar::is_current_on;

/// How a person works for the school (`staff_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StaffKind {
    Regular,
    Occasional,
    External,
}

impl StaffKind {
    pub const ALL: [StaffKind; 3] = [
        StaffKind::Regular,
        StaffKind::Occasional,
        StaffKind::External,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            StaffKind::Regular => "regular",
            StaffKind::Occasional => "occasional",
            StaffKind::External => "external",
        }
    }

    pub fn parse(text: &str) -> Option<StaffKind> {
        Self::ALL.into_iter().find(|k| k.as_str() == text.trim())
    }

    /// Occasional and external staff have limited active dates (FR-006): an end date is required.
    pub fn requires_end(self) -> bool {
        !matches!(self, StaffKind::Regular)
    }
}

/// Whether a stint `[starts_on, ends_on)` is active on `on`: `ends_on` is the first day not covered.
pub fn active_on(starts_on: NaiveDate, ends_on: Option<NaiveDate>, on: NaiveDate) -> bool {
    is_current_on(starts_on, ends_on, on)
}

/// Why a stint is refused. The text is a Fluent message id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StintError {
    /// An occasional or external stint without an end date.
    EndRequired,
    /// The end is not after the start (a stint that covers no day is not added).
    EndNotAfterStart,
}

impl StintError {
    pub fn message_key(self) -> &'static str {
        match self {
            StintError::EndRequired => "staff-error-end-required",
            StintError::EndNotAfterStart => "staff-error-end-order",
        }
    }
}

/// The rules of a stint as typed: occasional and external need an end date, and an end date covers
/// at least one day. (Effective dates not in the past are `calendar::check_effective_date`.)
pub fn check_stint(
    kind: StaffKind,
    starts_on: NaiveDate,
    ends_on: Option<NaiveDate>,
) -> Result<(), StintError> {
    match ends_on {
        None if kind.requires_end() => Err(StintError::EndRequired),
        Some(end) if end <= starts_on => Err(StintError::EndNotAfterStart),
        _ => Ok(()),
    }
}

/// One weekly window in which a staff member can teach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// ISO weekday, 1 (Monday) to 7 (Sunday).
    pub weekday: i16,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

/// Whether a slot on `weekday` from `start` to `end` lies inside the declared windows. No windows
/// means "not declared": always inside, so nothing is warned (data-model.md `Staff availability`).
pub fn within_availability(
    windows: &[Window],
    weekday: i16,
    start: NaiveTime,
    end: NaiveTime,
) -> bool {
    windows.is_empty()
        || windows
            .iter()
            .any(|w| w.weekday == weekday && w.start <= start && end <= w.end)
}

/// Why a weekly set of windows is refused. The text is a Fluent message id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowError {
    /// A weekday outside 1 to 7.
    Weekday,
    /// `start` is not before `end`.
    Order,
    /// Two windows of one weekday overlap (touching ends are fine).
    Overlap,
}

impl WindowError {
    pub fn message_key(self) -> &'static str {
        match self {
            WindowError::Weekday => "staff-error-window-day",
            WindowError::Order => "staff-error-window-order",
            WindowError::Overlap => "staff-error-window-overlap",
        }
    }
}

/// The weekly set: valid weekdays, `start < end`, no two windows of one weekday overlapping. Touching
/// windows (12:00 to 13:00 then 13:00 to 17:00) are allowed, as the database's half-open ranges do.
pub fn check_windows(windows: &[Window]) -> Result<(), WindowError> {
    for w in windows {
        if !(1..=7).contains(&w.weekday) {
            return Err(WindowError::Weekday);
        }
        if w.start >= w.end {
            return Err(WindowError::Order);
        }
    }
    for (i, a) in windows.iter().enumerate() {
        for b in &windows[i + 1..] {
            if a.weekday == b.weekday && a.start < b.end && b.start < a.end {
                return Err(WindowError::Overlap);
            }
        }
    }
    Ok(())
}

/// A time typed as `HH:MM` (what `<input type="time">` and the API send). Blank is
/// `validation-required`.
pub fn parse_time(raw: &str) -> Result<NaiveTime, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("validation-required");
    }
    let bad = "staff-error-time-invalid";
    let (h, m) = raw.split_once(':').ok_or(bad)?;
    if h.len() != 2 || m.len() != 2 {
        return Err(bad);
    }
    NaiveTime::from_hms_opt(h.parse().map_err(|_| bad)?, m.parse().map_err(|_| bad)?, 0).ok_or(bad)
}

/// The longest job title, in characters.
pub const TITLE_MAX: usize = 120;

/// A job title: trimmed, inner spaces collapsed; blank means none; at most [`TITLE_MAX`] characters.
pub fn title(raw: &str) -> Result<Option<String>, &'static str> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        Ok(None)
    } else if text.chars().count() > TITLE_MAX {
        Err("validation-too-long")
    } else {
        Ok(Some(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn w(weekday: i16, from: (u32, u32), to: (u32, u32)) -> Window {
        Window {
            weekday,
            start: t(from.0, from.1),
            end: t(to.0, to.1),
        }
    }

    #[test]
    fn a_stint_is_active_from_its_start_and_not_on_its_end_day() {
        let (from, end) = (d(2027, 1, 10), d(2027, 2, 1));
        assert!(!active_on(from, Some(end), d(2027, 1, 9)));
        assert!(active_on(from, Some(end), from));
        assert!(active_on(from, Some(end), d(2027, 1, 31)));
        assert!(
            !active_on(from, Some(end), end),
            "ends_on is the first day not covered"
        );
        assert!(
            active_on(from, None, d(2099, 1, 1)),
            "no end date means open"
        );
    }

    #[test]
    fn occasional_and_external_staff_need_an_end_date() {
        let from = d(2027, 1, 10);
        assert_eq!(check_stint(StaffKind::Regular, from, None), Ok(()));
        assert_eq!(
            check_stint(StaffKind::Occasional, from, None),
            Err(StintError::EndRequired)
        );
        assert_eq!(
            check_stint(StaffKind::External, from, None),
            Err(StintError::EndRequired)
        );
        assert_eq!(
            check_stint(StaffKind::External, from, Some(d(2027, 1, 11))),
            Ok(())
        );
        assert_eq!(
            check_stint(StaffKind::Regular, from, Some(from)),
            Err(StintError::EndNotAfterStart)
        );
        assert_eq!(
            check_stint(StaffKind::Regular, from, Some(d(2027, 1, 1))),
            Err(StintError::EndNotAfterStart)
        );
    }

    #[test]
    fn kinds_round_trip_through_their_names() {
        for kind in StaffKind::ALL {
            assert_eq!(StaffKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(StaffKind::parse("volunteer"), None);
        assert!(!StaffKind::Regular.requires_end());
    }

    #[test]
    fn a_slot_is_inside_availability_when_one_window_contains_it_whole() {
        let windows = [
            w(7, (8, 0), (12, 0)),
            w(1, (8, 0), (12, 0)),
            w(2, (13, 0), (17, 0)),
        ];
        assert!(within_availability(&windows, 7, t(8, 0), t(9, 0)));
        assert!(
            within_availability(&windows, 7, t(8, 0), t(12, 0)),
            "the end may touch the window's end"
        );
        assert!(
            !within_availability(&windows, 7, t(11, 30), t(12, 30)),
            "a slot sticking out is outside"
        );
        assert!(
            !within_availability(&windows, 3, t(8, 0), t(9, 0)),
            "Wednesday is not declared"
        );
        assert!(!within_availability(&windows, 2, t(12, 0), t(13, 30)));
        // Two touching windows do not make one: a slot across the join is outside.
        let split = [w(1, (8, 0), (10, 0)), w(1, (10, 0), (12, 0))];
        assert!(!within_availability(&split, 1, t(9, 0), t(11, 0)));
    }

    #[test]
    fn no_windows_means_not_declared_and_nothing_is_outside() {
        assert!(within_availability(&[], 3, t(3, 0), t(4, 0)));
    }

    #[test]
    fn windows_of_a_weekday_cannot_overlap_but_may_touch() {
        assert_eq!(
            check_windows(&[w(1, (8, 0), (10, 0)), w(1, (10, 0), (12, 0))]),
            Ok(())
        );
        assert_eq!(
            check_windows(&[w(1, (8, 0), (10, 0)), w(1, (9, 30), (12, 0))]),
            Err(WindowError::Overlap)
        );
        assert_eq!(
            check_windows(&[w(1, (8, 0), (10, 0)), w(2, (9, 0), (12, 0))]),
            Ok(()),
            "another weekday"
        );
        assert_eq!(
            check_windows(&[w(1, (9, 0), (9, 0))]),
            Err(WindowError::Order)
        );
        assert_eq!(
            check_windows(&[w(1, (10, 0), (9, 0))]),
            Err(WindowError::Order)
        );
        assert_eq!(
            check_windows(&[w(0, (9, 0), (10, 0))]),
            Err(WindowError::Weekday)
        );
        assert_eq!(
            check_windows(&[w(8, (9, 0), (10, 0))]),
            Err(WindowError::Weekday)
        );
        assert_eq!(check_windows(&[]), Ok(()));
    }

    #[test]
    fn times_are_hh_mm() {
        assert_eq!(parse_time("08:30"), Ok(t(8, 30)));
        assert_eq!(parse_time(" 23:59 "), Ok(t(23, 59)));
        assert_eq!(parse_time(""), Err("validation-required"));
        for bad in ["8:30", "24:00", "08:60", "0830", "08:30:00", "ab:cd"] {
            assert_eq!(parse_time(bad), Err("staff-error-time-invalid"), "{bad}");
        }
    }

    #[test]
    fn a_title_is_optional_and_tidied() {
        assert_eq!(title("  "), Ok(None));
        assert_eq!(
            title(" معلّمة   القرآن "),
            Ok(Some("معلّمة القرآن".to_string()))
        );
        assert_eq!(
            title(&"س".repeat(TITLE_MAX + 1)),
            Err("validation-too-long")
        );
    }
}
