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

/// Whether a register takes card scans at `now`: from `lead_minutes` before the session starts to its end,
/// or in a daily register to the later of the end and the cutoff (020 FR-005). The one definition for
/// scoped and entrance scans (027 research R6).
pub fn scan_open(
    day_scope: bool,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    due_at: DateTime<Utc>,
    lead_minutes: u8,
    now: DateTime<Utc>,
) -> bool {
    let end = scan_closes_at(day_scope, ends_at, due_at) + LATE_SCAN_GRACE;
    window(starts_at, end, lead_minutes, None, false).is_some_and(|(opens, closes)| opens <= now && now < closes)
}

/// How long after the scan window closes any scan is still accepted (020 FR-007, amended 2026-12-18).
pub const LATE_SCAN_GRACE: Duration = Duration::hours(24);

/// How long after the scan window closes a late scoped scan still sends the arrival alert (028 research R2).
pub const ARRIVAL_ALERT_LEEWAY: Duration = Duration::minutes(30);

/// When a register's scan window closes: the session end, or in a daily register the later of the end and
/// the cutoff (the same close as [`scan_open`]).
pub fn scan_closes_at(day_scope: bool, ends_at: DateTime<Utc>, due_at: DateTime<Utc>) -> DateTime<Utc> {
    if day_scope { due_at.max(ends_at) } else { ends_at }
}

/// The last instant a scoped scan still sends the arrival alert (028 FR-027).
pub fn arrival_alert_until(day_scope: bool, ends_at: DateTime<Utc>, due_at: DateTime<Utc>) -> DateTime<Utc> {
    scan_closes_at(day_scope, ends_at, due_at) + ARRIVAL_ALERT_LEEWAY
}

/// A scan inside one selected register (028 FR-012, FR-013; data-model.md "Scoped scan decision").
#[derive(Clone, Copy, Debug)]
pub struct ScopedScanInput {
    pub switch_on: bool,
    pub cancelled: bool,
    pub submitted: bool,
    pub day_scope: bool,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub due_at: DateTime<Utc>,
    pub lead_minutes: u8,
    /// Whether the actor may still mark this register by hand (office: not submitted; teacher of record or
    /// cover: also inside the correction window).
    pub may_mark_by_hand: bool,
    pub now: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopedScan {
    /// Answered `closed`.
    Refused,
    /// The mark is written; `alert` says whether the arrival alert goes out.
    Accepted { alert: bool },
}

/// The scoped scan decision, checked in order: refused when off, cancelled, submitted or not yet open;
/// accepted with alert inside the window; after it, accepted for [`LATE_SCAN_GRACE`] and then while the actor may mark by hand, with the
/// alert up to [`ARRIVAL_ALERT_LEEWAY`] after the close.
pub fn scoped_scan(i: &ScopedScanInput) -> ScopedScan {
    let opens = i.starts_at - Duration::minutes(i64::from(i.lead_minutes));
    let closes = scan_closes_at(i.day_scope, i.ends_at, i.due_at);
    if !i.switch_on || i.cancelled || i.submitted || i.now < opens {
        ScopedScan::Refused
    } else if i.now < closes {
        ScopedScan::Accepted { alert: true }
    } else if !i.may_mark_by_hand && i.now >= closes + LATE_SCAN_GRACE {
        ScopedScan::Refused
    } else {
        ScopedScan::Accepted { alert: i.now <= closes + ARRIVAL_ALERT_LEEWAY }
    }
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
    // Entrance outcomes (027 research R7).
    /// A valid card, but no register this operator may scan it into now.
    NoSession,
    /// Several eligible registers: the operator confirms one. Nothing is written.
    Choose,
    /// The confirmed register is no longer eligible. Nothing is written.
    StaleChoice,
    /// The staff member has no entrance authority now (no teaching, no active `card_scanning` grant).
    NotAuthorised,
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
            Self::NoSession => "no_session",
            Self::Choose => "choose",
            Self::StaleChoice => "stale_choice",
            Self::NotAuthorised => "not_authorised",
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

// ---------------------------------------------------------------------------------------------
// Entrance resolution (027 FR-015, FR-019, FR-020; research R7, R8)

/// Who is scanning, as far as authority goes. A student or guardian never gets here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Operator {
    /// Director or administrator: every register of the school.
    pub office: bool,
    /// A teacher-role membership: the registers they currently teach (teacher of record or cover).
    pub teacher: bool,
    /// An active `card_scanning` grant: every register, and nothing else of the roster.
    pub grant: bool,
}

impl Operator {
    /// Whether the operator may scan at the entrance at all. A teacher always may: what they reach is
    /// limited to their own registers, so a teacher outside the pupil's groups gets `no_session`.
    pub fn authorised(self) -> bool {
        self.office || self.teacher || self.grant
    }

    fn reaches(self, taught: bool) -> bool {
        self.office || self.grant || (self.teacher && taught)
    }

    /// Whether the pupil's name may be shown on a choice among `chosen` registers (FR-016): office
    /// operators always, a teacher only when every choice is a register they teach.
    pub fn sees_name(self, candidates: &[Candidate], chosen: &[usize]) -> bool {
        self.office || (self.teacher && chosen.iter().all(|&i| candidates[i].taught))
    }
}

/// A scheduled register of the pupil today, as the resolver query found it (one per register identity;
/// in a daily register the anchor session).
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub session_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub due_at: DateTime<Utc>,
    pub day_scope: bool,
    pub cancelled: bool,
    pub submitted: bool,
    /// The operator is the session's teacher of record or effective cover.
    pub taught: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// Exactly one register to scan into (the choice, or the only one).
    Target(usize),
    /// Two or more eligible registers and no choice yet.
    Choose(Vec<usize>),
    /// A choice was sent but it is not eligible any more, and other registers are.
    StaleChoice(Vec<usize>),
    /// No eligible register, but the operator may know of a cancelled or submitted one today.
    Closed,
    NoSession,
}

/// Applies the decision table of 027 FR-020 to the candidates. Registers the operator cannot reach are
/// ignored entirely (never named, never counted). Eligible means not cancelled, not submitted and inside
/// the scan window; already-marked registers stay eligible so a repeat cannot mark a second class.
pub fn resolve(
    operator: Operator,
    candidates: &[Candidate],
    chosen: Option<Uuid>,
    lead_minutes: u8,
    now: DateTime<Utc>,
) -> Resolution {
    let reachable = |c: &Candidate| operator.reaches(c.taught);
    let eligible: Vec<usize> = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            reachable(c)
                && !c.cancelled
                && !c.submitted
                && scan_open(c.day_scope, c.starts_at, c.ends_at, c.due_at, lead_minutes, now)
        })
        .map(|(i, _)| i)
        .collect();
    if let Some(id) = chosen {
        if let Some(&i) = eligible.iter().find(|&&i| candidates[i].session_id == id) {
            return Resolution::Target(i);
        }
        if !eligible.is_empty() {
            return Resolution::StaleChoice(eligible);
        }
    } else {
        match eligible.as_slice() {
            [only] => return Resolution::Target(*only),
            [_, _, ..] => return Resolution::Choose(eligible),
            [] => {}
        }
    }
    if candidates.iter().any(|c| reachable(c) && (c.cancelled || c.submitted)) {
        Resolution::Closed
    } else {
        Resolution::NoSession
    }
}

#[cfg(test)]
mod entrance_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 15, h, m, 0).unwrap()
    }

    fn cand(n: u128, from: (u32, u32), to: (u32, u32)) -> Candidate {
        Candidate {
            session_id: Uuid::from_u128(n),
            starts_at: at(from.0, from.1),
            ends_at: at(to.0, to.1),
            due_at: at(to.0, to.1) + Duration::minutes(30),
            day_scope: false,
            cancelled: false,
            submitted: false,
            taught: false,
        }
    }

    const OFFICE: Operator = Operator { office: true, teacher: false, grant: false };
    const GRANT: Operator = Operator { office: false, teacher: false, grant: true };
    const TEACHER: Operator = Operator { office: false, teacher: true, grant: false };
    const NOBODY: Operator = Operator { office: false, teacher: false, grant: false };

    #[test]
    fn one_eligible_register_resolves_by_itself() {
        let c = [cand(1, (14, 0), (16, 0))];
        assert_eq!(resolve(OFFICE, &c, None, 10, at(14, 5)), Resolution::Target(0));
    }

    #[test]
    fn several_eligible_registers_wait_for_a_choice_and_a_choice_picks_only_its_own() {
        let c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 30), (16, 0))];
        assert_eq!(resolve(OFFICE, &c, None, 10, at(14, 40)), Resolution::Choose(vec![0, 1]));
        assert_eq!(resolve(OFFICE, &c, Some(Uuid::from_u128(2)), 10, at(14, 40)), Resolution::Target(1));
    }

    #[test]
    fn the_lead_minutes_open_the_window_early_and_the_end_closes_it() {
        let c = [cand(1, (14, 0), (16, 0))];
        assert_eq!(resolve(OFFICE, &c, None, 10, at(13, 50)), Resolution::Target(0));
        assert_eq!(resolve(OFFICE, &c, None, 10, at(13, 49)), Resolution::NoSession);
        // 020 FR-007 (amended 2026-12-18): still taken for 24 hours after the end, then closed.
        assert_eq!(resolve(OFFICE, &c, None, 10, at(16, 0)), Resolution::Target(0));
        assert_eq!(resolve(OFFICE, &c, None, 10, at(16, 0) + LATE_SCAN_GRACE), Resolution::NoSession);
    }

    #[test]
    fn a_daily_register_stays_open_to_the_cutoff() {
        let mut c = [cand(1, (14, 0), (16, 0))];
        c[0].day_scope = true;
        c[0].due_at = at(18, 0);
        assert_eq!(resolve(OFFICE, &c, None, 10, at(17, 59)), Resolution::Target(0));
        assert_eq!(resolve(OFFICE, &c, None, 10, at(18, 0)), Resolution::Target(0));
        assert_eq!(resolve(OFFICE, &c, None, 10, at(18, 0) + LATE_SCAN_GRACE), Resolution::NoSession);
    }

    #[test]
    fn a_stale_choice_is_never_redirected() {
        let mut c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 0), (16, 0))];
        c[1].submitted = true;
        // The chosen register closed while the other is still open: refresh, do not mark the other.
        assert_eq!(resolve(OFFICE, &c, Some(Uuid::from_u128(2)), 10, at(14, 5)), Resolution::StaleChoice(vec![0]));
        // Nothing else is open: the closure is explained.
        c[0].cancelled = true;
        assert_eq!(resolve(OFFICE, &c, Some(Uuid::from_u128(2)), 10, at(14, 5)), Resolution::Closed);
        // A session the pupil never had is no choice at all.
        assert_eq!(resolve(OFFICE, &c, Some(Uuid::from_u128(9)), 10, at(14, 5)), Resolution::Closed);
    }

    #[test]
    fn cancelled_and_submitted_registers_answer_closed_and_the_rest_no_session() {
        let mut c = [cand(1, (14, 0), (16, 0))];
        c[0].cancelled = true;
        assert_eq!(resolve(OFFICE, &c, None, 10, at(14, 5)), Resolution::Closed);
        c[0].cancelled = false;
        c[0].submitted = true;
        assert_eq!(resolve(OFFICE, &c, None, 10, at(14, 5)), Resolution::Closed);
        assert_eq!(resolve(OFFICE, &[], None, 10, at(14, 5)), Resolution::NoSession);
        // Not yet open is not a closed register.
        let later = [cand(1, (18, 0), (19, 30))];
        assert_eq!(resolve(OFFICE, &later, None, 10, at(14, 5)), Resolution::NoSession);
    }

    #[test]
    fn a_submitted_register_does_not_hide_an_open_one() {
        let mut c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 0), (16, 0))];
        c[0].submitted = true;
        assert_eq!(resolve(OFFICE, &c, None, 10, at(14, 5)), Resolution::Target(1));
    }

    #[test]
    fn a_teacher_reaches_only_the_registers_they_teach_and_learns_nothing_of_the_others() {
        let mut c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 0), (16, 0))];
        c[1].taught = true;
        assert_eq!(resolve(TEACHER, &c, None, 10, at(14, 5)), Resolution::Target(1));
        // A cancelled register of someone else's is not even `closed`.
        c[1].taught = false;
        c[0].cancelled = true;
        assert_eq!(resolve(TEACHER, &c, None, 10, at(14, 5)), Resolution::NoSession);
        // Choosing one they do not teach is not a stale choice but nothing.
        assert_eq!(resolve(TEACHER, &c, Some(Uuid::from_u128(2)), 10, at(14, 5)), Resolution::NoSession);
    }

    #[test]
    fn a_grant_reaches_every_register() {
        let c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 0), (16, 0))];
        assert_eq!(resolve(GRANT, &c, None, 10, at(14, 5)), Resolution::Choose(vec![0, 1]));
    }

    #[test]
    fn only_office_or_an_all_taught_teacher_choice_shows_the_name() {
        let mut c = [cand(1, (14, 0), (16, 0)), cand(2, (14, 0), (16, 0))];
        assert!(OFFICE.sees_name(&c, &[0, 1]));
        assert!(!GRANT.sees_name(&c, &[0, 1]));
        assert!(!TEACHER.sees_name(&c, &[0, 1]));
        c[0].taught = true;
        c[1].taught = true;
        assert!(TEACHER.sees_name(&c, &[0, 1]));
        assert!(!Operator { teacher: false, ..TEACHER }.sees_name(&c, &[0, 1]));
    }

    #[test]
    fn an_operator_with_nothing_is_not_authorised() {
        assert!(!NOBODY.authorised());
        for op in [OFFICE, GRANT, TEACHER] {
            assert!(op.authorised());
        }
    }

    #[test]
    fn outcomes_have_distinct_texts() {
        let all = [
            Outcome::Disabled, Outcome::Invalid, Outcome::Closed, Outcome::Expired, Outcome::NotInCharge,
            Outcome::NotOnRoster, Outcome::AlreadyRecorded, Outcome::AlreadyTaken, Outcome::Accepted,
            Outcome::NoSession, Outcome::Choose, Outcome::StaleChoice, Outcome::NotAuthorised,
        ];
        let mut texts: Vec<_> = all.iter().map(|o| o.as_str()).collect();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), all.len());
    }
}

#[cfg(test)]
mod scoped_scan_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 15, h, m, s).unwrap()
    }

    /// A session from 14:00 to 16:00, 10 lead minutes, due 16:30, which the actor may mark by hand.
    fn input(now: DateTime<Utc>) -> ScopedScanInput {
        ScopedScanInput {
            switch_on: true,
            cancelled: false,
            submitted: false,
            day_scope: false,
            starts_at: at(14, 0, 0),
            ends_at: at(16, 0, 0),
            due_at: at(16, 30, 0),
            lead_minutes: 10,
            may_mark_by_hand: true,
            now,
        }
    }

    const ALERT: ScopedScan = ScopedScan::Accepted { alert: true };
    const QUIET: ScopedScan = ScopedScan::Accepted { alert: false };

    #[test]
    fn the_decision_table() {
        let off = ScopedScanInput { switch_on: false, ..input(at(14, 5, 0)) };
        let cancelled = ScopedScanInput { cancelled: true, ..input(at(14, 5, 0)) };
        let submitted = ScopedScanInput { submitted: true, ..input(at(16, 5, 0)) };
        // 020 FR-007 (amended 2026-12-18): 24 hours of grace after the end, then the hand-marking rule.
        let not_markable = ScopedScanInput { may_mark_by_hand: false, ..input(at(16, 0, 0) + LATE_SCAN_GRACE) };
        let not_markable_in_grace = ScopedScanInput { may_mark_by_hand: false, ..input(at(16, 0, 0)) };
        let not_markable_inside = ScopedScanInput { may_mark_by_hand: false, ..input(at(15, 59, 59)) };
        let daily = |now| ScopedScanInput { day_scope: true, due_at: at(18, 0, 0), ..input(now) };
        let rows = [
            ("before opening", input(at(13, 49, 59)), ScopedScan::Refused),
            ("opening", input(at(13, 50, 0)), ALERT),
            ("inside window", input(at(15, 0, 0)), ALERT),
            ("inside window, not hand-markable", not_markable_inside, ALERT),
            ("at the end", input(at(16, 0, 0)), ALERT),
            ("30 minutes exactly", input(at(16, 30, 0)), ALERT),
            ("30 minutes and 1 second", input(at(16, 30, 1)), QUIET),
            ("a week later", input(at(16, 0, 0) + Duration::days(7)), QUIET),
            ("not hand-markable, inside the 24 hours", not_markable_in_grace, ALERT),
            ("not hand-markable after the 24 hours", not_markable, ScopedScan::Refused),
            ("daily, before the cutoff", daily(at(17, 59, 59)), ALERT),
            ("daily, 30 minutes after the cutoff", daily(at(18, 30, 0)), ALERT),
            ("daily, later", daily(at(18, 30, 1)), QUIET),
            ("switch off", off, ScopedScan::Refused),
            ("cancelled", cancelled, ScopedScan::Refused),
            ("submitted", submitted, ScopedScan::Refused),
        ];
        for (name, i, expected) in rows {
            assert_eq!(scoped_scan(&i), expected, "{name}");
        }
        assert_eq!(arrival_alert_until(false, at(16, 0, 0), at(16, 30, 0)), at(16, 30, 0));
        assert_eq!(arrival_alert_until(true, at(16, 0, 0), at(18, 0, 0)), at(18, 30, 0));
    }
}
