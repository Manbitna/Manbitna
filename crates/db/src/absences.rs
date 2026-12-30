//! Teacher absences (feature 004 User Story 1, T049, T058; data-model.md `Teacher absence`;
//! research R8, R10).
//!
//! Report, edit while `reported`, confirm, withdraw, amend (linked replacement), list with filters,
//! read with affected sessions (`app.affected_sessions`), outbox writes (`absence.reported`,
//! `absence.confirmed`, `absence.withdrawn`), and `report_audience` (coordinator if designated, else
//! administrators, plus all directors — called by 005 at delivery).
//!
//! An absence is evidence for feature 007 and never changes pay or creates a charge (FR-003): no
//! function here touches a pay or tuition table.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::absence::{
    AbsenceError, AbsenceStatus, DeskState, clean_optional_reason, validate_edit, validate_range,
    validate_report, validate_required_reason,
};
use domain::cover::{DecisionKind, EndCause, OverrideFlag};
use domain::events::Event;
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::{Error, Result};

/// The audit actions of the absences. `absence.withdrawn` and `absence.amended` require a reason.
pub mod actions {
    pub const REPORTED: &str = "absence.reported";
    pub const UPDATED: &str = "absence.updated";
    pub const CONFIRMED: &str = "absence.confirmed";
    pub const WITHDRAWN: &str = "absence.withdrawn";
    pub const AMENDED: &str = "absence.amended";

    pub const ALL: [&str; 5] = [REPORTED, UPDATED, CONFIRMED, WITHDRAWN, AMENDED];
}

/// Why an absence operation was refused.
#[derive(Debug)]
pub enum Refusal {
    Invalid(AbsenceError),
    Overlaps(Uuid),
    NotFound,
    StatusInvalid,
    Forbidden,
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

/// A cover decision attached to an affected session (summary view).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionSummary {
    pub id: Uuid,
    pub session_id: Uuid,
    pub absence_id: Uuid,
    pub kind: DecisionKind,
    pub note: Option<String>,
    pub change_reason: Option<String>,
    pub late: bool,
    pub decided_by_name: String,
    pub decided_at: DateTime<Utc>,
    pub substitute_staff_id: Option<Uuid>,
    pub substitute_name: Option<String>,
    pub override_flags: Vec<OverrideFlag>,
    pub override_reason: Option<String>,
    pub invited: bool,
    pub superseded_at: Option<DateTime<Utc>>,
    pub end_cause: Option<EndCause>,
}

/// One session affected by an absence (`app.affected_sessions` enriched for display and API).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffectedSession {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub session_date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub session_status: String,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub absence_id: Uuid,
    pub absence_status: AbsenceStatus,
    pub absent_staff_id: Uuid,
    pub absent_staff_name: String,
    pub state: DeskState,
    pub decision: Option<DecisionSummary>,
}

/// One absence record with display names and (when loaded) its affected sessions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbsenceRow {
    pub id: Uuid,
    pub staff_id: Uuid,
    pub staff_person_id: Uuid,
    pub staff_name: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<String>,
    pub status: AbsenceStatus,
    pub reported_by: Uuid,
    pub reported_by_name: String,
    pub reported_at: DateTime<Utc>,
    pub on_behalf: bool,
    pub entered_after_start: bool,
    pub late_reason: Option<String>,
    pub confirmed_by: Option<Uuid>,
    pub confirmed_by_name: Option<String>,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub withdrawn_by: Option<Uuid>,
    pub withdrawn_at: Option<DateTime<Utc>>,
    pub withdrawn_reason: Option<String>,
    pub replaces_absence_id: Option<Uuid>,
    pub affected_sessions: Vec<AffectedSession>,
}

/// Input to report a new absence.
#[derive(Clone, Debug)]
pub struct NewAbsence<'a> {
    pub id: Uuid,
    pub outbox_id: Uuid,
    pub staff_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<&'a str>,
    pub on_behalf: bool,
    pub late_reason: Option<&'a str>,
    pub reported_at: DateTime<Utc>,
    /// The outbox id of the confirmation, when whoever enters it may confirm it: it is confirmed on saving (FR-041).
    pub confirm: Option<Uuid>,
}

/// Filters for [`list`].
#[derive(Clone, Debug, Default)]
pub struct ListFilter {
    pub status: Option<AbsenceStatus>,
    pub staff_id: Option<Uuid>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub limit: i64,
    pub offset: i64,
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

const SELECT_ABSENCE: &str = "\
    SELECT a.id, a.staff_id, st.person_id, sp.name_ar, sp.name_latin, \
           a.starts_at, a.ends_at, a.reason, a.status::text, \
           a.reported_by, rp.name_ar, rp.name_latin, a.reported_at, \
           a.on_behalf, a.entered_after_start, a.late_reason, \
           a.confirmed_by, cp.name_ar, cp.name_latin, a.confirmed_at, \
           a.withdrawn_by, a.withdrawn_at, a.withdrawn_reason, a.replaces_absence_id \
      FROM teacher_absences a \
      JOIN staff st ON st.school_id = a.school_id AND st.id = a.staff_id \
      JOIN persons sp ON sp.school_id = st.school_id AND sp.id = st.person_id \
      JOIN memberships rm ON rm.school_id = a.school_id AND rm.id = a.reported_by \
      JOIN persons rp ON rp.school_id = rm.school_id AND rp.id = rm.person_id \
      LEFT JOIN memberships cm ON cm.school_id = a.school_id AND cm.id = a.confirmed_by \
      LEFT JOIN persons cp ON cp.school_id = cm.school_id AND cp.id = cm.person_id \
     WHERE a.school_id = (SELECT app.current_school_id())";

fn absence_of(r: &tokio_postgres::Row) -> Result<AbsenceRow> {
    let status_s: String = r.try_get(8)?;
    let status = AbsenceStatus::parse(&status_s)
        .ok_or_else(|| Error::Data(format!("unknown absence_status `{status_s}`")))?;
    let confirmed_by: Option<Uuid> = r.try_get(16)?;
    let confirmed_by_name = confirmed_by
        .map(|_| display_name(r.try_get(17).ok().flatten(), r.try_get(18).ok().flatten()));
    Ok(AbsenceRow {
        id: r.try_get(0)?,
        staff_id: r.try_get(1)?,
        staff_person_id: r.try_get(2)?,
        staff_name: display_name(r.try_get(3)?, r.try_get(4)?),
        starts_at: r.try_get(5)?,
        ends_at: r.try_get(6)?,
        reason: r.try_get(7)?,
        status,
        reported_by: r.try_get(9)?,
        reported_by_name: display_name(r.try_get(10)?, r.try_get(11)?),
        reported_at: r.try_get(12)?,
        on_behalf: r.try_get(13)?,
        entered_after_start: r.try_get(14)?,
        late_reason: r.try_get(15)?,
        confirmed_by,
        confirmed_by_name,
        confirmed_at: r.try_get(19)?,
        withdrawn_by: r.try_get(20)?,
        withdrawn_at: r.try_get(21)?,
        withdrawn_reason: r.try_get(22)?,
        replaces_absence_id: r.try_get(23)?,
        affected_sessions: Vec::new(),
    })
}

/// Finds the active staff record for a person in the caller's school (preferring current on `on`).
pub async fn staff_id_for_person(tx: &impl GenericClient, person_id: Uuid, on: NaiveDate) -> Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT id FROM staff \
              WHERE school_id = (SELECT app.current_school_id()) AND person_id = $1 \
              ORDER BY (starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on)) DESC, starts_on DESC \
              LIMIT 1",
            &[(&person_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.first().map(|r| Ok(r.try_get(0)?)).transpose()
}

/// Affected sessions of `absence_id` via `app.affected_sessions`, enriched with labels and decision details.
pub async fn affected_sessions(
    tx: &impl GenericClient,
    absence_id: Uuid,
    absence_status: AbsenceStatus,
    absent_staff_id: Uuid,
    absent_staff_name: &str,
) -> Result<Vec<AffectedSession>> {
    let rows = tx
        .query_typed(
            "SELECT af.session_id, af.group_id, g.label, af.session_date, af.start_time, af.end_time, \
                    af.session_status::text, af.room_id, rm.name, af.state, \
                    d.id, d.kind::text, d.note, d.change_reason, d.late, dp.name_ar, dp.name_latin, d.decided_at, \
                    ca.substitute_staff_id, subp.name_ar, subp.name_latin, \
                    ca.override_flags::text[], ca.override_reason, (ca.invitation_id IS NOT NULL), \
                    d.superseded_at, d.end_cause::text \
               FROM app.affected_sessions($1) af \
               JOIN groups g ON g.school_id = (SELECT app.current_school_id()) AND g.id = af.group_id \
               LEFT JOIN rooms rm ON rm.school_id = (SELECT app.current_school_id()) AND rm.id = af.room_id \
               LEFT JOIN cover_decisions d ON d.school_id = (SELECT app.current_school_id()) AND d.id = af.decision_id \
               LEFT JOIN memberships dm ON dm.school_id = d.school_id AND dm.id = d.decided_by \
               LEFT JOIN persons dp ON dp.school_id = dm.school_id AND dp.id = dm.person_id \
               LEFT JOIN cover_assignments ca ON ca.school_id = d.school_id AND ca.decision_id = d.id \
               LEFT JOIN staff subst ON subst.school_id = ca.school_id AND subst.id = ca.substitute_staff_id \
               LEFT JOIN persons subp ON subp.school_id = subst.school_id AND subp.id = subst.person_id",
            &[(&absence_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let state_s: String = r.try_get(9)?;
            let state = DeskState::parse(&state_s)
                .ok_or_else(|| Error::Data(format!("unknown desk state `{state_s}`")))?;
            let decision_id: Option<Uuid> = r.try_get(10)?;
            let decision = if let Some(did) = decision_id {
                let kind_s: String = r.try_get(11)?;
                let kind = DecisionKind::parse(&kind_s)
                    .ok_or_else(|| Error::Data(format!("unknown decision kind `{kind_s}`")))?;
                let sub_id: Option<Uuid> = r.try_get(18)?;
                let sub_name = sub_id
                    .map(|_| display_name(r.try_get(19).ok().flatten(), r.try_get(20).ok().flatten()));
                let end_cause_s: Option<String> = r.try_get(25)?;
                Some(DecisionSummary {
                    id: did,
                    session_id: r.try_get(0)?,
                    absence_id,
                    kind,
                    note: r.try_get(12)?,
                    change_reason: r.try_get(13)?,
                    late: r.try_get(14)?,
                    decided_by_name: display_name(r.try_get(15)?, r.try_get(16)?),
                    decided_at: r.try_get(17)?,
                    substitute_staff_id: sub_id,
                    substitute_name: sub_name,
                    override_flags: parse_override_flags(r.try_get(21)?),
                    override_reason: r.try_get(22)?,
                    invited: r.try_get::<_, Option<bool>>(23)?.unwrap_or(false),
                    superseded_at: r.try_get(24)?,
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
                absence_id,
                absence_status,
                absent_staff_id,
                absent_staff_name: absent_staff_name.to_string(),
                state,
                decision,
            })
        })
        .collect()
}

/// Fetches one absence with its affected sessions.
pub async fn get(tx: &impl GenericClient, id: Uuid) -> Result<Option<AbsenceRow>> {
    let rows = tx
        .query_typed(&format!("{SELECT_ABSENCE} AND a.id = $1"), &[(&id, Type::UUID)])
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let mut row = absence_of(r)?;
    row.affected_sessions =
        affected_sessions(tx, row.id, row.status, row.staff_id, &row.staff_name).await?;
    Ok(Some(row))
}

/// Lists absences newest first. Returns `(items, has_more)`.
pub async fn list(tx: &impl GenericClient, f: &ListFilter) -> Result<(Vec<AbsenceRow>, bool)> {
    let limit = f.limit.clamp(1, 200);
    let offset = f.offset.max(0);
    let fetch = limit + 1;
    let status = f.status.map(|s| s.as_str().to_string());
    let rows = tx
        .query_typed(
            &format!(
                "{SELECT_ABSENCE} \
                   AND ($1::text IS NULL OR a.status = $1::text::absence_status) \
                   AND ($2::uuid IS NULL OR a.staff_id = $2) \
                   AND ($3::date IS NULL OR a.ends_at > ($3::date::timestamp AT TIME ZONE (SELECT timezone FROM schools WHERE id = a.school_id))) \
                   AND ($4::date IS NULL OR a.starts_at < ($4::date::timestamp AT TIME ZONE (SELECT timezone FROM schools WHERE id = a.school_id))) \
                 ORDER BY a.starts_at DESC, a.id DESC \
                 LIMIT $5 OFFSET $6"
            ),
            &[
                (&status, Type::TEXT),
                (&f.staff_id, Type::UUID),
                (&f.from, Type::DATE),
                (&f.to, Type::DATE),
                (&fetch, Type::INT8),
                (&offset, Type::INT8),
            ],
        )
        .await?;
    let has_more = rows.len() as i64 > limit;
    let items = rows
        .iter()
        .take(limit as usize)
        .map(absence_of)
        .collect::<Result<Vec<_>>>()?;
    Ok((items, has_more))
}

async fn find_overlap(
    tx: &impl GenericClient,
    staff_id: Uuid,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    exclude_id: Option<Uuid>,
) -> Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT id FROM teacher_absences \
              WHERE school_id = (SELECT app.current_school_id()) \
                AND staff_id = $1 AND status <> 'withdrawn' \
                AND ($4::uuid IS NULL OR id <> $4) \
                AND tstzrange(starts_at, ends_at) && tstzrange($2, $3) \
              LIMIT 1",
            &[
                (&staff_id, Type::UUID),
                (&starts_at, Type::TIMESTAMPTZ),
                (&ends_at, Type::TIMESTAMPTZ),
                (&exclude_id, Type::UUID),
            ],
        )
        .await?;
    rows.first().map(|r| Ok(r.try_get(0)?)).transpose()
}

/// Whether a session the absence would affect has already started: its late entry then needs a reason (FR-011).
pub async fn session_started(tx: &impl GenericClient, staff_id: Uuid, starts_at: DateTime<Utc>, ends_at: DateTime<Utc>, now: DateTime<Utc>) -> Result<bool> {
    let rows = tx
        .query_typed(
            "SELECT EXISTS (SELECT FROM sessions s JOIN schools sc ON sc.id = s.school_id \
                              JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
                             WHERE s.school_id = (SELECT app.current_school_id()) AND tr.staff_id = $1 AND s.status IN ('scheduled', 'changed') \
                               AND s.session_date BETWEEN ($2::timestamptz AT TIME ZONE sc.timezone)::date - 1 AND ($4::timestamptz AT TIME ZONE sc.timezone)::date \
                               AND tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                             (s.session_date + s.end_time) AT TIME ZONE sc.timezone) && tstzrange($2, $3) \
                               AND (s.session_date + s.start_time) AT TIME ZONE sc.timezone < $4)",
            &[(&staff_id, Type::UUID), (&starts_at, Type::TIMESTAMPTZ), (&ends_at, Type::TIMESTAMPTZ), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Reports a teacher absence (teacher for herself or office on her behalf).
pub async fn report(req: &Request<'_>, new: &NewAbsence<'_>) -> std::result::Result<AbsenceRow, Refusal> {
    validate_range(new.starts_at, new.ends_at).map_err(Refusal::Invalid)?;
    let started = new.on_behalf && session_started(&req.tx, new.staff_id, new.starts_at, new.ends_at, new.reported_at).await?;
    let v = validate_report(
        new.starts_at,
        new.ends_at,
        new.reason,
        new.on_behalf,
        new.reported_at,
        new.late_reason,
        started,
    )
    .map_err(Refusal::Invalid)?;

    let staff_exists = req
        .tx
        .query_typed(
            "SELECT 1 FROM staff WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&new.staff_id, Type::UUID)],
        )
        .await?;
    if staff_exists.is_empty() {
        return Err(Refusal::NotFound);
    }

    if let Some(existing) = find_overlap(&req.tx, new.staff_id, new.starts_at, new.ends_at, None).await? {
        return Err(Refusal::Overlaps(existing));
    }

    req.tx
        .execute_typed(
            "INSERT INTO teacher_absences \
                (id, school_id, staff_id, starts_at, ends_at, reason, status, \
                 reported_by, reported_at, on_behalf, entered_after_start, late_reason) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, 'reported', \
                     $6, $7, $8, $9, $10)",
            &[
                (&new.id, Type::UUID),
                (&new.staff_id, Type::UUID),
                (&new.starts_at, Type::TIMESTAMPTZ),
                (&new.ends_at, Type::TIMESTAMPTZ),
                (&v.reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&new.reported_at, Type::TIMESTAMPTZ),
                (&v.on_behalf, Type::BOOL),
                (&v.entered_after_start, Type::BOOL),
                (&v.late_reason, Type::TEXT),
            ],
        )
        .await?;

    let mut ev = AuditEvent::new(actions::REPORTED, "teacher_absence", new.id)
        .change("staff_id", Value::Null, json!(new.staff_id.to_string()))
        .change("starts_at", Value::Null, json!(new.starts_at.to_rfc3339()))
        .change("ends_at", Value::Null, json!(new.ends_at.to_rfc3339()))
        .change("on_behalf", Value::Null, json!(v.on_behalf))
        .change("entered_after_start", Value::Null, json!(v.entered_after_start));
    if let Some(ref lr) = v.late_reason {
        ev = ev.reason(lr);
    }
    audit(&req.tx, req, req.request_id, &ev).await?;

    outbox::write(&req.tx, &[OutboxNewRow::new(new.outbox_id, Event::absence_reported(new.id))]).await?;

    if let Some(outbox_id) = new.confirm {
        return confirm(req, new.id, outbox_id).await;
    }
    get(&req.tx, new.id).await?.ok_or(Refusal::NotFound)
}

/// Edits a still-`reported` absence; audited with the field diff.
pub async fn update(
    req: &Request<'_>,
    id: Uuid,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    reason: Option<Option<&str>>,
) -> std::result::Result<AbsenceRow, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT staff_id, starts_at, ends_at, reason, status::text \
               FROM teacher_absences \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let staff_id: Uuid = r.try_get(0)?;
    let old_starts: DateTime<Utc> = r.try_get(1)?;
    let old_ends: DateTime<Utc> = r.try_get(2)?;
    let old_reason: Option<String> = r.try_get(3)?;
    let status_s: String = r.try_get(4)?;
    let status = AbsenceStatus::parse(&status_s).ok_or(Refusal::StatusInvalid)?;
    if !status.can_edit() {
        return Err(Refusal::StatusInvalid);
    }

    let next_starts = starts_at.unwrap_or(old_starts);
    let next_ends = ends_at.unwrap_or(old_ends);
    let raw_reason = match reason {
        Some(r) => r,
        None => old_reason.as_deref(),
    };
    let next_reason = validate_edit(next_starts, next_ends, raw_reason).map_err(Refusal::Invalid)?;

    if let Some(existing) = find_overlap(&req.tx, staff_id, next_starts, next_ends, Some(id)).await? {
        return Err(Refusal::Overlaps(existing));
    }

    req.tx
        .execute_typed(
            "UPDATE teacher_absences SET starts_at = $2, ends_at = $3, reason = $4 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[
                (&id, Type::UUID),
                (&next_starts, Type::TIMESTAMPTZ),
                (&next_ends, Type::TIMESTAMPTZ),
                (&next_reason, Type::TEXT),
            ],
        )
        .await?;

    let mut ev = AuditEvent::new(actions::UPDATED, "teacher_absence", id);
    let mut changed = false;
    if next_starts != old_starts {
        ev = ev.change("starts_at", json!(old_starts.to_rfc3339()), json!(next_starts.to_rfc3339()));
        changed = true;
    }
    if next_ends != old_ends {
        ev = ev.change("ends_at", json!(old_ends.to_rfc3339()), json!(next_ends.to_rfc3339()));
        changed = true;
    }
    if next_reason != old_reason {
        ev = ev.change("reason", json!(old_reason), json!(next_reason));
        changed = true;
    }
    if changed {
        audit(&req.tx, req, req.request_id, &ev).await?;
    }

    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Confirms a `reported` absence and writes `absence.confirmed` to the outbox.
pub async fn confirm(req: &Request<'_>, id: Uuid, outbox_id: Uuid) -> std::result::Result<AbsenceRow, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT status::text FROM teacher_absences \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let status_s: String = r.try_get(0)?;
    if !AbsenceStatus::parse(&status_s).is_some_and(AbsenceStatus::can_confirm) {
        return Err(Refusal::StatusInvalid);
    }

    req.tx
        .execute_typed(
            "UPDATE teacher_absences SET status = 'confirmed', confirmed_by = $2, confirmed_at = now() \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;

    let ev = AuditEvent::new(actions::CONFIRMED, "teacher_absence", id)
        .change("status", json!("reported"), json!("confirmed"));
    audit(&req.tx, req, req.request_id, &ev).await?;
    outbox::write(&req.tx, &[OutboxNewRow::new(outbox_id, Event::absence_confirmed(id))]).await?;

    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Supersedes any open cover decisions/assignments belonging to `absence_id` when it is withdrawn or
/// amended, revokes any cover announcement grants, and reinstates sessions cancelled for it.
pub async fn supersede_open_decisions(
    req: &Request<'_>,
    absence_id: Uuid,
    cause: EndCause,
    reason: &str,
) -> std::result::Result<(), Refusal> {
    let cause_s = cause.as_str();
    let ended_grants = req
        .tx
        .query_typed(
            "UPDATE cover_assignments ca \
                SET ended_at = now(), ended_by = $2, ended_cause = $3::text::cover_end_cause \
               FROM cover_decisions d \
              WHERE ca.school_id = (SELECT app.current_school_id()) \
                AND d.school_id = ca.school_id AND d.id = ca.decision_id \
                AND d.absence_id = $1 AND ca.ended_at IS NULL \
              RETURNING ca.announcements_grant_id",
            &[(&absence_id, Type::UUID), (&req.actor.membership_id, Type::UUID), (&cause_s, Type::TEXT)],
        )
        .await?;
    for row in ended_grants {
        if let Some(grant_id) = row.try_get::<_, Option<Uuid>>(0)? {
            let _ = crate::grants::revoke(req, grant_id, reason).await;
        }
    }

    let cancelled = req
        .tx
        .query_typed(
            "UPDATE cover_decisions \
                SET superseded_at = now(), end_cause = $2::text::cover_end_cause \
              WHERE school_id = (SELECT app.current_school_id()) \
                AND absence_id = $1 AND superseded_at IS NULL \
              RETURNING session_id, kind::text",
            &[(&absence_id, Type::UUID), (&cause_s, Type::TEXT)],
        )
        .await?;
    for row in cancelled {
        let kind: String = row.try_get(1)?;
        if kind == "cancelled" {
            let session_id: Uuid = row.try_get(0)?;
            let _ = crate::sessions::reinstate(req, session_id, crate::sessions::CancelReason::TeacherAbsence).await;
        }
    }
    Ok(())
}

/// Withdraws a `reported` or `confirmed` absence with a mandatory reason.
pub async fn withdraw(
    req: &Request<'_>,
    id: Uuid,
    outbox_id: Uuid,
    reason: &str,
) -> std::result::Result<AbsenceRow, Refusal> {
    let reason = validate_required_reason(Some(reason)).map_err(Refusal::Invalid)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT status::text FROM teacher_absences \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let status_s: String = r.try_get(0)?;
    if !AbsenceStatus::parse(&status_s).is_some_and(AbsenceStatus::can_withdraw) {
        return Err(Refusal::StatusInvalid);
    }

    supersede_open_decisions(req, id, EndCause::AbsenceWithdrawn, &reason).await?;

    req.tx
        .execute_typed(
            "UPDATE teacher_absences \
                SET status = 'withdrawn', withdrawn_by = $2, withdrawn_at = now(), withdrawn_reason = $3 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&id, Type::UUID), (&req.actor.membership_id, Type::UUID), (&reason, Type::TEXT)],
        )
        .await?;

    let ev = AuditEvent::new(actions::WITHDRAWN, "teacher_absence", id)
        .change("status", json!(status_s), json!("withdrawn"))
        .reason(&reason);
    audit(&req.tx, req, req.request_id, &ev).await?;
    outbox::write(&req.tx, &[OutboxNewRow::new(outbox_id, Event::absence_withdrawn(id))]).await?;

    get(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// Parameters for amending a confirmed absence.
#[derive(Clone, Debug)]
pub struct AmendAbsence<'a> {
    pub original_id: Uuid,
    pub replacement_id: Uuid,
    pub withdrawn_outbox_id: Uuid,
    pub confirmed_outbox_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<&'a str>,
    pub change_reason: &'a str,
}

/// Amends a confirmed absence: withdraws the original and inserts a linked confirmed replacement.
pub async fn amend(req: &Request<'_>, a: &AmendAbsence<'_>) -> std::result::Result<AbsenceRow, Refusal> {
    validate_range(a.starts_at, a.ends_at).map_err(Refusal::Invalid)?;
    let next_reason = clean_optional_reason(a.reason).map_err(Refusal::Invalid)?;
    let change_reason = validate_required_reason(Some(a.change_reason)).map_err(Refusal::Invalid)?;

    let rows = req
        .tx
        .query_typed(
            "SELECT staff_id, starts_at, ends_at, reason, status::text, \
                    reported_by, reported_at, on_behalf, entered_after_start, late_reason \
               FROM teacher_absences \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&a.original_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Err(Refusal::NotFound);
    };
    let staff_id: Uuid = r.try_get(0)?;
    let old_starts: DateTime<Utc> = r.try_get(1)?;
    let old_ends: DateTime<Utc> = r.try_get(2)?;
    let old_reason: Option<String> = r.try_get(3)?;
    let status_s: String = r.try_get(4)?;
    let reported_by: Uuid = r.try_get(5)?;
    let reported_at: DateTime<Utc> = r.try_get(6)?;
    let on_behalf: bool = r.try_get(7)?;
    let entered_after_start: bool = r.try_get(8)?;
    let late_reason: Option<String> = r.try_get(9)?;

    if !AbsenceStatus::parse(&status_s).is_some_and(AbsenceStatus::can_amend) {
        return Err(Refusal::StatusInvalid);
    }

    if let Some(existing) = find_overlap(&req.tx, staff_id, a.starts_at, a.ends_at, Some(a.original_id)).await? {
        return Err(Refusal::Overlaps(existing));
    }

    supersede_open_decisions(req, a.original_id, EndCause::AbsenceAmended, &change_reason).await?;

    req.tx
        .execute_typed(
            "UPDATE teacher_absences \
                SET status = 'withdrawn', withdrawn_by = $2, withdrawn_at = now(), withdrawn_reason = $3 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&a.original_id, Type::UUID), (&req.actor.membership_id, Type::UUID), (&change_reason, Type::TEXT)],
        )
        .await?;

    req.tx
        .execute_typed(
            "INSERT INTO teacher_absences \
                (id, school_id, staff_id, starts_at, ends_at, reason, status, \
                 reported_by, reported_at, on_behalf, entered_after_start, late_reason, \
                 confirmed_by, confirmed_at, replaces_absence_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, 'confirmed', \
                     $6, $7, $8, $9, $10, $11, now(), $12)",
            &[
                (&a.replacement_id, Type::UUID),
                (&staff_id, Type::UUID),
                (&a.starts_at, Type::TIMESTAMPTZ),
                (&a.ends_at, Type::TIMESTAMPTZ),
                (&next_reason, Type::TEXT),
                (&reported_by, Type::UUID),
                (&reported_at, Type::TIMESTAMPTZ),
                (&on_behalf, Type::BOOL),
                (&entered_after_start, Type::BOOL),
                (&late_reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&a.original_id, Type::UUID),
            ],
        )
        .await?;

    let ev_old = AuditEvent::new(actions::WITHDRAWN, "teacher_absence", a.original_id)
        .change("status", json!("confirmed"), json!("withdrawn"))
        .reason(&change_reason);
    let ev_new = AuditEvent::new(actions::AMENDED, "teacher_absence", a.replacement_id)
        .change("replaces_absence_id", Value::Null, json!(a.original_id.to_string()))
        .change("starts_at", json!(old_starts.to_rfc3339()), json!(a.starts_at.to_rfc3339()))
        .change("ends_at", json!(old_ends.to_rfc3339()), json!(a.ends_at.to_rfc3339()))
        .change("reason", json!(old_reason), json!(next_reason))
        .reason(&change_reason);
    audit(&req.tx, req, req.request_id, &ev_old).await?;
    audit(&req.tx, req, req.request_id, &ev_new).await?;

    outbox::write(
        &req.tx,
        &[
            OutboxNewRow::new(a.withdrawn_outbox_id, Event::absence_withdrawn(a.original_id)),
            OutboxNewRow::new(a.confirmed_outbox_id, Event::absence_confirmed(a.replacement_id)),
        ],
    )
    .await?;

    let audience = report_audience(&req.tx, a.replacement_id).await?;
    crate::notification_center::project(
        &req.tx, &audience, crate::notification_center::Kind::CoverWork,
        a.confirmed_outbox_id, &[a.replacement_id],
    ).await?;
    get(&req.tx, a.replacement_id).await?.ok_or(Refusal::NotFound)
}

/// Resolves the intended membership audience for `absence.reported` (research R10, FR-004):
/// the current cover coordinator if one is designated on the absence's school-local date (else all
/// active administrators), plus all active directors. Called by 005 at delivery.
pub async fn report_audience(tx: &impl GenericClient, absence_id: Uuid) -> Result<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "WITH target AS ( \
                 SELECT a.school_id, (a.reported_at AT TIME ZONE sc.timezone)::date AS on_day \
                   FROM teacher_absences a \
                   JOIN schools sc ON sc.id = a.school_id \
                  WHERE a.school_id = (SELECT app.current_school_id()) AND a.id = $1), \
             coord AS ( \
                 SELECT c.membership_id \
                   FROM cover_coordinators c \
                   JOIN target t ON t.school_id = c.school_id \
                   JOIN memberships m ON m.school_id = c.school_id AND m.id = c.membership_id \
                  WHERE c.starts_on <= t.on_day AND (c.ends_on IS NULL OR t.on_day < c.ends_on) \
                    AND m.status = 'active' AND m.role NOT IN ('guardian', 'student') \
                    AND m.starts_on <= t.on_day AND (m.ends_on IS NULL OR t.on_day < m.ends_on)), \
             directors AS ( \
                 SELECT m.id AS membership_id \
                   FROM memberships m JOIN target t ON t.school_id = m.school_id \
                  WHERE m.role = 'director' AND m.status = 'active' \
                    AND m.starts_on <= t.on_day AND (m.ends_on IS NULL OR t.on_day < m.ends_on)), \
             admins AS ( \
                 SELECT m.id AS membership_id \
                   FROM memberships m JOIN target t ON t.school_id = m.school_id \
                  WHERE m.role = 'administrator' AND m.status = 'active' \
                    AND m.starts_on <= t.on_day AND (m.ends_on IS NULL OR t.on_day < m.ends_on) \
                    AND NOT EXISTS (SELECT 1 FROM coord)) \
             SELECT DISTINCT membership_id FROM ( \
                 SELECT membership_id FROM coord \
                 UNION SELECT membership_id FROM admins \
                 UNION SELECT membership_id FROM directors \
             ) u ORDER BY membership_id",
            &[(&absence_id, Type::UUID)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Today's office summary for `getAttendanceToday` and the director / administrator / coordinator homes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodaySummary {
    pub date: NaiveDate,
    pub pending_confirmation: i64,
    pub pending: i64,
    pub uncovered_decided: i64,
    pub registers_expected: i64,
    pub registers_submitted: i64,
    pub registers_outstanding: i64,
    pub awaiting_release_count: i64,
    pub absent_pupils_count: i64,
    pub today_absences: Vec<AbsenceRow>,
    pub desk_preview: Vec<AffectedSession>,
}

/// Computes today's summary counts, today's non-withdrawn absences, and a short desk preview.
pub async fn today_summary(tx: &impl GenericClient, date: NaiveDate, now: DateTime<Utc>) -> Result<TodaySummary> {
    let next_day = date.succ_opt().unwrap_or(date);
    let counts_rows = tx
        .query_typed(
            "WITH day_abs AS ( \
                 SELECT a.id, a.status, a.staff_id, a.starts_at, a.ends_at, a.school_id \
                   FROM teacher_absences a \
                   JOIN schools sc ON sc.id = a.school_id \
                  WHERE a.school_id = (SELECT app.current_school_id()) \
                    AND a.status <> 'withdrawn' \
                    AND tstzrange(a.starts_at, a.ends_at) \
                        && tstzrange(($1::date::timestamp AT TIME ZONE sc.timezone), \
                                     (($1::date + 1)::timestamp AT TIME ZONE sc.timezone))), \
             affected AS ( \
                 SELECT DISTINCT s.id AS session_id, a.status AS abs_status, d.kind AS dec_kind \
                   FROM day_abs a \
                   JOIN schools sc ON sc.id = a.school_id \
                   JOIN sessions s ON s.school_id = a.school_id AND s.session_date = $1 \
                   JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
                   LEFT JOIN cover_decisions d ON d.school_id = s.school_id AND d.session_id = s.id \
                        AND d.absence_id = a.id AND d.superseded_at IS NULL \
                  WHERE tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                  (s.session_date + s.end_time) AT TIME ZONE sc.timezone) \
                        && tstzrange(a.starts_at, a.ends_at) \
                    AND ((tr.staff_id = a.staff_id AND s.status IN ('scheduled', 'changed')) OR d.id IS NOT NULL)), \
             exp AS ( \
                 SELECT e.session_id, e.due_at, r.status AS reg_status \
                   FROM app.expected_registers($1, $2) e \
                   LEFT JOIN registers r ON r.school_id = (SELECT app.current_school_id()) AND r.session_id = e.session_id), \
             rel AS ( \
                 SELECT count(*) AS n FROM registers \
                  WHERE school_id = (SELECT app.current_school_id()) \
                    AND status = 'submitted' AND released_at IS NULL), \
             abs_pupils AS ( \
                 SELECT count(*) AS n FROM student_attendance_effective \
                  WHERE school_id = (SELECT app.current_school_id()) \
                    AND register_date = $1 AND effective_mark IN ('absent', 'late', 'excused')) \
             SELECT \
               (SELECT count(*) FROM affected WHERE dec_kind IS NULL AND abs_status = 'reported'), \
               (SELECT count(*) FROM affected WHERE dec_kind IS NULL AND abs_status = 'confirmed'), \
               (SELECT count(*) FROM affected WHERE dec_kind = 'uncovered'), \
               (SELECT count(*) FROM exp), \
               (SELECT count(*) FROM exp WHERE reg_status = 'submitted'), \
               (SELECT count(*) FROM exp WHERE reg_status IS DISTINCT FROM 'submitted' AND due_at < $3), \
               (SELECT n FROM rel), \
               (SELECT n FROM abs_pupils)",
            &[(&date, Type::DATE), (&next_day, Type::DATE), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let counts = &counts_rows[0];

    let (today_absences, _) = list(
        tx,
        &ListFilter {
            from: Some(date),
            to: Some(next_day),
            limit: 20,
            offset: 0,
            ..Default::default()
        },
    )
    .await?;
    let today_absences: Vec<AbsenceRow> = today_absences
        .into_iter()
        .filter(|a| a.status != AbsenceStatus::Withdrawn)
        .collect();

    let mut desk_preview = Vec::new();
    for abs in &today_absences {
        if desk_preview.len() >= 5 {
            break;
        }
        let sessions = affected_sessions(tx, abs.id, abs.status, abs.staff_id, &abs.staff_name).await?;
        for s in sessions {
            if s.session_date == date
                && matches!(s.state, DeskState::Pending | DeskState::PendingConfirmation | DeskState::Uncovered)
            {
                desk_preview.push(s);
                if desk_preview.len() >= 5 {
                    break;
                }
            }
        }
    }

    Ok(TodaySummary {
        date,
        pending_confirmation: counts.try_get(0)?,
        pending: counts.try_get(1)?,
        uncovered_decided: counts.try_get(2)?,
        registers_expected: counts.try_get(3)?,
        registers_submitted: counts.try_get(4)?,
        registers_outstanding: counts.try_get(5)?,
        awaiting_release_count: counts.try_get(6)?,
        absent_pupils_count: counts.try_get(7)?,
        today_absences,
        desk_preview,
    })
}
