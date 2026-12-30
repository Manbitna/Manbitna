//! Registers, marks, offline sync, corrections, outstanding follow-up, release and family reads
//! (feature 004 US2–US5, US7; T071, T094–T097, T106, T114–T115, T120, T126, T131, T147;
//! research R1–R3, R6, R7, R12, R14, R16).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::Role;
use domain::attendance::check_in;
use domain::attendance::{
    CanonicalCorrectionOp, CanonicalMarkOp, CanonicalSubmit, IncomingOp, Mark, MarkLabels,
    MergeOutcome, RegisterState, RegisterStatus, ReleasePolicy, Scope, StoredDraft, WindowCheck,
    canonical_correction_bytes, canonical_sync_bytes, check_correction_time, count_marks,
    decide_merge, register_state, releases_on_submission, validate_submit,
    visible_event_on_correction, visible_events_on_release,
};
use domain::events::Event;
use domain::ports::{PortError, RegisterMarksPort};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::attendance_settings;
use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::{Error, Result};

/// The audit actions of the registers (research R16 of 004). `register.submitted_late` and
/// `attendance.corrected` need a reason.
pub mod actions {
    pub const SUBMITTED: &str = "register.submitted";
    /// Needs a reason: a register submitted after its correction window, by the office.
    pub const SUBMITTED_LATE: &str = "register.submitted_late";
    pub const RELEASED: &str = "register.released";
    pub const REMINDED: &str = "register.reminded";
    /// The `.corrected` suffix requires a reason.
    pub const CORRECTED: &str = "attendance.corrected";

    pub const ALL: [&str; 5] = [SUBMITTED, SUBMITTED_LATE, RELEASED, REMINDED, CORRECTED];
}

/// Real `RegisterMarksPort` (feature 004 T071; research R1): true when the session's register is
/// submitted, has any non-null draft mark, or is the anchor of an existing `day` register.
pub async fn has_marks(tx: &impl GenericClient, session_id: Uuid) -> Result<bool> {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT 1 FROM registers r \
                WHERE r.school_id = (SELECT app.current_school_id()) \
                  AND r.session_id = $1 \
                  AND (r.status = 'submitted' \
                       OR r.scope = 'day' \
                       OR EXISTS (SELECT 1 FROM attendance_marks m \
                                   WHERE m.school_id = r.school_id AND m.register_id = r.id \
                                     AND m.mark IS NOT NULL)))",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    Ok(rows.first().is_some_and(|r| r.get::<_, bool>(0)))
}

/// Port adapter backed by a Postgres transaction/client, replacing 003's stub.
pub struct RegisterMarks<'a, C>(pub &'a C);

impl<'a, C: GenericClient + Sync> RegisterMarks<'a, C> {
    pub fn new(tx: &'a C) -> Self {
        Self(tx)
    }
}

impl<C: GenericClient + Sync> RegisterMarksPort for RegisterMarks<'_, C> {
    async fn has_marks(&self, session_id: Uuid) -> std::result::Result<bool, PortError> {
        has_marks(self.0, session_id)
            .await
            .map_err(|e| PortError(e.to_string()))
    }
}

/// Daily purge wrapper for `register_syncs` older than 30 days (feature 004 T097; max 2,000/call) and
/// for check-in attempts older than 120 days (020), in one round trip.
pub async fn purge_register_syncs(tx: &impl GenericClient) -> Result<i32> {
    let rows = tx.query_typed("SELECT app.purge_register_syncs() + app.purge_check_in_attempts()", &[]).await?;
    Ok(rows[0].try_get(0)?)
}

// ---------------------------------------------------------------------------------------------
// Types & Refusals

#[derive(Debug)]
pub enum Refusal {
    NotFound,
    Forbidden,
    /// A teacher who works on paper gets no late-register reminder (061 FR-002).
    PaperTeacher,
    CoverAccessEnded,
    SessionCancelled,
    SessionInFuture,
    NoRegisterForSession(Uuid),
    RegisterSubmitted(RegisterSummary),
    RegisterNotSubmitted,
    RosterIncomplete { missing: Vec<Uuid>, roster: Vec<RosterEntry> },
    BatchIdReused,
    CorrectionWindowClosed,
    ReasonRequired,
    ValidationFailed,
    RateLimited(DateTime<Utc>),
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::from(e))
    }
}

fn display_name(ar: Option<String>, latin: Option<String>) -> String {
    ar.filter(|s| !s.trim().is_empty())
        .or_else(|| latin.filter(|s| !s.trim().is_empty()))
        .unwrap_or_default()
}

fn parse_mark(s: &str) -> Result<Mark> {
    Mark::parse(s).ok_or_else(|| Error::Data(format!("unknown attendance_mark `{s}`")))
}

fn parse_scope(s: &str) -> Result<Scope> {
    Scope::parse(s).ok_or_else(|| Error::Data(format!("unknown register_scope `{s}`")))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRefRow {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterEntry {
    pub student_id: Uuid,
    pub name: String,
    pub mark: Option<String>,
    pub submitted_mark: Option<String>,
    pub corrected: bool,
    pub marked_at: Option<DateTime<Utc>>,
    /// `teacher`, or a scan source for a card or a historical self check-in (020). `None`
    /// when the pupil has no mark row.
    pub source: Option<String>,
    /// Takes part in an activity overlapping the session (047 FR-025). It marks nothing.
    pub activity: bool,
    /// The family announced an absence for the session's day (059 FR-007). It marks nothing, and says no reason.
    pub announced: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterSummary {
    pub session_id: Uuid,
    pub status: String,
    pub revision: i32,
    pub submitted_at: Option<DateTime<Utc>>,
    pub released_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterCan {
    pub write: bool,
    pub submit: bool,
    pub correct: bool,
    pub release: bool,
    pub submit_late: bool,
    /// May change an absence into an excused absence (FR-025, FR-029).
    pub excuse: bool,
}

#[derive(Clone, Debug)]
pub struct RegisterView {
    pub register_id: Option<Uuid>,
    pub session: SessionRefRow,
    pub scope: Scope,
    pub status: RegisterState,
    pub revision: i32,
    pub due_at: DateTime<Utc>,
    pub overdue: bool,
    pub teacher_of_record_id: Option<Uuid>,
    pub teacher_of_record_name: String,
    pub teacher_of_record_source: String,
    pub labels: MarkLabels,
    pub roster: Vec<RosterEntry>,
    pub submitted_at: Option<DateTime<Utc>>,
    pub released_at: Option<DateTime<Utc>>,
    pub correction_window_ends_at: DateTime<Utc>,
    /// An offline upper bound from the caller's non-cover read authority, if any.
    pub offline_until: Option<DateTime<Utc>>,
    pub submitted_by_name: Option<String>,
    /// Office-only provenance of a register entered from a paper sheet (060 FR-024).
    pub sheet_source: Option<RegisterSheetInfo>,
    pub can: RegisterCan,
    pub server_time: DateTime<Utc>,
    /// Whether this caller can scan cards now.
    pub can_scan_cards: bool,
    /// After this instant a scan in this register no longer sends the arrival alert (028 FR-027).
    pub arrival_alert_until: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct MyRegisterItem {
    pub session: SessionRefRow,
    pub scope: Scope,
    pub status: RegisterState,
    pub due_at: DateTime<Utc>,
    pub cover: bool,
    pub roster_size: i64,
    pub can_write: bool,
    /// The session's start time has come.
    pub started: bool,
}

/// Where a teacher's own register belongs (FR-028). The one definition the list, Home, the badge and
/// the apps read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MyRegisterView {
    /// Can be written now: the only one that is counted.
    Todo,
    Upcoming,
    /// Unsent past the correction window: the administration records it.
    Closed,
    Sent,
}

impl MyRegisterView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Upcoming => "upcoming",
            Self::Closed => "closed",
            Self::Sent => "sent",
        }
    }
}

impl MyRegisterItem {
    pub fn view(&self) -> MyRegisterView {
        if self.status == RegisterState::Submitted {
            MyRegisterView::Sent
        } else if !self.started {
            MyRegisterView::Upcoming
        } else if self.can_write {
            MyRegisterView::Todo
        } else {
            MyRegisterView::Closed
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Teacher list & register fetch (T094, T147)

/// The range of a teacher's own registers (FR-028): from the first day still inside the correction
/// window, and at least [`OVERDUE_LOOKBACK_DAYS`] back, to two days ahead. The window counts teaching
/// days, so it is walked back over the days that had sessions until one is closed.
pub async fn mine_range(tx: &impl GenericClient, today: NaiveDate, now: DateTime<Utc>) -> Result<(NaiveDate, NaiveDate)> {
    let first = today - chrono::Duration::days(OVERDUE_LOOKBACK_DAYS);
    let rows = tx
        .query_typed(
            "WITH RECURSIVE open(day) AS ( \
                 SELECT $1::date \
                 UNION ALL \
                 SELECT p.day FROM open, LATERAL ( \
                     SELECT max(s.session_date) AS day FROM sessions s \
                      WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date < open.day) p \
                  WHERE p.day IS NOT NULL \
                    AND coalesce(app.correction_window_end((SELECT app.current_school_id()), p.day) > $2, false)) \
             SELECT min(day) FROM open",
            &[(&first, Type::DATE), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    Ok((rows[0].try_get(0)?, today + chrono::Duration::days(3)))
}

/// The teacher's own registers over [`mine_range`], oldest first.
pub async fn list_own(tx: &impl GenericClient, person_id: Uuid, today: NaiveDate, now: DateTime<Utc>) -> Result<Vec<MyRegisterItem>> {
    let (from, to) = mine_range(tx, today, now).await?;
    list_mine(tx, person_id, from, to, now).await
}

/// Registers the teacher (`person_id`) is teacher of record for over `[from, to)` (soonest first).
pub async fn list_mine(
    tx: &impl GenericClient,
    person_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Vec<MyRegisterItem>> {
    let rows = tx
        .query_typed(
            "SELECT e.session_id, e.group_id, g.label, e.register_date, s.start_time, s.end_time, \
                    s.room_id, rm.name, s.status::text, e.scope::text, e.due_at, \
                    r.status::text, \
                    EXISTS (SELECT 1 FROM attendance_marks m WHERE m.school_id = s.school_id AND m.register_id = r.id AND m.mark IS NOT NULL), \
                    (sor.source = 'cover'), \
                    (SELECT count(*) FROM group_enrolments ge \
                       JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled' \
                      WHERE ge.school_id = s.school_id AND ge.group_id = e.group_id \
                        AND ge.starts_on <= e.register_date AND (ge.ends_on IS NULL OR e.register_date < ge.ends_on)), \
                    (e.register_date <= ($4::timestamptz AT TIME ZONE sc.timezone)::date \
                     AND coalesce(r.status::text, 'in_progress') <> 'submitted' \
                     AND coalesce(app.correction_window_end(s.school_id, e.register_date) > $4, false)), \
                    (e.register_date + s.start_time) AT TIME ZONE sc.timezone <= $4 \
               FROM app.expected_registers($2, $3) e \
               JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
               JOIN schools sc ON sc.id = s.school_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = e.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
               JOIN staff st ON st.school_id = s.school_id AND st.id = sor.staff_id AND st.person_id = $1 \
               LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
              ORDER BY e.register_date, s.start_time, g.label, e.session_id",
            &[(&person_id, Type::UUID), (&from, Type::DATE), (&to, Type::DATE), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let status_raw: Option<String> = r.try_get(11)?;
            let has_any_mark: bool = r.try_get(12)?;
            let reg_status = status_raw.as_deref().and_then(RegisterStatus::parse);
            Ok(MyRegisterItem {
                session: SessionRefRow {
                    id: r.try_get(0)?,
                    group_id: r.try_get(1)?,
                    group_label: r.try_get(2)?,
                    session_date: r.try_get(3)?,
                    start_time: r.try_get(4)?,
                    end_time: r.try_get(5)?,
                    room_id: r.try_get(6)?,
                    room_name: r.try_get(7)?,
                    status: r.try_get(8)?,
                },
                scope: parse_scope(&r.try_get::<_, String>(9)?)?,
                status: register_state(reg_status, usize::from(has_any_mark)),
                due_at: r.try_get(10)?,
                cover: r.try_get(13)?,
                roster_size: r.try_get(14)?,
                can_write: r.try_get(15)?,
                started: r.try_get(16)?,
            })
        })
        // A substitute's access ends with the window (FR-009): the page would only refuse her.
        .filter(|i| !i.as_ref().is_ok_and(|i| i.cover && i.view() == MyRegisterView::Closed))
        .collect()
}

/// Marked and enrolled pupils of each session's register (028 research R7), in one query: `(marked, total)`.
/// A daily register counts for every session of its group and day. The caller checks who may read registers.
pub async fn progress_of(tx: &impl GenericClient, sessions: &[Uuid]) -> Result<HashMap<Uuid, (i64, i64)>> {
    let rows = tx
        .query_typed(
            "SELECT s.id,                     (SELECT count(*) FROM registers r                        JOIN attendance_marks m ON m.school_id = r.school_id AND m.register_id = r.id AND m.mark IS NOT NULL                       WHERE r.school_id = s.school_id AND r.group_id = s.group_id AND r.register_date = s.session_date                         AND (r.session_id = s.id OR r.scope = 'day')),                     (SELECT count(*) FROM group_enrolments ge                        JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled'                       WHERE ge.school_id = s.school_id AND ge.group_id = s.group_id                         AND ge.starts_on <= s.session_date AND (ge.ends_on IS NULL OR s.session_date < ge.ends_on))                FROM sessions s               WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY($1)",
            &[(&sessions, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, (r.try_get(1)?, r.try_get(2)?)))).collect()
}

pub(crate) struct SessionContext {
    pub(crate) session: SessionRefRow,
    pub(crate) register_id: Option<Uuid>,
    pub(crate) register_status: Option<RegisterStatus>,
    revision: i32,
    pub(crate) scope: Scope,
    pub(crate) due_at: DateTime<Utc>,
    submitted_at: Option<DateTime<Utc>>,
    submitted_by_name: Option<String>,
    sheet_source: Option<RegisterSheetInfo>,
    released_at: Option<DateTime<Utc>>,
    teacher_of_record_id: Option<Uuid>,
    teacher_of_record_name: String,
    teacher_of_record_source: String,
    window_end: Option<DateTime<Utc>>,
    school_today: NaiveDate,
    anchor_session_id: Option<Uuid>,
    release_policy: ReleasePolicy,
    excuse_roles: Vec<Role>,
    labels: MarkLabels,
    pub(crate) is_teacher_of_record: bool,
    is_submitter: bool,
    teaches_group: bool,
    pub(crate) had_ended_cover: bool,
    membership_ends_at: Option<DateTime<Utc>>,
    pub(crate) self_check_in: bool,
    pub(crate) check_in_lead_minutes: i16,
    pub(crate) starts_at: DateTime<Utc>,
    pub(crate) ends_at: DateTime<Utc>,
}

impl SessionContext {
    fn can_excuse(&self, role: Role) -> bool {
        role == Role::Director || self.excuse_roles.contains(&role)
    }

    pub(crate) fn card_scan_open(&self, now: DateTime<Utc>) -> bool {
        self.self_check_in
            && self.register_status != Some(RegisterStatus::Submitted)
            && matches!(self.session.status.as_str(), "scheduled" | "changed")
            && check_in::scan_open(
                self.scope == Scope::Day, self.starts_at, self.ends_at, self.due_at, self.check_in_lead_minutes as u8, now)
    }

    /// The scan decision inside this one register (028 research R2): like [`Self::card_scan_open`], and after
    /// the window while the actor may still mark by hand. The caller has checked who may scan here.
    pub(crate) fn scoped_scan(&self, office: bool, now: DateTime<Utc>) -> check_in::ScopedScan {
        let submitted = self.register_status == Some(RegisterStatus::Submitted);
        let may_mark_by_hand = !submitted && (office || (self.is_teacher_of_record && self.window_end.is_some_and(|w| now < w)));
        check_in::scoped_scan(&check_in::ScopedScanInput {
            switch_on: self.self_check_in,
            cancelled: !matches!(self.session.status.as_str(), "scheduled" | "changed"),
            submitted,
            day_scope: self.scope == Scope::Day,
            starts_at: self.starts_at,
            ends_at: self.ends_at,
            due_at: self.due_at,
            lead_minutes: self.check_in_lead_minutes as u8,
            may_mark_by_hand,
            now,
        })
    }

    pub(crate) fn arrival_alert_until(&self) -> DateTime<Utc> {
        check_in::arrival_alert_until(self.scope == Scope::Day, self.ends_at, self.due_at)
    }
}

/// Loads session, register, settings, mode/anchor and caller access in **one query** (research R16).
pub(crate) async fn load_context(
    tx: &impl GenericClient,
    membership_id: Uuid,
    session_id: Uuid,
    now: DateTime<Utc>,
    for_update: bool,
) -> std::result::Result<SessionContext, Refusal> {
    let lock = if for_update { " FOR UPDATE OF s" } else { "" };
    let rows = tx
        .query_typed(
            &format!(
                "WITH m AS ( \
                     SELECT mm.id, mm.school_id, mm.person_id, mm.role, mm.ends_on \
                       FROM memberships mm \
                      WHERE mm.school_id = (SELECT app.current_school_id()) AND mm.id = $1) \
                 SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, \
                        s.room_id, rm.name, s.status::text, \
                        r.id, r.status::text, coalesce(r.revision, 0), \
                        coalesce(r.scope::text, CASE app.mode_on(s.school_id, s.session_date) WHEN 'daily' THEN 'day' ELSE 'session' END), \
                        coalesce(r.due_at, CASE app.mode_on(s.school_id, s.session_date) \
                            WHEN 'daily' THEN (s.session_date + att.daily_cutoff_time) AT TIME ZONE sc.timezone \
                            ELSE ((s.session_date + s.end_time) AT TIME ZONE sc.timezone) + make_interval(mins => att.session_grace_minutes::integer) END), \
                        r.submitted_at, r.released_at, \
                        sor.staff_id, tp.name_ar, tp.name_latin, sor.source, \
                        app.correction_window_end(s.school_id, s.session_date), \
                        ($3::timestamptz AT TIME ZONE sc.timezone)::date, \
                        CASE WHEN app.mode_on(s.school_id, s.session_date) = 'daily' THEN \
                             coalesce( \
                                 (SELECT dr.session_id FROM registers dr WHERE dr.school_id = s.school_id AND dr.group_id = s.group_id AND dr.register_date = s.session_date AND dr.scope = 'day' LIMIT 1), \
                                 (SELECT fs.id FROM sessions fs WHERE fs.school_id = s.school_id AND fs.group_id = s.group_id AND fs.session_date = s.session_date AND fs.status IN ('scheduled', 'changed', 'taught') ORDER BY fs.start_time, fs.id LIMIT 1)) \
                             ELSE s.id END, \
                        att.release_policy::text, att.excuse_conversion_roles::text[], att.mark_labels, \
                        EXISTS (SELECT 1 FROM m JOIN staff st ON st.school_id = s.school_id AND st.id = sor.staff_id AND st.person_id = m.person_id WHERE m.role = 'teacher'), \
                        (r.submitted_by = $1), \
                        EXISTS (SELECT 1 FROM m JOIN staff st ON st.school_id = s.school_id AND st.person_id = m.person_id \
                                  JOIN teaching_assignments ta ON ta.school_id = st.school_id AND ta.staff_id = st.id AND ta.group_id = s.group_id \
                                   AND ta.starts_on <= s.session_date AND (ta.ends_on IS NULL OR s.session_date < ta.ends_on) \
                                 WHERE m.role = 'teacher'), \
                        EXISTS (SELECT 1 FROM m JOIN staff st ON st.school_id = s.school_id AND st.person_id = m.person_id \
                                  JOIN cover_assignments ca ON ca.school_id = st.school_id AND ca.session_id = s.id AND ca.substitute_staff_id = st.id AND ca.ended_at IS NOT NULL), \
                        submitter.name_ar, submitter.name_latin, \
                        (SELECT m.ends_on::timestamp AT TIME ZONE sc.timezone FROM m), \
                        att.self_check_in, att.check_in_lead_minutes, \
                        (s.session_date + s.start_time) AT TIME ZONE sc.timezone, (s.session_date + s.end_time) AT TIME ZONE sc.timezone, \
                        ps.number, coalesce(r.from_photo, false) \
                   FROM sessions s \
                   JOIN schools sc ON sc.id = s.school_id \
                   JOIN attendance_settings att ON att.school_id = s.school_id \
                   JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
                   LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
                   JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
                   LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = sor.staff_id \
                   LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
                   LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
                   LEFT JOIN paper_sheets ps ON ps.school_id = r.school_id AND ps.id = r.sheet_id \
                   LEFT JOIN memberships sm ON sm.school_id = r.school_id AND sm.id = r.submitted_by \
                   LEFT JOIN persons submitter ON submitter.school_id = sm.school_id AND submitter.id = sm.person_id \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $2 AND s.status <> 'withdrawn'{lock}"
            ),
            &[(&membership_id, Type::UUID), (&session_id, Type::UUID), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let status_s: Option<String> = r.try_get(10)?;
    let policy_s: String = r.try_get(23)?;
    let roles_s: Vec<String> = r.try_get(24)?;
    let labels_val: Option<Value> = r.try_get(25)?;
    let labels = match labels_val {
        None => MarkLabels::standard(),
        Some(Value::Object(map)) => {
            let pairs: Vec<(&str, &str)> = map.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.as_str(), s))).collect();
            MarkLabels::from_pairs(pairs).unwrap_or_else(|_| MarkLabels::standard())
        }
        _ => MarkLabels::standard(),
    };
    Ok(SessionContext {
        session: SessionRefRow {
            id: r.try_get(0)?,
            group_id: r.try_get(1)?,
            group_label: r.try_get(2)?,
            session_date: r.try_get(3)?,
            start_time: r.try_get(4)?,
            end_time: r.try_get(5)?,
            room_id: r.try_get(6)?,
            room_name: r.try_get(7)?,
            status: r.try_get(8)?,
        },
        register_id: r.try_get(9)?,
        register_status: status_s.as_deref().and_then(RegisterStatus::parse),
        revision: r.try_get(11)?,
        scope: parse_scope(&r.try_get::<_, String>(12)?)?,
        due_at: r.try_get(13)?,
        submitted_at: r.try_get(14)?,
        submitted_by_name: {
            let ar: Option<String> = r.try_get(30)?;
            let latin: Option<String> = r.try_get(31)?;
            (ar.is_some() || latin.is_some()).then(|| display_name(ar, latin))
        },
        sheet_source: {
            let number: Option<i32> = r.try_get(37)?;
            let from_photo: bool = r.try_get(38)?;
            number.map(|number| RegisterSheetInfo { number, from_photo })
        },
        released_at: r.try_get(15)?,
        teacher_of_record_id: r.try_get(16)?,
        teacher_of_record_name: display_name(r.try_get(17)?, r.try_get(18)?),
        teacher_of_record_source: r.try_get(19)?,
        window_end: r.try_get(20)?,
        school_today: r.try_get(21)?,
        anchor_session_id: r.try_get(22)?,
        release_policy: ReleasePolicy::parse(&policy_s).unwrap_or(ReleasePolicy::OnSubmission),
        excuse_roles: roles_s.iter().filter_map(|s| Role::parse(s)).collect(),
        labels,
        is_teacher_of_record: r.try_get(26)?,
        is_submitter: r.try_get::<_, Option<bool>>(27)?.unwrap_or(false),
        teaches_group: r.try_get(28)?,
        had_ended_cover: r.try_get(29)?,
        membership_ends_at: r.try_get(32)?,
        self_check_in: r.try_get(33)?,
        check_in_lead_minutes: r.try_get(34)?,
        starts_at: r.try_get(35)?,
        ends_at: r.try_get(36)?,
    })
}

pub(crate) fn check_session_openable(ctx: &SessionContext) -> std::result::Result<(), Refusal> {
    if ctx.session.status == "cancelled" {
        return Err(Refusal::SessionCancelled);
    }
    if ctx.scope == Scope::Day
        && let Some(anchor) = ctx.anchor_session_id
        && anchor != ctx.session.id
    {
        return Err(Refusal::NoRegisterForSession(anchor));
    }
    if ctx.session.session_date > ctx.school_today {
        return Err(Refusal::SessionInFuture);
    }
    Ok(())
}

/// Loads the roster + current/effective marks for a session in **one query** (research R16).
async fn mark_activity(tx: &impl GenericClient, session: &SessionRefRow, roster: &mut [RosterEntry]) -> Result<()> {
    let ids: Vec<Uuid> = roster.iter().map(|e| e.student_id).collect();
    let out = crate::activities::out_on_activity(tx, session.session_date, session.start_time, session.end_time, &ids).await?;
    roster.iter_mut().for_each(|e| e.activity = out.contains(&e.student_id));
    Ok(())
}

async fn load_roster(
    tx: &impl GenericClient,
    group_id: Uuid,
    session_date: NaiveDate,
    register_id: Option<Uuid>,
) -> Result<Vec<RosterEntry>> {
    let rows = tx
        .query_typed(
            "WITH roster AS ( \
                 SELECT st.id AS student_id, p.name_ar, p.name_latin \
                   FROM group_enrolments ge \
                   JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled' \
                   JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
                  WHERE ge.school_id = (SELECT app.current_school_id()) \
                    AND ge.group_id = $1 \
                    AND ge.starts_on <= $2 AND (ge.ends_on IS NULL OR $2 < ge.ends_on) \
                 UNION \
                 SELECT m.student_id, p.name_ar, p.name_latin \
                   FROM attendance_marks m \
                   JOIN students st ON st.school_id = m.school_id AND st.id = m.student_id \
                   JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
                  WHERE $3::uuid IS NOT NULL AND m.school_id = (SELECT app.current_school_id()) \
                    AND m.register_id = $3 AND m.added_after_submit) \
             SELECT r.student_id, r.name_ar, r.name_latin, \
                    m.mark::text, \
                    coalesce(c.to_mark, m.mark)::text, \
                    (c.id IS NOT NULL), \
                    m.marked_at, m.source::text, \
                    r.student_id IN (SELECT app.announced_absent($2, ARRAY(SELECT student_id FROM roster))) \
               FROM roster r \
               LEFT JOIN attendance_marks m ON $3::uuid IS NOT NULL \
                    AND m.school_id = (SELECT app.current_school_id()) AND m.register_id = $3 AND m.student_id = r.student_id \
               LEFT JOIN LATERAL ( \
                    SELECT x.id, x.to_mark FROM attendance_corrections x \
                     WHERE m.id IS NOT NULL AND x.school_id = m.school_id AND x.mark_id = m.id \
                     ORDER BY x.seq DESC LIMIT 1) c ON true \
              ORDER BY coalesce(nullif(btrim(r.name_ar), ''), r.name_latin, ''), r.student_id",
            &[(&group_id, Type::UUID), (&session_date, Type::DATE), (&register_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(RosterEntry {
                student_id: r.try_get(0)?,
                name: display_name(r.try_get(1)?, r.try_get(2)?),
                submitted_mark: r.try_get(3)?,
                mark: r.try_get(4)?,
                corrected: r.try_get(5)?,
                marked_at: r.try_get(6)?,
                source: r.try_get(7)?,
                activity: false,
                announced: r.try_get(8)?,
            })
        })
        .collect()
}

/// Read-only register fetch (never creates a register row, 2 SQL queries after `begin_request`).
pub async fn get_register(
    tx: &impl GenericClient,
    membership_id: Uuid,
    role: Role,
    session_id: Uuid,
    now: DateTime<Utc>,
) -> std::result::Result<RegisterView, Refusal> {
    let ctx = load_context(tx, membership_id, session_id, now, false).await?;
    check_session_openable(&ctx)?;

    let window_open = ctx.window_end.is_some_and(|w| now < w);
    let is_office = role.is_office();
    let teacher_can_write = (ctx.is_teacher_of_record || ctx.is_submitter) && window_open;
    let can_read = is_office || teacher_can_write || ctx.teaches_group;
    if !can_read {
        return Err(if ctx.had_ended_cover { Refusal::CoverAccessEnded } else { Refusal::Forbidden });
    }

    let mut roster = load_roster(tx, ctx.session.group_id, ctx.session.session_date, ctx.register_id).await?;
    mark_activity(tx, &ctx.session, &mut roster).await?;
    let has_any_mark = roster.iter().any(|e| e.mark.is_some());
    let state = register_state(ctx.register_status, usize::from(has_any_mark));
    let is_submitted = ctx.register_status == Some(RegisterStatus::Submitted);
    let can_write = !is_submitted && (is_office || teacher_can_write);
    let can_submit = can_write && (window_open || is_office);
    let can_correct = is_submitted && (is_office || teacher_can_write);
    let can_release = is_office && is_submitted && ctx.released_at.is_none();
    let can_excuse = ctx.can_excuse(role);
    let can_submit_late = is_office && !is_submitted && !window_open;
    // Cover can be withdrawn before the correction window ends. In particular, a former
    // substitute who submitted can still read online while the source now says "regular".
    let regular_access = ctx.teacher_of_record_source == "regular" && (ctx.teaches_group || ctx.is_teacher_of_record);
    let offline_until = if role == Role::Teacher && regular_access {
        ctx.window_end
            .map(|until| ctx.membership_ends_at.map_or(until, |end| end.min(until)))
            .filter(|until| *until > now)
    } else {
        None
    };

    Ok(RegisterView {
        can_scan_cards: (is_office || ctx.is_teacher_of_record)
            && matches!(ctx.scoped_scan(is_office, now), check_in::ScopedScan::Accepted { .. }),
        arrival_alert_until: ctx.arrival_alert_until(),
        register_id: ctx.register_id,
        session: ctx.session,
        scope: ctx.scope,
        status: state,
        revision: ctx.revision,
        due_at: ctx.due_at,
        overdue: !is_submitted && now > ctx.due_at,
        teacher_of_record_id: ctx.teacher_of_record_id,
        teacher_of_record_name: ctx.teacher_of_record_name,
        teacher_of_record_source: ctx.teacher_of_record_source,
        labels: ctx.labels,
        roster,
        submitted_at: ctx.submitted_at,
        submitted_by_name: ctx.submitted_by_name,
        sheet_source: if is_office { ctx.sheet_source } else { None },
        released_at: ctx.released_at,
        correction_window_ends_at: ctx.window_end.unwrap_or(now),
        offline_until,
        can: RegisterCan {
            write: can_write,
            submit: can_submit,
            correct: can_correct,
            release: can_release,
            submit_late: can_submit_late,
            excuse: can_excuse,
        },
        server_time: now,
    })
}

// ---------------------------------------------------------------------------------------------
// Offline sync batch (T095, T106; research R3, R16)

#[derive(Clone, Debug)]
pub struct MarkOpInput {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub mark: Option<Mark>,
    /// The mark the device showed when the person acted (FR-026).
    pub from_mark: Option<Mark>,
    pub marked_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct SubmitInput {
    pub submitted_at: DateTime<Utc>,
    pub student_ids: Vec<Uuid>,
    pub late_reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SyncBatchInput {
    pub session_id: Uuid,
    pub batch_id: Uuid,
    pub new_register_id: Uuid,
    pub ops: Vec<MarkOpInput>,
    pub submit: Option<SubmitInput>,
    pub now: DateTime<Utc>,
    /// Entered from a paper sheet (061); `None` for everything else.
    pub sheet: Option<SheetSource>,
}

/// The sheet a submission is typed from. `quiet`: entered after the day itself, so families are not
/// alerted, then or on release (061 FR-021). `from_photo`: confirmed from an on-device reading (060 FR-024).
#[derive(Clone, Copy, Debug)]
pub struct SheetSource {
    pub id: Uuid,
    pub quiet: bool,
    pub from_photo: bool,
}

/// Office-only summary of the paper sheet that produced a submitted register (060 FR-024).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterSheetInfo {
    pub number: i32,
    pub from_photo: bool,
}

#[derive(Clone, Debug)]
pub struct SyncRejected {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct SyncConflict {
    pub student_id: Uuid,
    pub server_mark: Option<String>,
    pub set_by_name: Option<String>,
    pub set_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct SyncResult {
    pub register: RegisterSummary,
    pub applied: Vec<Uuid>,
    pub rejected: Vec<SyncRejected>,
    pub conflicts: Vec<SyncConflict>,
    pub roster: Option<Vec<RosterEntry>>,
    pub received_at: DateTime<Utc>,
    pub replayed: bool,
}

fn summary_to_json(s: &RegisterSummary) -> Value {
    json!({
        "session_id": s.session_id,
        "status": s.status,
        "revision": s.revision,
        "submitted_at": s.submitted_at.map(|t| t.to_rfc3339()),
        "released_at": s.released_at.map(|t| t.to_rfc3339()),
    })
}

fn parse_dt_opt(v: &Value) -> Option<DateTime<Utc>> {
    v.as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.with_timezone(&Utc))
}

fn summary_from_json(v: &Value) -> Result<RegisterSummary> {
    Ok(RegisterSummary {
        session_id: v["session_id"].as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| Error::Data("receipt session_id".into()))?,
        status: v["status"].as_str().unwrap_or("in_progress").to_string(),
        revision: v["revision"].as_i64().unwrap_or(1) as i32,
        submitted_at: parse_dt_opt(&v["submitted_at"]),
        released_at: parse_dt_opt(&v["released_at"]),
    })
}

fn roster_entry_to_json(e: &RosterEntry) -> Value {
    json!({
        "student_id": e.student_id,
        "name": e.name,
        "mark": e.mark,
        "submitted_mark": e.submitted_mark,
        "corrected": e.corrected,
        "marked_at": e.marked_at.map(|t| t.to_rfc3339()),
        "source": e.source,
        "activity": e.activity,
        "announced": e.announced,
    })
}

fn roster_entry_from_json(v: &Value) -> Option<RosterEntry> {
    Some(RosterEntry {
        student_id: Uuid::parse_str(v["student_id"].as_str()?).ok()?,
        name: v["name"].as_str().unwrap_or("").to_string(),
        mark: v["mark"].as_str().map(str::to_string),
        submitted_mark: v["submitted_mark"].as_str().map(str::to_string),
        corrected: v["corrected"].as_bool().unwrap_or(false),
        marked_at: parse_dt_opt(&v["marked_at"]),
        source: v["source"].as_str().map(str::to_string),
        activity: v["activity"].as_bool().unwrap_or(false),
        announced: v["announced"].as_bool().unwrap_or(false),
    })
}

fn sync_result_to_json(r: &SyncResult) -> Value {
    let mut obj = json!({
        "register": summary_to_json(&r.register),
        "applied": r.applied,
        "rejected": r.rejected.iter().map(|x| json!({"op_id": x.op_id, "student_id": x.student_id, "reason": x.reason})).collect::<Vec<_>>(),
        "conflicts": r.conflicts.iter().map(|c| json!({"student_id": c.student_id, "server_mark": c.server_mark, "set_by_name": c.set_by_name, "set_at": c.set_at.to_rfc3339()})).collect::<Vec<_>>(),
        "received_at": r.received_at.to_rfc3339(),
        "replayed": r.replayed,
    });
    if let (Some(roster), Value::Object(map)) = (&r.roster, &mut obj) {
        map.insert("roster".into(), Value::Array(roster.iter().map(roster_entry_to_json).collect()));
    }
    obj
}

fn sync_result_from_json(v: &Value) -> Result<SyncResult> {
    let applied = v["applied"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect())
        .unwrap_or_default();
    let rejected = v["rejected"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(SyncRejected {
                        op_id: Uuid::parse_str(x["op_id"].as_str()?).ok()?,
                        student_id: Uuid::parse_str(x["student_id"].as_str()?).ok()?,
                        reason: x["reason"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let conflicts = v["conflicts"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(SyncConflict {
                        student_id: Uuid::parse_str(x["student_id"].as_str()?).ok()?,
                        server_mark: x["server_mark"].as_str().map(str::to_string),
                        set_by_name: x["set_by_name"].as_str().map(str::to_string),
                        set_at: parse_dt_opt(&x["set_at"])?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let roster = v
        .get("roster")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(roster_entry_from_json).collect());
    Ok(SyncResult {
        register: summary_from_json(&v["register"])?,
        applied,
        rejected,
        conflicts,
        roster,
        received_at: parse_dt_opt(&v["received_at"]).unwrap_or_else(Utc::now),
        replayed: true,
    })
}

/// Applies a sealed sync batch idempotently (with optional submit + auto-release + outbox + receipt).
pub async fn sync_batch(req: &Request<'_>, inp: &SyncBatchInput) -> std::result::Result<SyncResult, Refusal> {
    if inp.ops.len() > 200 {
        return Err(Refusal::ValidationFailed);
    }
    let canon_ops: Vec<CanonicalMarkOp> = inp
        .ops
        .iter()
        .map(|o| CanonicalMarkOp { op_id: o.op_id, student_id: o.student_id, mark: o.mark, from_mark: o.from_mark, marked_at: o.marked_at })
        .collect();
    let canon_sub = inp.submit.as_ref().map(|s| CanonicalSubmit {
        submitted_at: s.submitted_at,
        student_ids: &s.student_ids,
        late_reason: s.late_reason.as_deref(),
    });
    let canon_bytes = canonical_sync_bytes(inp.session_id, inp.batch_id, &canon_ops, canon_sub.as_ref());

    // 1. Receipt lookup + SHA-256 computed in Postgres (no extra crate dependency in db).
    let receipt = req
        .tx
        .query_typed(
            "SELECT sha256($2), r.request_hash, r.response \
               FROM (SELECT 1) _ \
               LEFT JOIN register_syncs r \
                 ON r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1",
            &[(&inp.batch_id, Type::UUID), (&canon_bytes, Type::BYTEA)],
        )
        .await?;
    let hash: Vec<u8> = receipt[0].try_get(0)?;
    if let Some(stored_hash) = receipt[0].try_get::<_, Option<Vec<u8>>>(1)? {
        if stored_hash != hash {
            return Err(Refusal::BatchIdReused);
        }
        let val: Value = receipt[0].try_get(2)?;
        return Ok(sync_result_from_json(&val)?);
    }

    // 2. Context + auth + status checks.
    let ctx = load_context(&req.tx, req.actor.membership_id, inp.session_id, inp.now, true).await?;
    check_session_openable(&ctx)?;
    let is_office = req.actor.role.is_office();
    let window_open = ctx.window_end.is_some_and(|w| inp.now < w);

    if !is_office && !ctx.is_teacher_of_record {
        return Err(if ctx.had_ended_cover { Refusal::CoverAccessEnded } else { Refusal::Forbidden });
    }
    if ctx.register_status == Some(RegisterStatus::Submitted) {
        return Err(Refusal::RegisterSubmitted(RegisterSummary {
            session_id: ctx.session.id,
            status: "submitted".into(),
            revision: ctx.revision,
            submitted_at: ctx.submitted_at,
            released_at: ctx.released_at,
        }));
    }
    let is_late_submit = inp.submit.is_some() && !window_open;
    let clean_late_reason = if is_late_submit {
        if !is_office {
            return Err(Refusal::CorrectionWindowClosed);
        }
        let r = inp
            .submit
            .as_ref()
            .and_then(|s| s.late_reason.as_deref())
            .map(str::trim)
            .unwrap_or("");
        if r.chars().count() < 3 || r.chars().count() > 280 {
            return Err(Refusal::ReasonRequired);
        }
        Some(r.to_string())
    } else {
        None
    };

    // 3. Load roster + existing draft marks (with actor names) in one query.
    let draft_rows = req
        .tx
        .query_typed(
            "WITH roster AS ( \
                 SELECT st.id AS student_id, p.name_ar, p.name_latin \
                   FROM group_enrolments ge \
                   JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled' \
                   JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
                  WHERE ge.school_id = (SELECT app.current_school_id()) \
                    AND ge.group_id = $1 \
                    AND ge.starts_on <= $2 AND (ge.ends_on IS NULL OR $2 < ge.ends_on)) \
             SELECT r.student_id, r.name_ar, r.name_latin, \
                    m.id, m.mark::text, m.marked_at, m.received_at, m.batch_id, \
                    mp.name_ar, mp.name_latin, m.source <> 'teacher', \
                    r.student_id IN (SELECT app.announced_absent($2, ARRAY(SELECT student_id FROM roster))) \
               FROM roster r \
               LEFT JOIN attendance_marks m ON $3::uuid IS NOT NULL \
                    AND m.school_id = (SELECT app.current_school_id()) AND m.register_id = $3 AND m.student_id = r.student_id \
               LEFT JOIN memberships mm ON mm.school_id = m.school_id AND mm.id = m.marked_by \
               LEFT JOIN persons mp ON mp.school_id = mm.school_id AND mp.id = mm.person_id \
              ORDER BY coalesce(nullif(btrim(r.name_ar), ''), r.name_latin, ''), r.student_id",
            &[(&ctx.session.group_id, Type::UUID), (&ctx.session.session_date, Type::DATE), (&ctx.register_id, Type::UUID)],
        )
        .await?;

    struct ExistingDraft {
        mark_id: Option<Uuid>,
        draft: Option<StoredDraft>,
        name: String,
        set_by_name: Option<String>,
        /// The stored mark was recorded by the pupil's scan (feature 020).
        scanned: bool,
        announced: bool,
    }

    impl ExistingDraft {
        // shortcut: a refusal's roster says `check_in_phone` for a printed scan too; the client reloads
        // the register for the exact source.
        fn source(&self) -> Option<String> {
            self.draft.map(|_| if self.scanned { "check_in_phone" } else { "teacher" }.to_string())
        }
    }

    let mut roster_ids: Vec<Uuid> = Vec::with_capacity(draft_rows.len());
    let mut state_map: HashMap<Uuid, ExistingDraft> = HashMap::with_capacity(draft_rows.len());
    let mut post_marks: BTreeMap<Uuid, Option<Mark>> = BTreeMap::new();

    for r in &draft_rows {
        let sid: Uuid = r.try_get(0)?;
        let name = display_name(r.try_get(1)?, r.try_get(2)?);
        let mark_id: Option<Uuid> = r.try_get(3)?;
        let mark_s: Option<String> = r.try_get(4)?;
        let mark = mark_s.as_deref().map(parse_mark).transpose()?;
        let draft = if mark_id.is_some() {
            Some(StoredDraft {
                mark,
                marked_at: r.try_get(5)?,
                received_at: r.try_get(6)?,
                batch_id: r.try_get(7)?,
            })
        } else {
            None
        };
        let set_by = mark_id.map(|_| display_name(r.try_get(8).ok().flatten(), r.try_get(9).ok().flatten()));
        roster_ids.push(sid);
        post_marks.insert(sid, mark);
        let scanned = r.try_get::<_, Option<bool>>(10)?.unwrap_or(false);
        state_map.insert(sid, ExistingDraft { mark_id, draft, name, set_by_name: set_by, scanned, announced: r.try_get(11)? });
    }

    // 4. Merge ops in Rust via domain::attendance::decide_merge.
    let mut applied: Vec<Uuid> = Vec::new();
    let mut rejected: Vec<SyncRejected> = Vec::new();
    let mut conflicts: Vec<SyncConflict> = Vec::new();
    let mut winners: BTreeMap<Uuid, (Option<Mark>, DateTime<Utc>)> = BTreeMap::new();

    for op in &inp.ops {
        let Some(entry) = state_map.get_mut(&op.student_id) else {
            rejected.push(SyncRejected {
                op_id: op.op_id,
                student_id: op.student_id,
                reason: "not_on_roster".into(),
            });
            continue;
        };
        let incoming = IncomingOp {
            op_id: op.op_id,
            student_id: op.student_id,
            mark: op.mark,
            from_mark: op.from_mark,
            marked_at: op.marked_at,
            batch_id: inp.batch_id,
        };
        // A teacher's op always beats a self-recorded mark, whatever the times (feature 020 research R5).
        let stored = if entry.scanned { None } else { entry.draft };
        match decide_merge(stored, incoming, inp.now) {
            MergeOutcome::Apply => {
                entry.scanned = false;
                entry.draft = Some(StoredDraft {
                    mark: op.mark,
                    marked_at: op.marked_at,
                    received_at: inp.now,
                    batch_id: inp.batch_id,
                });
                post_marks.insert(op.student_id, op.mark);
                winners.insert(op.student_id, (op.mark, op.marked_at));
                applied.push(op.op_id);
            }
            MergeOutcome::AlreadyHeld => applied.push(op.op_id),
            MergeOutcome::Conflict => {
                let cur = entry.draft.unwrap();
                conflicts.push(SyncConflict {
                    student_id: op.student_id,
                    server_mark: cur.mark.map(|m| m.as_str().to_string()),
                    set_by_name: entry.set_by_name.clone(),
                    set_at: cur.received_at,
                });
            }
        }
    }

    // FR-026: nothing becomes final while the school kept a mark this person has not seen.
    let submit = inp.submit.as_ref().filter(|_| conflicts.is_empty());

    // 5. If submitting, validate roster completeness BEFORE mutating DB so 422 submits nothing.
    if submit.is_some()
        && let Err(missing) = validate_submit(&roster_ids, &post_marks)
    {
        let mut roster_view: Vec<RosterEntry> = roster_ids
            .iter()
            .map(|sid| {
                let e = &state_map[sid];
                let m = post_marks.get(sid).copied().flatten().map(|x| x.as_str().to_string());
                RosterEntry {
                    student_id: *sid,
                    name: e.name.clone(),
                    submitted_mark: m.clone(),
                    mark: m,
                    corrected: false,
                    marked_at: e.draft.map(|d| d.marked_at),
                    source: e.source(),
                    activity: false,
                    announced: e.announced,
                }
            })
            .collect();
        mark_activity(&req.tx, &ctx.session, &mut roster_view).await?;
        return Err(Refusal::RosterIncomplete { missing, roster: roster_view });
    }

    // 6. Ensure register row exists (calling app.lock_session(session_id, false) on first creation).
    let (register_id, mut revision) = if let Some(rid) = ctx.register_id {
        (rid, ctx.revision)
    } else {
        let scope_s = ctx.scope.as_str();
        req.tx
            .execute_typed(
                "WITH lock AS (SELECT app.lock_session($2, false)) \
                 INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
                 SELECT $1, (SELECT app.current_school_id()), $2, $3, $4, $5::text::register_scope, $6, $7 FROM lock",
                &[
                    (&inp.new_register_id, Type::UUID),
                    (&ctx.session.id, Type::UUID),
                    (&ctx.session.group_id, Type::UUID),
                    (&ctx.session.session_date, Type::DATE),
                    (&scope_s, Type::TEXT),
                    (&req.actor.membership_id, Type::UUID),
                    (&ctx.due_at, Type::TIMESTAMPTZ),
                ],
            )
            .await?;
        (inp.new_register_id, 1)
    };

    // 7. Upsert winning draft marks in ONE unnest statement.
    let mut mark_ids_by_student: HashMap<Uuid, Uuid> = state_map
        .iter()
        .filter_map(|(sid, e)| e.mark_id.map(|mid| (*sid, mid)))
        .collect();
    if !winners.is_empty() {
        let mut u_ids = Vec::with_capacity(winners.len());
        let mut u_students = Vec::with_capacity(winners.len());
        let mut u_marks: Vec<Option<String>> = Vec::with_capacity(winners.len());
        let mut u_marked_at = Vec::with_capacity(winners.len());
        for (idx, (sid, (m, mat))) in winners.iter().enumerate() {
            // Deterministic unique UUID derived from batch_id + index if new mark row.
            let new_mid = Uuid::from_u128(inp.batch_id.as_u128().wrapping_add((idx as u128 + 1) << 16));
            u_ids.push(mark_ids_by_student.get(sid).copied().unwrap_or(new_mid));
            u_students.push(*sid);
            u_marks.push(m.map(|x| x.as_str().to_string()));
            u_marked_at.push(*mat);
        }
        let upserted = req
            .tx
            .query_typed(
                "INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, received_at, batch_id) \
                 SELECT t.id, (SELECT app.current_school_id()), $1, t.student_id, t.mark::attendance_mark, $2, t.marked_at, $3, $4 \
                   FROM unnest($5::uuid[], $6::uuid[], $7::text[], $8::timestamptz[]) AS t (id, student_id, mark, marked_at) \
                 ON CONFLICT (school_id, register_id, student_id) DO UPDATE \
                    SET mark = EXCLUDED.mark, marked_by = EXCLUDED.marked_by, \
                        marked_at = EXCLUDED.marked_at, received_at = EXCLUDED.received_at, batch_id = EXCLUDED.batch_id, \
                        source = 'teacher' \
                 RETURNING student_id, id",
                &[
                    (&register_id, Type::UUID),
                    (&req.actor.membership_id, Type::UUID),
                    (&inp.now, Type::TIMESTAMPTZ),
                    (&inp.batch_id, Type::UUID),
                    (&u_ids, Type::UUID_ARRAY),
                    (&u_students, Type::UUID_ARRAY),
                    (&u_marks, Type::TEXT_ARRAY),
                    (&u_marked_at, Type::TIMESTAMPTZ_ARRAY),
                ],
            )
            .await?;
        for r in upserted {
            mark_ids_by_student.insert(r.try_get(0)?, r.try_get(1)?);
        }
    }

    // 8. Submit (or bump revision).
    let (final_status, submitted_at, released_at) = if submit.is_some() {
        revision += 1;
        let auto_release = releases_on_submission(ctx.release_policy);
        let rel_at = auto_release.then_some(inp.now);
        let rel_kind = auto_release.then_some("automatic");
        let rsize = i16::try_from(roster_ids.len()).unwrap_or(i16::MAX);
        req.tx
            .execute_typed(
                "WITH lock AS (SELECT app.lock_session($2, true)) \
                 UPDATE registers SET status = 'submitted', revision = $3, roster_size = $4, \
                        submitted_at = $5, submitted_by = $6, submitted_batch_id = $7, \
                        late_reason = $8, released_at = $9, release_kind = $10::text::release_kind, \
                        sheet_id = $11, quiet = $12, from_photo = $13 \
                  FROM lock \
                 WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
                &[
                    (&register_id, Type::UUID),
                    (&ctx.session.id, Type::UUID),
                    (&revision, Type::INT4),
                    (&rsize, Type::INT2),
                    (&inp.now, Type::TIMESTAMPTZ),
                    (&req.actor.membership_id, Type::UUID),
                    (&inp.batch_id, Type::UUID),
                    (&clean_late_reason, Type::TEXT),
                    (&rel_at, Type::TIMESTAMPTZ),
                    (&rel_kind, Type::TEXT),
                    (&inp.sheet.map(|h| h.id), Type::UUID),
                    (&inp.sheet.is_some_and(|h| h.quiet), Type::BOOL),
                    (&inp.sheet.is_some_and(|h| h.from_photo), Type::BOOL),
                ],
            )
            .await?;

        let counts = count_marks(&roster_ids, &post_marks);
        let action = if is_late_submit { actions::SUBMITTED_LATE } else { actions::SUBMITTED };
        let mut ev = AuditEvent::new(action, "register", register_id)
            .change("status", json!("in_progress"), json!("submitted"))
            .change("present", Value::Null, json!(counts.present))
            .change("absent", Value::Null, json!(counts.absent))
            .change("late", Value::Null, json!(counts.late))
            .change("excused", Value::Null, json!(counts.excused));
        if let Some(ref lr) = clean_late_reason {
            ev = ev.reason(lr);
        }
        audit(&req.tx, req, req.request_id, &ev).await?;

        if auto_release {
            let pairs: Vec<(Uuid, Uuid, Mark)> = roster_ids
                .iter()
                .filter_map(|sid| {
                    let mid = mark_ids_by_student.get(sid).copied()?;
                    let mk = post_marks.get(sid).copied().flatten()?;
                    Some((*sid, mid, mk))
                })
                .collect();
            let events = visible_events_on_release(register_id, &pairs);
            let outbox_rows: Vec<OutboxNewRow> = events
                .into_iter()
                .enumerate()
                .map(|(i, e)| {
                    let oid = Uuid::from_u128(inp.batch_id.as_u128().wrapping_add((i as u128 + 1) << 24));
                    OutboxNewRow::new(oid, e)
                })
                .collect();
            if !inp.sheet.is_some_and(|h| h.quiet) {
                outbox::write(&req.tx, &outbox_rows).await?;
            }
        }

        ("submitted".to_string(), Some(inp.now), rel_at)
    } else {
        if ctx.register_id.is_some() && !applied.is_empty() {
            revision += 1;
            req.tx
                .execute_typed(
                    "UPDATE registers SET revision = $2 WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
                    &[(&register_id, Type::UUID), (&revision, Type::INT4)],
                )
                .await?;
        }
        ("in_progress".to_string(), None, None)
    };

    // Include current roster if submit sent a different set of student ids.
    let mut roster_opt: Option<Vec<RosterEntry>> = submit.and_then(|s| {
        let mut sent = s.student_ids.clone();
        sent.sort();
        let mut cur = roster_ids.clone();
        cur.sort();
        (sent != cur).then(|| {
            roster_ids
                .iter()
                .map(|sid| {
                    let e = &state_map[sid];
                    let m = post_marks.get(sid).copied().flatten().map(|x| x.as_str().to_string());
                    RosterEntry {
                        student_id: *sid,
                        name: e.name.clone(),
                        submitted_mark: m.clone(),
                        mark: m,
                        corrected: false,
                        marked_at: e.draft.map(|d| d.marked_at),
                        source: e.source(),
                        activity: false,
                        announced: e.announced,
                    }
                })
                .collect()
        })
    });
    if let Some(roster) = &mut roster_opt {
        mark_activity(&req.tx, &ctx.session, roster).await?;
    }

    let result = SyncResult {
        register: RegisterSummary {
            session_id: ctx.session.id,
            status: final_status,
            revision,
            submitted_at,
            released_at,
        },
        applied,
        rejected,
        conflicts,
        roster: roster_opt,
        received_at: inp.now,
        replayed: false,
    };

    // 9. Store receipt.
    let resp_json = sync_result_to_json(&result);
    req.tx
        .execute_typed(
            "INSERT INTO register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_at, received_by) \
             VALUES ((SELECT app.current_school_id()), $1, $2, 'marks', $3, $4, $5, $6)",
            &[
                (&inp.batch_id, Type::UUID),
                (&ctx.session.id, Type::UUID),
                (&hash, Type::BYTEA),
                (&resp_json, Type::JSONB),
                (&inp.now, Type::TIMESTAMPTZ),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;

    Ok(result)
}

// ---------------------------------------------------------------------------------------------
// Corrections batch (T096, T106, T114; research R2, R3, R6; FR-017, FR-025)

#[derive(Clone, Debug)]
pub struct CorrectionOpInput {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub from_mark: Option<Mark>,
    pub to_mark: Mark,
    pub reason: String,
    pub marked_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct CorrectionBatchInput {
    pub session_id: Uuid,
    pub batch_id: Uuid,
    pub corrections: Vec<CorrectionOpInput>,
    pub now: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct CorrectionApplied {
    pub op_id: Uuid,
    pub correction_id: Uuid,
    pub effective_mark: String,
}

#[derive(Clone, Debug)]
pub struct CorrectionRejected {
    pub op_id: Uuid,
    pub reason: String,
    pub current_mark: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CorrectionResult {
    pub register: RegisterSummary,
    pub applied: Vec<CorrectionApplied>,
    pub rejected: Vec<CorrectionRejected>,
    pub received_at: DateTime<Utc>,
    pub replayed: bool,
}

fn correction_result_to_json(r: &CorrectionResult) -> Value {
    json!({
        "register": summary_to_json(&r.register),
        "applied": r.applied.iter().map(|a| json!({"op_id": a.op_id, "correction_id": a.correction_id, "effective_mark": a.effective_mark})).collect::<Vec<_>>(),
        "rejected": r.rejected.iter().map(|x| {
            let mut m = json!({"op_id": x.op_id, "reason": x.reason});
            if let (Some(cm), Value::Object(map)) = (&x.current_mark, &mut m) {
                map.insert("current_mark".into(), json!(cm));
            }
            m
        }).collect::<Vec<_>>(),
        "received_at": r.received_at.to_rfc3339(),
        "replayed": r.replayed,
    })
}

fn correction_result_from_json(v: &Value) -> Result<CorrectionResult> {
    let applied = v["applied"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(CorrectionApplied {
                        op_id: Uuid::parse_str(x["op_id"].as_str()?).ok()?,
                        correction_id: Uuid::parse_str(x["correction_id"].as_str()?).ok()?,
                        effective_mark: x["effective_mark"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let rejected = v["rejected"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(CorrectionRejected {
                        op_id: Uuid::parse_str(x["op_id"].as_str()?).ok()?,
                        reason: x["reason"].as_str()?.to_string(),
                        current_mark: x.get("current_mark").and_then(Value::as_str).map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(CorrectionResult {
        register: summary_from_json(&v["register"])?,
        applied,
        rejected,
        received_at: parse_dt_opt(&v["received_at"]).unwrap_or_else(Utc::now),
        replayed: true,
    })
}

pub async fn correct_batch(
    req: &Request<'_>,
    inp: &CorrectionBatchInput,
) -> std::result::Result<CorrectionResult, Refusal> {
    if inp.corrections.is_empty() || inp.corrections.len() > 100 {
        return Err(Refusal::ValidationFailed);
    }
    for op in &inp.corrections {
        let len = op.reason.trim().chars().count();
        if !(3..=280).contains(&len) {
            return Err(Refusal::ReasonRequired);
        }
    }

    let canon_ops: Vec<CanonicalCorrectionOp<'_>> = inp
        .corrections
        .iter()
        .map(|c| CanonicalCorrectionOp {
            op_id: c.op_id,
            student_id: c.student_id,
            from_mark: c.from_mark,
            to_mark: c.to_mark,
            reason: &c.reason,
            marked_at: c.marked_at,
        })
        .collect();
    let canon_bytes = canonical_correction_bytes(inp.session_id, inp.batch_id, &canon_ops);

    let receipt = req
        .tx
        .query_typed(
            "SELECT sha256($2), r.request_hash, r.response \
               FROM (SELECT 1) _ \
               LEFT JOIN register_syncs r \
                 ON r.school_id = (SELECT app.current_school_id()) AND r.batch_id = $1",
            &[(&inp.batch_id, Type::UUID), (&canon_bytes, Type::BYTEA)],
        )
        .await?;
    let hash: Vec<u8> = receipt[0].try_get(0)?;
    if let Some(stored_hash) = receipt[0].try_get::<_, Option<Vec<u8>>>(1)? {
        if stored_hash != hash {
            return Err(Refusal::BatchIdReused);
        }
        let val: Value = receipt[0].try_get(2)?;
        return Ok(correction_result_from_json(&val)?);
    }

    let ctx = load_context(&req.tx, req.actor.membership_id, inp.session_id, inp.now, true).await?;
    let Some(register_id) = ctx.register_id else {
        return Err(Refusal::RegisterNotSubmitted);
    };
    if ctx.register_status != Some(RegisterStatus::Submitted) {
        return Err(Refusal::RegisterNotSubmitted);
    }
    let is_office = req.actor.role.is_office();
    if !is_office && !ctx.is_teacher_of_record && !ctx.is_submitter {
        return Err(if ctx.had_ended_cover { Refusal::CoverAccessEnded } else { Refusal::Forbidden });
    }

    // Teacher window check (with 3-day offline grace on min(marked_at, received_at)).
    if !is_office {
        let all_closed = inp.corrections.iter().all(|c| {
            check_correction_time(ctx.window_end, c.marked_at, inp.now) == WindowCheck::Closed
        });
        if all_closed {
            return Err(Refusal::CorrectionWindowClosed);
        }
    }

    let can_excuse = ctx.can_excuse(req.actor.role);
    let mut applied = Vec::new();
    let mut rejected = Vec::new();
    let mut outbox_rows = Vec::new();

    for (idx, op) in inp.corrections.iter().enumerate() {
        if !is_office && check_correction_time(ctx.window_end, op.marked_at, inp.now) == WindowCheck::Closed {
            rejected.push(CorrectionRejected {
                op_id: op.op_id,
                reason: "correction_window_closed".into(),
                current_mark: None,
            });
            continue;
        }
        if op.from_mark == Some(Mark::Absent) && op.to_mark == Mark::Excused && !can_excuse {
            rejected.push(CorrectionRejected {
                op_id: op.op_id,
                reason: "excuse_not_permitted".into(),
                current_mark: Some("absent".into()),
            });
            continue;
        }
        if op.from_mark.is_none() && !is_office {
            rejected.push(CorrectionRejected {
                op_id: op.op_id,
                reason: "forbidden".into(),
                current_mark: None,
            });
            continue;
        }

        // Load existing mark & latest correction sequence for this student on this register.
        let m_rows = req
            .tx
            .query_typed(
                "SELECT m.id, m.mark::text, \
                        (SELECT c.seq FROM attendance_corrections c WHERE c.school_id = m.school_id AND c.mark_id = m.id ORDER BY c.seq DESC LIMIT 1), \
                        (SELECT c.to_mark::text FROM attendance_corrections c WHERE c.school_id = m.school_id AND c.mark_id = m.id ORDER BY c.seq DESC LIMIT 1) \
                   FROM attendance_marks m \
                  WHERE m.school_id = (SELECT app.current_school_id()) AND m.register_id = $1 AND m.student_id = $2 \
                  FOR UPDATE OF m",
                &[(&register_id, Type::UUID), (&op.student_id, Type::UUID)],
            )
            .await?;

        let (mark_id, seq, current_eff) = if let Some(mr) = m_rows.first() {
            let mid: Uuid = mr.try_get(0)?;
            let sub_m: String = mr.try_get(1)?;
            let last_seq: Option<i32> = mr.try_get(2)?;
            let last_to: Option<String> = mr.try_get(3)?;
            let eff_s = last_to.unwrap_or(sub_m);
            let eff = parse_mark(&eff_s)?;
            if op.from_mark != Some(eff) {
                rejected.push(CorrectionRejected {
                    op_id: op.op_id,
                    reason: "mark_changed".into(),
                    current_mark: Some(eff_s),
                });
                continue;
            }
            (mid, last_seq.unwrap_or(0) + 1, Some(eff))
        } else if op.from_mark.is_none() && is_office {
            // Administrator adding a pupil to a submitted register.
            let st_ok = req
                .tx
                .query_typed(
                    "SELECT 1 FROM students WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
                    &[(&op.student_id, Type::UUID)],
                )
                .await?;
            if st_ok.is_empty() {
                rejected.push(CorrectionRejected {
                    op_id: op.op_id,
                    reason: "not_on_register".into(),
                    current_mark: None,
                });
                continue;
            }
            let new_mid = Uuid::from_u128(op.op_id.as_u128().wrapping_add(1 << 12));
            let to_s = op.to_mark.as_str();
            req.tx
                .execute_typed(
                    "INSERT INTO attendance_marks \
                        (id, school_id, register_id, student_id, mark, marked_by, marked_at, received_at, batch_id, added_after_submit) \
                     VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4::text::attendance_mark, $5, $6, $7, $8, true)",
                    &[
                        (&new_mid, Type::UUID),
                        (&register_id, Type::UUID),
                        (&op.student_id, Type::UUID),
                        (&to_s, Type::TEXT),
                        (&req.actor.membership_id, Type::UUID),
                        (&op.marked_at, Type::TIMESTAMPTZ),
                        (&inp.now, Type::TIMESTAMPTZ),
                        (&inp.batch_id, Type::UUID),
                    ],
                )
                .await?;
            (new_mid, 1, None)
        } else {
            rejected.push(CorrectionRejected {
                op_id: op.op_id,
                reason: "not_on_register".into(),
                current_mark: None,
            });
            continue;
        };

        let corr_id = Uuid::from_u128(op.op_id.as_u128().wrapping_add(1 << 20));
        let from_s = op.from_mark.map(|m| m.as_str().to_string());
        let to_s = op.to_mark.as_str();
        let reason_trim = op.reason.trim();
        req.tx
            .execute_typed(
                "INSERT INTO attendance_corrections \
                    (id, school_id, mark_id, register_id, student_id, seq, from_mark, to_mark, reason, corrected_by, corrected_at, marked_at, batch_id, op_id) \
                 VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6::text::attendance_mark, $7::text::attendance_mark, $8, $9, $10, $11, $12, $13)",
                &[
                    (&corr_id, Type::UUID),
                    (&mark_id, Type::UUID),
                    (&register_id, Type::UUID),
                    (&op.student_id, Type::UUID),
                    (&seq, Type::INT4),
                    (&from_s, Type::TEXT),
                    (&to_s, Type::TEXT),
                    (&reason_trim, Type::TEXT),
                    (&req.actor.membership_id, Type::UUID),
                    (&inp.now, Type::TIMESTAMPTZ),
                    (&op.marked_at, Type::TIMESTAMPTZ),
                    (&inp.batch_id, Type::UUID),
                    (&op.op_id, Type::UUID),
                ],
            )
            .await?;

        let ev = AuditEvent::new(actions::CORRECTED, "attendance_mark", mark_id)
            .change("mark", json!(from_s), json!(to_s))
            .change("student_id", Value::Null, json!(op.student_id.to_string()))
            .reason(reason_trim);
        audit(&req.tx, req, req.request_id, &ev).await?;

        if let Some(outbox_ev) = visible_event_on_correction(
            ctx.released_at.is_some(),
            register_id,
            op.student_id,
            mark_id,
            seq,
            current_eff,
            op.to_mark,
        ) {
            let oid = Uuid::from_u128(inp.batch_id.as_u128().wrapping_add((idx as u128 + 1) << 28));
            outbox_rows.push(OutboxNewRow::new(oid, outbox_ev));
        }

        applied.push(CorrectionApplied {
            op_id: op.op_id,
            correction_id: corr_id,
            effective_mark: to_s.to_string(),
        });
    }

    // A correction of a quiet register is quiet too.
    let quiet = !outbox_rows.is_empty()
        && req.tx.query_typed("SELECT quiet FROM registers WHERE id = $1", &[(&register_id, Type::UUID)]).await?.iter().any(|r| r.get(0));
    if !outbox_rows.is_empty() && !quiet {
        outbox::write(&req.tx, &outbox_rows).await?;
    }

    let revision = if !applied.is_empty() {
        let rev = ctx.revision + 1;
        req.tx
            .execute_typed(
                "UPDATE registers SET revision = $2 WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
                &[(&register_id, Type::UUID), (&rev, Type::INT4)],
            )
            .await?;
        rev
    } else {
        ctx.revision
    };

    let result = CorrectionResult {
        register: RegisterSummary {
            session_id: ctx.session.id,
            status: "submitted".into(),
            revision,
            submitted_at: ctx.submitted_at,
            released_at: ctx.released_at,
        },
        applied,
        rejected,
        received_at: inp.now,
        replayed: false,
    };

    let resp_json = correction_result_to_json(&result);
    req.tx
        .execute_typed(
            "INSERT INTO register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_at, received_by) \
             VALUES ((SELECT app.current_school_id()), $1, $2, 'corrections', $3, $4, $5, $6)",
            &[
                (&inp.batch_id, Type::UUID),
                (&ctx.session.id, Type::UUID),
                (&hash, Type::BYTEA),
                (&resp_json, Type::JSONB),
                (&inp.now, Type::TIMESTAMPTZ),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;

    Ok(result)
}

// ---------------------------------------------------------------------------------------------
// US4: Outstanding registers, reminders, correction history, pupil attendance (T114, T115, T120)

#[derive(Clone, Debug)]
pub struct OutstandingItem {
    pub session: SessionRefRow,
    pub scope: Scope,
    pub status: RegisterState,
    pub due_at: DateTime<Utc>,
    pub overdue: bool,
    pub teacher_id: Option<Uuid>,
    pub teacher_name: String,
    pub cover: bool,
    pub last_reminded_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug)]
pub struct OutstandingPage {
    pub items: Vec<OutstandingItem>,
    pub expected_total: i64,
    pub submitted_on_time_total: i64,
    /// Expected, unsubmitted registers strictly past their deadline in the window and filters
    /// (027 FR-003): the one overdue count, whatever the page lists.
    pub overdue_total: i64,
    /// Of those, the ones with a reminder already sent (027 FR-004).
    pub reminded_total: i64,
    pub has_more: bool,
}

/// Days before today the office's overdue window starts (027 FR-003): Home, Today and the late
/// registers page all count `[today - 6, today + 1)`.
pub const OVERDUE_LOOKBACK_DAYS: i64 = 6;

/// The one definition of an overdue register (027 FR-003, research R10): expected (so neither
/// cancelled nor withdrawn, per `app.expected_registers`), not submitted, and strictly past the
/// per-session grace or the daily cutoff. Aliases `e` (expected_registers) and `r` (registers) must
/// be in scope; `now_param` is the placeholder of the clock, for example `$2`.
pub fn overdue_clause(now_param: &str) -> String {
    format!("(coalesce(r.status::text, 'in_progress') <> 'submitted' AND e.due_at < {now_param})")
}

#[allow(clippy::too_many_arguments)]
pub async fn outstanding(
    tx: &impl GenericClient,
    from: NaiveDate,
    to: NaiveDate,
    group_id: Option<Uuid>,
    staff_id: Option<Uuid>,
    now: DateTime<Utc>,
    limit: i64,
    offset: i64,
) -> Result<OutstandingPage> {
    outstanding_scoped(tx, from, to, group_id, staff_id, now, limit, offset, false).await
}

/// The late registers page (027 US1): only the overdue ones, the same rows `outstanding` marks overdue.
#[allow(clippy::too_many_arguments)]
pub async fn overdue(
    tx: &impl GenericClient,
    from: NaiveDate,
    to: NaiveDate,
    group_id: Option<Uuid>,
    staff_id: Option<Uuid>,
    now: DateTime<Utc>,
    limit: i64,
    offset: i64,
) -> Result<OutstandingPage> {
    outstanding_scoped(tx, from, to, group_id, staff_id, now, limit, offset, true).await
}

#[allow(clippy::too_many_arguments)]
async fn outstanding_scoped(
    tx: &impl GenericClient,
    from: NaiveDate,
    to: NaiveDate,
    group_id: Option<Uuid>,
    staff_id: Option<Uuid>,
    now: DateTime<Utc>,
    limit: i64,
    offset: i64,
    only_overdue: bool,
) -> Result<OutstandingPage> {
    let limit = limit.clamp(1, 200);
    let offset = offset.max(0);
    let fetch = limit + 1;

    let totals_rows = tx
        .query_typed(
            &format!(
                "SELECT count(*), \
                        count(*) FILTER (WHERE r.status = 'submitted' AND r.submitted_at <= r.due_at), \
                        count(*) FILTER (WHERE {overdue}), \
                        count(*) FILTER (WHERE {overdue} AND EXISTS ( \
                            SELECT 1 FROM attendance_outbox o \
                             WHERE o.school_id = s.school_id AND o.kind = 'register.reminder' \
                               AND o.payload ->> 'session_id' = s.id::text)) \
                   FROM app.expected_registers($1, $2) e \
                   JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
                   JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
                   LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
                  WHERE ($3::uuid IS NULL OR e.group_id = $3) \
                    AND ($4::uuid IS NULL OR sor.staff_id = $4)",
                overdue = overdue_clause("$5")
            ),
            &[
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&group_id, Type::UUID),
                (&staff_id, Type::UUID),
                (&now, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    let totals = &totals_rows[0];

    let rows = tx
        .query_typed(
            "SELECT e.session_id, e.group_id, g.label, e.register_date, s.start_time, s.end_time, \
                    s.room_id, rm.name, s.status::text, e.scope::text, e.due_at, \
                    r.status::text, \
                    EXISTS (SELECT 1 FROM attendance_marks m WHERE m.school_id = s.school_id AND m.register_id = r.id AND m.mark IS NOT NULL), \
                    sor.staff_id, tp.name_ar, tp.name_latin, (sor.source = 'cover'), \
                    (SELECT max(o.created_at) FROM attendance_outbox o \
                      WHERE o.school_id = s.school_id AND o.kind = 'register.reminder' \
                        AND o.payload ->> 'session_id' = s.id::text) \
               FROM app.expected_registers($1, $2) e \
               JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = e.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
               LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = sor.staff_id \
               LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
               LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
              WHERE coalesce(r.status::text, 'in_progress') <> 'submitted' \
                AND ($3::uuid IS NULL OR e.group_id = $3) \
                AND ($4::uuid IS NULL OR sor.staff_id = $4) \
                AND (NOT $8::bool OR e.due_at < $5) \
              ORDER BY (e.due_at < $5) DESC, e.register_date DESC, g.label, s.start_time, e.session_id \
              LIMIT $6 OFFSET $7",
            &[
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&group_id, Type::UUID),
                (&staff_id, Type::UUID),
                (&now, Type::TIMESTAMPTZ),
                (&fetch, Type::INT8),
                (&offset, Type::INT8),
                (&only_overdue, Type::BOOL),
            ],
        )
        .await?;

    let has_more = rows.len() as i64 > limit;
    let items = rows
        .iter()
        .take(limit as usize)
        .map(|r| {
            let due_at: DateTime<Utc> = r.try_get(10)?;
            let status_raw: Option<String> = r.try_get(11)?;
            let has_any_mark: bool = r.try_get(12)?;
            Ok(OutstandingItem {
                session: SessionRefRow {
                    id: r.try_get(0)?,
                    group_id: r.try_get(1)?,
                    group_label: r.try_get(2)?,
                    session_date: r.try_get(3)?,
                    start_time: r.try_get(4)?,
                    end_time: r.try_get(5)?,
                    room_id: r.try_get(6)?,
                    room_name: r.try_get(7)?,
                    status: r.try_get(8)?,
                },
                scope: parse_scope(&r.try_get::<_, String>(9)?)?,
                status: register_state(status_raw.as_deref().and_then(RegisterStatus::parse), usize::from(has_any_mark)),
                due_at,
                overdue: due_at < now,
                teacher_id: r.try_get(13)?,
                teacher_name: display_name(r.try_get(14)?, r.try_get(15)?),
                cover: r.try_get(16)?,
                last_reminded_at: r.try_get(17)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(OutstandingPage {
        items,
        expected_total: totals.try_get(0)?,
        submitted_on_time_total: totals.try_get(1)?,
        overdue_total: totals.try_get(2)?,
        reminded_total: totals.try_get(3)?,
        has_more,
    })
}

/// The register state of one expected register of a date range, for the office's session rows
/// (027 FR-008): keyed by its anchor session, and by group and date for a daily register.
#[derive(Clone, Debug)]
pub struct DayRegisterState {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub scope: Scope,
    pub state: RegisterState,
    /// Strictly past its deadline and not submitted: the same test as [`overdue_clause`].
    pub overdue: bool,
}

/// The expected registers of `[from, to)` with their state (no teacher join, so a session without a
/// teacher still shows its register).
pub async fn day_states(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, now: DateTime<Utc>) -> Result<Vec<DayRegisterState>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT e.session_id, e.group_id, e.register_date, e.scope::text, r.status::text, \
                        EXISTS (SELECT 1 FROM attendance_marks m WHERE m.school_id = r.school_id AND m.register_id = r.id AND m.mark IS NOT NULL), \
                        {overdue} \
                   FROM app.expected_registers($1, $2) e \
                   LEFT JOIN registers r ON r.school_id = (SELECT app.current_school_id()) AND r.session_id = e.session_id",
                overdue = overdue_clause("$3")
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let status: Option<String> = r.try_get(4)?;
            let marked: bool = r.try_get(5)?;
            Ok(DayRegisterState {
                session_id: r.try_get(0)?,
                group_id: r.try_get(1)?,
                date: r.try_get(2)?,
                scope: parse_scope(&r.try_get::<_, String>(3)?)?,
                state: register_state(status.as_deref().and_then(RegisterStatus::parse), usize::from(marked)),
                overdue: r.try_get(6)?,
            })
        })
        .collect()
}

/// Sends a reminder for an unsubmitted register (max 1 per UTC clock hour via `dedupe_key`).
pub async fn remind(
    req: &Request<'_>,
    session_id: Uuid,
    outbox_id: Uuid,
    now: DateTime<Utc>,
) -> std::result::Result<DateTime<Utc>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT s.status::text, r.status::text \
               FROM sessions s \
               LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.status <> 'withdrawn'",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let s_status: String = r.try_get(0)?;
    if s_status == "cancelled" {
        return Err(Refusal::SessionCancelled);
    }
    if r.try_get::<_, Option<String>>(1)?.as_deref() == Some("submitted") {
        return Err(Refusal::RegisterSubmitted(RegisterSummary {
            session_id,
            status: "submitted".into(),
            revision: 0,
            submitted_at: None,
            released_at: None,
        }));
    }

    let paper = req
        .tx
        .query_typed(
            "SELECT 1 FROM app.session_teacher_of_record sor \
               JOIN staff st ON st.school_id = sor.school_id AND st.id = sor.staff_id \
              WHERE sor.school_id = (SELECT app.current_school_id()) AND sor.session_id = $1 \
                AND (SELECT m.on_paper FROM staff_work_marks m WHERE m.school_id = st.school_id AND m.person_id = st.person_id \
                      ORDER BY m.set_at DESC, m.id DESC LIMIT 1)",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    if !paper.is_empty() {
        return Err(Refusal::PaperTeacher);
    }

    let ev = Event::register_reminder(session_id, now);
    let key = ev.dedupe_key.clone();
    let written = outbox::write(&req.tx, &[OutboxNewRow::new(outbox_id, ev)]).await?;
    if written.is_empty() {
        let first = outbox::created_at_of(&req.tx, &key).await?.unwrap_or(now);
        return Err(Refusal::RateLimited(first));
    }
    let audit_ev = AuditEvent::new(actions::REMINDED, "session", session_id);
    audit(&req.tx, req, req.request_id, &audit_ev).await?;
    Ok(now)
}

#[derive(Clone, Debug)]
pub struct CorrectionHistoryItem {
    pub correction_id: Uuid,
    pub student_id: Uuid,
    pub student_name: String,
    pub submitted_mark: Option<String>,
    pub from_mark: Option<String>,
    pub to_mark: String,
    pub reason: String,
    pub corrected_by: String,
    pub corrected_at: DateTime<Utc>,
}

pub async fn history(tx: &impl GenericClient, session_id: Uuid) -> Result<Vec<CorrectionHistoryItem>> {
    let rows = tx
        .query_typed(
            "SELECT c.id, c.student_id, sp.name_ar, sp.name_latin, \
                    m.mark::text, c.from_mark::text, c.to_mark::text, c.reason, \
                    ap.name_ar, ap.name_latin, c.corrected_at \
               FROM registers r \
               JOIN attendance_corrections c ON c.school_id = r.school_id AND c.register_id = r.id \
               JOIN attendance_marks m ON m.school_id = c.school_id AND m.id = c.mark_id \
               JOIN students st ON st.school_id = c.school_id AND st.id = c.student_id \
               JOIN persons sp ON sp.school_id = st.school_id AND sp.id = st.person_id \
               JOIN memberships am ON am.school_id = c.school_id AND am.id = c.corrected_by \
               JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id \
              WHERE r.school_id = (SELECT app.current_school_id()) AND r.session_id = $1 \
              ORDER BY c.corrected_at ASC, c.seq ASC, c.id ASC",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(CorrectionHistoryItem {
                correction_id: r.try_get(0)?,
                student_id: r.try_get(1)?,
                student_name: display_name(r.try_get(2)?, r.try_get(3)?),
                submitted_mark: r.try_get(4)?,
                from_mark: r.try_get(5)?,
                to_mark: r.try_get(6)?,
                reason: r.try_get(7)?,
                corrected_by: display_name(r.try_get(8)?, r.try_get(9)?),
                corrected_at: r.try_get(10)?,
            })
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct StudentAttendanceEntry {
    pub register_date: NaiveDate,
    pub scope: Scope,
    pub session: SessionRefRow,
    pub mark: String,
    pub submitted_mark: String,
    pub corrected: bool,
    pub released_at: Option<DateTime<Utc>>,
    pub corrections: Vec<CorrectionHistoryItem>,
}

#[derive(Clone, Debug)]
pub struct StudentAttendanceView {
    pub student_id: Uuid,
    pub student_name: String,
    pub entries: Vec<StudentAttendanceEntry>,
}

/// One pupil's effective attendance over `[from, to)` for staff (includes unreleased + corrections).
pub async fn student_attendance(
    tx: &impl GenericClient,
    student_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Option<StudentAttendanceView>> {
    let st_rows = tx
        .query_typed(
            "SELECT st.id, p.name_ar, p.name_latin \
               FROM students st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE st.school_id = (SELECT app.current_school_id()) AND st.id = $1",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    let Some(sr) = st_rows.first() else {
        return Ok(None);
    };
    let student_name = display_name(sr.try_get(1)?, sr.try_get(2)?);

    let rows = tx
        .query_typed(
            "SELECT e.register_date, e.scope::text, e.session_id, e.group_id, g.label, \
                    s.start_time, s.end_time, s.room_id, rm.name, s.status::text, \
                    e.effective_mark::text, e.submitted_mark::text, e.corrected, e.released_at, e.mark_id \
               FROM student_attendance_effective e \
               JOIN sessions s ON s.school_id = e.school_id AND s.id = e.session_id \
               JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
              WHERE e.school_id = (SELECT app.current_school_id()) AND e.student_id = $1 \
                AND e.register_date >= $2 AND e.register_date < $3 \
              ORDER BY e.register_date DESC, s.start_time DESC, e.session_id",
            &[(&student_id, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;

    let corr_rows = tx
        .query_typed(
            "SELECT c.mark_id, c.id, m.mark::text, c.from_mark::text, c.to_mark::text, c.reason, \
                    ap.name_ar, ap.name_latin, c.corrected_at \
               FROM attendance_corrections c \
               JOIN attendance_marks m ON m.school_id = c.school_id AND m.id = c.mark_id \
               JOIN registers r ON r.school_id = c.school_id AND r.id = c.register_id \
               JOIN memberships am ON am.school_id = c.school_id AND am.id = c.corrected_by \
               JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id \
              WHERE c.school_id = (SELECT app.current_school_id()) AND c.student_id = $1 \
                AND r.register_date >= $2 AND r.register_date < $3 \
              ORDER BY c.seq ASC",
            &[(&student_id, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;

    let mut corrs_by_mark: HashMap<Uuid, Vec<CorrectionHistoryItem>> = HashMap::new();
    for cr in &corr_rows {
        let mid: Uuid = cr.try_get(0)?;
        corrs_by_mark.entry(mid).or_default().push(CorrectionHistoryItem {
            correction_id: cr.try_get(1)?,
            student_id,
            student_name: student_name.clone(),
            submitted_mark: cr.try_get(2)?,
            from_mark: cr.try_get(3)?,
            to_mark: cr.try_get(4)?,
            reason: cr.try_get(5)?,
            corrected_by: display_name(cr.try_get(6)?, cr.try_get(7)?),
            corrected_at: cr.try_get(8)?,
        });
    }

    let entries = rows
        .iter()
        .map(|r| {
            let mark_id: Uuid = r.try_get(14)?;
            Ok(StudentAttendanceEntry {
                register_date: r.try_get(0)?,
                scope: parse_scope(&r.try_get::<_, String>(1)?)?,
                session: SessionRefRow {
                    id: r.try_get(2)?,
                    group_id: r.try_get(3)?,
                    group_label: r.try_get(4)?,
                    session_date: r.try_get(0)?,
                    start_time: r.try_get(5)?,
                    end_time: r.try_get(6)?,
                    room_id: r.try_get(7)?,
                    room_name: r.try_get(8)?,
                    status: r.try_get(9)?,
                },
                mark: r.try_get(10)?,
                submitted_mark: r.try_get(11)?,
                corrected: r.try_get(12)?,
                released_at: r.try_get(13)?,
                corrections: corrs_by_mark.remove(&mark_id).unwrap_or_default(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(Some(StudentAttendanceView { student_id, student_name, entries }))
}

// ---------------------------------------------------------------------------------------------
// US5: Manual release, release queue and family reads (T126, T131; FR-022, FR-023)

#[derive(Clone, Debug)]
pub struct AwaitingReleaseItem {
    pub session: SessionRefRow,
    pub scope: Scope,
    pub submitted_at: DateTime<Utc>,
    pub present: i64,
    pub absent: i64,
    pub late: i64,
    pub excused: i64,
}

pub async fn awaiting_release(
    tx: &impl GenericClient,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> Result<Vec<AwaitingReleaseItem>> {
    let rows = tx
        .query_typed(
            "SELECT r.session_id, r.group_id, g.label, r.register_date, s.start_time, s.end_time, \
                    s.room_id, rm.name, s.status::text, r.scope::text, r.submitted_at, \
                    count(*) FILTER (WHERE e.effective_mark = 'present'), \
                    count(*) FILTER (WHERE e.effective_mark = 'absent'), \
                    count(*) FILTER (WHERE e.effective_mark = 'late'), \
                    count(*) FILTER (WHERE e.effective_mark = 'excused') \
               FROM registers r \
               JOIN sessions s ON s.school_id = r.school_id AND s.id = r.session_id AND s.status NOT IN ('cancelled', 'withdrawn') \
               JOIN groups g ON g.school_id = r.school_id AND g.id = r.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               LEFT JOIN student_attendance_effective e ON e.school_id = r.school_id AND e.register_id = r.id \
              WHERE r.school_id = (SELECT app.current_school_id()) \
                AND r.status = 'submitted' AND r.released_at IS NULL \
                AND ($1::date IS NULL OR r.register_date >= $1) \
                AND ($2::date IS NULL OR r.register_date < $2) \
              GROUP BY r.id, g.label, s.start_time, s.end_time, s.room_id, rm.name, s.status \
              ORDER BY r.register_date DESC, s.start_time DESC, r.id",
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(AwaitingReleaseItem {
                session: SessionRefRow {
                    id: r.try_get(0)?,
                    group_id: r.try_get(1)?,
                    group_label: r.try_get(2)?,
                    session_date: r.try_get(3)?,
                    start_time: r.try_get(4)?,
                    end_time: r.try_get(5)?,
                    room_id: r.try_get(6)?,
                    room_name: r.try_get(7)?,
                    status: r.try_get(8)?,
                },
                scope: parse_scope(&r.try_get::<_, String>(9)?)?,
                submitted_at: r.try_get(10)?,
                present: r.try_get(11)?,
                absent: r.try_get(12)?,
                late: r.try_get(13)?,
                excused: r.try_get(14)?,
            })
        })
        .collect()
}

/// Releases a submitted register manually (idempotent, never undone, emits `attendance.visible`).
pub async fn release(
    req: &Request<'_>,
    session_id: Uuid,
    outbox_seed: Uuid,
    now: DateTime<Utc>,
) -> std::result::Result<RegisterSummary, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT id, status::text, revision, submitted_at, released_at, quiet \
               FROM registers \
              WHERE school_id = (SELECT app.current_school_id()) AND session_id = $1 FOR UPDATE",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::RegisterNotSubmitted);
    };
    let register_id: Uuid = r.try_get(0)?;
    let status: String = r.try_get(1)?;
    let revision: i32 = r.try_get(2)?;
    let submitted_at: Option<DateTime<Utc>> = r.try_get(3)?;
    let released_at: Option<DateTime<Utc>> = r.try_get(4)?;
    if status != "submitted" {
        return Err(Refusal::RegisterNotSubmitted);
    }
    if let Some(already) = released_at {
        return Ok(RegisterSummary {
            session_id,
            status,
            revision,
            submitted_at,
            released_at: Some(already),
        });
    }

    req.tx
        .execute_typed(
            "UPDATE registers SET released_at = $2, release_kind = 'manual', released_by = $3 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&register_id, Type::UUID), (&now, Type::TIMESTAMPTZ), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;

    let ev = AuditEvent::new(actions::RELEASED, "register", register_id)
        .change("release_kind", Value::Null, json!("manual"));
    audit(&req.tx, req, req.request_id, &ev).await?;

    let eff_rows = req
        .tx
        .query_typed(
            "SELECT student_id, mark_id, effective_mark::text \
               FROM student_attendance_effective \
              WHERE school_id = (SELECT app.current_school_id()) AND register_id = $1",
            &[(&register_id, Type::UUID)],
        )
        .await?;
    let mut pairs = Vec::with_capacity(eff_rows.len());
    for er in &eff_rows {
        let sid: Uuid = er.try_get(0)?;
        let mid: Uuid = er.try_get(1)?;
        let mk = parse_mark(&er.try_get::<_, String>(2)?)?;
        pairs.push((sid, mid, mk));
    }
    let outbox_rows: Vec<OutboxNewRow> = visible_events_on_release(register_id, &pairs)
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            let oid = Uuid::from_u128(outbox_seed.as_u128().wrapping_add((i as u128 + 1) << 16));
            OutboxNewRow::new(oid, e)
        })
        .collect();
    if !r.try_get::<_, bool>(5)? {
        outbox::write(&req.tx, &outbox_rows).await?;
    }

    Ok(RegisterSummary {
        session_id,
        status,
        revision,
        submitted_at,
        released_at: Some(now),
    })
}

#[derive(Clone, Debug)]
pub struct FamilyEntry {
    pub register_date: NaiveDate,
    pub scope: Scope,
    pub group_label: String,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub mark: Mark,
    pub corrected: bool,
}

#[derive(Clone, Debug)]
pub struct FamilyAttendanceView {
    pub student_id: Uuid,
    pub student_name: String,
    pub labels: MarkLabels,
    pub entries: Vec<FamilyEntry>,
}

/// Released attendance of one student for a guardian or the student themselves (never returns
/// unreleased marks, reasons, teachers or other pupils; FR-022).
pub async fn family_attendance(
    tx: &impl GenericClient,
    student_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Option<FamilyAttendanceView>> {
    let st_rows = tx
        .query_typed(
            "SELECT st.id, p.name_ar, p.name_latin \
               FROM students st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE st.school_id = (SELECT app.current_school_id()) AND st.id = $1",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    let Some(sr) = st_rows.first() else {
        return Ok(None);
    };
    let student_name = display_name(sr.try_get(1)?, sr.try_get(2)?);
    let stored = attendance_settings::get(tx).await?;

    let rows = tx
        .query_typed(
            "SELECT e.register_date, e.scope::text, g.label, s.start_time, s.end_time, \
                    e.effective_mark::text, e.corrected \
               FROM student_attendance_effective e \
               JOIN sessions s ON s.school_id = e.school_id AND s.id = e.session_id \
               JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
              WHERE e.school_id = (SELECT app.current_school_id()) \
                AND e.student_id = $1 AND e.released_at IS NOT NULL \
                AND e.register_date >= $2 AND e.register_date < $3 \
              ORDER BY e.register_date DESC, s.start_time DESC, e.session_id",
            &[(&student_id, Type::UUID), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;

    let entries = rows
        .iter()
        .map(|r| {
            let scope = parse_scope(&r.try_get::<_, String>(1)?)?;
            let (start_time, end_time) = if scope == Scope::Day {
                (None, None)
            } else {
                (Some(r.try_get(3)?), Some(r.try_get(4)?))
            };
            Ok(FamilyEntry {
                register_date: r.try_get(0)?,
                scope,
                group_label: r.try_get(2)?,
                start_time,
                end_time,
                mark: parse_mark(&r.try_get::<_, String>(5)?)?,
                corrected: r.try_get(6)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(Some(FamilyAttendanceView {
        student_id,
        student_name,
        labels: stored.settings.mark_labels,
        entries,
    }))
}

/// Finds the student record belonging to `person_id` (for `getMyAttendance`).
pub async fn student_id_for_person(tx: &impl GenericClient, person_id: Uuid) -> Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT id FROM students WHERE school_id = (SELECT app.current_school_id()) AND person_id = $1 LIMIT 1",
            &[(&person_id, Type::UUID)],
        )
        .await?;
    rows.first().map(|r| Ok(r.try_get(0)?)).transpose()
}

// ---------------------------------------------------------------------------------------------
// Today's marks across the school (012 T023, research R7): the director home's attendance block
// ---------------------------------------------------------------------------------------------

/// The CTEs of today's marks, shared by [`today_marks`] and the director home statement
/// (`crate::homes`): `$1` is the school's date, `$2` the current instant. `today_marks` counts the
/// effective mark (corrections applied) of every submitted register of the day; `today_expected`
/// counts the enrolled pupils of the day's expected registers whose session has started. Both stay in
/// the request's school through `app.current_school_id()` and row-level security.
pub(crate) const TODAY_MARKS_CTE: &str = "\
    today_marks AS ( \
        SELECT count(*) FILTER (WHERE x.effective_mark = 'present') AS present, \
               count(*) FILTER (WHERE x.effective_mark = 'absent') AS absent, \
               count(*) FILTER (WHERE x.effective_mark = 'late') AS late, \
               count(*) FILTER (WHERE x.effective_mark = 'excused') AS excused \
          FROM student_attendance_effective x \
         WHERE x.school_id = (SELECT app.current_school_id()) AND x.register_date = $1), \
    today_expected AS ( \
        SELECT count(*) AS expected \
          FROM app.expected_registers($1, $1 + 1) e \
          JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
          JOIN schools sc ON sc.id = s.school_id \
          JOIN group_enrolments ge ON ge.school_id = s.school_id AND ge.group_id = e.group_id \
                                  AND ge.starts_on <= $1 AND (ge.ends_on IS NULL OR $1 < ge.ends_on) \
          JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled' \
         WHERE (s.session_date + s.start_time) AT TIME ZONE sc.timezone <= $2)";

/// Today's attendance across the school: each mark's count and the pupils expected so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TodayMarks {
    pub present: i64,
    pub absent: i64,
    pub late: i64,
    pub excused: i64,
    pub expected: i64,
}

impl TodayMarks {
    pub fn marked(&self) -> i64 {
        self.present + self.absent + self.late + self.excused
    }
}

/// Today's marks of the request's school (`today` is the school's date). Office homes only: the
/// caller checks the role, the database keeps it inside the school.
pub async fn today_marks(tx: &impl GenericClient, today: NaiveDate, now: DateTime<Utc>) -> Result<TodayMarks> {
    let sql = format!(
        "WITH {TODAY_MARKS_CTE} \
         SELECT m.present, m.absent, m.late, m.excused, e.expected FROM today_marks m, today_expected e"
    );
    let row = tx.query_typed(&sql, &[(&today, Type::DATE), (&now, Type::TIMESTAMPTZ)]).await?;
    let r = &row[0];
    Ok(TodayMarks { present: r.try_get(0)?, absent: r.try_get(1)?, late: r.try_get(2)?, excused: r.try_get(3)?, expected: r.try_get(4)? })
}
