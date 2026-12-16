//! Rules of invitations, one-time sign-in codes and sessions (feature 001 T040; data-model.md
//! Invitation, One-time sign-in code, Session; research R4).
//!
//! Pure and deterministic: callers pass the clock. These are the numbers and decisions of
//! `app.begin_request`, `app.request_sign_in_code`, `app.verify_sign_in_code` and
//! `app.accept_invitation` (migrations 0007 and 0008), stated once in Rust so the application
//! builds cookies, expiry dates and messages from the same values. The access suites
//! (`tests/access/tests/invitations.rs`, `sign_in_codes.rs`) check that the database and this module
//! agree.

use chrono::{DateTime, Duration, Utc};

use crate::roles::Permission;

// ---------------------------------------------------------------------------------------------
// Invitations

/// An invitation link works for 7 days (FR-007).
pub const INVITATION_VALIDITY_DAYS: i64 = 7;

/// `expires_at` of an invitation made at `created_at`.
pub fn invitation_expires_at(created_at: DateTime<Utc>) -> DateTime<Utc> {
    created_at + Duration::days(INVITATION_VALIDITY_DAYS)
}

/// The stored state of an invitation (`invitation_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvitationStatus {
    Pending,
    Accepted,
    Expired,
    Revoked,
}

impl InvitationStatus {
    pub fn parse(s: &str) -> Option<InvitationStatus> {
        match s {
            "pending" => Some(InvitationStatus::Pending),
            "accepted" => Some(InvitationStatus::Accepted),
            "expired" => Some(InvitationStatus::Expired),
            "revoked" => Some(InvitationStatus::Revoked),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            InvitationStatus::Pending => "pending",
            InvitationStatus::Accepted => "accepted",
            InvitationStatus::Expired => "expired",
            InvitationStatus::Revoked => "revoked",
        }
    }
}

/// What the person who opens the link meets, and what the office sees: the stored status, except
/// that a pending invitation past `expires_at` is expired whether or not anyone has marked it so
/// (the database marks it lazily, when the link is opened).
pub fn effective_invitation_status(
    stored: InvitationStatus,
    expires_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> InvitationStatus {
    if stored == InvitationStatus::Pending && expires_at <= now {
        InvitationStatus::Expired
    } else {
        stored
    }
}

/// Whether the link can still be accepted: pending, and not past `expires_at` (single use).
pub fn invitation_acceptable(
    status: InvitationStatus,
    expires_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> bool {
    effective_invitation_status(status, expires_at, now) == InvitationStatus::Pending
}

// ---------------------------------------------------------------------------------------------
// One-time sign-in codes

/// A code has six digits.
pub const CODE_LENGTH: usize = 6;
/// A code is valid for 10 minutes.
pub const CODE_VALIDITY_MINUTES: i64 = 10;
/// The fifth wrong attempt locks the code.
pub const CODE_MAX_ATTEMPTS: u8 = 5;
/// At most this many codes per email address within [`CODE_RATE_WINDOW_MINUTES`].
pub const CODE_RATE_LIMIT: u32 = 3;
pub const CODE_RATE_WINDOW_MINUTES: i64 = 15;
/// How long the app asks a person to wait before requesting another code.
pub const CODE_RESEND_AFTER_SECONDS: u32 = 60;

/// `expires_at` of a code issued at `created_at`.
pub fn code_expires_at(created_at: DateTime<Utc>) -> DateTime<Utc> {
    created_at + Duration::minutes(CODE_VALIDITY_MINUTES)
}

/// Whether another code may be issued for an address that was sent `issued_in_window` codes in the
/// last [`CODE_RATE_WINDOW_MINUTES`] minutes.
pub fn code_may_be_issued(issued_in_window: u32) -> bool {
    issued_in_window < CODE_RATE_LIMIT
}

/// A stored code, as far as its state goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeState {
    pub expires_at: DateTime<Utc>,
    pub attempts: u8,
    pub consumed: bool,
}

/// Why a code can or cannot be used now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeAvailability {
    Usable,
    /// Past `expires_at`.
    Expired,
    /// [`CODE_MAX_ATTEMPTS`] wrong attempts.
    Locked,
    /// Already used (single use).
    Used,
}

pub fn code_availability(code: &CodeState, now: DateTime<Utc>) -> CodeAvailability {
    if code.consumed {
        CodeAvailability::Used
    } else if code.attempts >= CODE_MAX_ATTEMPTS {
        CodeAvailability::Locked
    } else if code.expires_at <= now {
        CodeAvailability::Expired
    } else {
        CodeAvailability::Usable
    }
}

/// Tries left before the code locks, after `attempts` wrong ones.
pub fn attempts_left(attempts: u8) -> u8 {
    CODE_MAX_ATTEMPTS.saturating_sub(attempts)
}

// ---------------------------------------------------------------------------------------------
// Sessions

/// A session lasts 30 days, extended by use.
pub const SESSION_LIFETIME_DAYS: i64 = 30;
/// The default idle timeout equals the lifetime.
pub const SESSION_IDLE_TIMEOUT_DAYS: i64 = 30;
/// Once a membership holding `tuition` or `salary_visibility` is used, the session ends after this
/// many idle hours (FR-009), and keeps that shorter timeout for the rest of its life.
pub const SENSITIVE_IDLE_TIMEOUT_HOURS: i64 = 12;
/// `last_seen_at` (and so the extension of the lifetime) is refreshed at most this often.
pub const LAST_SEEN_REFRESH_MINUTES: i64 = 5;

/// `Max-Age` of the web session cookie, in seconds.
pub const SESSION_COOKIE_MAX_AGE_SECONDS: u64 = (SESSION_LIFETIME_DAYS as u64) * 24 * 60 * 60;

/// Whether a membership with these grants is "sensitive": it can see tuition or salaries.
pub fn is_sensitive(grants: &[Permission]) -> bool {
    grants
        .iter()
        .any(|g| matches!(g, Permission::Tuition | Permission::SalaryVisibility))
}

/// `expires_at` of a session last used (or started) at `at`.
pub fn session_expires_at(at: DateTime<Utc>) -> DateTime<Utc> {
    at + Duration::days(SESSION_LIFETIME_DAYS)
}

/// The idle timeout after a request that used a membership: the shorter one once the membership is
/// sensitive, never raised again.
pub fn idle_timeout_after_use(current: Duration, used_membership_is_sensitive: bool) -> Duration {
    if used_membership_is_sensitive {
        current.min(Duration::hours(SENSITIVE_IDLE_TIMEOUT_HOURS))
    } else {
        current
    }
}

/// A stored session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionState {
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub idle_timeout: Duration,
    pub revoked: bool,
}

/// What a request finds when it presents a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionCheck {
    /// The session is valid. `refresh` says whether `last_seen_at` is touched (and the lifetime
    /// extended) by this request; `idle_timeout` is the timeout stored after it.
    Valid {
        refresh: bool,
        idle_timeout: Duration,
    },
    Revoked,
    /// Past `expires_at`.
    Expired,
    /// Unused for longer than its idle timeout.
    Idle,
}

/// The decision of `app.begin_request` for a session and the membership it asks for
/// (`used_membership_is_sensitive`).
pub fn check_session(
    session: &SessionState,
    used_membership_is_sensitive: bool,
    now: DateTime<Utc>,
) -> SessionCheck {
    if session.revoked {
        return SessionCheck::Revoked;
    }
    if session.expires_at <= now {
        return SessionCheck::Expired;
    }
    let idle_timeout = idle_timeout_after_use(session.idle_timeout, used_membership_is_sensitive);
    if session.last_seen_at + idle_timeout < now {
        return SessionCheck::Idle;
    }
    SessionCheck::Valid {
        refresh: session.last_seen_at < now - Duration::minutes(LAST_SEEN_REFRESH_MINUTES),
        idle_timeout,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(h: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 30, 8, 0, 0).unwrap() + Duration::hours(h)
    }

    #[test]
    fn an_invitation_expires_after_seven_days() {
        let created = t(0);
        let expires = invitation_expires_at(created);
        assert_eq!(expires - created, Duration::days(7));
        assert!(invitation_acceptable(
            InvitationStatus::Pending,
            expires,
            expires - Duration::seconds(1)
        ));
        assert!(!invitation_acceptable(
            InvitationStatus::Pending,
            expires,
            expires
        ));
        assert_eq!(
            effective_invitation_status(
                InvitationStatus::Pending,
                expires,
                expires + Duration::days(1)
            ),
            InvitationStatus::Expired
        );
    }

    #[test]
    fn an_invitation_is_single_use_and_revocable() {
        let expires = invitation_expires_at(t(0));
        for status in [
            InvitationStatus::Accepted,
            InvitationStatus::Revoked,
            InvitationStatus::Expired,
        ] {
            assert!(!invitation_acceptable(status, expires, t(1)), "{status:?}");
            assert_eq!(effective_invitation_status(status, expires, t(1)), status);
        }
        for status in [
            InvitationStatus::Pending,
            InvitationStatus::Accepted,
            InvitationStatus::Expired,
            InvitationStatus::Revoked,
        ] {
            assert_eq!(InvitationStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(InvitationStatus::parse("queued"), None);
    }

    #[test]
    fn a_code_lasts_ten_minutes_and_five_attempts() {
        let issued = t(0);
        let code = CodeState {
            expires_at: code_expires_at(issued),
            attempts: 0,
            consumed: false,
        };
        assert_eq!(code.expires_at - issued, Duration::minutes(10));
        assert_eq!(
            code_availability(&code, issued + Duration::minutes(9)),
            CodeAvailability::Usable
        );
        assert_eq!(
            code_availability(&code, issued + Duration::minutes(10)),
            CodeAvailability::Expired
        );
        let four = CodeState {
            attempts: 4,
            ..code
        };
        let five = CodeState {
            attempts: 5,
            ..code
        };
        assert_eq!(code_availability(&four, issued), CodeAvailability::Usable);
        assert_eq!(code_availability(&five, issued), CodeAvailability::Locked);
        let used = CodeState {
            consumed: true,
            ..code
        };
        assert_eq!(code_availability(&used, issued), CodeAvailability::Used);
        assert_eq!(attempts_left(0), 5);
        assert_eq!(attempts_left(4), 1);
        assert_eq!(attempts_left(5), 0);
        assert_eq!(attempts_left(9), 0);
    }

    #[test]
    fn three_codes_per_fifteen_minutes() {
        assert!(code_may_be_issued(0) && code_may_be_issued(2));
        assert!(!code_may_be_issued(3) && !code_may_be_issued(4));
        assert_eq!((CODE_RATE_LIMIT, CODE_RATE_WINDOW_MINUTES), (3, 15));
        assert_eq!(CODE_LENGTH, 6);
    }

    fn session(last_seen_h: i64, idle: Duration) -> SessionState {
        SessionState {
            last_seen_at: t(last_seen_h),
            expires_at: session_expires_at(t(last_seen_h)),
            idle_timeout: idle,
            revoked: false,
        }
    }

    #[test]
    fn a_session_unused_for_thirty_days_is_refused() {
        let s = session(0, Duration::days(SESSION_IDLE_TIMEOUT_DAYS));
        let day = |d: i64| t(24 * d);
        assert!(matches!(
            check_session(&s, false, day(29)),
            SessionCheck::Valid { refresh: true, .. }
        ));
        assert_eq!(check_session(&s, false, day(31)), SessionCheck::Expired);
        // Idle past the timeout while the absolute lifetime was extended by a later use.
        let extended = SessionState {
            expires_at: day(60),
            ..s
        };
        assert_eq!(check_session(&extended, false, day(31)), SessionCheck::Idle);
        assert_eq!(
            check_session(&SessionState { revoked: true, ..s }, false, day(1)),
            SessionCheck::Revoked
        );
    }

    #[test]
    fn a_sensitive_membership_times_out_after_twelve_hours_and_stays_short() {
        let s = session(0, Duration::days(30));
        assert!(matches!(
            check_session(&s, true, t(11)),
            SessionCheck::Valid { .. }
        ));
        assert_eq!(check_session(&s, true, t(13)), SessionCheck::Idle);
        // An ordinary membership of the same session is still fine at 13 hours.
        assert!(matches!(
            check_session(&s, false, t(13)),
            SessionCheck::Valid { .. }
        ));
        // Once lowered, the timeout is stored and never raised by an ordinary membership.
        match check_session(&s, true, t(1)) {
            SessionCheck::Valid { idle_timeout, .. } => {
                assert_eq!(idle_timeout, Duration::hours(12));
                let lowered = SessionState { idle_timeout, ..s };
                assert_eq!(check_session(&lowered, false, t(13)), SessionCheck::Idle);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn last_seen_is_refreshed_at_most_every_five_minutes() {
        let s = session(0, Duration::days(30));
        let at = |minutes: i64| t(0) + Duration::minutes(minutes);
        for (minutes, refresh) in [(1, false), (5, false), (6, true), (60, true)] {
            match check_session(&s, false, at(minutes)) {
                SessionCheck::Valid { refresh: r, .. } => {
                    assert_eq!(r, refresh, "{minutes} minutes")
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn tuition_and_salary_make_a_membership_sensitive() {
        assert!(is_sensitive(&[Permission::Tuition]));
        assert!(is_sensitive(&[
            Permission::ManageRoles,
            Permission::SalaryVisibility
        ]));
        assert!(!is_sensitive(&[
            Permission::ManageRoles,
            Permission::ContactVisibility
        ]));
        assert!(!is_sensitive(&[]));
    }

    #[test]
    fn the_cookie_lives_as_long_as_the_session() {
        assert_eq!(SESSION_COOKIE_MAX_AGE_SECONDS, 2_592_000);
    }
}
