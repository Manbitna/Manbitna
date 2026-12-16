//! Group rules (feature 003 US3, T055; data-model.md `Group`, `Teaching assignment`, `Group
//! enrolment`; research R6; FR-008 to FR-010): capacity, transfer and the roster as of a date.
//!
//! The module is pure. A membership is `[starts_on, ends_on)`: `ends_on` is the first day the student
//! is no longer in the group. The roster on a date is whatever covers that date, never "now", so a
//! change made today moves rosters from its date forward and leaves every earlier roster as it was
//! (SC-004). What the database must decide itself (an overlap, a taught session in the way) is the
//! repository's. Refusals that belong to a field carry the Fluent message id, like
//! [`crate::calendar::label`].

use chrono::NaiveDate;

use crate::calendar::{check_effective_date, is_current_on};

/// The longest reason, in characters (the dialogs' rule, checked again by the server).
pub const REASON_MAX: usize = 500;

/// The shortest reason, in characters.
pub const REASON_MIN: usize = 3;

/// A reason of [`REASON_MIN`] to [`REASON_MAX`] characters, trimmed. The text is a Fluent message id on
/// refusal.
pub fn reason(raw: &str) -> Result<String, &'static str> {
    let text = raw.trim();
    match text.chars().count() {
        n if n < REASON_MIN => Err("validation-reason-required"),
        n if n > REASON_MAX => Err("validation-too-long"),
        _ => Ok(text.to_string()),
    }
}

/// A group's capacity as typed: blank means none (it is advisory), otherwise a whole number of at
/// least 1.
pub fn capacity(raw: &str) -> Result<Option<i32>, &'static str> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<i64>() {
        Ok(n) if (1..=100_000).contains(&n) => Ok(Some(n as i32)),
        _ => Err("groups-error-capacity"),
    }
}

/// Adding one student would take the roster past the group's capacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityExceeded {
    pub capacity: i32,
    /// The roster size on the start date, before the add.
    pub count: i64,
}

/// Whether a group of `capacity` (none: unlimited) with `count` on the roster on the start date can
/// take one more student without a reason. The capacity is advisory (FR-008): going over it is not
/// refused for good, it needs a reason ([`override_reason`]).
pub fn check_capacity(capacity: Option<i32>, count: i64) -> Result<(), CapacityExceeded> {
    match capacity {
        Some(c) if count >= i64::from(c) => Err(CapacityExceeded { capacity: c, count }),
        _ => Ok(()),
    }
}

/// The reason that goes with an over-capacity add: required once the add exceeds the capacity, kept
/// only then. `Ok(None)` when no reason is needed, whatever was typed.
pub fn override_reason(exceeds: bool, typed: &str) -> Result<Option<String>, &'static str> {
    if exceeds {
        reason(typed).map(Some)
    } else {
        Ok(None)
    }
}

/// Why a transfer is refused before the database is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferError {
    /// The two groups are the same.
    SameGroup,
    /// The date is before today (`effective_date_in_past`).
    InPast,
}

/// The rules of a transfer: two different groups, from today or later (research R6).
pub fn check_transfer<G: PartialEq>(
    from: &G,
    to: &G,
    effective_on: NaiveDate,
    today: NaiveDate,
) -> Result<(), TransferError> {
    if from == to {
        return Err(TransferError::SameGroup);
    }
    check_effective_date(effective_on, today).map_err(|_| TransferError::InPast)
}

/// The day a withdrawal ends the student's open memberships: the withdrawal's own date, but never
/// before today, so a withdrawal dated in the past does not rewrite a past roster (research R6).
pub fn withdrawal_end(effective_on: NaiveDate, today: NaiveDate) -> NaiveDate {
    effective_on.max(today)
}

/// The end stored for a membership that a withdrawal reaches. One that has not started by the end
/// date is ended at its own start, an empty period kept for history.
pub fn end_for(starts_on: NaiveDate, end: NaiveDate) -> NaiveDate {
    end.max(starts_on)
}

/// Whether a membership (or a teaching assignment) covers `on`.
pub fn covers(starts_on: NaiveDate, ends_on: Option<NaiveDate>, on: NaiveDate) -> bool {
    is_current_on(starts_on, ends_on, on)
}

/// How many of `memberships` (start and exclusive end) are on the roster on `on`.
pub fn roster_size(memberships: &[(NaiveDate, Option<NaiveDate>)], on: NaiveDate) -> usize {
    memberships
        .iter()
        .filter(|(from, to)| covers(*from, *to, on))
        .count()
}

/// Whether two memberships of one student in one group overlap. An empty period (`ends_on` equal to
/// `starts_on`) overlaps nothing, as the database's half-open ranges do.
pub fn overlaps(a: (NaiveDate, Option<NaiveDate>), b: (NaiveDate, Option<NaiveDate>)) -> bool {
    let empty = |(from, to): (NaiveDate, Option<NaiveDate>)| to.is_some_and(|t| t <= from);
    if empty(a) || empty(b) {
        return false;
    }
    a.0 < b.1.unwrap_or(NaiveDate::MAX) && b.0 < a.1.unwrap_or(NaiveDate::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn a_reason_is_three_to_five_hundred_characters() {
        assert_eq!(
            reason("  انتقل إلى فوج آخر  ").as_deref(),
            Ok("انتقل إلى فوج آخر")
        );
        assert_eq!(reason("ab"), Err("validation-reason-required"));
        assert_eq!(reason("   "), Err("validation-reason-required"));
        assert!(reason(&"ا".repeat(REASON_MAX)).is_ok());
        assert_eq!(
            reason(&"ا".repeat(REASON_MAX + 1)),
            Err("validation-too-long")
        );
    }

    #[test]
    fn a_capacity_is_blank_or_a_positive_whole_number() {
        assert_eq!(capacity(""), Ok(None));
        assert_eq!(capacity(" 10 "), Ok(Some(10)));
        for bad in ["0", "-3", "ten", "2.5", "100001"] {
            assert_eq!(capacity(bad), Err("groups-error-capacity"), "{bad}");
        }
    }

    #[test]
    fn the_eleventh_add_to_a_group_of_ten_needs_a_reason() {
        assert_eq!(check_capacity(Some(10), 9), Ok(()));
        assert_eq!(
            check_capacity(Some(10), 10),
            Err(CapacityExceeded {
                capacity: 10,
                count: 10
            })
        );
        assert_eq!(
            check_capacity(Some(10), 25),
            Err(CapacityExceeded {
                capacity: 10,
                count: 25
            })
        );
        assert_eq!(
            check_capacity(None, 10_000),
            Ok(()),
            "no capacity, no limit"
        );
    }

    #[test]
    fn the_override_reason_is_needed_and_kept_only_when_the_add_exceeds() {
        assert_eq!(override_reason(false, ""), Ok(None));
        assert_eq!(
            override_reason(false, "any text"),
            Ok(None),
            "not stored when the group has room"
        );
        assert_eq!(override_reason(true, ""), Err("validation-reason-required"));
        assert_eq!(
            override_reason(true, " طلب الأهل "),
            Ok(Some("طلب الأهل".into()))
        );
    }

    #[test]
    fn a_transfer_needs_two_groups_and_a_date_from_today() {
        let today = d(2026, 12, 1);
        assert_eq!(check_transfer(&1, &2, today, today), Ok(()));
        assert_eq!(check_transfer(&1, &2, d(2027, 1, 5), today), Ok(()));
        assert_eq!(
            check_transfer(&1, &1, today, today),
            Err(TransferError::SameGroup)
        );
        assert_eq!(
            check_transfer(&1, &2, d(2026, 11, 30), today),
            Err(TransferError::InPast)
        );
    }

    #[test]
    fn a_withdrawal_in_the_past_ends_memberships_today_and_a_future_one_on_its_date() {
        let today = d(2026, 12, 1);
        assert_eq!(withdrawal_end(d(2026, 11, 1), today), today);
        assert_eq!(withdrawal_end(today, today), today);
        assert_eq!(withdrawal_end(d(2026, 12, 20), today), d(2026, 12, 20));
        // A membership that starts later than the end is ended at its own start.
        assert_eq!(end_for(d(2027, 1, 10), today), d(2027, 1, 10));
        assert_eq!(end_for(d(2026, 11, 1), today), today);
    }

    #[test]
    fn the_roster_on_a_date_counts_what_covers_it() {
        let rows = [
            (d(2026, 9, 1), None),
            (d(2026, 9, 1), Some(d(2026, 12, 15))),
            (d(2026, 12, 15), Some(d(2026, 12, 15))), // empty: ended at its own start
            (d(2027, 1, 1), None),                    // not started yet
        ];
        assert_eq!(roster_size(&rows, d(2026, 12, 1)), 2);
        assert_eq!(
            roster_size(&rows, d(2026, 12, 15)),
            1,
            "ends_on is the first day not covered"
        );
        assert_eq!(roster_size(&rows, d(2027, 1, 1)), 2);
        assert_eq!(roster_size(&rows, d(2026, 8, 31)), 0);
    }

    #[test]
    fn a_transfer_leaves_past_rosters_unchanged_and_never_counts_the_student_twice() {
        // Old row ends on the transfer date E, the new one starts on E.
        let (start, e) = (d(2026, 9, 1), d(2027, 1, 10));
        let old = (start, Some(e));
        let new = (e, None);
        assert!(
            !overlaps(old, new),
            "the day E belongs to the new group only"
        );
        let both = [old, new];
        assert_eq!(roster_size(&[old], d(2026, 12, 1)), 1);
        assert_eq!(
            roster_size(&[new], d(2026, 12, 1)),
            0,
            "the old roster is unchanged"
        );
        assert_eq!(roster_size(&both, d(2027, 1, 9)), 1);
        assert_eq!(roster_size(&both, e), 1);
    }

    #[test]
    fn overlap_follows_half_open_ranges_and_ignores_empty_periods() {
        let a = (d(2026, 9, 1), Some(d(2026, 10, 1)));
        assert!(overlaps(a, (d(2026, 9, 30), None)));
        assert!(!overlaps(a, (d(2026, 10, 1), None)));
        assert!(
            !overlaps(a, (d(2026, 9, 15), Some(d(2026, 9, 15)))),
            "an empty period overlaps nothing"
        );
        assert!(overlaps((d(2026, 9, 1), None), (d(2030, 1, 1), None)));
    }
}
