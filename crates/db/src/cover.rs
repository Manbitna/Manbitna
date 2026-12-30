//! The cover desk (feature 004 US2 T070, T072, T078; data-model.md `Cover decision`,
//! `Cover assignment`; research R7 to R11).
//!
//! - [`desk`]: sessions affected by absences on a date, ordered undecided first.
//! - [`options`]: one query over staff, availability, overlapping sessions and absences, classified
//!   by `domain::cover::classify` into `free`, `override` and `blocked`.
//! - [`decide`]: optimistic concurrency on `expected_decision_id`, immediate publishing, external
//!   substitute invitation for the cover window (`db::invitations::create`), optional
//!   `cover_announcements` grant (`db::grants::create`, `GrantRoute::CoverDesk`), 003
//!   `db::sessions::cancel` / `reinstate` through the real `RegisterMarks`, audit (`cover.decided`
//!   / `cover.changed`) and outbox (`cover.decided`) in one transaction.
//! - [`history`]: every decision for a session, newest first.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use domain::absence::{AbsenceStatus, DeskState};
use domain::auth::invitation_expires_at;
use domain::cover::{
    BlockedReason, CandidateInput, CoverError, DecisionKind, Eligibility, EndCause, OverrideFlag,
    check_expected_decision, classify, validate_decision,
};
use domain::events::Event;
use domain::{GrantRoute, Permission, Role};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::absences::{AffectedSession, DecisionSummary};
use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::grants::{NewGrant, create as create_grant, revoke as revoke_grant};
use crate::invitations::{NewInvitation, create as create_invitation};
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::persons::set_person_email;
use crate::registers::RegisterMarks;
use crate::staff::directory::TEACHING;
use crate::sessions::{CancelReason, cancel as cancel_session, reinstate as reinstate_session};
use crate::timetable::Refusal as TimetableRefusal;
use crate::{Error, Result};

/// The audit actions of the cover desk. `cover.changed` needs a reason.
pub mod actions {
    pub const DECIDED: &str = "cover.decided";
    /// Needs a reason: a decision that replaces another, including the removal of a substitute.
    pub const CHANGED: &str = "cover.changed";

    pub const ALL: [&str; 2] = [DECIDED, CHANGED];
}

/// Why a cover decision was refused.
#[derive(Debug)]
pub enum Refusal {
    NotFound,
    /// Cancelling from the desk is the direction's (038 FR-048).
    Forbidden,
    AbsenceStatusInvalid,
    CoverConflict(Option<DecisionSummary>),
    SessionHasMarks,
    SessionNotEditable,
    Invalid(CoverError),
    InviteError(String),
    GrantError(String),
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

fn parse_override_flags(raw: Option<Vec<String>>) -> Vec<OverrideFlag> {
    raw.unwrap_or_default()
        .into_iter()
        .filter_map(|s| OverrideFlag::parse(&s))
        .collect()
}

/// A session header returned with [`CoverOptions`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub status: String,
    pub absence_id: Option<Uuid>,
    pub absent_staff_id: Option<Uuid>,
    pub absence_status: Option<AbsenceStatus>,
}

/// One staff candidate classified for a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRow {
    pub staff_id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    pub kind: String,
    pub has_account: bool,
    /// A teacher (018 FR-002); the other employees come after them (FR-006).
    pub teaching: bool,
    pub override_flags: Vec<OverrideFlag>,
    pub blocked_reasons: Vec<BlockedReason>,
}

/// Candidates grouped by eligibility (`getCoverOptions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverOptions {
    pub session: SessionInfo,
    pub current_decision: Option<DecisionSummary>,
    /// The session has started: a decision needs a dated reason (FR-011).
    pub late: bool,
    pub free: Vec<CandidateRow>,
    pub override_list: Vec<CandidateRow>,
    pub blocked: Vec<CandidateRow>,
}

impl CoverOptions {
    /// [`decide`] will ask for `change_reason` (FR-011).
    pub fn change_reason_required(&self) -> bool {
        self.late || self.current_decision.is_some()
    }
}

/// Input to [`decide`].
#[derive(Clone, Debug)]
pub struct DecideInput<'a> {
    pub decision_id: Uuid,
    pub assignment_id: Uuid,
    pub outbox_id: Uuid,
    pub invitation_id: Uuid,
    pub membership_id: Uuid,
    pub grant_id: Uuid,
    pub token_hash: [u8; 32],
    pub session_id: Uuid,
    pub absence_id: Uuid,
    pub expected_decision_id: Option<Uuid>,
    pub kind: DecisionKind,
    pub substitute_staff_id: Option<Uuid>,
    pub override_reason: Option<&'a str>,
    pub note: Option<&'a str>,
    pub change_reason: Option<&'a str>,
    pub invite_email: Option<&'a str>,
    pub allow_announcements: bool,
    pub now: DateTime<Utc>,
}

const SELECT_DECISION: &str = "\
    SELECT d.id, d.session_id, d.absence_id, d.kind::text, d.note, d.change_reason, d.late, \
           dp.name_ar, dp.name_latin, d.decided_at, \
           ca.substitute_staff_id, subp.name_ar, subp.name_latin, \
           ca.override_flags::text[], ca.override_reason, (ca.invitation_id IS NOT NULL), \
           d.superseded_at, d.end_cause::text \
      FROM cover_decisions d \
      JOIN memberships dm ON dm.school_id = d.school_id AND dm.id = d.decided_by \
      JOIN persons dp ON dp.school_id = dm.school_id AND dp.id = dm.person_id \
      LEFT JOIN cover_assignments ca ON ca.school_id = d.school_id AND ca.decision_id = d.id \
      LEFT JOIN staff subst ON subst.school_id = ca.school_id AND subst.id = ca.substitute_staff_id \
      LEFT JOIN persons subp ON subp.school_id = subst.school_id AND subp.id = subst.person_id \
     WHERE d.school_id = (SELECT app.current_school_id())";

fn decision_of(r: &tokio_postgres::Row) -> Result<DecisionSummary> {
    let kind_s: String = r.try_get(3)?;
    let kind = DecisionKind::parse(&kind_s)
        .ok_or_else(|| Error::Data(format!("unknown decision kind `{kind_s}`")))?;
    let sub_id: Option<Uuid> = r.try_get(10)?;
    let sub_name = sub_id.map(|_| display_name(r.try_get(11).ok().flatten(), r.try_get(12).ok().flatten()));
    let end_cause_s: Option<String> = r.try_get(17)?;
    Ok(DecisionSummary {
        id: r.try_get(0)?,
        session_id: r.try_get(1)?,
        absence_id: r.try_get(2)?,
        kind,
        note: r.try_get(4)?,
        change_reason: r.try_get(5)?,
        late: r.try_get(6)?,
        decided_by_name: display_name(r.try_get(7)?, r.try_get(8)?),
        decided_at: r.try_get(9)?,
        substitute_staff_id: sub_id,
        substitute_name: sub_name,
        override_flags: parse_override_flags(r.try_get(13)?),
        override_reason: r.try_get(14)?,
        invited: r.try_get::<_, Option<bool>>(15)?.unwrap_or(false),
        superseded_at: r.try_get(16)?,
        end_cause: end_cause_s.as_deref().and_then(EndCause::parse),
    })
}

async fn current_decision_summary(tx: &impl GenericClient, session_id: Uuid) -> Result<Option<DecisionSummary>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT_DECISION} AND d.session_id = $1 AND d.superseded_at IS NULL LIMIT 1"),
            &[(&session_id, Type::UUID)],
        )
        .await?;
    rows.first().map(decision_of).transpose()
}

/// Every decision on `session_id`, newest first (`getCoverHistory`).
pub async fn history(tx: &impl GenericClient, session_id: Uuid) -> Result<Vec<DecisionSummary>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT_DECISION} AND d.session_id = $1 ORDER BY d.decided_at DESC, d.id DESC"),
            &[(&session_id, Type::UUID)],
        )
        .await?;
    rows.iter().map(decision_of).collect()
}

/// The cover desk for `date` (undecided first, research R8, FR-005).
pub async fn desk(tx: &impl GenericClient, date: NaiveDate) -> Result<Vec<AffectedSession>> {
    let rows = tx
        .query_typed(
            "SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, \
                    s.status::text, s.room_id, rm.name, \
                    a.id, a.status::text, a.staff_id, ap.name_ar, ap.name_latin, \
                    CASE WHEN d.id IS NOT NULL THEN d.kind::text \
                         WHEN a.status = 'confirmed' THEN 'pending' \
                         ELSE 'pending_confirmation' END AS state, \
                    d.id, d.kind::text, d.note, d.change_reason, d.late, dp.name_ar, dp.name_latin, d.decided_at, \
                    ca.substitute_staff_id, subp.name_ar, subp.name_latin, \
                    ca.override_flags::text[], ca.override_reason, (ca.invitation_id IS NOT NULL), \
                    d.superseded_at, d.end_cause::text \
               FROM teacher_absences a \
               JOIN schools sc ON sc.id = a.school_id \
               JOIN staff ast ON ast.school_id = a.school_id AND ast.id = a.staff_id \
               JOIN persons ap ON ap.school_id = ast.school_id AND ap.id = ast.person_id \
               JOIN sessions s ON s.school_id = a.school_id AND s.session_date = $1 \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
               LEFT JOIN cover_decisions d \
                      ON d.school_id = s.school_id AND d.session_id = s.id \
                     AND d.absence_id = a.id AND d.superseded_at IS NULL \
               LEFT JOIN memberships dm ON dm.school_id = d.school_id AND dm.id = d.decided_by \
               LEFT JOIN persons dp ON dp.school_id = dm.school_id AND dp.id = dm.person_id \
               LEFT JOIN cover_assignments ca ON ca.school_id = d.school_id AND ca.decision_id = d.id \
               LEFT JOIN staff subst ON subst.school_id = ca.school_id AND subst.id = ca.substitute_staff_id \
               LEFT JOIN persons subp ON subp.school_id = subst.school_id AND subp.id = subst.person_id \
              WHERE a.school_id = (SELECT app.current_school_id()) \
                AND a.status <> 'withdrawn' \
                AND tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                              (s.session_date + s.end_time) AT TIME ZONE sc.timezone) \
                    && tstzrange(a.starts_at, a.ends_at) \
                AND ((tr.staff_id = a.staff_id AND s.status IN ('scheduled', 'changed')) OR d.id IS NOT NULL) \
              ORDER BY \
                CASE WHEN d.id IS NULL AND a.status = 'confirmed' THEN 0 \
                     WHEN d.id IS NULL THEN 1 \
                     WHEN d.kind = 'uncovered' THEN 2 \
                     WHEN d.kind = 'assigned' THEN 3 \
                     ELSE 4 END, \
                s.start_time, g.label, s.id",
            &[(&date, Type::DATE)],
        )
        .await?;

    rows.iter()
        .map(|r| {
            let abs_status_s: String = r.try_get(10)?;
            let absence_status = AbsenceStatus::parse(&abs_status_s)
                .ok_or_else(|| Error::Data(format!("unknown absence status `{abs_status_s}`")))?;
            let state_s: String = r.try_get(14)?;
            let state = DeskState::parse(&state_s)
                .ok_or_else(|| Error::Data(format!("unknown desk state `{state_s}`")))?;
            let decision_id: Option<Uuid> = r.try_get(15)?;
            let decision = if let Some(did) = decision_id {
                let kind_s: String = r.try_get(16)?;
                let kind = DecisionKind::parse(&kind_s)
                    .ok_or_else(|| Error::Data(format!("unknown decision kind `{kind_s}`")))?;
                let sub_id: Option<Uuid> = r.try_get(23)?;
                let sub_name = sub_id.map(|_| display_name(r.try_get(24).ok().flatten(), r.try_get(25).ok().flatten()));
                let end_cause_s: Option<String> = r.try_get(30)?;
                Some(DecisionSummary {
                    id: did,
                    session_id: r.try_get(0)?,
                    absence_id: r.try_get(9)?,
                    kind,
                    note: r.try_get(17)?,
                    change_reason: r.try_get(18)?,
                    late: r.try_get(19)?,
                    decided_by_name: display_name(r.try_get(20)?, r.try_get(21)?),
                    decided_at: r.try_get(22)?,
                    substitute_staff_id: sub_id,
                    substitute_name: sub_name,
                    override_flags: parse_override_flags(r.try_get(26)?),
                    override_reason: r.try_get(27)?,
                    invited: r.try_get::<_, Option<bool>>(28)?.unwrap_or(false),
                    superseded_at: r.try_get(29)?,
                    end_cause: end_cause_s.as_deref().and_then(EndCause::parse),
                })
            } else {
                None
            };
            Ok(AffectedSession {
                session_id: r.try_get(0)?,
                group_id: r.try_get(1)?,
                group_label: r.try_get(2)?,
                session_date: r.try_get(3)?,
                start_time: r.try_get(4)?,
                end_time: r.try_get(5)?,
                session_status: r.try_get(6)?,
                room_id: r.try_get(7)?,
                room_name: r.try_get(8)?,
                absence_id: r.try_get(9)?,
                absence_status,
                absent_staff_id: r.try_get(11)?,
                absent_staff_name: display_name(r.try_get(12)?, r.try_get(13)?),
                state,
                decision,
            })
        })
        .collect()
}

/// Cover options for `session_id` in two queries (session info + all candidates with flags, research R9, R16).
pub async fn options(tx: &impl GenericClient, session_id: Uuid, now: DateTime<Utc>) -> Result<Option<CoverOptions>> {
    let sess_rows = tx
        .query_typed(
            "SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, \
                    s.room_id, rm.name, s.status::text, \
                    ab.id, ab.staff_id, ab.status::text, \
                    ((s.session_date + s.start_time) AT TIME ZONE sc.timezone) < $2 \
               FROM sessions s \
               JOIN schools sc ON sc.id = s.school_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
               LEFT JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
               LEFT JOIN LATERAL ( \
                    SELECT a.id, a.staff_id, a.status FROM teacher_absences a \
                     WHERE a.school_id = s.school_id AND a.status <> 'withdrawn' \
                       AND tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                     (s.session_date + s.end_time) AT TIME ZONE sc.timezone) \
                           && tstzrange(a.starts_at, a.ends_at) \
                       AND (a.staff_id = tr.staff_id \
                            OR EXISTS (SELECT 1 FROM cover_decisions cd \
                                        WHERE cd.school_id = s.school_id AND cd.session_id = s.id \
                                          AND cd.absence_id = a.id AND cd.superseded_at IS NULL)) \
                     ORDER BY (a.status = 'confirmed') DESC, a.created_at DESC LIMIT 1 \
               ) ab ON true \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.status <> 'withdrawn'",
            &[(&session_id, Type::UUID), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let Some(sr) = sess_rows.first() else {
        return Ok(None);
    };
    let info = SessionInfo {
        id: sr.try_get(0)?,
        group_id: sr.try_get(1)?,
        group_label: sr.try_get(2)?,
        session_date: sr.try_get(3)?,
        start_time: sr.try_get(4)?,
        end_time: sr.try_get(5)?,
        room_id: sr.try_get(6)?,
        room_name: sr.try_get(7)?,
        status: sr.try_get(8)?,
        absence_id: sr.try_get(9)?,
        absent_staff_id: sr.try_get(10)?,
        absence_status: sr.try_get::<_, Option<String>>(11)?.as_deref().and_then(AbsenceStatus::parse),
    };
    let late: bool = sr.try_get(12)?;

    // ISO weekday: 1 = Monday .. 7 = Sunday (matches 003 staff_availability.weekday).
    let weekday = i16::try_from(info.session_date.weekday().number_from_monday()).unwrap_or(1);

    let cand_rows = tx
        .query_typed(
            &format!("WITH target AS ( \
                 SELECT s.school_id, s.id, s.session_date, s.start_time, s.end_time, \
                        tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                  (s.session_date + s.end_time) AT TIME ZONE sc.timezone) AS span \
                   FROM sessions s JOIN schools sc ON sc.id = s.school_id \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1) \
             SELECT st.id, st.person_id, p.name_ar, p.name_latin, st.kind::text, \
                    EXISTS (SELECT 1 FROM memberships m \
                             WHERE m.school_id = st.school_id AND m.person_id = st.person_id \
                               AND m.role = 'teacher' AND m.status = 'active' \
                               AND m.starts_on <= t.session_date AND (m.ends_on IS NULL OR t.session_date < m.ends_on)), \
                    (st.starts_on <= t.session_date AND (st.ends_on IS NULL OR t.session_date < st.ends_on)), \
                    EXISTS (SELECT 1 FROM teacher_absences b \
                             WHERE b.school_id = st.school_id AND b.staff_id = st.id AND b.status = 'confirmed' \
                               AND tstzrange(b.starts_at, b.ends_at) && t.span), \
                    EXISTS (SELECT 1 FROM sessions o \
                              JOIN app.session_teacher_of_record otr ON otr.school_id = o.school_id AND otr.session_id = o.id \
                             WHERE o.school_id = st.school_id AND o.id <> t.id \
                               AND o.session_date = t.session_date \
                               AND o.status IN ('scheduled', 'changed', 'taught') \
                               AND otr.staff_id = st.id \
                               AND o.start_time < t.end_time AND t.start_time < o.end_time), \
                    (NOT EXISTS (SELECT 1 FROM staff_availability av \
                                  WHERE av.school_id = st.school_id AND av.staff_id = st.id AND av.removed_at IS NULL) \
                     OR EXISTS (SELECT 1 FROM staff_availability av \
                                 WHERE av.school_id = st.school_id AND av.staff_id = st.id AND av.removed_at IS NULL \
                                   AND av.weekday = $2 AND av.start_time <= t.start_time AND av.end_time >= t.end_time)), \
                    tt.teaching \
               FROM staff st \
               JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              CROSS JOIN target t \
              CROSS JOIN LATERAL (SELECT ({TEACHING}) AS teaching FROM staff s WHERE s.school_id = st.school_id AND s.id = st.id) tt \
              WHERE st.school_id = (SELECT app.current_school_id()) \
              ORDER BY tt.teaching DESC, p.name_ar, p.name_latin, st.id"),
            &[(&session_id, Type::UUID), (&weekday, Type::INT2)],
        )
        .await?;

    let mut free = Vec::new();
    let mut override_list = Vec::new();
    let mut blocked = Vec::new();

    for r in &cand_rows {
        let staff_id: Uuid = r.try_get(0)?;
        let person_id: Uuid = r.try_get(1)?;
        let name = display_name(r.try_get(2)?, r.try_get(3)?);
        let kind: String = r.try_get(4)?;
        let has_account: bool = r.try_get(5)?;
        let active_on_date: bool = r.try_get(6)?;
        let has_confirmed_absence: bool = r.try_get(7)?;
        let has_overlapping_session: bool = r.try_get(8)?;
        let within_availability: bool = r.try_get(9)?;
        let teaching: bool = r.try_get(10)?;
        let is_absent_person = info.absent_staff_id == Some(staff_id);

        match classify(&CandidateInput {
            is_absent_person,
            has_confirmed_absence,
            active_on_date,
            has_overlapping_session,
            within_availability,
        }) {
            Eligibility::Suggested => free.push(CandidateRow {
                staff_id,
                person_id,
                name,
                kind,
                has_account,
                teaching,
                override_flags: Vec::new(),
                blocked_reasons: Vec::new(),
            }),
            Eligibility::NeedsOverride(flags) => override_list.push(CandidateRow {
                staff_id,
                person_id,
                name,
                kind,
                has_account,
                teaching,
                override_flags: flags,
                blocked_reasons: Vec::new(),
            }),
            Eligibility::Blocked(reasons) => blocked.push(CandidateRow {
                staff_id,
                person_id,
                name,
                kind,
                has_account,
                teaching,
                override_flags: Vec::new(),
                blocked_reasons: reasons,
            }),
        }
    }

    let current_decision = current_decision_summary(tx, session_id).await?;
    Ok(Some(CoverOptions {
        session: info,
        current_decision,
        late,
        free,
        override_list,
        blocked,
    }))
}

/// A decision taken at the cover desk (FR-005). A coordinator outside the direction cannot cancel there; 038's
/// confirmation, which decides who may cancel by itself, calls [`decide`].
pub async fn decide_at_desk(req: &Request<'_>, inp: &DecideInput<'_>) -> std::result::Result<DecisionSummary, Refusal> {
    if inp.kind == DecisionKind::Cancelled && !req.actor.role.is_office() {
        return Err(Refusal::Forbidden);
    }
    decide(req, inp).await
}

/// Takes or replaces a cover decision on a session (research R7–R11; FR-005–FR-011).
pub async fn decide(req: &Request<'_>, inp: &DecideInput<'_>) -> std::result::Result<DecisionSummary, Refusal> {
    // 1. Load session, absence and school timing; lock session row to serialize concurrent decisions.
    let ctx_rows = req
        .tx
        .query_typed(
            "SELECT s.group_id, s.session_date, s.start_time, s.end_time, s.status::text, \
                    ((s.session_date + s.start_time) AT TIME ZONE sc.timezone) < $3, \
                    app.correction_window_end(s.school_id, s.session_date), \
                    (app.correction_window_end(s.school_id, s.session_date) AT TIME ZONE sc.timezone)::date, \
                    a.status::text, a.staff_id, sc.timezone \
               FROM sessions s \
               JOIN schools sc ON sc.id = s.school_id \
               LEFT JOIN teacher_absences a ON a.school_id = s.school_id AND a.id = $2 \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 \
              FOR UPDATE OF s",
            &[(&inp.session_id, Type::UUID), (&inp.absence_id, Type::UUID), (&inp.now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let Some(cr) = ctx_rows.first() else {
        return Err(Refusal::NotFound);
    };
    let group_id: Uuid = cr.try_get(0)?;
    let session_date: NaiveDate = cr.try_get(1)?;
    let start_time: NaiveTime = cr.try_get(2)?;
    let end_time: NaiveTime = cr.try_get(3)?;
    let session_status: String = cr.try_get(4)?;
    let late: bool = cr.try_get(5)?;
    let window_end: Option<DateTime<Utc>> = cr.try_get(6)?;
    let window_end_local_date: Option<NaiveDate> = cr.try_get(7)?;
    let abs_status: Option<String> = cr.try_get(8)?;
    let absent_staff_id: Option<Uuid> = cr.try_get(9)?;
    let tz_name: String = cr.try_get(10)?;

    if abs_status.as_deref() != Some("confirmed") {
        return Err(if abs_status.is_none() { Refusal::NotFound } else { Refusal::AbsenceStatusInvalid });
    }
    let absent_staff_id = absent_staff_id.ok_or(Refusal::NotFound)?;

    // 2. Check optimistic concurrency against current decision.
    let current = current_decision_summary(&req.tx, inp.session_id).await?;
    let current_id = current.as_ref().map(|d| d.id);
    if check_expected_decision(inp.expected_decision_id, current_id).is_err() {
        return Err(Refusal::CoverConflict(current));
    }
    let is_change = current.is_some();

    // 3. If assigning, evaluate candidate eligibility in one query.
    let mut sub_person_id: Option<Uuid> = None;
    let eligibility = if inp.kind == DecisionKind::Assigned {
        let Some(sub_id) = inp.substitute_staff_id else {
            return Err(Refusal::Invalid(CoverError::SubstituteRequired));
        };
        let weekday = i16::try_from(session_date.weekday().number_from_monday()).unwrap_or(1);
        let sub_rows = req
            .tx
            .query_typed(
                "WITH target AS ( \
                     SELECT tstzrange(($2::date + $3::time) AT TIME ZONE $5, \
                                      ($2::date + $4::time) AT TIME ZONE $5) AS span) \
                 SELECT st.person_id, \
                        (st.starts_on <= $2 AND (st.ends_on IS NULL OR $2 < st.ends_on)), \
                        EXISTS (SELECT 1 FROM teacher_absences b CROSS JOIN target t \
                                 WHERE b.school_id = st.school_id AND b.staff_id = st.id AND b.status = 'confirmed' \
                                   AND tstzrange(b.starts_at, b.ends_at) && t.span), \
                        EXISTS (SELECT 1 FROM sessions o \
                                  JOIN app.session_teacher_of_record otr ON otr.school_id = o.school_id AND otr.session_id = o.id \
                                 WHERE o.school_id = st.school_id AND o.id <> $6 \
                                   AND o.session_date = $2 \
                                   AND o.status IN ('scheduled', 'changed', 'taught') \
                                   AND otr.staff_id = st.id \
                                   AND o.start_time < $4 AND $3 < o.end_time), \
                        (NOT EXISTS (SELECT 1 FROM staff_availability av \
                                      WHERE av.school_id = st.school_id AND av.staff_id = st.id AND av.removed_at IS NULL) \
                         OR EXISTS (SELECT 1 FROM staff_availability av \
                                     WHERE av.school_id = st.school_id AND av.staff_id = st.id AND av.removed_at IS NULL \
                                       AND av.weekday = $7 AND av.start_time <= $3 AND av.end_time >= $4)) \
                   FROM staff st \
                  WHERE st.school_id = (SELECT app.current_school_id()) AND st.id = $1",
                &[
                    (&sub_id, Type::UUID),
                    (&session_date, Type::DATE),
                    (&start_time, Type::TIME),
                    (&end_time, Type::TIME),
                    (&tz_name, Type::TEXT),
                    (&inp.session_id, Type::UUID),
                    (&weekday, Type::INT2),
                ],
            )
            .await?;
        let Some(sr) = sub_rows.first() else {
            return Err(Refusal::Invalid(CoverError::SubstituteUnavailable));
        };
        sub_person_id = Some(sr.try_get(0)?);
        let elig = classify(&CandidateInput {
            is_absent_person: sub_id == absent_staff_id,
            has_confirmed_absence: sr.try_get(2)?,
            active_on_date: sr.try_get(1)?,
            has_overlapping_session: sr.try_get(3)?,
            within_availability: sr.try_get(4)?,
        });
        Some(elig)
    } else {
        None
    };

    let validated = validate_decision(
        inp.kind,
        is_change,
        late,
        inp.note,
        inp.change_reason,
        inp.substitute_staff_id,
        eligibility.as_ref(),
        inp.override_reason,
    )
    .map_err(Refusal::Invalid)?;

    // 4. Session cancel / reinstate transitions through 003's sessions module + real RegisterMarks.
    let was_cancelled = current.as_ref().is_some_and(|d| d.kind == DecisionKind::Cancelled);
    if inp.kind == DecisionKind::Cancelled && !was_cancelled {
        let marks = RegisterMarks::new(&req.tx);
        if let Err(e) = cancel_session(req, &marks, inp.session_id, CancelReason::TeacherAbsence, validated.note.as_deref()).await {
            return Err(match e {
                TimetableRefusal::SessionHasMarks => Refusal::SessionHasMarks,
                TimetableRefusal::SessionNotEditable => Refusal::SessionNotEditable,
                TimetableRefusal::NotFound => Refusal::NotFound,
                TimetableRefusal::Db(db_err) => Refusal::Db(db_err),
                _ => Refusal::SessionNotEditable,
            });
        }
    } else if inp.kind != DecisionKind::Cancelled && was_cancelled && session_status == "cancelled" {
        if let Err(e) = reinstate_session(req, inp.session_id, CancelReason::TeacherAbsence).await {
            return Err(match e {
                TimetableRefusal::SessionNotEditable => Refusal::SessionNotEditable,
                TimetableRefusal::NotFound => Refusal::NotFound,
                TimetableRefusal::Db(db_err) => Refusal::Db(db_err),
                _ => Refusal::SessionNotEditable,
            });
        }
    }

    // 5. Supersede previous decision & end any previous assignment (revoking its cover grant).
    if let Some(prev_id) = current_id {
        let revoke_reason = validated.change_reason.as_deref().unwrap_or("تغيير قرار التعويض");
        let ended = req
            .tx
            .query_typed(
                "UPDATE cover_assignments \
                    SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' \
                  WHERE school_id = (SELECT app.current_school_id()) \
                    AND session_id = $1 AND ended_at IS NULL \
                  RETURNING announcements_grant_id",
                &[(&inp.session_id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
            )
            .await?;
        for row in ended {
            if let Some(gid) = row.try_get::<_, Option<Uuid>>(0)? {
                let _ = revoke_grant(req, gid, revoke_reason).await;
            }
        }
        req.tx
            .execute_typed(
                "UPDATE cover_decisions SET superseded_at = now(), end_cause = 'replaced' \
                  WHERE school_id = (SELECT app.current_school_id()) AND id = $1 AND superseded_at IS NULL",
                &[(&prev_id, Type::UUID)],
            )
            .await?;
    }

    // 6. Insert new decision.
    let kind_s = inp.kind.as_str();
    req.tx
        .execute_typed(
            "INSERT INTO cover_decisions \
                (id, school_id, session_id, absence_id, kind, note, change_reason, late, decided_by, decided_at, supersedes_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4::text::cover_decision_kind, $5, $6, $7, $8, $9, $10)",
            &[
                (&inp.decision_id, Type::UUID),
                (&inp.session_id, Type::UUID),
                (&inp.absence_id, Type::UUID),
                (&kind_s, Type::TEXT),
                (&validated.note, Type::TEXT),
                (&validated.change_reason, Type::TEXT),
                (&late, Type::BOOL),
                (&req.actor.membership_id, Type::UUID),
                (&inp.now, Type::TIMESTAMPTZ),
                (&current_id, Type::UUID),
            ],
        )
        .await?;

    // 7. If Assigned: optional external-substitute invitation, optional cover_announcements grant, insert assignment.
    if inp.kind == DecisionKind::Assigned {
        let sub_id = inp.substitute_staff_id.unwrap();
        let person_id = sub_person_id.unwrap();
        let effective_window_end = window_end.unwrap_or_else(|| inp.now + chrono::Duration::days(2));
        // Half-open exclusive membership end date: `app.correction_window_end` is `(closing_day + 1) 00:00`
        // in school time, so its school-local date is the first day NOT covered.
        let membership_ends_on = match window_end_local_date {
            Some(d) if d > session_date => d,
            _ => session_date.succ_opt().unwrap_or(session_date),
        };

        let mut invitation_id: Option<Uuid> = None;
        let mut target_membership_id: Option<Uuid> = req
            .tx
            .query_typed(
                "SELECT id FROM memberships \
                  WHERE school_id = (SELECT app.current_school_id()) AND person_id = $1 \
                    AND role = 'teacher' AND status IN ('active', 'invited') \
                  ORDER BY (status = 'active') DESC, starts_on DESC LIMIT 1",
                &[(&person_id, Type::UUID)],
            )
            .await?
            .first()
            .map(|r| r.get(0));

        if let Some(email) = inp.invite_email.map(str::trim).filter(|s| !s.is_empty())
            && target_membership_id.is_none()
        {
            set_person_email(&req.tx, person_id, Some(email))
                .await
                .map_err(|e| Refusal::InviteError(e.to_string()))?;
            let inv = create_invitation(
                req,
                &NewInvitation {
                    invitation_id: inp.invitation_id,
                    membership_id: inp.membership_id,
                    person_id,
                    role: Role::Teacher,
                    token_hash: inp.token_hash,
                    expires_at: invitation_expires_at(inp.now),
                    starts_on: Some(session_date),
                    ends_on: Some(membership_ends_on),
                    grants: &[],
                },
            )
            .await
            .map_err(|e| Refusal::InviteError(e.to_string()))?;
            invitation_id = Some(inv.invitation_id);
            target_membership_id = Some(inv.membership_id);
        }

        let mut announcements_grant_id: Option<Uuid> = None;
        if inp.allow_announcements
            && let Some(mid) = target_membership_id
        {
            let grant = create_grant(
                req,
                &NewGrant {
                    grant_id: inp.grant_id,
                    membership_id: mid,
                    permission: Permission::CoverAnnouncements,
                    group_id: Some(group_id),
                    ends_at: Some(effective_window_end),
                    reason: "صلاحية إعلانات لفترة التعويض",
                    route: GrantRoute::CoverDesk,
                },
            )
            .await
            .map_err(|e| Refusal::GrantError(e.to_string()))?;
            announcements_grant_id = Some(grant.grant_id);
        }

        let flags_text: Vec<&str> = validated.override_flags.iter().map(|f| f.as_str()).collect();
        req.tx
            .execute_typed(
                "INSERT INTO cover_assignments \
                    (id, school_id, decision_id, session_id, substitute_staff_id, published_at, \
                     override_flags, override_reason, invitation_id, announcements_grant_id) \
                 VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, \
                         $6::text[]::override_flag[], $7, $8, $9)",
                &[
                    (&inp.assignment_id, Type::UUID),
                    (&inp.decision_id, Type::UUID),
                    (&inp.session_id, Type::UUID),
                    (&sub_id, Type::UUID),
                    (&inp.now, Type::TIMESTAMPTZ),
                    (&flags_text, Type::TEXT_ARRAY),
                    (&validated.override_reason, Type::TEXT),
                    (&invitation_id, Type::UUID),
                    (&announcements_grant_id, Type::UUID),
                ],
            )
            .await?;
    }

    // 8. Audit + outbox.
    let action = if is_change { actions::CHANGED } else { actions::DECIDED };
    let mut ev = AuditEvent::new(action, "cover_decision", inp.decision_id)
        .change("session_id", Value::Null, json!(inp.session_id.to_string()))
        .change("kind", Value::Null, json!(kind_s));
    if let Some(sub) = inp.substitute_staff_id {
        ev = ev.change("substitute_staff_id", Value::Null, json!(sub.to_string()));
    }
    if let Some(ref r) = validated.change_reason {
        ev = ev.reason(r);
    } else if let Some(ref r) = validated.override_reason {
        ev = ev.reason(r);
    }
    audit(&req.tx, req, req.request_id, &ev).await?;

    outbox::write(
        &req.tx,
        &[OutboxNewRow::new(
            inp.outbox_id,
            Event::cover_decided(inp.decision_id, inp.session_id, inp.absence_id),
        )],
    )
    .await?;

    current_decision_summary(&req.tx, inp.session_id)
        .await?
        .ok_or(Refusal::NotFound)
}
