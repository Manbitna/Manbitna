//! Groups, teaching assignments and group enrolments (feature 003 US3, T056, T057, T061; data-model.md
//! `Group`, `Teaching assignment`, `Group enrolment`; research R6, R16; FR-008 to FR-010).
//!
//! This module is **the single writer of `group_enrolments`**: feature 002 never writes the table.
//! Its transfer and its withdrawal go through [`transfer`] and [`end_enrolments_for_student`], and the
//! student record reads the history through [`enrolments_for_student`]; [`Enrolments`] is 002's
//! `domain::ports::EnrolmentPort` over them, so what the port writes commits or rolls back with the
//! caller's own change.
//!
//! - Groups: create, change the label and the capacity, archive. The programme and the term never
//!   change (a trigger, for any role). Archiving is refused with `group_in_use` while the group has
//!   sessions on or after today that are not `withdrawn`; the check runs here, against `sessions`.
//! - Teaching assignments: assign from a date and end from a date. They are what gives a teacher reach
//!   to a group, its roster and its students (`relationships::teacher`).
//! - Enrolments: add (the capacity is counted on the roster on the start date, in the same statement
//!   that inserts: `capacity_exceeded` first, then the same call with a reason), end, transfer, end for
//!   a withdrawal.
//!
//! Effective dates are today or later (research R6). A new teaching assignment can start in a
//! still-active staff stint's past (FR-008c). A withdrawal may also be dated in the past and ends
//! memberships at `max(effective_on, today)`. Ranges are half-open: `ends_on` is the first day
//! the record no longer covers. Every write records an audit event in the request's transaction, with
//! its reason where one is required (research R16). The group a school-day session belongs to never
//! changes: past sessions keep pointing at the group they were taught in, so a transfer leaves registers
//! and charges attributable (SC-004).

use std::collections::HashMap;

use chrono::NaiveDate;
use domain::calendar::check_effective_date;
use domain::groups::{self as rules, CapacityExceeded, TransferError};
use domain::ports::{EnrolmentPort, EnrolmentSummary, PortError};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit, audit_many};
use crate::context::Request;
use crate::staff::directory::Assignment;
use crate::{Error, Result};

/// The audit actions of groups, assignments and enrolments (research R16). Written through the
/// constants so the access suite can assert one event per action.
pub mod actions {
    pub const GROUP_CREATED: &str = "group.created";
    pub const GROUP_UPDATED: &str = "group.updated";
    /// Needs a reason (`audit::REASON_REQUIRED`).
    pub const GROUP_ARCHIVED: &str = "group.archived";
    pub const ASSIGNMENT_CREATED: &str = "teaching_assignment.created";
    /// Needs a reason (the `.ended` suffix rule).
    pub const ASSIGNMENT_ENDED: &str = "teaching_assignment.ended";
    pub const ENROLMENT_CREATED: &str = "group_enrolment.created";
    /// Needs a reason (the `.ended` suffix rule).
    pub const ENROLMENT_ENDED: &str = "group_enrolment.ended";
    /// A move between two groups, from a date. Needs a reason (`audit::REASON_REQUIRED`).
    pub const ENROLMENT_TRANSFERRED: &str = "group_enrolment.transferred";
    /// An add or a transfer that went over the group's capacity. Needs a reason (`audit::REASON_REQUIRED`).
    pub const CAPACITY_OVERRIDDEN: &str = "group_enrolment.capacity_overridden";

    pub const ALL: [&str; 9] = [
        GROUP_CREATED,
        GROUP_UPDATED,
        GROUP_ARCHIVED,
        ASSIGNMENT_CREATED,
        ASSIGNMENT_ENDED,
        ENROLMENT_CREATED,
        ENROLMENT_ENDED,
        ENROLMENT_TRANSFERRED,
        CAPACITY_OVERRIDDEN,
    ];
}

/// Why a write of this module was refused.
#[derive(Debug)]
pub enum Refusal {
    /// No such group, assignment, enrolment or student in this school.
    NotFound,
    /// An effective date before today (research R6).
    EffectiveDateInPast,
    /// Adding would take the roster past the capacity and no valid reason came with it
    /// (`capacity_exceeded`, `can_override`).
    CapacityExceeded(CapacityExceeded),
    /// A reason that was typed does not fit (the Fluent message id).
    Reason(&'static str),
    /// The student already has a membership of this group that overlaps these dates.
    EnrolmentOverlap,
    /// The teacher already has an assignment to this group that overlaps these dates.
    AssignmentOverlap,
    /// The staff member is not active on the first day of the assignment (`teacher_inactive`).
    TeacherInactive,
    /// The group has sessions on or after today that are not withdrawn (`group_in_use`).
    GroupInUse,
    /// Another active group of the term and programme has this label.
    DuplicateLabel,
    InvalidActivityPeriod,
    /// A disabled programme takes no new groups.
    ProgrammeDisabled,
    /// A programme, term, staff member or student that does not exist in this school (the field).
    UnknownReference(&'static str),
    /// An archived group takes no new teachers and no new students.
    GroupArchived,
    /// A withdrawn or graduated student takes no new membership.
    StudentNotActive,
    /// A transfer between a group and itself.
    SameGroup,
    /// The student has no membership of the source group on the transfer date.
    NotInGroup,
    /// The end is before the start of the record.
    EndBeforeStart,
    /// The record ended already, on or before the date asked (an end can be earlier, never later).
    EndLaterThanCurrent,
    /// The database failed.
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::Postgres(e))
    }
}

pub type Outcome<T> = std::result::Result<T, Refusal>;

/// Maps the constraint errors the three tables can raise to a [`Refusal`].
fn classify(e: tokio_postgres::Error) -> Refusal {
    if let Some(db) = e.as_db_error() {
        let constraint = db.constraint().unwrap_or_default();
        match (db.code().code(), constraint) {
            ("23505", "groups_label_active" | "groups_year_label_active") => return Refusal::DuplicateLabel,
            ("23514", "groups_activity_period") => return Refusal::InvalidActivityPeriod,
            ("23514", "groups_programme_enabled") => return Refusal::ProgrammeDisabled,
            ("23514", "teaching_assignments_staff_active") => return Refusal::TeacherInactive,
            ("23P01", "teaching_assignments_no_overlap") => return Refusal::AssignmentOverlap,
            ("23P01", "group_enrolments_no_overlap") => return Refusal::EnrolmentOverlap,
            ("23503", c) if c.contains("programme") => return Refusal::UnknownReference("programme_id"),
            ("23503", c) if c.contains("academic_year") => return Refusal::UnknownReference("academic_year_id"),
            ("23503", c) if c.contains("term") => return Refusal::UnknownReference("term_id"),
            ("23503", c) if c.contains("staff") => return Refusal::UnknownReference("staff_id"),
            ("23503", c) if c.contains("student") => return Refusal::UnknownReference("student_id"),
            ("23503", c) if c.contains("group") => return Refusal::UnknownReference("group_id"),
            _ => {}
        }
    }
    Refusal::Db(Error::Postgres(e))
}

/// The school-local date of the request.
pub async fn today(req: &Request<'_>) -> Result<NaiveDate> {
    crate::calendar::today(req).await
}

fn name_of(ar: Option<String>, latin: Option<String>) -> String {
    ar.filter(|n| !n.trim().is_empty()).or(latin).unwrap_or_default()
}

fn date_json(d: Option<NaiveDate>) -> Value {
    d.map_or(Value::Null, |d| json!(d.to_string()))
}

/// The roster size of a group on `on`, counted as the roster is read: the memberships that cover
/// that day, of students whose 002 status is `enrolled`.
const ROSTER_COUNT: &str = "SELECT count(*) FROM group_enrolments e \
       JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
      WHERE e.group_id = $1 AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on)";

// ---------------------------------------------------------------------------------------------
// Groups

/// One group, with the roster size today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    pub id: Uuid,
    pub programme_id: Uuid,
    pub programme_name: String,
    pub term_id: Option<Uuid>,
    pub term_label: Option<String>,
    pub academic_year_id: Uuid,
    pub academic_year_label: String,
    pub active_from: NaiveDate,
    pub active_until: NaiveDate,
    pub label: String,
    pub capacity: Option<i32>,
    pub archived: bool,
    /// The roster on the date the row was read for.
    pub student_count: i64,
}

impl GroupRow {
    pub fn period_label(&self) -> String {
        match &self.term_label {
            Some(term) => format!("{} · {term}", self.academic_year_label),
            None => self.academic_year_label.clone(),
        }
    }
}

/// What a group list asks for.
#[derive(Clone, Debug, Default)]
pub struct GroupQuery {
    pub term_id: Option<Uuid>,
    pub academic_year_id: Option<Uuid>,
    pub programme_id: Option<Uuid>,
    /// What was typed in the search box: a part of the label.
    pub q: Option<String>,
    pub include_archived: bool,
    /// Only the groups this person teaches today (a teacher's list).
    pub taught_by_person: Option<Uuid>,
    pub limit: i64,
    pub offset: i64,
}

const GROUP_COLUMNS: &str = "g.id, g.programme_id, p.name, g.term_id, t.label, g.label, g.capacity, g.archived_at IS NOT NULL, \
    (SELECT count(*) FROM group_enrolments e \
       JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
      WHERE e.school_id = g.school_id AND e.group_id = g.id AND e.starts_on <= $1 AND (e.ends_on IS NULL OR $1 < e.ends_on)), \
      y.id, y.label, g.active_from, g.active_until";

const GROUP_FROM: &str = "FROM groups g \
    JOIN programmes p ON p.school_id = g.school_id AND p.id = g.programme_id \
    JOIN academic_years y ON y.school_id = g.school_id AND y.id = g.academic_year_id \
    LEFT JOIN terms t ON t.school_id = g.school_id AND t.id = g.term_id";

fn group_of(r: &tokio_postgres::Row) -> Result<GroupRow> {
    Ok(GroupRow {
        id: r.try_get(0)?,
        programme_id: r.try_get(1)?,
        programme_name: r.try_get(2)?,
        term_id: r.try_get(3)?,
        term_label: r.try_get(4)?,
        label: r.try_get(5)?,
        capacity: r.try_get(6)?,
        archived: r.try_get(7)?,
        student_count: r.try_get(8)?,
        academic_year_id: r.try_get(9)?,
        academic_year_label: r.try_get(10)?,
        active_from: r.try_get(11)?,
        active_until: r.try_get(12)?,
    })
}

/// The groups of the school, by term (newest first), programme and label; `today` is the date the
/// student counts are read for.
pub async fn list(tx: &impl GenericClient, query: &GroupQuery, today: NaiveDate) -> Result<Vec<GroupRow>> {
    let pattern = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()).map(|q| format!("%{}%", q.replace(['%', '_'], "")));
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {GROUP_COLUMNS} {GROUP_FROM} \
                  WHERE ($2::uuid IS NULL OR g.term_id = $2) \
                    AND ($3::uuid IS NULL OR g.programme_id = $3) \
                    AND ($4::text IS NULL OR g.label ILIKE $4) \
                    AND ($5 OR g.archived_at IS NULL) \
                    AND ($6::uuid IS NULL OR EXISTS ( \
                         SELECT 1 FROM teaching_assignments a \
                           JOIN staff st ON st.school_id = a.school_id AND st.id = a.staff_id \
                          WHERE a.school_id = g.school_id AND a.group_id = g.id AND st.person_id = $6 \
                            AND a.starts_on <= $1 AND (a.ends_on IS NULL OR $1 < a.ends_on) \
                            AND st.starts_on <= $1 AND (st.ends_on IS NULL OR $1 < st.ends_on))) \
                    AND ($9::uuid IS NULL OR g.academic_year_id = $9) \
                  ORDER BY y.starts_on DESC, p.name, g.label, g.active_from DESC, g.id \
                  LIMIT $7 OFFSET $8"
            ),
            &[
                (&today, Type::DATE),
                (&query.term_id, Type::UUID),
                (&query.programme_id, Type::UUID),
                (&pattern, Type::TEXT),
                (&query.include_archived, Type::BOOL),
                (&query.taught_by_person, Type::UUID),
                (&query.limit, Type::INT8),
                (&query.offset, Type::INT8),
                (&query.academic_year_id, Type::UUID),
            ],
        )
        .await?;
    rows.iter().map(group_of).collect()
}

/// One group of the school with its roster size on `today`.
pub async fn get(tx: &impl GenericClient, id: Uuid, today: NaiveDate) -> Result<Option<GroupRow>> {
    let rows = tx
        .query_typed(&format!("SELECT {GROUP_COLUMNS} {GROUP_FROM} WHERE g.id = $2"), &[(&today, Type::DATE), (&id, Type::UUID)])
        .await?;
    rows.first().map(group_of).transpose()
}

/// A group to create, already checked for what was typed.
#[derive(Clone, Debug)]
pub struct NewGroup {
    /// The id of the new row (UUIDv7, from the caller).
    pub id: Uuid,
    pub programme_id: Uuid,
    pub term_id: Option<Uuid>,
    pub academic_year_id: Option<Uuid>,
    pub active_from: Option<NaiveDate>,
    pub active_until: Option<NaiveDate>,
    pub label: String,
    pub capacity: Option<i32>,
}

/// Creates a group (`group.created`). The programme must be enabled, the label unused among the
/// term's and programme's active groups.
pub async fn create(req: &Request<'_>, today: NaiveDate, new: &NewGroup) -> Outcome<GroupRow> {
    // The programme's trigger answers "disabled" for a programme it cannot find; an id that is not one
    // of this school's is a reference error instead.
    let programme = req.tx.query_typed("SELECT 1 FROM programmes WHERE id = $1", &[(&new.programme_id, Type::UUID)]).await?;
    if programme.is_empty() {
        return Err(Refusal::UnknownReference("programme_id"));
    }
    req.tx
        .execute_typed(
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, capacity, created_by, academic_year_id, active_from, active_until) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&new.programme_id, Type::UUID),
                (&new.term_id, Type::UUID),
                (&new.label, Type::TEXT),
                (&new.capacity, Type::INT4),
                (&req.actor.membership_id, Type::UUID),
                (&new.academic_year_id, Type::UUID),
                (&new.active_from, Type::DATE),
                (&new.active_until, Type::DATE),
            ],
        )
        .await
        .map_err(classify)?;
    let group = get(&req.tx, new.id, today).await?.ok_or(Refusal::NotFound)?;
    let event = AuditEvent::new(actions::GROUP_CREATED, "group", new.id)
        .change("programme_id", Value::Null, json!(new.programme_id.to_string()))
        .change("term_id", Value::Null, json!(new.term_id))
        .change("academic_year_id", Value::Null, json!(group.academic_year_id))
        .change("active_from", Value::Null, json!(group.active_from.to_string()))
        .change("active_until", Value::Null, json!(group.active_until.to_string()))
        .change("label", Value::Null, json!(new.label))
        .change("capacity", Value::Null, json!(new.capacity));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(group)
}

/// What to change on a group. `None` leaves a field alone; `Some(None)` clears the capacity.
#[derive(Clone, Debug, Default)]
pub struct GroupChange {
    pub label: Option<String>,
    pub capacity: Option<Option<i32>>,
}

/// Changes a group's label or capacity (`group.updated`). Nothing is written, and nothing audited,
/// when nothing changes.
pub async fn update(req: &Request<'_>, id: Uuid, today: NaiveDate, change: &GroupChange) -> Outcome<GroupRow> {
    let old = get(&req.tx, id, today).await?.ok_or(Refusal::NotFound)?;
    let label = change.label.clone().unwrap_or_else(|| old.label.clone());
    let capacity = change.capacity.unwrap_or(old.capacity);
    if label == old.label && capacity == old.capacity {
        return Ok(old);
    }
    req.tx
        .execute_typed(
            "UPDATE groups SET label = $2, capacity = $3 WHERE id = $1",
            &[(&id, Type::UUID), (&label, Type::TEXT), (&capacity, Type::INT4)],
        )
        .await
        .map_err(classify)?;
    let mut event = AuditEvent::new(actions::GROUP_UPDATED, "group", id);
    if label != old.label {
        event = event.change("label", json!(old.label), json!(label));
    }
    if capacity != old.capacity {
        event = event.change("capacity", json!(old.capacity), json!(capacity));
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id, today).await?.ok_or(Refusal::NotFound)
}

/// How many sessions of the group on or after `today` are not `withdrawn`: what keeps a group from
/// being archived.
pub async fn sessions_in_use(tx: &impl GenericClient, id: Uuid, today: NaiveDate) -> Result<i64> {
    let rows = tx
        .query_typed(
            "SELECT count(*) FROM sessions WHERE group_id = $1 AND session_date >= $2 AND status <> 'withdrawn'",
            &[(&id, Type::UUID), (&today, Type::DATE)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Archives a group (`group.archived`, with the reason). Refused with [`Refusal::GroupInUse`] while it
/// has sessions on or after today that are not withdrawn. Archiving an archived group changes nothing.
pub async fn archive(req: &Request<'_>, id: Uuid, today: NaiveDate, reason: &str) -> Outcome<GroupRow> {
    let old = get(&req.tx, id, today).await?.ok_or(Refusal::NotFound)?;
    if old.archived {
        return Ok(old);
    }
    if sessions_in_use(&req.tx, id, today).await? > 0 {
        return Err(Refusal::GroupInUse);
    }
    req.tx.execute_typed("UPDATE groups SET archived_at = now() WHERE id = $1 AND archived_at IS NULL", &[(&id, Type::UUID)]).await?;
    let event = AuditEvent::new(actions::GROUP_ARCHIVED, "group", id).reason(reason).change("archived", json!(false), json!(true));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, id, today).await?.ok_or(Refusal::NotFound)
}

// ---------------------------------------------------------------------------------------------
// Teaching assignments

const ASSIGNMENT_SELECT: &str = "SELECT a.id, a.group_id, g.label, a.staff_id, p.name_ar, p.name_latin, a.starts_on, a.ends_on, a.ended_reason \
     FROM teaching_assignments a \
     JOIN groups g ON g.school_id = a.school_id AND g.id = a.group_id \
     JOIN staff s ON s.school_id = a.school_id AND s.id = a.staff_id \
     JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id";

fn assignment_of(r: &tokio_postgres::Row) -> Result<Assignment> {
    Ok(Assignment {
        id: r.try_get(0)?,
        group_id: r.try_get(1)?,
        group_label: r.try_get(2)?,
        staff_id: r.try_get(3)?,
        staff_name: name_of(r.try_get(4)?, r.try_get(5)?),
        starts_on: r.try_get(6)?,
        ends_on: r.try_get(7)?,
        ended_reason: r.try_get(8)?,
    })
}

/// The teaching assignments of a group, current and future first, then past ones.
pub async fn assignments_of_group(tx: &impl GenericClient, group_id: Uuid) -> Result<Vec<Assignment>> {
    let rows = tx
        .query_typed(
            &format!("{ASSIGNMENT_SELECT} WHERE a.group_id = $1 ORDER BY (a.ends_on IS NOT NULL), a.starts_on DESC, p.name_search, a.id"),
            &[(&group_id, Type::UUID)],
        )
        .await?;
    rows.iter().map(assignment_of).collect()
}

/// One assignment.
pub async fn assignment(tx: &impl GenericClient, id: Uuid) -> Result<Option<Assignment>> {
    let rows = tx.query_typed(&format!("{ASSIGNMENT_SELECT} WHERE a.id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(assignment_of).transpose()
}

/// A teacher of a group as a list shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeacherRef {
    pub staff_id: Uuid,
    pub name: String,
}

/// The teachers each of `group_ids` has on `on` (assignments current that day), by name.
pub async fn teachers_on(tx: &impl GenericClient, group_ids: &[Uuid], on: NaiveDate) -> Result<HashMap<Uuid, Vec<TeacherRef>>> {
    let mut map: HashMap<Uuid, Vec<TeacherRef>> = HashMap::new();
    if group_ids.is_empty() {
        return Ok(map);
    }
    let rows = tx
        .query_typed(
            "SELECT a.group_id, a.staff_id, p.name_ar, p.name_latin FROM teaching_assignments a \
               JOIN staff s ON s.school_id = a.school_id AND s.id = a.staff_id \
               JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE a.group_id = ANY ($1) AND a.starts_on <= $2 AND (a.ends_on IS NULL OR $2 < a.ends_on) \
              ORDER BY p.name_search, a.id",
            &[(&group_ids, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in &rows {
        map.entry(r.try_get(0)?).or_default().push(TeacherRef { staff_id: r.try_get(1)?, name: name_of(r.try_get(2)?, r.try_get(3)?) });
    }
    Ok(map)
}

/// A teaching assignment to create.
#[derive(Clone, Debug)]
pub struct NewAssignment {
    pub id: Uuid,
    pub group_id: Uuid,
    pub staff_id: Uuid,
    pub starts_on: NaiveDate,
}

/// Assigns a teacher to a group from a date (`teaching_assignment.created`). The staff stint must
/// cover the start date and must still be active today for a past start (FR-008c).
/// Assignments for the same teacher and group cannot overlap.
pub async fn assign(req: &Request<'_>, today: NaiveDate, new: &NewAssignment) -> Outcome<Assignment> {
    let group = req
        .tx
        .query_typed("SELECT archived_at IS NOT NULL FROM groups WHERE id = $1", &[(&new.group_id, Type::UUID)])
        .await?;
    match group.first() {
        None => return Err(Refusal::NotFound),
        Some(r) if r.try_get::<_, bool>(0)? => return Err(Refusal::GroupArchived),
        Some(_) => {}
    }
    // Lock the stint against concurrent ending. The insert trigger checks the effective start.
    let staff = req.tx
        .query_typed("SELECT ends_on IS NULL OR ends_on > $2 FROM staff WHERE id = $1 FOR SHARE", &[(&new.staff_id, Type::UUID), (&today, Type::DATE)])
        .await?;
    let staff = staff.first().ok_or(Refusal::UnknownReference("staff_id"))?;
    if !staff.try_get::<_, bool>(0)? {
        return Err(Refusal::TeacherInactive);
    }
    req.tx
        .execute_typed(
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&new.group_id, Type::UUID),
                (&new.staff_id, Type::UUID),
                (&new.starts_on, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await
        .map_err(classify)?;
    let event = AuditEvent::new(actions::ASSIGNMENT_CREATED, "teaching_assignment", new.id)
        .change("group_id", Value::Null, json!(new.group_id.to_string()))
        .change("staff_id", Value::Null, json!(new.staff_id.to_string()))
        .change("starts_on", Value::Null, json!(new.starts_on.to_string()));
    audit(&req.tx, req, req.request_id, &event).await?;
    assignment(&req.tx, new.id).await?.ok_or(Refusal::NotFound)
}

/// Ends a teaching assignment from `effective_on` (exclusive: the teacher no longer reaches the group
/// that day), with a reason (`teaching_assignment.ended`). Today or later; not before the assignment
/// starts; never later than an end already set. Reach follows at once: it is read against the date asked.
pub async fn end_assignment(req: &Request<'_>, id: Uuid, today: NaiveDate, effective_on: NaiveDate, reason: &str) -> Outcome<Assignment> {
    check_effective_date(effective_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    let rows = req
        .tx
        .query_typed("SELECT starts_on, ends_on FROM teaching_assignments WHERE id = $1 FOR UPDATE", &[(&id, Type::UUID)])
        .await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    let (starts_on, current): (NaiveDate, Option<NaiveDate>) = (row.try_get(0)?, row.try_get(1)?);
    if effective_on < starts_on {
        return Err(Refusal::EndBeforeStart);
    }
    if current.is_some_and(|c| effective_on > c) {
        return Err(Refusal::EndLaterThanCurrent);
    }
    req.tx
        .execute_typed(
            "UPDATE teaching_assignments SET ends_on = $2, ended_reason = $3 WHERE id = $1",
            &[(&id, Type::UUID), (&effective_on, Type::DATE), (&reason, Type::TEXT)],
        )
        .await?;
    let event = AuditEvent::new(actions::ASSIGNMENT_ENDED, "teaching_assignment", id)
        .reason(reason)
        .change("ends_on", date_json(current), json!(effective_on.to_string()));
    audit(&req.tx, req, req.request_id, &event).await?;
    assignment(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

// ---------------------------------------------------------------------------------------------
// Enrolments

/// One membership of a student in a group, with the names a page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrolmentRow {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub programme_name: String,
    pub student_id: Uuid,
    pub student_name: String,
    pub starts_on: NaiveDate,
    /// Exclusive: the first day the student is no longer in the group.
    pub ends_on: Option<NaiveDate>,
    pub ended_reason: Option<String>,
    pub transferred_from_id: Option<Uuid>,
    pub capacity_override_reason: Option<String>,
}

impl EnrolmentRow {
    /// Whether the membership covers `on`.
    pub fn covers(&self, on: NaiveDate) -> bool {
        rules::covers(self.starts_on, self.ends_on, on)
    }
}

const ENROLMENT_SELECT: &str = "SELECT e.id, e.group_id, g.label, pr.name, e.student_id, p.name_ar, p.name_latin, \
        e.starts_on, e.ends_on, e.ended_reason, e.transferred_from_id, e.capacity_override_reason \
     FROM group_enrolments e \
     JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
     JOIN programmes pr ON pr.school_id = g.school_id AND pr.id = g.programme_id \
     JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id \
     JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id";

fn enrolment_of(r: &tokio_postgres::Row) -> Result<EnrolmentRow> {
    Ok(EnrolmentRow {
        id: r.try_get(0)?,
        group_id: r.try_get(1)?,
        group_label: r.try_get(2)?,
        programme_name: r.try_get(3)?,
        student_id: r.try_get(4)?,
        student_name: name_of(r.try_get(5)?, r.try_get(6)?),
        starts_on: r.try_get(7)?,
        ends_on: r.try_get(8)?,
        ended_reason: r.try_get(9)?,
        transferred_from_id: r.try_get(10)?,
        capacity_override_reason: r.try_get(11)?,
    })
}

/// One membership.
pub async fn enrolment(tx: &impl GenericClient, id: Uuid) -> Result<Option<EnrolmentRow>> {
    let rows = tx.query_typed(&format!("{ENROLMENT_SELECT} WHERE e.id = $1"), &[(&id, Type::UUID)]).await?;
    rows.first().map(enrolment_of).transpose()
}

/// The memberships of a group, by student name. Without `include_ended`, only those that have not
/// ended by `today`.
pub async fn enrolments_of_group(tx: &impl GenericClient, group_id: Uuid, include_ended: bool, today: NaiveDate) -> Result<Vec<EnrolmentRow>> {
    let rows = tx
        .query_typed(
            &format!(
                "{ENROLMENT_SELECT} WHERE e.group_id = $1 AND ($3 OR e.ends_on IS NULL OR e.ends_on > $2) \
                  ORDER BY (e.ends_on IS NOT NULL AND e.ends_on <= $2), p.name_search, e.starts_on DESC, e.id"
            ),
            &[(&group_id, Type::UUID), (&today, Type::DATE), (&include_ended, Type::BOOL)],
        )
        .await?;
    rows.iter().map(enrolment_of).collect()
}

/// A student's group history, newest first: what the Groups tab of the student record shows.
pub async fn enrolments_for_student(tx: &impl GenericClient, student_id: Uuid) -> Result<Vec<EnrolmentRow>> {
    let rows = tx
        .query_typed(&format!("{ENROLMENT_SELECT} WHERE e.student_id = $1 ORDER BY e.starts_on DESC, g.label, e.id"), &[(&student_id, Type::UUID)])
        .await?;
    rows.iter().map(enrolment_of).collect()
}

/// One student on a roster: the name and nothing else (a teacher reads this; numbers are never here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterEntry {
    pub student_id: Uuid,
    pub name: String,
}

/// The roster of a group on `on`: the students whose membership covers that date and whose 002 status
/// is `enrolled`, by name. Names only.
pub async fn roster(tx: &impl GenericClient, group_id: Uuid, on: NaiveDate) -> Result<Vec<RosterEntry>> {
    let rows = tx
        .query_typed(
            "SELECT s.id, p.name_ar, p.name_latin FROM group_enrolments e \
               JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
               JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE e.group_id = $1 AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on) \
              ORDER BY p.name_search, s.id",
            &[(&group_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok(RosterEntry { student_id: r.try_get(0)?, name: name_of(r.try_get(1)?, r.try_get(2)?) })).collect()
}

/// The roster size of a group on `on` (the capacity is counted on the start date).
pub async fn roster_count(tx: &impl GenericClient, group_id: Uuid, on: NaiveDate) -> Result<i64> {
    Ok(tx.query_typed(ROSTER_COUNT, &[(&group_id, Type::UUID), (&on, Type::DATE)]).await?[0].try_get(0)?)
}

/// A membership to add. `capacity_override_reason` is what the person typed when asked to confirm an
/// over-capacity add; it is stored, and audited, only when the add really exceeds the capacity.
#[derive(Clone, Debug)]
pub struct NewEnrolment {
    pub id: Uuid,
    pub group_id: Uuid,
    pub student_id: Uuid,
    pub starts_on: NaiveDate,
    pub capacity_override_reason: Option<String>,
}

/// Inserts a membership, locking the group first so two concurrent adds cannot both take the last
/// place, then counting the roster on the start date and inserting in **one statement**. Returns
/// whether the capacity was overridden.
async fn insert_enrolment(req: &Request<'_>, new: &NewEnrolment, transferred_from: Option<Uuid>) -> Outcome<bool> {
    let group = req
        .tx
        .query_typed("SELECT capacity, archived_at IS NOT NULL FROM groups WHERE id = $1 FOR UPDATE", &[(&new.group_id, Type::UUID)])
        .await?;
    let Some(group) = group.first() else { return Err(Refusal::NotFound) };
    let capacity: Option<i32> = group.try_get(0)?;
    if group.try_get::<_, bool>(1)? {
        return Err(Refusal::GroupArchived);
    }
    let student = req.tx.query_typed("SELECT status::text FROM students WHERE id = $1", &[(&new.student_id, Type::UUID)]).await?;
    match student.first().map(|r| r.try_get::<_, String>(0)).transpose()?.as_deref() {
        None => return Err(Refusal::UnknownReference("student_id")),
        Some("withdrawn" | "graduated") => return Err(Refusal::StudentNotActive),
        Some(_) => {}
    }
    // A reason that was typed must be a valid one, even when the group has room (then it is dropped).
    let typed = new.capacity_override_reason.as_deref().map(str::trim).filter(|r| !r.is_empty());
    let typed = typed.map(rules::reason).transpose().map_err(Refusal::Reason)?;

    let rows = req
        .tx
        .query_typed(
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, transferred_from_id, capacity_override_reason, created_by) \
             SELECT $1, g.school_id, g.id, $3, $4, $6, \
                    CASE WHEN g.capacity IS NOT NULL AND c.n >= g.capacity THEN $5::text END, $7 \
               FROM groups g, LATERAL ( \
                    SELECT count(*) AS n FROM group_enrolments e \
                      JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
                     WHERE e.group_id = g.id AND e.starts_on <= $4 AND (e.ends_on IS NULL OR $4 < e.ends_on)) c \
              WHERE g.id = $2 AND g.archived_at IS NULL \
                AND (g.capacity IS NULL OR c.n < g.capacity OR $5::text IS NOT NULL) \
             RETURNING capacity_override_reason",
            &[
                (&new.id, Type::UUID),
                (&new.group_id, Type::UUID),
                (&new.student_id, Type::UUID),
                (&new.starts_on, Type::DATE),
                (&typed, Type::TEXT),
                (&transferred_from, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await
        .map_err(classify)?;
    let Some(inserted) = rows.first() else {
        let count = roster_count(&req.tx, new.group_id, new.starts_on).await?;
        let capacity = capacity.unwrap_or(i32::MAX);
        return Err(Refusal::CapacityExceeded(CapacityExceeded { capacity, count }));
    };
    let stored: Option<String> = inserted.try_get(0)?;
    Ok(stored.is_some())
}

fn created_event(new: &NewEnrolment) -> AuditEvent {
    AuditEvent::new(actions::ENROLMENT_CREATED, "group_enrolment", new.id)
        .change("group_id", Value::Null, json!(new.group_id.to_string()))
        .change("student_id", Value::Null, json!(new.student_id.to_string()))
        .change("starts_on", Value::Null, json!(new.starts_on.to_string()))
}

fn override_event(new: &NewEnrolment, reason: &str) -> AuditEvent {
    AuditEvent::new(actions::CAPACITY_OVERRIDDEN, "group_enrolment", new.id)
        .reason(reason)
        .change("group_id", Value::Null, json!(new.group_id.to_string()))
        .change("starts_on", Value::Null, json!(new.starts_on.to_string()))
}

/// Adds a student to a group from a date (`group_enrolment.created`). The start is today or later.
/// When the roster on that date is already at the capacity, the add is refused with
/// [`Refusal::CapacityExceeded`] (the office may repeat it with `capacity_override_reason`, which is
/// stored and audited as `group_enrolment.capacity_overridden`). A student may be in several groups;
/// two overlapping memberships of one group are refused.
pub async fn add(req: &Request<'_>, today: NaiveDate, new: &NewEnrolment) -> Outcome<EnrolmentRow> {
    check_effective_date(new.starts_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    let overridden = insert_enrolment(req, new, None).await?;
    let mut events = vec![created_event(new)];
    if overridden {
        let reason = new.capacity_override_reason.as_deref().map(str::trim).unwrap_or_default();
        events.push(override_event(new, reason));
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    enrolment(&req.tx, new.id).await?.ok_or(Refusal::NotFound)
}

/// What [`add_many`] and [`place`] did with each student.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub added: Vec<Uuid>,
    /// Already in the group on the start date or later: left as they are.
    pub already: Vec<Uuid>,
    /// Left out because the group is full (only [`place`]).
    pub full: Vec<Uuid>,
    /// Left out because the group is archived (only [`place`]).
    pub archived: Vec<Uuid>,
}

/// Adds several students to one group from one date (FR-010a). Students already in it are skipped and
/// counted. All or nothing otherwise: an archived group, an unknown or archived student, or more
/// students than places without `capacity_override_reason` refuses the whole call before anything is
/// written. With the reason, it is stored for the students over the capacity only.
pub async fn add_many(req: &Request<'_>, today: NaiveDate, group_id: Uuid, students: &[(Uuid, Uuid)], starts_on: NaiveDate, capacity_override_reason: Option<&str>) -> Outcome<Placed> {
    check_effective_date(starts_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    let reason = capacity_override_reason.map(str::trim).filter(|r| !r.is_empty()).map(rules::reason).transpose().map_err(Refusal::Reason)?;
    let rows: Vec<(Uuid, Uuid, Uuid)> = students.iter().map(|(id, student)| (*id, group_id, *student)).collect();
    write_many(req, &rows, starts_on, reason.as_deref(), true).await
}

/// Puts each student of `rows` (`(membership id, group, student)`) in their group from `starts_on`,
/// leaving out, and reporting, those whose group is full or archived: an import never stops on a group.
pub async fn place(req: &Request<'_>, rows: &[(Uuid, Uuid, Uuid)], starts_on: NaiveDate) -> Outcome<Placed> {
    write_many(req, rows, starts_on, None, false).await
}

/// The memberships of [`add_many`] and [`place`], in four statements whatever their number. The groups
/// are locked first, so two concurrent adds cannot both take the last place.
async fn write_many(req: &Request<'_>, rows: &[(Uuid, Uuid, Uuid)], starts_on: NaiveDate, reason: Option<&str>, whole: bool) -> Outcome<Placed> {
    let mut placed = Placed::default();
    if rows.is_empty() {
        return Ok(placed);
    }
    let mut seen = std::collections::HashSet::new();
    let rows: Vec<(Uuid, Uuid, Uuid)> = rows.iter().copied().filter(|(_, g, s)| seen.insert((*g, *s))).collect();
    let group_ids: Vec<Uuid> = rows.iter().map(|r| r.1).collect();
    let student_ids: Vec<Uuid> = rows.iter().map(|r| r.2).collect();
    let locked = req
        .tx
        .query_typed("SELECT id, capacity, archived_at IS NOT NULL FROM groups WHERE id = ANY ($1) ORDER BY id FOR UPDATE", &[(&group_ids, Type::UUID_ARRAY)])
        .await?;
    let mut groups: HashMap<Uuid, (Option<i32>, bool)> = HashMap::new();
    for r in &locked {
        groups.insert(r.try_get(0)?, (r.try_get(1)?, r.try_get(2)?));
    }
    let found = req
        .tx
        .query_typed(
            "WITH c AS MATERIALIZED ( \
                SELECT e.group_id, count(*) AS n FROM group_enrolments e \
                  JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
                 WHERE e.group_id = ANY ($1) AND e.starts_on <= $3 AND (e.ends_on IS NULL OR $3 < e.ends_on) \
                 GROUP BY e.group_id) \
             SELECT s.status::text, coalesce(c.n, 0), \
                    EXISTS (SELECT 1 FROM group_enrolments e WHERE e.group_id = u.group_id AND e.student_id = u.student_id \
                               AND e.ends_on IS DISTINCT FROM e.starts_on AND (e.ends_on IS NULL OR e.ends_on > $3)) \
               FROM unnest($1::uuid[], $2::uuid[]) WITH ORDINALITY AS u(group_id, student_id, ord) \
               LEFT JOIN students s ON s.id = u.student_id \
               LEFT JOIN c ON c.group_id = u.group_id \
              ORDER BY u.ord",
            &[(&group_ids, Type::UUID_ARRAY), (&student_ids, Type::UUID_ARRAY), (&starts_on, Type::DATE)],
        )
        .await?;
    let mut taken: HashMap<Uuid, i64> = HashMap::new();
    let mut write: Vec<NewEnrolment> = Vec::new();
    for ((id, group_id, student_id), r) in rows.iter().copied().zip(&found) {
        let Some((capacity, archived)) = groups.get(&group_id).copied() else { return Err(Refusal::NotFound) };
        let status: Option<String> = r.try_get(0)?;
        match status.as_deref() {
            None => return Err(Refusal::UnknownReference("student_ids")),
            Some("withdrawn" | "graduated") => return Err(Refusal::StudentNotActive),
            Some(_) => {}
        }
        if archived {
            if whole {
                return Err(Refusal::GroupArchived);
            }
            placed.archived.push(student_id);
            continue;
        }
        if r.try_get::<_, bool>(2)? {
            placed.already.push(student_id);
            continue;
        }
        let count: i64 = r.try_get(1)?;
        let used = taken.entry(group_id).or_insert(count);
        let over = capacity.is_some_and(|c| *used >= i64::from(c));
        if over && reason.is_none() {
            if whole {
                return Err(Refusal::CapacityExceeded(CapacityExceeded { capacity: capacity.unwrap_or(i32::MAX), count }));
            }
            placed.full.push(student_id);
            continue;
        }
        *used += 1;
        placed.added.push(student_id);
        write.push(NewEnrolment { id, group_id, student_id, starts_on, capacity_override_reason: reason.filter(|_| over).map(str::to_string) });
    }
    if write.is_empty() {
        return Ok(placed);
    }
    let ids: Vec<Uuid> = write.iter().map(|w| w.id).collect();
    let group_ids: Vec<Uuid> = write.iter().map(|w| w.group_id).collect();
    let student_ids: Vec<Uuid> = write.iter().map(|w| w.student_id).collect();
    let reasons: Vec<Option<&str>> = write.iter().map(|w| w.capacity_override_reason.as_deref()).collect();
    req.tx
        .execute_typed(
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, capacity_override_reason, created_by) \
             SELECT u.id, $5, u.group_id, u.student_id, $6, u.reason, $7 \
               FROM unnest($1::uuid[], $2::uuid[], $3::uuid[], $4::text[]) AS u(id, group_id, student_id, reason)",
            &[
                (&ids, Type::UUID_ARRAY),
                (&group_ids, Type::UUID_ARRAY),
                (&student_ids, Type::UUID_ARRAY),
                (&reasons, Type::TEXT_ARRAY),
                (&req.actor.school_id, Type::UUID),
                (&starts_on, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await
        .map_err(classify)?;
    let mut events = Vec::with_capacity(write.len());
    for new in &write {
        events.push(created_event(new));
        if let Some(why) = &new.capacity_override_reason {
            events.push(override_event(new, why));
        }
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(placed)
}

/// Ends a membership from `effective_on` (exclusive), with a reason (`group_enrolment.ended`). Today or
/// later; not before the membership starts (end a membership that has not begun on its own start day);
/// never later than an end already set. The roster of an earlier date is unchanged.
pub async fn end(req: &Request<'_>, id: Uuid, today: NaiveDate, effective_on: NaiveDate, reason: &str) -> Outcome<EnrolmentRow> {
    check_effective_date(effective_on, today).map_err(|_| Refusal::EffectiveDateInPast)?;
    let rows = req.tx.query_typed("SELECT starts_on, ends_on FROM group_enrolments WHERE id = $1 FOR UPDATE", &[(&id, Type::UUID)]).await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    let (starts_on, current): (NaiveDate, Option<NaiveDate>) = (row.try_get(0)?, row.try_get(1)?);
    if effective_on < starts_on {
        return Err(Refusal::EndBeforeStart);
    }
    if current.is_some_and(|c| effective_on > c) {
        return Err(Refusal::EndLaterThanCurrent);
    }
    req.tx
        .execute_typed(
            "UPDATE group_enrolments SET ends_on = $2, ended_reason = $3 WHERE id = $1",
            &[(&id, Type::UUID), (&effective_on, Type::DATE), (&reason, Type::TEXT)],
        )
        .await?;
    let event = AuditEvent::new(actions::ENROLMENT_ENDED, "group_enrolment", id)
        .reason(reason)
        .change("ends_on", date_json(current), json!(effective_on.to_string()));
    audit(&req.tx, req, req.request_id, &event).await?;
    enrolment(&req.tx, id).await?.ok_or(Refusal::NotFound)
}

/// A move of a student between two groups.
#[derive(Clone, Debug)]
pub struct Transfer {
    /// The id of the new membership (UUIDv7, from the caller).
    pub new_id: Uuid,
    pub student_id: Uuid,
    pub from_group_id: Uuid,
    pub to_group_id: Uuid,
    pub effective_on: NaiveDate,
    pub reason: String,
    /// For an over-capacity target group, as in [`NewEnrolment`].
    pub capacity_override_reason: Option<String>,
}

/// The one transfer action (`group_enrolment.transferred`): ends the student's membership of the old
/// group at `ends_on = effective_on` and creates the membership of the new group from the same day,
/// with `transferred_from_id`, in the request's transaction. Past rosters, sessions, registers and
/// charges stay with the old group (SC-004). The date is today or later. The target's capacity is
/// counted on the transfer date, as for an add. The student's other groups are untouched.
pub async fn transfer(req: &Request<'_>, today: NaiveDate, t: &Transfer) -> Outcome<EnrolmentRow> {
    rules::check_transfer(&t.from_group_id, &t.to_group_id, t.effective_on, today).map_err(|e| match e {
        TransferError::SameGroup => Refusal::SameGroup,
        TransferError::InPast => Refusal::EffectiveDateInPast,
    })?;
    let old = req
        .tx
        .query_typed(
            "SELECT id, ends_on FROM group_enrolments \
              WHERE group_id = $1 AND student_id = $2 AND starts_on <= $3 AND (ends_on IS NULL OR $3 < ends_on) FOR UPDATE",
            &[(&t.from_group_id, Type::UUID), (&t.student_id, Type::UUID), (&t.effective_on, Type::DATE)],
        )
        .await?;
    let old = old.first().ok_or(Refusal::NotInGroup)?;
    let (old_id, old_end): (Uuid, Option<NaiveDate>) = (old.try_get(0)?, old.try_get(1)?);

    // The new membership first: a refusal (capacity, overlap, an archived target) leaves the old one
    // untouched, and the foreign key finds the old row.
    let new = NewEnrolment {
        id: t.new_id,
        group_id: t.to_group_id,
        student_id: t.student_id,
        starts_on: t.effective_on,
        capacity_override_reason: t.capacity_override_reason.clone(),
    };
    let overridden = insert_enrolment(req, &new, Some(old_id)).await?;
    req.tx
        .execute_typed(
            "UPDATE group_enrolments SET ends_on = $2, ended_reason = $3 WHERE id = $1",
            &[(&old_id, Type::UUID), (&t.effective_on, Type::DATE), (&t.reason, Type::TEXT)],
        )
        .await?;
    let mut events = vec![
        AuditEvent::new(actions::ENROLMENT_TRANSFERRED, "group_enrolment", t.new_id)
            .reason(&t.reason)
            .change("student_id", Value::Null, json!(t.student_id.to_string()))
            .change("group_id", json!(t.from_group_id.to_string()), json!(t.to_group_id.to_string()))
            .change("effective_on", Value::Null, json!(t.effective_on.to_string()))
            .change("ended_enrolment_id", Value::Null, json!(old_id.to_string()))
            .change("ends_on", date_json(old_end), json!(t.effective_on.to_string())),
    ];
    if overridden {
        let reason = t.capacity_override_reason.as_deref().map(str::trim).unwrap_or_default();
        events.push(override_event(&new, reason));
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    enrolment(&req.tx, t.new_id).await?.ok_or(Refusal::NotFound)
}

/// Ends every open membership of a withdrawn student in the same transaction as the withdrawal, at
/// `max(effective_on, today)`: a withdrawal dated in the past never rewrites a past roster. A
/// membership that has not started by then is ended at its own start (an empty period kept for
/// history). A membership that ends earlier already is left alone. Audited as `group_enrolment.ended`,
/// one event per membership, with the reason. Returns the memberships ended.
pub async fn end_enrolments_for_student(req: &Request<'_>, student_id: Uuid, effective_on: NaiveDate, reason: &str) -> Outcome<Vec<Uuid>> {
    let today = today(req).await?;
    let end = rules::withdrawal_end(effective_on, today);
    let rows = req
        .tx
        .query_typed(
            "UPDATE group_enrolments SET ends_on = greatest(starts_on, $2), ended_reason = $3 \
              WHERE student_id = $1 AND (ends_on IS NULL OR ends_on > greatest(starts_on, $2)) \
             RETURNING id, ends_on",
            &[(&student_id, Type::UUID), (&end, Type::DATE), (&reason, Type::TEXT)],
        )
        .await?;
    let mut ids = Vec::with_capacity(rows.len());
    let mut events = Vec::with_capacity(rows.len());
    for r in &rows {
        let id: Uuid = r.try_get(0)?;
        let ended: NaiveDate = r.try_get(1)?;
        ids.push(id);
        events.push(
            AuditEvent::new(actions::ENROLMENT_ENDED, "group_enrolment", id)
                .reason(reason)
                .change("ends_on", Value::Null, json!(ended.to_string()))
                .change("student_id", Value::Null, json!(student_id.to_string())),
        );
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(ids)
}

// ---------------------------------------------------------------------------------------------
// The port of feature 002

/// 002's `EnrolmentPort` over this module, reading and writing in the request's transaction:
/// `Enrolments::new(&request)`.
pub struct Enrolments<'r, 'c> {
    req: &'r Request<'c>,
}

impl<'r, 'c> Enrolments<'r, 'c> {
    pub fn new(req: &'r Request<'c>) -> Self {
        Enrolments { req }
    }
}

fn port_error(e: impl std::fmt::Display) -> PortError {
    PortError(e.to_string())
}

impl EnrolmentPort for Enrolments<'_, '_> {
    async fn list_for_student(&self, student_id: Uuid) -> std::result::Result<Vec<EnrolmentSummary>, PortError> {
        let rows = enrolments_for_student(&self.req.tx, student_id).await.map_err(port_error)?;
        Ok(rows
            .into_iter()
            .map(|e| EnrolmentSummary {
                id: e.id,
                group_id: e.group_id,
                group_label: e.group_label,
                programme_name: e.programme_name,
                starts_on: e.starts_on,
                ends_on: e.ends_on,
                ended_reason: e.ended_reason,
            })
            .collect())
    }

    async fn end_enrolments_for_student(&self, student_id: Uuid, effective_on: NaiveDate, reason: &str) -> std::result::Result<(), PortError> {
        end_enrolments_for_student(self.req, student_id, effective_on, reason).await.map(|_| ()).map_err(|r| match r {
            Refusal::Db(e) => port_error(e),
            other => port_error(format!("{other:?}")),
        })
    }
}
