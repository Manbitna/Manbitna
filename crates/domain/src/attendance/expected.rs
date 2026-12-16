//! The registers a school expects, and when they are due (research R1; data-model.md `Register`,
//! `Attendance settings.daily_cutoff_time` and `session_grace_minutes`). The reference of
//! `app.expected_registers`, which implements the same rules in SQL.
//!
//! Expected registers are derived, never stored: a session needs one when its status is `scheduled`,
//! `changed` or `taught` and its group has an enrolled pupil on the date, so a cancelled or withdrawn
//! session expects nothing. The mode of each date comes from the effective-dated periods
//! (`app.mode_on`), so a school that changes mode keeps the expectations of the past.
//!
//! - per-session: one register per session, due at the session end plus the grace;
//! - daily: one register per group and day, anchored on the group's first non-cancelled session (by
//!   start time, then id), due at the cutoff. A register row that exists keeps its session as the anchor.
//!
//! A due time is a wall-clock time of the school turned into an instant in the school's time zone, so it
//! follows a daylight-saving change; the grace is added to the instant, in absolute minutes.

use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

/// The attendance mode of a date (`attendance_mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Daily,
    PerSession,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Daily => "daily",
            Mode::PerSession => "per_session",
        }
    }

    pub fn parse(text: &str) -> Option<Mode> {
        [Mode::Daily, Mode::PerSession]
            .into_iter()
            .find(|m| m.as_str() == text)
    }

    /// The scope of the registers the mode expects.
    pub fn scope(self) -> Scope {
        match self {
            Mode::Daily => Scope::Day,
            Mode::PerSession => Scope::Session,
        }
    }
}

/// What a register covers (`register_scope`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Session,
    Day,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Session => "session",
            Scope::Day => "day",
        }
    }

    pub fn parse(text: &str) -> Option<Scope> {
        [Scope::Session, Scope::Day]
            .into_iter()
            .find(|s| s.as_str() == text)
    }
}

/// The status of a session (003 `session_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SessionStatus {
    Scheduled,
    Changed,
    Cancelled,
    Taught,
    Withdrawn,
}

impl SessionStatus {
    pub fn parse(text: &str) -> Option<SessionStatus> {
        Some(match text {
            "scheduled" => SessionStatus::Scheduled,
            "changed" => SessionStatus::Changed,
            "cancelled" => SessionStatus::Cancelled,
            "taught" => SessionStatus::Taught,
            "withdrawn" => SessionStatus::Withdrawn,
            _ => return None,
        })
    }

    /// Whether a session in this status needs a register: not a cancelled or withdrawn one.
    pub fn expects_register(self) -> bool {
        matches!(
            self,
            SessionStatus::Scheduled | SessionStatus::Changed | SessionStatus::Taught
        )
    }
}

/// A session as the expectation sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub status: SessionStatus,
    /// The group has an enrolled pupil on `date`.
    pub has_enrolled_pupil: bool,
}

/// A register row that already exists: it keeps its anchor and its stamped due time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingRegister {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub scope: Scope,
    pub due_at: DateTime<Utc>,
}

/// The school's settings that decide when a register is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DueRules {
    pub timezone: Tz,
    /// Daily mode: due at this local time.
    pub daily_cutoff: NaiveTime,
    /// Per-session mode: due at the session end plus this.
    pub grace_minutes: u32,
}

/// An expected register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expected {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub scope: Scope,
    pub due_at: DateTime<Utc>,
}

/// A wall-clock time of the school as an instant. A time that does not exist (the hour skipped when the
/// clocks go forward) is read as the same time after the change; an ambiguous one (the hour repeated when
/// they go back) as its first occurrence.
pub fn local_instant(date: NaiveDate, time: NaiveTime, timezone: Tz) -> DateTime<Utc> {
    let naive = date.and_time(time);
    let local = match timezone.from_local_datetime(&naive) {
        LocalResult::Single(t) => Some(t),
        LocalResult::Ambiguous(first, _) => Some(first),
        LocalResult::None => timezone
            .from_local_datetime(&(naive + Duration::hours(1)))
            .earliest(),
    };
    local.map_or_else(|| Utc.from_utc_datetime(&naive), |t| t.with_timezone(&Utc))
}

/// When a daily register of `date` is due: the cutoff, in the school's time.
pub fn daily_due_at(date: NaiveDate, rules: &DueRules) -> DateTime<Utc> {
    local_instant(date, rules.daily_cutoff, rules.timezone)
}

/// When a per-session register is due: the session's end in the school's time, plus the grace.
pub fn session_due_at(date: NaiveDate, end: NaiveTime, rules: &DueRules) -> DateTime<Utc> {
    local_instant(date, end, rules.timezone) + Duration::minutes(i64::from(rules.grace_minutes))
}

/// Whether a register is outstanding: past its due time and not submitted.
pub fn is_outstanding(due_at: DateTime<Utc>, submitted: bool, now: DateTime<Utc>) -> bool {
    !submitted && now > due_at
}

/// Whether a submitted register was on time: submitted at or before its due time (SC-001).
pub fn on_time(submitted_at: DateTime<Utc>, due_at: DateTime<Utc>) -> bool {
    submitted_at <= due_at
}

/// The registers expected for `candidates`, in the order of date then session id. `mode_on` is the mode of
/// a date, `existing` the registers that have a row.
pub fn expected_registers(
    candidates: &[Candidate],
    mode_on: impl Fn(NaiveDate) -> Mode,
    existing: &[ExistingRegister],
    rules: &DueRules,
) -> Vec<Expected> {
    let eligible: Vec<&Candidate> = candidates
        .iter()
        .filter(|c| c.status.expects_register() && c.has_enrolled_pupil)
        .collect();
    let row = |session_id: Uuid| existing.iter().find(|r| r.session_id == session_id);
    let mut expected = Vec::new();
    for c in &eligible {
        let mode = mode_on(c.date);
        let keep = match mode {
            Mode::PerSession => true,
            Mode::Daily => {
                let anchor = existing.iter().find(|r| {
                    r.group_id == c.group_id && r.date == c.date && r.scope == Scope::Day
                });
                match anchor {
                    Some(anchor) => anchor.session_id == c.session_id,
                    None => {
                        let first = eligible
                            .iter()
                            .filter(|o| o.group_id == c.group_id && o.date == c.date)
                            .min_by_key(|o| (o.start, o.session_id));
                        first.is_some_and(|f| f.session_id == c.session_id)
                    }
                }
            }
        };
        if !keep {
            continue;
        }
        let due_at = row(c.session_id).map_or_else(
            || match mode {
                Mode::Daily => daily_due_at(c.date, rules),
                Mode::PerSession => session_due_at(c.date, c.end, rules),
            },
            |r| r.due_at,
        );
        expected.push(Expected {
            session_id: c.session_id,
            group_id: c.group_id,
            date: c.date,
            scope: mode.scope(),
            due_at,
        });
    }
    expected.sort_by_key(|e| (e.date, e.session_id));
    expected
}
