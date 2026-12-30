//! Drafted one-off session changes and calendar exceptions, and their publish (feature 003 US5, research
//! R5, R7, R16; data-model.md `Session change`, `Timetable publication`).
//!
//! - [`drafts`]: draft, list and discard a change of room, time or teacher, a cancel, a restore, or an extra
//!   one-off session, with the validation of data-model.md `Session change`; a draft touches no session.
//! - [`exceptions`]: withdraw a published holiday or closure (reason); the sessions it cancelled return.
//! - [`notices`]: who is told of a publication: teachers at once, families from the queue (FR-025).
//! - [`publish`]: the preview and the publish of any mix of drafts as **one** publication of kind
//!   `changes`, in one transaction: the pins (`overridden`), the cancels through `db::sessions::cancel`, the
//!   exceptions through `reconcile_window`, and the audit events. The preview is the same code inside a
//!   savepoint that is rolled back, so the office sees exactly what the publish does.

use chrono::NaiveDate;

pub mod drafts;
pub mod exceptions;
pub mod notices;
pub mod publish;

/// The audit actions of the changes (research R16).
pub mod actions {
    /// A session change that took effect, with its reason (written once per change at publish).
    pub const CHANGE_PUBLISHED: &str = "session_change.published";
    /// A calendar exception that took effect.
    pub const EXCEPTION_PUBLISHED: &str = "calendar_exception.published";
    /// A published exception taken back. Needs a reason (`audit::REASON_REQUIRED`).
    pub const EXCEPTION_WITHDRAWN: &str = "calendar_exception.withdrawn";

    pub const ALL: [&str; 3] = [CHANGE_PUBLISHED, EXCEPTION_PUBLISHED, EXCEPTION_WITHDRAWN];
}

/// The kinds of a one-off change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Room,
    Time,
    Teacher,
    Cancel,
    Restore,
    Add,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Room, Kind::Time, Kind::Teacher, Kind::Cancel, Kind::Restore, Kind::Add];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Room => "room",
            Kind::Time => "time",
            Kind::Teacher => "teacher",
            Kind::Cancel => "cancel",
            Kind::Restore => "restore",
            Kind::Add => "add",
        }
    }

    pub fn parse(text: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == text.trim())
    }

    /// The field a published change pins (`overridden`), when it pins one.
    pub fn pins(self) -> Option<&'static str> {
        match self {
            Kind::Room => Some("room"),
            Kind::Time => Some("time"),
            Kind::Teacher => Some("teacher"),
            _ => None,
        }
    }
}

/// A date range `[from, to)`.
pub(crate) type Window = (NaiveDate, NaiveDate);

/// The 14-day windows a range needs: the first (reconciled at once) and the rest (for the queue).
pub(crate) fn split_windows(from: NaiveDate, to: NaiveDate) -> Option<(Window, Vec<Window>)> {
    let ((first_from, first_to), _) = domain::timetable::first_window(from, to)?;
    let rest = if first_to < to { domain::timetable::windows(first_to, to) } else { Vec::new() };
    Some(((first_from, first_to), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip_and_only_three_pin_a_field() {
        for kind in Kind::ALL {
            assert_eq!(Kind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(Kind::parse("move"), None);
        let pinned: Vec<_> = Kind::ALL.into_iter().filter_map(Kind::pins).collect();
        assert_eq!(pinned, ["room", "time", "teacher"]);
    }

    #[test]
    fn a_long_range_leaves_the_queue_the_rest_in_windows() {
        let d = |m, day| NaiveDate::from_ymd_opt(2027, m, day).unwrap();
        let (first, rest) = split_windows(d(3, 1), d(4, 1)).unwrap();
        assert_eq!(first, (d(3, 1), d(3, 15)));
        assert_eq!(rest.first().map(|w| w.0), Some(d(3, 15)));
        assert_eq!(rest.last().map(|w| w.1), Some(d(4, 1)));
        let (_, none) = split_windows(d(3, 1), d(3, 5)).unwrap();
        assert!(none.is_empty());
        assert!(split_windows(d(3, 5), d(3, 5)).is_none());
    }
}
