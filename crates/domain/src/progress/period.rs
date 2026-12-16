//! Report periods (FR-001) and the absence rule (FR-011).

use arabic::hijri;
use chrono::{Datelike, Days, Months, NaiveDate};

use crate::attendance::Mark;

/// The school setting's bounds and default, in points per unexcused day.
pub const DEFAULT_DEDUCTION: u32 = 1;
pub const MAX_DEDUCTION: u32 = 20;

/// An exercise is outstanding once its due date has passed with no hand-in (FR-027).
pub fn outstanding(due_on: NaiveDate, today: NaiveDate, received: bool) -> bool {
    !received && due_on < today
}

/// The kind of period a report covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PeriodKind {
    #[default]
    Month,
    Term,
    Year,
}

impl PeriodKind {
    pub const ALL: [PeriodKind; 3] = [PeriodKind::Month, PeriodKind::Term, PeriodKind::Year];

    pub fn as_str(self) -> &'static str {
        match self {
            PeriodKind::Month => "month",
            PeriodKind::Term => "term",
            PeriodKind::Year => "year",
        }
    }

    pub fn parse(s: &str) -> Option<PeriodKind> {
        PeriodKind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// `[from, to)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl Range {
    pub fn contains(self, day: NaiveDate) -> bool {
        self.from <= day && day < self.to
    }
}

/// The month holding `on`: the Hijri month for a school that writes Hijri dates, else (and outside the
/// Hijri table) the Gregorian one.
pub fn month(on: NaiveDate, hijri_calendar: bool) -> Range {
    if hijri_calendar
        && let Some(h) = hijri::from_gregorian(on.year(), on.month(), on.day())
        && let Some(length) = hijri::month_length(h.year, h.month)
        && let Some(from) = on.checked_sub_days(Days::new(u64::from(h.day - 1)))
        && let Some(to) = from.checked_add_days(Days::new(u64::from(length)))
    {
        return Range { from, to };
    }
    let from = on.with_day(1).unwrap_or(on);
    Range {
        from,
        to: from.checked_add_months(Months::new(1)).unwrap_or(from),
    }
}

/// The term or year that holds `on`, or else the last one that started before it, as an index into
/// `ranges`, which are oldest first. The one before it is the previous period. `None` before the first.
pub fn pick(ranges: &[Range], on: NaiveDate) -> Option<usize> {
    ranges.partition_point(|r| r.from <= on).checked_sub(1)
}

/// Whether a day counts as missed, given the mark of every recorded session of that day, and if so
/// whether it is excused (FR-011). A daily register gives one mark. Late is attendance.
pub fn missed_day(marks: &[Mark]) -> Option<bool> {
    let missed = !marks.is_empty()
        && marks
            .iter()
            .all(|m| matches!(m, Mark::Absent | Mark::Excused));
    missed.then(|| marks.contains(&Mark::Excused))
}

/// The points lost: unexcused days only.
pub fn deduction(unexcused_days: u32, per_day: u32) -> u32 {
    unexcused_days.saturating_mul(per_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn gregorian_and_hijri_months_and_their_previous_one() {
        let december = month(d(2026, 12, 16), false);
        assert_eq!(
            december,
            Range {
                from: d(2026, 12, 1),
                to: d(2027, 1, 1)
            }
        );
        assert_eq!(
            month(december.from.pred_opt().unwrap(), false),
            Range {
                from: d(2026, 11, 1),
                to: december.from
            }
        );
        let hijri_month = month(d(2026, 12, 16), true);
        assert!(hijri_month.contains(d(2026, 12, 16)));
        assert!(matches!(
            (hijri_month.to - hijri_month.from).num_days(),
            29 | 30
        ));
        assert_eq!(
            hijri::from_gregorian(
                hijri_month.from.year(),
                hijri_month.from.month(),
                hijri_month.from.day()
            )
            .unwrap()
            .day,
            1
        );
        assert_eq!(
            month(hijri_month.from.pred_opt().unwrap(), true).to,
            hijri_month.from
        );
        // Outside the Hijri table.
        assert_eq!(month(d(1990, 3, 9), true), month(d(1990, 3, 9), false));
    }

    #[test]
    fn a_holiday_belongs_to_the_last_term_that_started() {
        let terms = [
            Range {
                from: d(2026, 9, 1),
                to: d(2026, 12, 1),
            },
            Range {
                from: d(2027, 1, 5),
                to: d(2027, 4, 1),
            },
        ];
        assert_eq!(pick(&terms, d(2026, 8, 31)), None);
        assert_eq!(pick(&terms, d(2026, 9, 1)), Some(0));
        assert_eq!(pick(&terms, d(2026, 12, 20)), Some(0));
        assert_eq!(pick(&terms, d(2027, 1, 5)), Some(1));
        assert_eq!(pick(&[], d(2027, 1, 5)), None);
    }

    #[test]
    fn a_daily_register_decides_the_day_by_its_mark() {
        assert_eq!(missed_day(&[Mark::Absent]), Some(false));
        assert_eq!(missed_day(&[Mark::Excused]), Some(true));
        assert_eq!(missed_day(&[Mark::Late]), None);
        assert_eq!(missed_day(&[Mark::Present]), None);
        assert_eq!(missed_day(&[]), None);
    }

    #[test]
    fn per_session_registers_count_only_a_day_missed_in_every_session() {
        assert_eq!(missed_day(&[Mark::Absent, Mark::Absent]), Some(false));
        assert_eq!(
            missed_day(&[Mark::Absent, Mark::Excused, Mark::Absent]),
            Some(true)
        );
        assert_eq!(missed_day(&[Mark::Absent, Mark::Present]), None);
        assert_eq!(missed_day(&[Mark::Excused, Mark::Late]), None);
    }

    #[test]
    fn only_unexcused_days_lose_points() {
        assert_eq!(deduction(3, DEFAULT_DEDUCTION), 3);
        assert_eq!(deduction(2, 3), 6);
        assert_eq!(deduction(5, 0), 0);
    }

    #[test]
    fn outstanding_only_after_the_due_day_and_without_a_hand_in() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert!(outstanding(day(15), day(16), false));
        assert!(!outstanding(day(16), day(16), false));
        assert!(!outstanding(day(15), day(16), true));
    }
}
