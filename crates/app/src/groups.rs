//! Groups, teaching assignments and student memberships: the rules the web pages and the API share
//! (feature 003 US3; FR-008 to FR-010, FR-021).
//!
//! A page or an API handler reads its request into the inputs below (dates as text, ISO `YYYY-MM-DD`;
//! an end or a transfer takes the first day the change applies, which is stored as the exclusive
//! `ends_on`), calls one function and gets the stored row or a [`Failed`]. What was typed is checked by
//! `domain::groups` and `domain::calendar`; what only the database can decide comes back as
//! `db::groups::Refusal` and is worded here once, so both surfaces refuse the same way. Effective dates
//! follow research R6, including the late assignment start in FR-008c. Every write is audited by
//! `db::groups` in the request's transaction.
//!
//! Reading follows research R8: the office reads and manages groups and memberships; a teacher reads
//! the roster of a group they are assigned to on the date asked, names only (the policy asks
//! `db::relationships::teacher` at read time, so an ended assignment removes reach the same day); a
//! student's group history is the office's or a teacher who currently reaches the student. No function
//! here reads a phone number.

use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::groups::{self, EnrolmentRow, GroupChange, GroupQuery, GroupRow, NewAssignment, NewEnrolment, NewGroup, Placed, Refusal, RosterEntry, TeacherRef, Transfer};
use db::staff::directory::Assignment;
use domain::calendar as calendar_rules;
use domain::groups as rules;
use domain::groups::CapacityExceeded;
use domain::{Action, Decision, Resource};
use uuid::Uuid;

use crate::Relationships;
use crate::calendar::{Errors, Refused};
use crate::http::{ProblemCode, uuid_v7};
use crate::page::{member, may};

/// How many groups a page or an API page shows.
pub const PAGE_SIZE: i64 = 50;

/// Why a write was refused: the shared refusals of the calendar and staff pages, or an add that would
/// take a group past its capacity (the office may repeat it with a reason: `can_override`).
#[derive(Debug)]
pub enum Failed {
    Refused(Refused),
    CapacityExceeded(CapacityExceeded),
}

impl From<Refused> for Failed {
    fn from(r: Refused) -> Failed {
        Failed::Refused(r)
    }
}

impl From<db::Error> for Failed {
    fn from(e: db::Error) -> Failed {
        Failed::Refused(Refused::Internal(e.to_string()))
    }
}

pub type Outcome<T> = std::result::Result<T, Failed>;

fn one(field: &'static str, key: &'static str) -> Failed {
    Failed::Refused(Refused::Invalid(Errors::from([(field, key)])))
}

impl Failed {
    /// The refusal of a write. `date_field` is the form field an effective date in the past is shown on.
    fn of(r: Refusal, date_field: &'static str) -> Failed {
        match r {
            Refusal::NotFound => Failed::Refused(Refused::NotFound),
            Refusal::EffectiveDateInPast => Failed::Refused(Refused::Code { code: ProblemCode::EffectiveDateInPast, field: Some(date_field) }),
            Refusal::CapacityExceeded(c) => Failed::CapacityExceeded(c),
            Refusal::Reason(key) => one("capacity_override_reason", key),
            Refusal::EnrolmentOverlap => Failed::Refused(Refused::Code { code: ProblemCode::EnrolmentOverlap, field: Some(date_field) }),
            Refusal::AssignmentOverlap => one("staff_id", "groups-error-assignment-overlap"),
            Refusal::TeacherInactive => Failed::Refused(Refused::Code { code: ProblemCode::TeacherInactive, field: Some(date_field) }),
            Refusal::GroupInUse => Failed::Refused(Refused::Code { code: ProblemCode::GroupInUse, field: None }),
            Refusal::DuplicateLabel => one("label", "groups-error-label-taken"),
            Refusal::InvalidActivityPeriod => one("active_until", "groups-error-activity-period"),
            Refusal::ProgrammeDisabled => one("programme_id", "groups-error-programme-disabled"),
            Refusal::UnknownReference(field) => one(field, "validation-choice-invalid"),
            Refusal::GroupArchived => one("group_id", "groups-error-archived"),
            Refusal::StudentNotActive => one("student_id", "groups-error-student-inactive"),
            Refusal::SameGroup => one("to_group_id", "groups-error-same-group"),
            Refusal::NotInGroup => one("from_group_id", "groups-error-not-in-group"),
            Refusal::EndBeforeStart => one(date_field, "groups-error-end-before-start"),
            Refusal::EndLaterThanCurrent => one(date_field, "groups-error-end-later"),
            Refusal::Db(e) => Failed::Refused(Refused::Internal(e.to_string())),
        }
    }
}

fn invalid(errors: Errors) -> Outcome<()> {
    if errors.is_empty() { Ok(()) } else { Err(Failed::Refused(Refused::Invalid(errors))) }
}

fn internal(what: &str) -> Failed {
    Failed::Refused(Refused::Internal(what.to_string()))
}

fn uuid_field(text: &str, field: &'static str, errors: &mut Errors) -> Option<Uuid> {
    let text = text.trim();
    if text.is_empty() {
        errors.insert(field, "validation-required");
        return None;
    }
    Uuid::parse_str(text).map_err(|_| errors.insert(field, "validation-choice-invalid")).ok()
}

fn date_field(text: &str, field: &'static str, errors: &mut Errors) -> Option<NaiveDate> {
    calendar_rules::parse_date(text).map_err(|key| errors.insert(field, key)).ok()
}

fn reason_field(text: &str, field: &'static str, errors: &mut Errors) -> Option<String> {
    rules::reason(text).map_err(|key| errors.insert(field, key)).ok()
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// A new group.
#[derive(Clone, Debug, Default)]
pub struct GroupForm {
    pub programme_id: String,
    pub term_id: String,
    pub academic_year_id: String,
    pub active_from: String,
    pub active_until: String,
    pub label: String,
    /// Blank: no capacity.
    pub capacity: String,
}

/// A change of label and capacity. `None` keeps the value; `Some("")` clears the capacity.
#[derive(Clone, Debug, Default)]
pub struct GroupUpdateForm {
    pub label: Option<String>,
    pub capacity: Option<String>,
}

/// A teacher assigned from a date.
#[derive(Clone, Debug, Default)]
pub struct AssignForm {
    pub staff_id: String,
    pub starts_on: String,
}

/// A student added from a date; the reason is only for an add over the capacity.
#[derive(Clone, Debug, Default)]
pub struct EnrolForm {
    pub student_id: String,
    pub starts_on: String,
    pub capacity_override_reason: String,
}

/// An end from a date: the first day the record no longer covers, and the reason.
#[derive(Clone, Debug, Default)]
pub struct EndForm {
    pub effective_on: String,
    pub reason: String,
}

/// A move between two groups from a date.
#[derive(Clone, Debug, Default)]
pub struct TransferForm {
    pub student_id: String,
    pub from_group_id: String,
    pub to_group_id: String,
    pub effective_on: String,
    pub reason: String,
    pub capacity_override_reason: String,
}

// ---------------------------------------------------------------------------------------------
// Writes

/// Creates a group (`group.created`).
pub async fn create_group(req: &Request<'_>, id: Uuid, form: &GroupForm) -> Outcome<GroupRow> {
    let mut errors = Errors::new();
    let programme_id = uuid_field(&form.programme_id, "programme_id", &mut errors);
    let (term_id, academic_year_id) = if form.term_id.trim().is_empty() {
        (None, uuid_field(&form.academic_year_id, "academic_year_id", &mut errors))
    } else {
        if [&form.academic_year_id, &form.active_from, &form.active_until].iter().any(|field| !field.trim().is_empty()) {
            errors.insert("term_id", "validation-choice-invalid");
        }
        (uuid_field(&form.term_id, "term_id", &mut errors), None)
    };
    let mut optional_date = |text: &str, field| {
        if text.trim().is_empty() { None } else { date_field(text, field, &mut errors) }
    };
    let active_from = optional_date(&form.active_from, "active_from");
    let active_until = optional_date(&form.active_until, "active_until");
    let label = calendar_rules::label(&form.label).map_err(|key| errors.insert("label", key)).ok();
    let capacity = rules::capacity(&form.capacity).map_err(|key| errors.insert("capacity", key)).ok();
    invalid(errors)?;
    let (Some(programme_id), Some(label), Some(capacity)) = (programme_id, label, capacity) else {
        return Err(internal("checked above"));
    };
    let today = groups::today(req).await?;
    groups::create(req, today, &NewGroup { id, programme_id, term_id, academic_year_id, active_from, active_until, label, capacity })
        .await.map_err(|r| Failed::of(r, "active_until"))
}

/// Changes a group's label or capacity (`group.updated`).
pub async fn update_group(req: &Request<'_>, id: Uuid, form: &GroupUpdateForm) -> Outcome<GroupRow> {
    let mut errors = Errors::new();
    let label = form.label.as_deref().and_then(|l| calendar_rules::label(l).map_err(|key| errors.insert("label", key)).ok());
    let capacity = form.capacity.as_deref().and_then(|c| rules::capacity(c).map_err(|key| errors.insert("capacity", key)).ok());
    invalid(errors)?;
    let today = groups::today(req).await?;
    groups::update(req, id, today, &GroupChange { label, capacity }).await.map_err(|r| Failed::of(r, "starts_on"))
}

/// Archives a group (`group.archived`), refused with `group_in_use` while it has sessions from today.
pub async fn archive_group(req: &Request<'_>, id: Uuid, reason_text: &str) -> Outcome<GroupRow> {
    let mut errors = Errors::new();
    let why = reason_field(reason_text, "reason", &mut errors);
    invalid(errors)?;
    let why = why.ok_or_else(|| internal("checked above"))?;
    let today = groups::today(req).await?;
    groups::archive(req, id, today, &why).await.map_err(|r| Failed::of(r, "reason"))
}

/// Assigns a teacher to a group from a date (`teaching_assignment.created`).
pub async fn assign_teacher(req: &Request<'_>, id: Uuid, group_id: Uuid, form: &AssignForm) -> Outcome<Assignment> {
    let mut errors = Errors::new();
    let staff_id = uuid_field(&form.staff_id, "staff_id", &mut errors);
    let starts_on = date_field(&form.starts_on, "starts_on", &mut errors);
    invalid(errors)?;
    let (Some(staff_id), Some(starts_on)) = (staff_id, starts_on) else { return Err(internal("checked above")) };
    let today = groups::today(req).await?;
    groups::assign(req, today, &NewAssignment { id, group_id, staff_id, starts_on }).await.map_err(|r| Failed::of(r, "starts_on"))
}

/// Ends a teaching assignment from a date (`teaching_assignment.ended`).
pub async fn end_assignment(req: &Request<'_>, id: Uuid, form: &EndForm) -> Outcome<Assignment> {
    let (effective_on, why) = end_inputs(form)?;
    let today = groups::today(req).await?;
    groups::end_assignment(req, id, today, effective_on, &why).await.map_err(|r| Failed::of(r, "effective_on"))
}

fn end_inputs(form: &EndForm) -> Outcome<(NaiveDate, String)> {
    let mut errors = Errors::new();
    let effective_on = date_field(&form.effective_on, "effective_on", &mut errors);
    let why = reason_field(&form.reason, "reason", &mut errors);
    invalid(errors)?;
    match (effective_on, why) {
        (Some(e), Some(w)) => Ok((e, w)),
        _ => Err(internal("checked above")),
    }
}

/// Adds a student to a group from a date (`group_enrolment.created`). Over the capacity the first call
/// is [`Failed::CapacityExceeded`]; the same call with a reason goes through and is audited.
pub async fn add_student(req: &Request<'_>, id: Uuid, group_id: Uuid, form: &EnrolForm) -> Outcome<EnrolmentRow> {
    let mut errors = Errors::new();
    let student_id = uuid_field(&form.student_id, "student_id", &mut errors);
    let starts_on = date_field(&form.starts_on, "starts_on", &mut errors);
    invalid(errors)?;
    let (Some(student_id), Some(starts_on)) = (student_id, starts_on) else { return Err(internal("checked above")) };
    let today = groups::today(req).await?;
    let new = NewEnrolment { id, group_id, student_id, starts_on, capacity_override_reason: Some(form.capacity_override_reason.clone()) };
    groups::add(req, today, &new).await.map_err(|r| Failed::of(r, "starts_on"))
}

/// The most students of one bulk add: what a list's selection holds at most.
pub const MAX_BULK: usize = 1000;

/// Adds several students to a group from one date (FR-010a); a blank date is today. Students already in
/// it are skipped and counted.
pub async fn add_students(req: &Request<'_>, now_ms: u64, group_id: Uuid, students: &[Uuid], starts_on: &str, reason: &str) -> Outcome<Placed> {
    let mut errors = Errors::new();
    let today = groups::today(req).await?;
    let starts_on = if starts_on.trim().is_empty() { Some(today) } else { date_field(starts_on, "starts_on", &mut errors) };
    if students.is_empty() {
        errors.insert("student_ids", "groups-error-nobody-chosen");
    } else if students.len() > MAX_BULK {
        errors.insert("student_ids", "validation-choice-invalid");
    }
    invalid(errors)?;
    let starts_on = starts_on.ok_or_else(|| internal("checked above"))?;
    let rows: Vec<(Uuid, Uuid)> = students.iter().map(|s| (uuid_v7(now_ms), *s)).collect();
    groups::add_many(req, today, group_id, &rows, starts_on, Some(reason)).await.map_err(|r| match r {
        // An unknown group in a form is a bad choice, not a missing page.
        Refusal::NotFound => one("group_id", "validation-choice-invalid"),
        other => Failed::of(other, "starts_on"),
    })
}

/// The optional group of the enrolment form and of a status change (002 FR-024), as typed.
#[derive(Clone, Debug, Default)]
pub struct GroupPick {
    /// Empty: no group.
    pub group_id: String,
    pub capacity_override_reason: String,
}

/// Why the chosen group was refused: the caller drops the transaction, so nothing is half saved.
#[derive(Debug)]
pub enum PickRefused {
    Invalid(crate::students::Errors),
    Full(CapacityExceeded),
}

/// Puts a student in the group picked in a form, from today. No group picked does nothing.
pub async fn place_pick(req: &Request<'_>, now_ms: u64, student_id: Uuid, pick: &GroupPick) -> db::Result<std::result::Result<(), PickRefused>> {
    if pick.group_id.trim().is_empty() {
        return Ok(Ok(()));
    }
    let bad = |field: &str, key| Ok(Err(PickRefused::Invalid(vec![(field.to_string(), key)])));
    let Ok(group_id) = Uuid::parse_str(pick.group_id.trim()) else { return bad("group_id", "validation-choice-invalid") };
    // An applicant may already be in the group being approved into.
    let today = groups::today(req).await?;
    let held = groups::enrolments_for_student(&req.tx, student_id).await?;
    if held.iter().any(|e| e.group_id == group_id && e.ends_on.is_none_or(|end| end > today)) {
        return Ok(Ok(()));
    }
    match add_students(req, now_ms, group_id, &[student_id], "", &pick.capacity_override_reason).await {
        Ok(_) => Ok(Ok(())),
        Err(Failed::CapacityExceeded(c)) => Ok(Err(PickRefused::Full(c))),
        Err(Failed::Refused(Refused::Invalid(errors))) => {
            // A student who cannot join any group is said next to the group too.
            let errors = errors.into_iter().map(|(f, key)| (if f == "capacity_override_reason" { f } else { "group_id" }.to_string(), key)).collect();
            Ok(Err(PickRefused::Invalid(errors)))
        }
        Err(Failed::Refused(Refused::Internal(cause))) => Err(db::Error::Data(cause)),
        Err(Failed::Refused(_)) => bad("group_id", "validation-choice-invalid"),
    }
}

/// The groups a student can be put in: the active ones, with their places today.
pub async fn open_groups(req: &Request<'_>) -> db::Result<Vec<GroupRow>> {
    let today = groups::today(req).await?;
    groups::list(&req.tx, &GroupQuery { limit: 500, ..GroupQuery::default() }, today).await
}

/// «الصف الثالث · 14/14 · ممتلئة»; the programme too when another group has the same label.
pub fn choice_label(tr: i18n::Translator, g: &GroupRow, all: &[GroupRow]) -> String {
    let mut label = g.label.clone();
    if all.iter().any(|o| o.id != g.id && o.label == g.label) {
        label = format!("{label} · {} · {}", g.programme_name, g.period_label());
    }
    if let Some(capacity) = g.capacity {
        let args = i18n::Args::new().num("count", g.student_count).num("capacity", i64::from(capacity));
        label = format!("{label} · {}", tr.t_args("groups-places", &args));
    }
    if is_full(g) {
        label = format!("{label} · {}", tr.t("groups-full-chip"));
    }
    label
}

/// Whether one more student goes over the capacity.
pub fn is_full(g: &GroupRow) -> bool {
    g.capacity.is_some_and(|c| g.student_count >= i64::from(c))
}

/// Ends a membership from a date (`group_enrolment.ended`).
pub async fn end_enrolment(req: &Request<'_>, id: Uuid, form: &EndForm) -> Outcome<EnrolmentRow> {
    let (effective_on, why) = end_inputs(form)?;
    let today = groups::today(req).await?;
    groups::end(req, id, today, effective_on, &why).await.map_err(|r| Failed::of(r, "effective_on"))
}

/// Moves a student from one group to another from a date (`group_enrolment.transferred`).
pub async fn transfer(req: &Request<'_>, new_id: Uuid, form: &TransferForm) -> Outcome<EnrolmentRow> {
    let mut errors = Errors::new();
    let student_id = uuid_field(&form.student_id, "student_id", &mut errors);
    let from_group_id = uuid_field(&form.from_group_id, "from_group_id", &mut errors);
    let to_group_id = uuid_field(&form.to_group_id, "to_group_id", &mut errors);
    let effective_on = date_field(&form.effective_on, "effective_on", &mut errors);
    let reason = reason_field(&form.reason, "reason", &mut errors);
    invalid(errors)?;
    let (Some(student_id), Some(from_group_id), Some(to_group_id), Some(effective_on), Some(reason)) =
        (student_id, from_group_id, to_group_id, effective_on, reason)
    else {
        return Err(internal("checked above"));
    };
    let today = groups::today(req).await?;
    let t = Transfer {
        new_id,
        student_id,
        from_group_id,
        to_group_id,
        effective_on,
        reason,
        capacity_override_reason: Some(form.capacity_override_reason.clone()),
    };
    groups::transfer(req, today, &t).await.map_err(|r| Failed::of(r, "effective_on"))
}

// ---------------------------------------------------------------------------------------------
// Reading

/// Why a read is not shown.
#[derive(Debug)]
pub enum LoadError {
    NotFound,
    Forbidden,
    Db(db::Error),
}

impl From<db::Error> for LoadError {
    fn from(e: db::Error) -> Self {
        LoadError::Db(e)
    }
}

/// Whether the actor is the office (director, administrator) for groups.
pub fn office(actor: &Actor) -> bool {
    may(actor, Action::ViewGroups)
}

/// The groups of a page, with the teachers each has today: the office lists every group, a teacher
/// only those they teach today.
pub async fn list(req: &Request<'_>, mut query: GroupQuery) -> std::result::Result<Vec<(GroupRow, Vec<TeacherRef>)>, db::Error> {
    let today = groups::today(req).await?;
    if !office(&req.actor) {
        query.taught_by_person = Some(req.actor.person_id);
    }
    let rows = groups::list(&req.tx, &query, today).await?;
    let ids: Vec<Uuid> = rows.iter().map(|g| g.id).collect();
    let mut teachers = groups::teachers_on(&req.tx, &ids, today).await?;
    Ok(rows.into_iter().map(|g| { let t = teachers.remove(&g.id).unwrap_or_default(); (g, t) }).collect())
}

/// A group with what the actor may see of it.
#[derive(Clone, Debug)]
pub struct Detail {
    pub group: GroupRow,
    /// The day the roster is read for.
    pub on: NaiveDate,
    pub today: NaiveDate,
    /// Names only.
    pub roster: Vec<RosterEntry>,
    /// Office only: every teaching assignment, current and past.
    pub teachers: Vec<Assignment>,
    /// The teachers on the date asked, for a teacher's page.
    pub teachers_on: Vec<TeacherRef>,
    /// Office only: every membership, past ones included.
    pub history: Vec<EnrolmentRow>,
}

/// Whether the policy lets the actor read the roster of the group on `on`: the office always, a teacher
/// only with an assignment covering `on`, asked of the database now.
pub async fn may_view_roster(req: &Request<'_>, group_id: Uuid, on: NaiveDate) -> bool {
    let actor = &req.actor;
    let provider = Relationships::new(&req.tx);
    let subject = domain::Actor::Member(member(actor));
    let resource = Resource::Group { school_id: actor.school_id, group_id };
    crate::obs::decided(Action::ViewRoster, domain::can_with(&subject, Action::ViewRoster, &resource, &provider, on).await) == Decision::Allow
}

/// Loads a group for the actor, with the roster on `on` (today by default). The office reads any group
/// and its history; a teacher only a group they teach on that date, the roster (names) and nothing
/// else. A group that does not exist is `NotFound` for the office and `Forbidden` for everyone else, so
/// a teacher learns nothing about an id that is not theirs.
pub async fn load(req: &Request<'_>, id: Uuid, on: Option<NaiveDate>) -> std::result::Result<Detail, LoadError> {
    let today = groups::today(req).await?;
    let on = on.unwrap_or(today);
    let office = office(&req.actor);
    let Some(group) = groups::get(&req.tx, id, today).await? else {
        return Err(if office { LoadError::NotFound } else { LoadError::Forbidden });
    };
    if !may_view_roster(req, id, on).await {
        return Err(LoadError::Forbidden);
    }
    let roster = groups::roster(&req.tx, id, on).await?;
    let teachers_on = groups::teachers_on(&req.tx, &[id], on).await?.remove(&id).unwrap_or_default();
    let (teachers, history) = if office {
        (groups::assignments_of_group(&req.tx, id).await?, groups::enrolments_of_group(&req.tx, id, true, today).await?)
    } else {
        (Vec::new(), Vec::new())
    };
    Ok(Detail { group, on, today, roster, teachers, teachers_on, history })
}

/// A student's group history for the actor: the office, or a teacher who reaches the student today.
pub async fn student_history(req: &Request<'_>, student_id: Uuid) -> std::result::Result<(String, Vec<EnrolmentRow>), LoadError> {
    let actor = &req.actor;
    let today = groups::today(req).await?;
    let office = office(actor);
    let Some(record) = db::students::get(&req.tx, student_id).await? else {
        return Err(if office { LoadError::NotFound } else { LoadError::Forbidden });
    };
    let provider = Relationships::new(&req.tx);
    let subject = domain::Actor::Member(member(actor));
    let resource = Resource::Student { school_id: actor.school_id, student_id };
    if crate::obs::decided(Action::ViewStudent, domain::can_with(&subject, Action::ViewStudent, &resource, &provider, today).await) != Decision::Allow {
        return Err(LoadError::Forbidden);
    }
    let name = crate::page::display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    Ok((name, groups::enrolments_for_student(&req.tx, student_id).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_databases_refusals_become_the_contracts_words() {
        assert!(matches!(Failed::of(Refusal::NotFound, "starts_on"), Failed::Refused(Refused::NotFound)));
        assert!(matches!(
            Failed::of(Refusal::EffectiveDateInPast, "effective_on"),
            Failed::Refused(Refused::Code { code: ProblemCode::EffectiveDateInPast, field: Some("effective_on") })
        ));
        assert!(matches!(
            Failed::of(Refusal::GroupInUse, "reason"),
            Failed::Refused(Refused::Code { code: ProblemCode::GroupInUse, field: None })
        ));
        let Failed::CapacityExceeded(c) = Failed::of(Refusal::CapacityExceeded(CapacityExceeded { capacity: 10, count: 10 }), "starts_on") else {
            panic!("capacity")
        };
        assert_eq!((c.capacity, c.count), (10, 10));
        let Failed::Refused(Refused::Invalid(e)) = Failed::of(Refusal::DuplicateLabel, "starts_on") else { panic!("label") };
        assert_eq!(e.get("label"), Some(&"groups-error-label-taken"));
        let Failed::Refused(Refused::Invalid(e)) = Failed::of(Refusal::EndLaterThanCurrent, "effective_on") else { panic!("end") };
        assert_eq!(e.get("effective_on"), Some(&"groups-error-end-later"));
    }

    #[test]
    fn an_end_needs_a_date_and_a_reason_and_names_every_bad_field() {
        let Err(Failed::Refused(Refused::Invalid(e))) = end_inputs(&EndForm { effective_on: "x".into(), reason: "ab".into() }) else { panic!("invalid") };
        assert_eq!(e.get("effective_on"), Some(&"calendar-error-date-invalid"));
        assert_eq!(e.get("reason"), Some(&"validation-reason-required"));
        let (on, why) = end_inputs(&EndForm { effective_on: "2027-01-10".into(), reason: " انتقل ".into() }).ok().unwrap();
        assert_eq!((on.to_string(), why.as_str()), ("2027-01-10".to_string(), "انتقل"));
    }

    #[test]
    fn a_uuid_field_is_required_and_must_parse() {
        let mut e = Errors::new();
        assert_eq!(uuid_field("", "student_id", &mut e), None);
        assert_eq!(uuid_field("nope", "group_id", &mut e), None);
        assert_eq!(e.get("student_id"), Some(&"validation-required"));
        assert_eq!(e.get("group_id"), Some(&"validation-choice-invalid"));
        let id = Uuid::from_u128(7);
        assert_eq!(uuid_field(&format!(" {id} "), "x", &mut e), Some(id));
    }
}
