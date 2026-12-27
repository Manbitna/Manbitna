//! Timing and seat admission rules for voice lessons (052 FR-009, FR-018 and FR-022).

use chrono::{DateTime, TimeDelta, Utc};

/// Continuous time outside the room before the warning (052 FR-022, pilot timing).
pub const AWAY_WARNING_AFTER: TimeDelta = TimeDelta::minutes(30);
/// Continuous time away before the seat expires.
pub const AWAY_EXPIRES_AFTER: TimeDelta = TimeDelta::minutes(32);
/// How long a room stays open with nobody verified in it.
pub const EMPTY_ROOM_GRACE: TimeDelta = TimeDelta::minutes(5);
/// A visible client that stops reporting for this long is treated as gone.
pub const DEAD_CLIENT_AFTER: TimeDelta = TimeDelta::minutes(3);
const DEMO_WINDOW: TimeDelta = TimeDelta::minutes(10);
const DEMO_START_LIMIT: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeatAdmission {
    Vacant,
    Reserved(u64),
    Admitted(u64),
    Revoking(u64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmissionDecision {
    Reserve,
    Provisioning,
    TakeoverRequired(u64),
    Revoke(u64),
    WaitForRemoval,
    Stale,
}

impl SeatAdmission {
    /// Evaluate only for an eligible caller while holding the pupil's seat lock.
    pub fn join(self) -> AdmissionDecision {
        match self {
            Self::Vacant => AdmissionDecision::Reserve,
            Self::Reserved(_) => AdmissionDecision::Provisioning,
            Self::Admitted(generation) => AdmissionDecision::TakeoverRequired(generation),
            Self::Revoking(_) => AdmissionDecision::WaitForRemoval,
        }
    }

    pub fn takeover(self, expected: u64) -> AdmissionDecision {
        match self {
            Self::Reserved(generation) if generation == expected => AdmissionDecision::Provisioning,
            Self::Admitted(generation) if generation == expected => {
                AdmissionDecision::Revoke(generation)
            }
            Self::Revoking(generation) if generation == expected => {
                AdmissionDecision::WaitForRemoval
            }
            _ => AdmissionDecision::Stale,
        }
    }
}

/// Pass committed, non-seeded simulator starts from the same copy under its start lock.
pub fn demo_retry_after(
    now: DateTime<Utc>,
    starts: impl IntoIterator<Item = DateTime<Utc>>,
) -> Option<u32> {
    let mut ages: Vec<_> = starts
        .into_iter()
        .map(|start| now - start)
        .filter(|age| *age >= TimeDelta::zero() && *age < DEMO_WINDOW)
        .collect();
    if ages.len() < DEMO_START_LIMIT {
        return None;
    }
    let (_, limiting_age, _) = ages.select_nth_unstable(DEMO_START_LIMIT - 1);
    let remaining = DEMO_WINDOW - *limiting_age;
    let whole_seconds = remaining.num_seconds() as u32;
    Some(whole_seconds + u32::from(remaining.subsec_nanos() > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;

    fn at(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(seconds, 0).unwrap()
    }

    #[test]
    fn pupil_and_guardian_cannot_reserve_the_same_seat_twice() {
        assert_eq!(SeatAdmission::Vacant.join(), AdmissionDecision::Reserve);
        assert_eq!(
            SeatAdmission::Reserved(4).join(),
            AdmissionDecision::Provisioning
        );
        assert_eq!(
            SeatAdmission::Admitted(4).join(),
            AdmissionDecision::TakeoverRequired(4)
        );
    }

    #[test]
    fn takeover_must_match_current_admission_and_wait_for_removal() {
        assert_eq!(
            SeatAdmission::Admitted(5).takeover(4),
            AdmissionDecision::Stale
        );
        assert_eq!(
            SeatAdmission::Admitted(5).takeover(5),
            AdmissionDecision::Revoke(5)
        );
        assert_eq!(
            SeatAdmission::Revoking(5).takeover(5),
            AdmissionDecision::WaitForRemoval
        );
        assert_eq!(
            SeatAdmission::Revoking(5).join(),
            AdmissionDecision::WaitForRemoval
        );
    }

    #[test]
    fn demo_start_limit_releases_oldest_slot_at_exact_boundary() {
        let starts = [at(0), at(1), at(2)];
        assert_eq!(demo_retry_after(at(599), starts), Some(1));
        assert_eq!(demo_retry_after(at(600), starts), None);
    }

    #[test]
    fn demo_start_limit_rounds_fractional_wait_up() {
        let starts = [at(0), at(1), at(2)];
        let now = DateTime::from_timestamp(599, 900_000_000).unwrap();
        assert_eq!(demo_retry_after(now, starts), Some(1));
    }
}
