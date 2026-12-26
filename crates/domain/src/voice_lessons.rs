//! Timing and seat admission rules for voice lessons (052 FR-004, FR-009, FR-013 and FR-018).

use chrono::{DateTime, TimeDelta, Utc};

const LESSON_LENGTH: TimeDelta = TimeDelta::minutes(30);
const CONNECTION_GRACE: TimeDelta = TimeDelta::seconds(60);
const DEMO_WINDOW: TimeDelta = TimeDelta::minutes(10);
const DEMO_START_LIMIT: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LessonState {
    Preparing {
        created_at: DateTime<Utc>,
    },
    Live {
        deadline: DateTime<Utc>,
    },
    Suspended {
        deadline: DateTime<Utc>,
        grace_until: DateTime<Utc>,
    },
    Closing,
    Closed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseReason {
    PreparationExpired,
    Deadline,
    HostAbsent,
}

impl LessonState {
    /// Call after the host's confirmed presence and current authority have been checked.
    pub fn confirm_host(self, now: DateTime<Utc>) -> Option<Self> {
        match self {
            Self::Preparing { created_at }
                if now >= created_at && self.close_due(now).is_none() =>
            {
                let deadline = now.checked_add_signed(LESSON_LENGTH)?;
                Some(Self::Live { deadline })
            }
            Self::Suspended { deadline, .. } if self.close_due(now).is_none() => {
                Some(Self::Live { deadline })
            }
            _ => None,
        }
    }

    pub fn lose_host(self, now: DateTime<Utc>) -> Option<Self> {
        match self {
            Self::Live { deadline } if now < deadline => {
                let grace_until = now.checked_add_signed(CONNECTION_GRACE)?.min(deadline);
                Some(Self::Suspended {
                    deadline,
                    grace_until,
                })
            }
            _ => None,
        }
    }

    pub fn close_due(self, now: DateTime<Utc>) -> Option<CloseReason> {
        match self {
            Self::Preparing { created_at } if now - created_at >= CONNECTION_GRACE => {
                Some(CloseReason::PreparationExpired)
            }
            Self::Live { deadline } | Self::Suspended { deadline, .. } if now >= deadline => {
                Some(CloseReason::Deadline)
            }
            Self::Suspended { grace_until, .. } if now >= grace_until => {
                Some(CloseReason::HostAbsent)
            }
            _ => None,
        }
    }

    pub fn confirm_inactive(self) -> Option<Self> {
        (self == Self::Closing).then_some(Self::Closed)
    }
}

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
    fn only_a_confirmed_host_starts_the_lesson_clock() {
        let preparing = LessonState::Preparing { created_at: at(0) };
        assert_eq!(
            preparing.confirm_host(at(59)),
            Some(LessonState::Live { deadline: at(1859) })
        );
        assert_eq!(preparing.confirm_host(at(60)), None);
        assert_eq!(
            preparing.close_due(at(60)),
            Some(CloseReason::PreparationExpired)
        );
    }

    #[test]
    fn host_return_preserves_the_original_lesson_deadline() {
        let live = LessonState::Live { deadline: at(1800) };
        let suspended = live.lose_host(at(800)).unwrap();
        assert_eq!(suspended.confirm_host(at(859)), Some(live));
        assert_eq!(suspended.confirm_host(at(860)), None);
        assert_eq!(suspended.close_due(at(860)), Some(CloseReason::HostAbsent));
    }

    #[test]
    fn original_deadline_can_end_the_reconnect_window_early() {
        let live = LessonState::Live { deadline: at(1800) };
        let suspended = live.lose_host(at(1790)).unwrap();
        assert_eq!(suspended.confirm_host(at(1800)), None);
        assert_eq!(suspended.close_due(at(1800)), Some(CloseReason::Deadline));
    }

    #[test]
    fn closing_is_terminal_for_admission() {
        let closing = LessonState::Closing;
        assert_eq!(closing.confirm_host(at(0)), None);
        assert_eq!(closing.lose_host(at(0)), None);
        assert_eq!(closing.confirm_inactive(), Some(LessonState::Closed));
        assert_eq!(LessonState::Closed.confirm_host(at(0)), None);
        assert_eq!(LessonState::Closed.confirm_inactive(), None);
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
