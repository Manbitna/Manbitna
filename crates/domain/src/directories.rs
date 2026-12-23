//! The views of the office directories (046, specs/046-data-views/contracts/lists.md).

use chrono::NaiveDate;

/// The views of the teachers and employees lists, the first the default.
pub const STAFF_VIEWS: [&str; 3] = ["current", "ending", "ended"];

/// Which view a stint belongs to on `on`. `ends_on` is the first day it does not cover; it is
/// ending when that day is within `window` days. A stint still to start counts as current.
pub fn staff_view(starts_on: NaiveDate, ends_on: Option<NaiveDate>, on: NaiveDate, window: i64) -> &'static str {
    match ends_on {
        Some(end) if end <= on => "ended",
        Some(end) if starts_on <= on && (end - on).num_days() <= window => "ending",
        _ => "current",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stint_is_in_one_view() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 3, d).unwrap();
        assert_eq!(staff_view(day(1), None, day(10), 5), "current");
        assert_eq!(staff_view(day(1), Some(day(10)), day(10), 5), "ended", "the end day is not covered");
        assert_eq!(staff_view(day(1), Some(day(15)), day(10), 5), "ending");
        assert_eq!(staff_view(day(1), Some(day(16)), day(10), 5), "current");
        assert_eq!(staff_view(day(12), Some(day(15)), day(10), 5), "current", "not started yet");
    }
}
