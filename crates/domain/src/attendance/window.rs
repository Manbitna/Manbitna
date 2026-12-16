//! The correction window, counted in teaching days (research R6; data-model.md
//! `Attendance settings.correction_window_teaching_days`). The reference of `app.correction_window_end`.
//!
//! The window closes at the end of the N-th teaching day after the session date, in the school's time
//! zone, so a Thursday register is correctable on Sunday in a school whose weekend is Friday and
//! Saturday. Inside it the teacher of record corrects with a reason; after it only the office does.
//!
//! An offline correction is judged at `min(marked_at, received_at)`, and a batch is accepted for up to
//! [`OFFLINE_GRACE_DAYS`] days after the window closes (research R3).

use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;

use super::expected::local_instant;

/// How long after the window closes a correction made inside it is still accepted.
pub const OFFLINE_GRACE_DAYS: i64 = 3;

/// How far ahead the next teaching day is looked for, as in `app.next_teaching_day`.
const LOOKAHEAD_DAYS: u64 = 400;

/// The first teaching day after `after`, or `None` when the next 400 days hold none (a closed school).
pub fn next_teaching_day(
    after: NaiveDate,
    is_teaching_day: impl Fn(NaiveDate) -> bool,
) -> Option<NaiveDate> {
    (1..=LOOKAHEAD_DAYS)
        .filter_map(|i| after.checked_add_days(Days::new(i)))
        .find(|d| is_teaching_day(*d))
}

/// The instant the window of a session date closes: the end, in the school's time, of the
/// `teaching_days`-th teaching day after `session_date` (0 closes at the end of the date itself). `None`
/// when the calendar has no teaching day in reach: a closed window.
pub fn correction_window_end(
    session_date: NaiveDate,
    teaching_days: u8,
    timezone: Tz,
    is_teaching_day: impl Fn(NaiveDate) -> bool,
) -> Option<DateTime<Utc>> {
    let mut day = session_date;
    for _ in 0..teaching_days {
        day = next_teaching_day(day, &is_teaching_day)?;
    }
    let midnight_after = day.checked_add_days(Days::new(1))?;
    Some(local_instant(midnight_after, NaiveTime::MIN, timezone))
}

/// The answer to "may a teacher still correct this?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCheck {
    Open,
    /// `correction_window_closed`: the teacher is told to ask the office.
    Closed,
}

/// Judges a teacher's correction against the window: made inside it (at the earlier of the device time
/// and the server time, so a fast clock cannot stretch it) and received within the offline grace.
pub fn check_correction_time(
    window_end: Option<DateTime<Utc>>,
    marked_at: DateTime<Utc>,
    received_at: DateTime<Utc>,
) -> WindowCheck {
    let Some(end) = window_end else {
        return WindowCheck::Closed;
    };
    let effective = marked_at.min(received_at);
    if effective <= end && received_at <= end + Duration::days(OFFLINE_GRACE_DAYS) {
        WindowCheck::Open
    } else {
        WindowCheck::Closed
    }
}
