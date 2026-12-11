//! Self check-in codes and their checks (feature 020; research R1, R2, R4, R6).
//!
//! A code is the text of a QR: `MB1.T.<session>.<teacher>.<step>.<mac>` on the teacher's phone, changing
//! every [`STEP_SECONDS`], or `MB1.P.<session>.<mac>` on a printed page. Uuids and the MAC are base64url
//! without padding; the step is decimal. The MAC is the first [`MAC_BYTES`] bytes of
//! `HMAC-SHA256(key, mac_input(..))`: it is computed outside this crate (the server's `code::hmac_sha256`,
//! the phones' own HMAC), so this module only fixes the bytes that go in and the text that comes out.
//! The Android and iPhone generators are held to the same vectors (`crates/domain/tests/check_in.rs`).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use uuid::Uuid;

use super::expected::local_instant;

/// A phone code changes every 10 seconds.
pub const STEP_SECONDS: i64 = 10;
/// How far a phone code's step may be from the scan's time, and a scan's time ahead of the server's.
pub const FRESHNESS_SECONDS: i64 = 60;
/// The MAC is truncated to 10 bytes (80 bits): a code is checked once, online, by the server.
pub const MAC_BYTES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeKind {
    Phone,
    Print,
}

impl CodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Print => "print",
        }
    }
}

/// A code as read from a QR. `teacher` and `step` are set for a phone code only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code {
    pub kind: CodeKind,
    pub session: Uuid,
    pub teacher: Option<Uuid>,
    pub step: Option<i64>,
    pub mac: [u8; MAC_BYTES],
}

/// The step of an instant: `floor(unix_seconds / 10)`.
pub fn step_of(at: DateTime<Utc>) -> i64 {
    at.timestamp().div_euclid(STEP_SECONDS)
}

/// The instant a step starts.
pub fn step_start(step: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(step.checked_mul(STEP_SECONDS)?, 0)
}

/// What the phone key is derived from: `"phone" ‖ school ‖ session ‖ teacher membership` (16-byte uuids).
pub fn phone_key_input(school: Uuid, session: Uuid, teacher: Uuid) -> Vec<u8> {
    [b"phone".as_slice(), school.as_bytes(), session.as_bytes(), teacher.as_bytes()].concat()
}

/// What the printed key is derived from: `"print" ‖ school ‖ session`.
pub fn print_key_input(school: Uuid, session: Uuid) -> Vec<u8> {
    [b"print".as_slice(), school.as_bytes(), session.as_bytes()].concat()
}

/// What a code's MAC covers: `kind ‖ session ‖ step` (the step as 8 bytes big-endian; none when printed).
pub fn mac_input(kind: CodeKind, session: Uuid, step: Option<i64>) -> Vec<u8> {
    let mut out = [kind.as_str().as_bytes(), session.as_bytes()].concat();
    if let Some(step) = step {
        out.extend_from_slice(&step.to_be_bytes());
    }
    out
}

/// The text of a code.
pub fn format_code(code: &Code) -> String {
    let b64 = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    match (code.kind, code.teacher, code.step) {
        (CodeKind::Phone, Some(teacher), Some(step)) => {
            format!("MB1.T.{}.{}.{step}.{}", b64(code.session.as_bytes()), b64(teacher.as_bytes()), b64(&code.mac))
        }
        _ => format!("MB1.P.{}.{}", b64(code.session.as_bytes()), b64(&code.mac)),
    }
}

/// Reads a code's text, or `None` for anything that is not exactly one of the two shapes (`invalid`).
pub fn parse_code(text: &str) -> Option<Code> {
    let uuid = |part: &str| URL_SAFE_NO_PAD.decode(part).ok().and_then(|b| Uuid::from_slice(&b).ok());
    let mac = |part: &str| URL_SAFE_NO_PAD.decode(part).ok().and_then(|b| <[u8; MAC_BYTES]>::try_from(b.as_slice()).ok());
    let parts: Vec<&str> = text.trim().split('.').collect();
    match parts.as_slice() {
        ["MB1", "T", session, teacher, step, m] => {
            let step = (!step.starts_with(['+', '-']) && step.len() <= 12).then(|| step.parse::<i64>().ok()).flatten()?;
            Some(Code { kind: CodeKind::Phone, session: uuid(session)?, teacher: Some(uuid(teacher)?), step: Some(step), mac: mac(m)? })
        }
        ["MB1", "P", session, m] => Some(Code { kind: CodeKind::Print, session: uuid(session)?, teacher: None, step: None, mac: mac(m)? }),
        _ => None,
    }
}

/// When a session takes scans: from `lead_minutes` before its start to the earlier of its end and the
/// register's submission. `None` for a cancelled session (FR-007; research R4).
pub fn window(
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    lead_minutes: u8,
    submitted_at: Option<DateTime<Utc>>,
    cancelled: bool,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    if cancelled {
        return None;
    }
    let closes = submitted_at.map_or(ends_at, |s| s.min(ends_at));
    Some((starts_at - Duration::minutes(i64::from(lead_minutes)), closes))
}

/// The end of the offline grace: the end of the session's school day, in the school's time (FR-010).
pub fn grace_ends_at(session_date: NaiveDate, timezone: Tz) -> Option<DateTime<Utc>> {
    Some(local_instant(session_date.checked_add_days(Days::new(1))?, NaiveTime::MIN, timezone))
}

/// The outcome of a scan (data-model.md `check_in_attempts.outcome`), in the order the server checks
/// them: the first that applies is the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The school turned self check-in off.
    Disabled,
    /// Not a code, a wrong MAC, or a session this school does not have.
    Invalid,
    /// The session is cancelled or its register submitted.
    Closed,
    /// Outside the window, a stale or forwarded phone code, or received after the grace.
    Expired,
    /// The phone's membership was not the teacher of record at the code's time.
    NotInCharge,
    /// The student is not on the session's roster.
    NotOnRoster,
    /// The student is already marked by a scan.
    AlreadyRecorded,
    /// The teacher has already marked the student (or cleared the mark): the scan writes nothing.
    AlreadyTaken,
    Accepted,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Invalid => "invalid",
            Self::Closed => "closed",
            Self::Expired => "expired",
            Self::NotInCharge => "not_in_charge",
            Self::NotOnRoster => "not_on_roster",
            Self::AlreadyRecorded => "already_recorded",
            Self::AlreadyTaken => "already_taken",
            Self::Accepted => "accepted",
        }
    }
}

/// The time checks of research R2, once the code is authentic: `Closed` without a window or after
/// submission, `Invalid` for a scan stamped in the future, `Expired` for a late arrival, a moment outside
/// the window or a stale phone code. `Ok` means the scan may go on to the teacher and roster checks.
pub fn check_time(
    code: &Code,
    window: Option<(DateTime<Utc>, DateTime<Utc>)>,
    submitted: bool,
    scanned_at: DateTime<Utc>,
    received_at: DateTime<Utc>,
    grace_ends_at: DateTime<Utc>,
) -> Result<(), Outcome> {
    let fresh = Duration::seconds(FRESHNESS_SECONDS);
    let Some((opens, closes)) = window else { return Err(Outcome::Closed) };
    if submitted {
        return Err(Outcome::Closed);
    }
    if scanned_at > received_at + fresh {
        return Err(Outcome::Invalid);
    }
    if received_at > grace_ends_at {
        return Err(Outcome::Expired);
    }
    let moment = match code.step {
        Some(step) => {
            let at = step_start(step).ok_or(Outcome::Invalid)?;
            if (at - scanned_at).abs() > fresh {
                return Err(Outcome::Expired);
            }
            at
        }
        None => scanned_at,
    };
    if moment < opens || moment > closes {
        return Err(Outcome::Expired);
    }
    Ok(())
}
