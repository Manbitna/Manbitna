//! Affected-session derivation and desk state (feature 004 T048; research R8).

use chrono::{DateTime, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use crate::absence::AbsenceStatus;
use crate::attendance::SessionStatus;
use crate::cover::DecisionKind;

/// Derived display state of an affected session at the cover desk (research R8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeskState {
    PendingConfirmation,
    Pending,
    Assigned,
    Cancelled,
    Uncovered,
}

impl DeskState {
    pub fn as_str(self) -> &'static str {
        match self {
            DeskState::PendingConfirmation => "pending_confirmation",
            DeskState::Pending => "pending",
            DeskState::Assigned => "assigned",
            DeskState::Cancelled => "cancelled",
            DeskState::Uncovered => "uncovered",
        }
    }

    pub fn parse(text: &str) -> Option<DeskState> {
        match text {
            "pending_confirmation" => Some(DeskState::PendingConfirmation),
            "pending" => Some(DeskState::Pending),
            "assigned" => Some(DeskState::Assigned),
            "cancelled" => Some(DeskState::Cancelled),
            "uncovered" => Some(DeskState::Uncovered),
            _ => None,
        }
    }

    /// Derives desk state from the absence's status and its current decision (if any).
    pub fn derive(absence: AbsenceStatus, decision: Option<DecisionKind>) -> DeskState {
        if absence == AbsenceStatus::Reported {
            return DeskState::PendingConfirmation;
        }
        match decision {
            None => DeskState::Pending,
            Some(DecisionKind::Assigned) => DeskState::Assigned,
            Some(DecisionKind::Cancelled) => DeskState::Cancelled,
            Some(DecisionKind::Uncovered) => DeskState::Uncovered,
        }
    }
}

/// Converts a school-local `(date, time)` to UTC, resolving DST gaps/ambiguities the same way Postgres
/// `AT TIME ZONE` does (earliest valid instant on fold; next valid instant on gap).
pub fn local_to_utc(tz: Tz, date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let naive = date.and_time(time);
    match tz.from_local_datetime(&naive) {
        chrono::LocalResult::Single(dt) => dt.with_timezone(&Utc),
        chrono::LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
        chrono::LocalResult::None => {
            // Spring-forward gap: advance by 1 hour to the first valid wall time.
            let shifted = naive + chrono::Duration::hours(1);
            tz.from_local_datetime(&shifted)
                .earliest()
                .expect("shifted local time is valid")
                .with_timezone(&Utc)
        }
    }
}

/// Half-open overlap check between a session `[start_time, end_time)` in `tz` and `[starts_at, ends_at)`.
pub fn session_overlaps_absence(
    tz: Tz,
    session_date: NaiveDate,
    start_time: NaiveTime,
    end_time: NaiveTime,
    absence_starts_at: DateTime<Utc>,
    absence_ends_at: DateTime<Utc>,
) -> bool {
    let s_start = local_to_utc(tz, session_date, start_time);
    let s_end = local_to_utc(tz, session_date, end_time);
    s_start < absence_ends_at && absence_starts_at < s_end
}

/// Input session for pure affected-session derivation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionCandidate {
    pub session_id: Uuid,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub status: SessionStatus,
    pub teacher_of_record_id: Option<Uuid>,
    pub has_decision_for_absence: bool,
}

/// Returns the sessions affected by a non-withdrawn absence (matches `app.affected_sessions`).
pub fn affected_sessions(
    tz: Tz,
    absent_staff_id: Uuid,
    status: AbsenceStatus,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    candidates: &[SessionCandidate],
) -> Vec<Uuid> {
    if status == AbsenceStatus::Withdrawn {
        return Vec::new();
    }
    candidates
        .iter()
        .filter(|s| {
            session_overlaps_absence(
                tz,
                s.session_date,
                s.start_time,
                s.end_time,
                starts_at,
                ends_at,
            ) && ((s.teacher_of_record_id == Some(absent_staff_id)
                && matches!(s.status, SessionStatus::Scheduled | SessionStatus::Changed))
                || s.has_decision_for_absence)
        })
        .map(|s| s.session_id)
        .collect()
}
