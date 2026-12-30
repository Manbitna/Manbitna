//! A family's announced absence (059): the reasons, the channels and the days a report, a change or a
//! cancellation may name. Days are inclusive here; the table keeps them half open.

use chrono::{Days, NaiveDate};

pub const MAX_DAYS: i64 = 14;
pub const MAX_DAYS_AHEAD: u64 = 60;
pub const REASON_MAX: usize = 280;
/// FR-017: a version's reason is erased this many days after its last day (also in the guard of migration 0138).
pub const REASON_KEPT_DAYS: i32 = 90;

/// FR-013: health data. Read only by the office and the pupil's verified guardians.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Illness,
    Appointment,
    Family,
    Travel,
    Other,
}

/// Never the word, so that no debug output holds it.
impl std::fmt::Debug for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Category")
    }
}

impl Category {
    pub const ALL: [Category; 5] = [Category::Illness, Category::Appointment, Category::Family, Category::Travel, Category::Other];

    pub const fn code(self) -> &'static str {
        match self {
            Category::Illness => "illness",
            Category::Appointment => "appointment",
            Category::Family => "family",
            Category::Travel => "travel",
            Category::Other => "other",
        }
    }

    pub fn parse(code: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.code() == code)
    }
}

/// How the report reached the school.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    App,
    Web,
    Phone,
    Desk,
    Assistant,
}

impl Channel {
    pub const ALL: [Channel; 5] = [Channel::App, Channel::Web, Channel::Phone, Channel::Desk, Channel::Assistant];

    pub const fn code(self) -> &'static str {
        match self {
            Channel::App => "app",
            Channel::Web => "web",
            Channel::Phone => "phone",
            Channel::Desk => "desk",
            Channel::Assistant => "assistant",
        }
    }

    pub fn parse(code: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|c| c.code() == code)
    }
}

/// The first and the last day of a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub first: NaiveDate,
    pub last: NaiveDate,
}

impl Span {
    pub fn over(self, today: NaiveDate) -> bool {
        self.last < today
    }

    pub fn started(self, today: NaiveDate) -> bool {
        self.first < today
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayError {
    /// The last day is before the first.
    Order,
    Past,
    TooLong,
    TooFar,
}

/// FR-001, FR-005: the days of a new report.
pub fn check(today: NaiveDate, span: Span, office: bool) -> Result<(), DayError> {
    if span.last < span.first {
        Err(DayError::Order)
    } else if !office && span.started(today) {
        Err(DayError::Past)
    } else if (span.last - span.first).num_days() >= MAX_DAYS {
        Err(DayError::TooLong)
    } else if span.last > today + Days::new(MAX_DAYS_AHEAD) {
        Err(DayError::TooFar)
    } else {
        Ok(())
    }
}

/// Whether this person may still change or cancel an active report (FR-004, FR-005).
pub fn open(today: NaiveDate, span: Span, office: bool) -> bool {
    office || !span.over(today)
}

/// FR-004: the days of a changed report. A guardian keeps the first day of a report that has started and never
/// ends it in the past; that is what a cancellation does.
pub fn check_change(today: NaiveDate, old: Span, new: Span, office: bool) -> Result<(), DayError> {
    if !office && old.started(today) {
        if old.over(today) || new.first != old.first || new.over(today) {
            return Err(DayError::Past);
        }
        return check(today, new, true);
    }
    check(today, new, office)
}

/// What a cancellation leaves of a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancelled {
    Whole,
    /// The past days stay; the report now ends on this day.
    EndsOn(NaiveDate),
}

/// FR-004: `None` when a guardian comes too late. The office may withdraw a report that is over.
pub fn cancel(today: NaiveDate, span: Span, office: bool) -> Option<Cancelled> {
    if span.over(today) {
        office.then_some(Cancelled::Whole)
    } else if span.started(today) {
        Some(Cancelled::EndsOn(today - Days::new(1)))
    } else {
        Some(Cancelled::Whole)
    }
}

/// The office's reason for a change or a cancellation; `None` when it is empty or too long.
pub fn office_reason(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|t| !t.is_empty() && t.chars().count() <= REASON_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: i64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, 10).unwrap() + chrono::Duration::days(n)
    }

    fn span(first: i64, last: i64) -> Span {
        Span { first: day(first), last: day(last) }
    }

    #[test]
    fn a_report_names_today_or_later_within_its_limits() {
        for (s, guardian, office) in [
            (span(0, 0), Ok(()), Ok(())),
            (span(0, 13), Ok(()), Ok(())),
            (span(0, 14), Err(DayError::TooLong), Err(DayError::TooLong)),
            (span(60, 60), Ok(()), Ok(())),
            (span(60, 61), Err(DayError::TooFar), Err(DayError::TooFar)),
            (span(-1, 0), Err(DayError::Past), Ok(())),
            (span(3, 2), Err(DayError::Order), Err(DayError::Order)),
        ] {
            assert_eq!(check(day(0), s, false), guardian, "{s:?}");
            assert_eq!(check(day(0), s, true), office, "{s:?}");
        }
    }

    #[test]
    fn a_guardian_never_changes_a_past_day() {
        let old = span(-2, 3);
        assert_eq!(check_change(day(0), old, span(-2, 5), false), Ok(()));
        assert_eq!(check_change(day(0), old, span(-2, 0), false), Ok(()));
        for new in [span(-2, -1), span(-1, 3), span(-3, 3), span(0, 3)] {
            assert_eq!(check_change(day(0), old, new, false), Err(DayError::Past), "{new:?}");
        }
        assert_eq!(check_change(day(0), old, span(-2, 12), false), Err(DayError::TooLong));
        assert_eq!(check_change(day(0), span(-3, -1), span(-3, 1), false), Err(DayError::Past), "it is over");
        assert_eq!(check_change(day(0), span(1, 2), span(0, 2), false), Ok(()));
        assert_eq!(check_change(day(0), span(1, 2), span(-1, 2), false), Err(DayError::Past));
        assert_eq!(check_change(day(0), old, span(-3, -1), true), Ok(()));
    }

    #[test]
    fn cancelling_a_started_report_keeps_its_past_days() {
        assert_eq!(cancel(day(0), span(0, 2), false), Some(Cancelled::Whole));
        assert_eq!(cancel(day(0), span(-2, 2), false), Some(Cancelled::EndsOn(day(-1))));
        assert_eq!(cancel(day(0), span(-2, 0), true), Some(Cancelled::EndsOn(day(-1))));
        assert_eq!(cancel(day(0), span(-2, -1), false), None);
        assert_eq!(cancel(day(0), span(-2, -1), true), Some(Cancelled::Whole));
    }

    #[test]
    fn no_debug_output_holds_the_reason() {
        assert_eq!(format!("{:?}", Some(Category::Illness)), "Some(Category)");
    }
}
