//! Calendar rules (feature 003 T018; research R6, R12, R15; FR-017).
//!
//! Weekdays are ISO numbers, 1 (Monday) to 7 (Sunday), as `schools.weekend_days` and
//! `programmes.teaching_days` store them. Date ranges are half-open, `[starts_on, ends_on)`:
//! `ends_on` is the first day **not** covered, while screens ask for and show the last covered day.
//!
//! This module is pure. It does not know the time zone database: the database computes the
//! school-local date of a request, and [`local_today`] shows the same rule for a fixed offset.

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};

/// The problem code a past effective date is refused with (HTTP 422, research R6).
pub const EFFECTIVE_DATE_IN_PAST: &str = "effective_date_in_past";

/// An effective date before today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveDateInPast {
    pub effective: NaiveDate,
    pub today: NaiveDate,
}

impl EffectiveDateInPast {
    /// The problem code of `contracts/openapi.yaml`.
    pub fn code(&self) -> &'static str {
        EFFECTIVE_DATE_IN_PAST
    }
}

impl std::fmt::Display for EffectiveDateInPast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{EFFECTIVE_DATE_IN_PAST}: {} is before {}",
            self.effective, self.today
        )
    }
}

impl std::error::Error for EffectiveDateInPast {}

/// An effective date takes effect today or later, never in the past (research R6). `today` is the
/// school-local date.
pub fn check_effective_date(
    effective: NaiveDate,
    today: NaiveDate,
) -> Result<(), EffectiveDateInPast> {
    if effective < today {
        Err(EffectiveDateInPast { effective, today })
    } else {
        Ok(())
    }
}

/// The calendar date in a zone that is `utc_offset_minutes` east of UTC at that instant. The
/// application takes the offset from the school's IANA zone (daylight saving included); a test can
/// pass a fixed one.
pub fn local_today(utc: NaiveDateTime, utc_offset_minutes: i32) -> NaiveDate {
    (utc + chrono::Duration::minutes(i64::from(utc_offset_minutes))).date()
}

/// The stored `ends_on` for a range whose last covered day is `last_covered`: the next day. A
/// range ending on 14 March is stored as 15 March.
pub fn exclusive_end(last_covered: NaiveDate) -> NaiveDate {
    last_covered
        .checked_add_days(Days::new(1))
        .unwrap_or(NaiveDate::MAX)
}

/// The last covered day of a stored `ends_on`: the day before it. Shown as "حتى".
pub fn inclusive_end(ends_on: NaiveDate) -> NaiveDate {
    ends_on
        .checked_sub_days(Days::new(1))
        .unwrap_or(NaiveDate::MIN)
}

/// ISO weekday number of a date, 1 (Monday) to 7 (Sunday).
pub fn iso_weekday(date: NaiveDate) -> i16 {
    date.weekday().number_from_monday() as i16
}

/// Whether a range starting on `starts_on` with exclusive end `ends_on` covers at least one day.
pub fn is_nonempty_range(starts_on: NaiveDate, ends_on: NaiveDate) -> bool {
    starts_on < ends_on
}

/// Whether `on` is within `[starts_on, ends_on)`, `ends_on` being `None` for an open range.
pub fn is_current_on(starts_on: NaiveDate, ends_on: Option<NaiveDate>, on: NaiveDate) -> bool {
    starts_on <= on && ends_on.is_none_or(|e| on < e)
}

fn valid_day(d: i16) -> bool {
    (1..=7).contains(&d)
}

/// The teaching days of a programme: its own set when it has one (it may include weekend days),
/// otherwise every day except the school's weekend (`NULL` in `Programme.teaching_days`). Sorted
/// ascending, without duplicates and without numbers outside 1 to 7.
pub fn teaching_days_for(programme_days: Option<&[i16]>, weekend_days: &[i16]) -> Vec<i16> {
    let mut days: Vec<i16> = match programme_days {
        Some(own) => own.iter().copied().filter(|d| valid_day(*d)).collect(),
        None => (1..=7).filter(|d| !weekend_days.contains(d)).collect(),
    };
    days.sort_unstable();
    days.dedup();
    days
}

/// The weekday on which the school's week starts: the day after the weekend block. A Friday and
/// Saturday weekend gives Sunday (7), a Saturday and Sunday weekend gives Monday (1), a three-day
/// weekend (Thursday to Saturday) gives Sunday. With no weekend the week starts on Monday. If the
/// weekend is split into several blocks, the week starts after the longest one, and after the one
/// that comes first in ISO order when they are equal.
pub fn week_start(weekend_days: &[i16]) -> i16 {
    let is_weekend = |d: i16| weekend_days.contains(&d);
    let next = |d: i16| if d == 7 { 1 } else { d + 1 };
    let mut best: Option<(usize, i16)> = None; // (block length, day after the block)
    for first in (1..=7).filter(|d| is_weekend(*d)) {
        let previous = if first == 1 { 7 } else { first - 1 };
        if is_weekend(previous) {
            continue; // not the first day of a block
        }
        let mut len = 0usize;
        let mut day = first;
        while is_weekend(day) && len < 7 {
            len += 1;
            day = next(day);
        }
        if len == 7 {
            break; // every day is a weekend: no anchor
        }
        if best.is_none_or(|(l, _)| len > l) {
            best = Some((len, day));
        }
    }
    best.map_or(1, |(_, day)| day)
}

/// The weekdays a week view shows, from the school's first teaching day: weekend days are hidden
/// unless a programme teaches them (`programme_taught_days` is the union of the teaching days of
/// the programmes in view).
pub fn week_order(weekend_days: &[i16], programme_taught_days: &[i16]) -> Vec<i16> {
    let start = week_start(weekend_days);
    (0..7)
        .map(|i| (start - 1 + i) % 7 + 1)
        .filter(|d| !weekend_days.contains(d) || programme_taught_days.contains(d))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Input rules of the calendar forms (feature 003 US1; FR-001 to FR-003). Each returns the Fluent
// message id of the refusal, as `settings::campus_name` does, so the web pages and the API word
// the same refusal the same way.

/// The longest label or name of a year, term, programme, room or exception, in characters.
pub const LABEL_MAX: usize = 120;

/// A label or name: trimmed, inner spaces collapsed, not blank, at most [`LABEL_MAX`] characters.
pub fn label(raw: &str) -> Result<String, &'static str> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        Err("validation-required")
    } else if text.chars().count() > LABEL_MAX {
        Err("validation-too-long")
    } else {
        Ok(text)
    }
}

/// A date typed as `YYYY-MM-DD` (what `<input type="date">` and the API send). Blank is
/// `validation-required`.
pub fn parse_date(raw: &str) -> Result<NaiveDate, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("validation-required");
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| "calendar-error-date-invalid")
}

/// A stored range `[starts_on, ends_on)` must cover at least one day.
pub fn check_range(starts_on: NaiveDate, ends_on: NaiveDate) -> Result<(), &'static str> {
    if is_nonempty_range(starts_on, ends_on) {
        Ok(())
    } else {
        Err("calendar-error-range-order")
    }
}

/// Whether the range `[starts_on, ends_on)` lies inside `[outer_starts, outer_ends)`.
pub fn range_inside(
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    outer_starts: NaiveDate,
    outer_ends: NaiveDate,
) -> bool {
    outer_starts <= starts_on && ends_on <= outer_ends
}

/// The teaching days a programme form sends: none ticked means the school default (`None`);
/// otherwise ISO weekdays 1 to 7, without repeats, sorted. Anything else is refused.
pub fn parse_teaching_days(values: &[&str]) -> Result<Option<Vec<i16>>, &'static str> {
    if values.is_empty() {
        return Ok(None);
    }
    let mut days = Vec::with_capacity(values.len());
    for value in values {
        let day: i16 = value
            .trim()
            .parse()
            .map_err(|_| "calendar-error-days-invalid")?;
        if !valid_day(day) {
            return Err("calendar-error-days-invalid");
        }
        days.push(day);
    }
    days.sort_unstable();
    days.dedup();
    Ok(Some(days))
}
