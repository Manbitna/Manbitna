//! Property and unit tests of the calendar rules (feature 003 T017; FR-017, research R15).
//!
//! The "properties" are checked exhaustively: every valid weekend of a school (every subset of the
//! seven weekdays of at most three days, 64 of them) is run through the same invariants, so no
//! test generator is needed.

use chrono::{NaiveDate, NaiveDateTime};
use domain::calendar::*;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Every valid `schools.weekend_days`: at most three distinct days of 1 to 7.
fn every_weekend() -> Vec<Vec<i16>> {
    (0u32..128)
        .map(|mask| {
            (1i16..=7)
                .filter(|day| mask & (1 << (day - 1)) != 0)
                .collect::<Vec<_>>()
        })
        .filter(|days| days.len() <= 3)
        .collect()
}

#[test]
fn every_weekend_shape_is_covered() {
    // 1 + 7 + 21 + 35 subsets of at most three days.
    assert_eq!(every_weekend().len(), 64);
}

#[test]
fn friday_saturday_weekend_starts_the_week_on_sunday() {
    assert_eq!(week_start(&[5, 6]), 7);
    assert_eq!(week_order(&[5, 6], &[]), vec![7, 1, 2, 3, 4]);
}

#[test]
fn saturday_sunday_weekend_starts_the_week_on_monday() {
    assert_eq!(week_start(&[6, 7]), 1);
    assert_eq!(week_order(&[6, 7], &[]), vec![1, 2, 3, 4, 5]);
}

#[test]
fn no_weekend_starts_on_monday_and_shows_every_day() {
    assert_eq!(week_start(&[]), 1);
    assert_eq!(week_order(&[], &[]), vec![1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn a_three_day_weekend_starts_after_the_block() {
    // Thursday to Saturday: Sunday starts the week.
    assert_eq!(week_start(&[4, 5, 6]), 7);
    assert_eq!(week_order(&[4, 5, 6], &[]), vec![7, 1, 2, 3]);
    // A block that wraps over Sunday and Monday (Saturday, Sunday, Monday): Tuesday.
    assert_eq!(week_start(&[6, 7, 1]), 2);
    assert_eq!(week_order(&[6, 7, 1], &[]), vec![2, 3, 4, 5]);
}

#[test]
fn a_split_weekend_starts_after_its_longest_block() {
    // Friday and Saturday, and a lone Monday: the longer block decides, so Sunday.
    assert_eq!(week_start(&[1, 5, 6]), 7);
    // Two blocks of one day: the first in ISO order wins (after Tuesday is Wednesday).
    assert_eq!(week_start(&[2, 5]), 3);
}

#[test]
fn weekend_days_are_hidden_unless_a_programme_teaches_them() {
    // Sidr: Arabic teaches Saturday and Monday, the Qur'an circle Wednesday and Saturday.
    assert_eq!(week_order(&[5, 6], &[6, 1, 3]), vec![7, 1, 2, 3, 4, 6]);
    // Friday taught only: Friday appears, Saturday does not.
    assert_eq!(week_order(&[5, 6], &[5]), vec![7, 1, 2, 3, 4, 5]);
    // A teaching day that is not a weekend day changes nothing.
    assert_eq!(week_order(&[5, 6], &[1, 2]), week_order(&[5, 6], &[]));
}

#[test]
fn week_order_holds_its_invariants_for_every_weekend() {
    for weekend in every_weekend() {
        let start = week_start(&weekend);
        assert!((1..=7).contains(&start), "{weekend:?}");
        assert!(
            !weekend.contains(&start),
            "{weekend:?}: the week starts on a weekend day"
        );

        // Nothing taught: exactly the non-weekend days, each once, from the start.
        let order = week_order(&weekend, &[]);
        assert_eq!(order.len(), 7 - weekend.len(), "{weekend:?}");
        assert!(
            order.iter().all(|day| !weekend.contains(day)),
            "{weekend:?}"
        );
        assert_eq!(order[0], start, "{weekend:?}");
        let mut sorted = order.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), order.len(), "{weekend:?}: a day is repeated");

        // Everything taught: all seven days, still from the same start, in cyclic order.
        let all: Vec<i16> = (1..=7).collect();
        let full = week_order(&weekend, &all);
        assert_eq!(full.len(), 7, "{weekend:?}");
        assert_eq!(full[0], start, "{weekend:?}");
        for pair in full.windows(2) {
            assert_eq!(pair[1], pair[0] % 7 + 1, "{weekend:?}: not consecutive");
        }
        // The visible days are a subsequence of the full week (order preserved).
        let mut rest = full.iter();
        assert!(
            order.iter().all(|day| rest.any(|f| f == day)),
            "{weekend:?}"
        );
    }
}

#[test]
fn teaching_days_default_to_every_day_except_the_weekend() {
    assert_eq!(teaching_days_for(None, &[5, 6]), vec![1, 2, 3, 4, 7]);
    assert_eq!(teaching_days_for(None, &[6, 7]), vec![1, 2, 3, 4, 5]);
    assert_eq!(teaching_days_for(None, &[]), vec![1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn an_explicit_programme_set_replaces_the_default_and_may_use_weekend_days() {
    assert_eq!(teaching_days_for(Some(&[6, 1]), &[5, 6]), vec![1, 6]);
    assert_eq!(
        teaching_days_for(Some(&[3, 6, 3, 9, 0]), &[5, 6]),
        vec![3, 6]
    );
    assert_eq!(teaching_days_for(Some(&[]), &[5, 6]), Vec::<i16>::new());
}

#[test]
fn teaching_days_never_depend_on_the_weekend_when_the_programme_names_its_own() {
    for weekend in every_weekend() {
        assert_eq!(
            teaching_days_for(Some(&[2, 6]), &weekend),
            vec![2, 6],
            "{weekend:?}"
        );
        let default = teaching_days_for(None, &weekend);
        assert!(
            default.iter().all(|day| !weekend.contains(day)),
            "{weekend:?}"
        );
        assert_eq!(default.len(), 7 - weekend.len(), "{weekend:?}");
    }
}

#[test]
fn an_end_date_is_stored_exclusive_and_shown_inclusive() {
    // A range ending on 14 March is stored as 15 March.
    assert_eq!(exclusive_end(d(2027, 3, 14)), d(2027, 3, 15));
    assert_eq!(inclusive_end(d(2027, 3, 15)), d(2027, 3, 14));
    // Month, year and leap-day boundaries.
    assert_eq!(exclusive_end(d(2027, 3, 31)), d(2027, 4, 1));
    assert_eq!(exclusive_end(d(2026, 12, 31)), d(2027, 1, 1));
    assert_eq!(exclusive_end(d(2028, 2, 28)), d(2028, 2, 29));
    assert_eq!(exclusive_end(d(2028, 2, 29)), d(2028, 3, 1));
    // They are inverse over a whole year of days.
    let mut day = d(2027, 1, 1);
    for _ in 0..366 {
        assert_eq!(inclusive_end(exclusive_end(day)), day);
        day = day.succ_opt().unwrap();
    }
}

#[test]
fn a_one_day_range_covers_exactly_that_day() {
    let day = d(2027, 3, 14);
    let ends_on = exclusive_end(day);
    assert!(is_nonempty_range(day, ends_on));
    assert!(is_current_on(day, Some(ends_on), day));
    assert!(!is_current_on(day, Some(ends_on), ends_on));
    assert!(!is_current_on(day, Some(ends_on), d(2027, 3, 13)));
    // A range that ends where it starts is empty.
    assert!(!is_nonempty_range(day, day));
    // An open range covers every later day.
    assert!(is_current_on(day, None, d(2030, 1, 1)));
}

#[test]
fn an_effective_date_before_today_is_refused_and_today_is_accepted() {
    let today = d(2026, 12, 1);
    assert_eq!(check_effective_date(today, today), Ok(()));
    assert_eq!(check_effective_date(d(2026, 12, 2), today), Ok(()));
    assert_eq!(check_effective_date(d(2027, 6, 1), today), Ok(()));
    let err = check_effective_date(d(2026, 11, 30), today).unwrap_err();
    assert_eq!(err.code(), "effective_date_in_past");
    assert_eq!((err.effective, err.today), (d(2026, 11, 30), today));
    assert!(check_effective_date(NaiveDate::MIN, today).is_err());
}

fn at(y: i32, m: u32, day: u32, h: u32, min: u32) -> NaiveDateTime {
    d(y, m, day).and_hms_opt(h, min, 0).unwrap()
}

#[test]
fn today_is_the_school_local_date_not_the_utc_one() {
    // 23:30 UTC on 1 December is already 2 December at UTC+1 (Africa/Algiers all year).
    let instant = at(2026, 12, 1, 23, 30);
    assert_eq!(local_today(instant, 60), d(2026, 12, 2));
    assert_eq!(local_today(instant, 0), d(2026, 12, 1));
    // 00:30 UTC on 2 December is still 1 December at UTC-5.
    assert_eq!(local_today(at(2026, 12, 2, 0, 30), -300), d(2026, 12, 1));

    // So for a school at UTC+1, the 2nd is accepted at 23:30 UTC on the 1st, and the 1st is not.
    let today = local_today(instant, 60);
    assert_eq!(check_effective_date(d(2026, 12, 2), today), Ok(()));
    assert!(check_effective_date(d(2026, 12, 1), today).is_err());
    // For a school at UTC the same instant is still the 1st, and the 1st is accepted.
    let today_utc = local_today(instant, 0);
    assert_eq!(check_effective_date(d(2026, 12, 1), today_utc), Ok(()));
}

#[test]
fn paris_changes_offset_with_daylight_saving_and_algiers_does_not() {
    // Late-evening UTC on a summer day: Paris is UTC+2 and is already on the next date, Algiers
    // (UTC+1 all year) is not yet at 22:30 UTC.
    let instant = at(2027, 7, 14, 22, 30);
    assert_eq!(local_today(instant, 120), d(2027, 7, 15));
    assert_eq!(local_today(instant, 60), d(2027, 7, 14));
    // In winter the same UTC time is the same date in both.
    let winter = at(2027, 1, 14, 22, 30);
    assert_eq!(local_today(winter, 60), d(2027, 1, 14));
}

#[test]
fn iso_weekdays_match_the_database_numbers() {
    // 2026-12-01 is a Tuesday; 2026-12-06 a Sunday; 2026-12-07 a Monday.
    assert_eq!(iso_weekday(d(2026, 12, 1)), 2);
    assert_eq!(iso_weekday(d(2026, 12, 6)), 7);
    assert_eq!(iso_weekday(d(2026, 12, 7)), 1);
}

// ---------------------------------------------------------------------------------------------
// Input rules of the calendar forms (US1)

#[test]
fn a_label_is_trimmed_collapsed_and_bounded() {
    assert_eq!(label("  2026/2027 "), Ok("2026/2027".to_string()));
    assert_eq!(label("الفصل   الأول"), Ok("الفصل الأول".to_string()));
    assert_eq!(label("   "), Err("validation-required"));
    assert_eq!(label(&"ا".repeat(LABEL_MAX)), Ok("ا".repeat(LABEL_MAX)));
    assert_eq!(
        label(&"ا".repeat(LABEL_MAX + 1)),
        Err("validation-too-long")
    );
}

#[test]
fn a_date_is_read_as_iso_and_blank_or_nonsense_is_refused() {
    assert_eq!(parse_date("2027-03-10"), Ok(d(2027, 3, 10)));
    assert_eq!(parse_date(" 2027-03-10 "), Ok(d(2027, 3, 10)));
    assert_eq!(parse_date(""), Err("validation-required"));
    assert_eq!(parse_date("10/03/2027"), Err("calendar-error-date-invalid"));
    assert_eq!(parse_date("2027-02-30"), Err("calendar-error-date-invalid"));
}

#[test]
fn a_range_covers_at_least_one_day_and_nests_inside_another() {
    assert_eq!(check_range(d(2027, 3, 10), d(2027, 3, 15)), Ok(()));
    assert_eq!(
        check_range(d(2027, 3, 10), d(2027, 3, 11)),
        Ok(()),
        "one day"
    );
    assert_eq!(
        check_range(d(2027, 3, 10), d(2027, 3, 10)),
        Err("calendar-error-range-order")
    );
    assert_eq!(
        check_range(d(2027, 3, 10), d(2027, 3, 1)),
        Err("calendar-error-range-order")
    );
    let (year_from, year_to) = (d(2026, 9, 1), d(2027, 7, 1));
    assert!(range_inside(
        d(2026, 9, 1),
        d(2026, 12, 20),
        year_from,
        year_to
    ));
    assert!(
        range_inside(d(2027, 1, 5), year_to, year_from, year_to),
        "touching the end is inside"
    );
    assert!(!range_inside(
        d(2026, 8, 31),
        d(2026, 12, 20),
        year_from,
        year_to
    ));
    assert!(!range_inside(
        d(2027, 1, 5),
        d(2027, 7, 2),
        year_from,
        year_to
    ));
}

#[test]
fn programme_days_none_ticked_is_the_school_default() {
    assert_eq!(parse_teaching_days(&[]), Ok(None));
    assert_eq!(parse_teaching_days(&["6", "1"]), Ok(Some(vec![1, 6])));
    assert_eq!(parse_teaching_days(&["3", "3", "6"]), Ok(Some(vec![3, 6])));
    for bad in [["0"], ["8"], ["x"], [""]] {
        assert_eq!(
            parse_teaching_days(&bad),
            Err("calendar-error-days-invalid"),
            "{bad:?}"
        );
    }
}
