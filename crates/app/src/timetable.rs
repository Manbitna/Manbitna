//! The weekly timetable: the rules the web pages and the JSON API share (feature 003 US4 T085, T086; FR-011
//! to FR-014; research R2 to R4, R9, R13, R16).
//!
//! A page or an API handler reads its request into the inputs below (times as `HH:MM`, dates as ISO text; the
//! web forms ask for the last covered day of a special timetable and convert it with
//! `domain::calendar::exclusive_end` first, the API sends the exclusive end), calls one function and gets the
//! stored row or a [`Failed`]. What was typed is checked by `domain::timetable` and `domain::calendar`; what
//! only the database can decide comes back as `db::timetable::Refusal` and is worded here once, so both
//! surfaces refuse the same way. Drafts are the office's: every function that reads or writes one is behind
//! `Action::ViewDraftTimetable`, `ManageTimetable` or `PublishTimetable`, which the handlers check first.
//!
//! [`publish`] commits the publication and **then** sends the further generation windows to the queue
//! ([`crate::jobs::TimetableJobs`]): the consumer reads committed rows. A failed send is not the publish's: the
//! daily catch-up repairs the gap.

use chrono::NaiveDate;
use db::calendar::rooms;
use db::context::Request;
use db::groups::{GroupQuery, GroupRow};
use db::staff::directory::StaffRow;
use db::timetable::check::{self, Check};
use db::timetable::preview::{self as preview_db, Plan, PublishInput};
use db::timetable::publish::{self as publish_db, Published, PublicationRow};
use db::timetable::slots::{self, NewSlot, Saved, SlotChange, SlotRow};
use db::timetable::versions::{self, NewTimetable, TimetableChange, TimetableRow};
use db::timetable::{self, Refusal};
use domain::calendar as calendar_rules;
use domain::timetable as rules;
use domain::timetable::{Blocking, Clash, Kind};
use uuid::Uuid;

use crate::calendar::{Errors, Refused};
use crate::http::{ProblemCode, uuid_v7};
use crate::jobs::{TimetableJobs, send_windows};

/// Why a write was refused: the shared refusals of the calendar pages, a booking that clashes (with the rows it
/// clashes with), a draft that cannot be published (the blocking items), or one-off changes that would be
/// dropped and need a confirmation.
#[derive(Debug)]
pub enum Failed {
    Refused(Refused),
    Clash(Vec<Clash>),
    Blocked(Vec<Blocking>),
    Orphans(i64),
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

fn code(code: ProblemCode, field: Option<&'static str>) -> Failed {
    Failed::Refused(Refused::Code { code, field })
}

impl From<Refusal> for Failed {
    fn from(r: Refusal) -> Failed {
        match r {
            Refusal::NotFound => Failed::Refused(Refused::NotFound),
            Refusal::NotADraft => code(ProblemCode::NotADraft, None),
            Refusal::NotPublished => one("version", "timetable-error-not-published"),
            Refusal::EffectiveDateInPast => code(ProblemCode::EffectiveDateInPast, Some("effective_from")),
            Refusal::DraftExists => code(ProblemCode::DraftExists, None),
            Refusal::TimetableStarted => code(ProblemCode::TimetableStarted, None),
            Refusal::TimetableOverlap => code(ProblemCode::TimetableOverlap, None),
            Refusal::TimetableStale => code(ProblemCode::TimetableStale, None),
            Refusal::SlotClash(rows) if rows.is_empty() => code(ProblemCode::SlotClash, None),
            Refusal::SlotClash(rows) => Failed::Clash(rows),
            Refusal::TeacherNotAssigned => code(ProblemCode::TeacherNotAssigned, Some("teacher_id")),
            Refusal::TeacherInactive => code(ProblemCode::TeacherInactive, Some("teacher_id")),
            Refusal::OutsideTeachingDays => code(ProblemCode::OutsideTeachingDays, Some("weekday")),
            Refusal::StaleRevision => code(ProblemCode::StaleRevision, None),
            Refusal::Invalid(field, key) => one(field, key),
            Refusal::PublicationBlocked(items) => Failed::Blocked(items),
            Refusal::OrphanedOneOffs(n) => Failed::Orphans(n),
            Refusal::UnknownReference(field) => one(field, "validation-choice-invalid"),
            Refusal::GroupArchived => one("group_id", "groups-error-archived"),
            Refusal::GroupTermOutside => one("group_id", "timetable-error-group-term"),
            Refusal::SessionNotEditable => code(ProblemCode::SessionNotEditable, None),
            Refusal::SessionHasMarks => code(ProblemCode::SessionHasMarks, None),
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

/// An optional choice: blank is none.
fn optional_uuid(text: &str, field: &'static str, errors: &mut Errors) -> Option<Uuid> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Uuid::parse_str(text).map_err(|_| errors.insert(field, "validation-choice-invalid")).ok()
}

fn weekday_field(text: &str, errors: &mut Errors) -> Option<i16> {
    let text = text.trim();
    if text.is_empty() {
        errors.insert("weekday", "validation-required");
        return None;
    }
    match text.parse::<i16>() {
        Ok(d) if (1..=7).contains(&d) => Some(d),
        _ => {
            errors.insert("weekday", "validation-choice-invalid");
            None
        }
    }
}

fn revision_field(text: &str, errors: &mut Errors) -> Option<i32> {
    text.trim().parse::<i32>().ok().filter(|r| *r >= 1).or_else(|| {
        errors.insert("revision", "validation-choice-invalid");
        None
    })
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// A new draft. `effective_to` is the exclusive end (the web form converts the last covered day).
#[derive(Clone, Debug, Default)]
pub struct CreateForm {
    pub kind: String,
    pub label: String,
    pub effective_from: String,
    pub effective_to: String,
    /// Blank: a blank draft.
    pub clone_from_id: String,
}

/// A change of a draft's label or dates; `None` keeps the value. `Some("")` clears the end.
#[derive(Clone, Debug, Default)]
pub struct UpdateForm {
    pub label: Option<String>,
    pub effective_from: Option<String>,
    pub effective_to: Option<String>,
}

/// A slot to add.
#[derive(Clone, Debug, Default)]
pub struct SlotForm {
    pub group_id: String,
    pub weekday: String,
    pub start_time: String,
    pub end_time: String,
    pub teacher_id: String,
    pub room_id: String,
    /// "Assign this teacher and continue": assign the teacher to the group from today, then add the slot.
    pub assign_first: bool,
}

/// A change of a slot. `None` keeps the value; `Some("")` clears the teacher or the room.
#[derive(Clone, Debug, Default)]
pub struct SlotChangeForm {
    pub revision: String,
    pub group_id: Option<String>,
    pub weekday: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub teacher_id: Option<String>,
    pub room_id: Option<String>,
}

/// What a publish or a preview is told about the preview the person saw.
#[derive(Clone, Debug, Default)]
pub struct PublishForm {
    /// `None`: not said. `Some("")`: the preview replaced nothing.
    pub replaces_id: Option<String>,
    pub confirm_withdrawn_one_offs: bool,
}

fn publish_input(form: &PublishForm) -> Outcome<PublishInput> {
    let replaces = match form.replaces_id.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(text) => Some(Some(Uuid::parse_str(text).map_err(|_| one("replaces_id", "validation-choice-invalid"))?)),
    };
    Ok(PublishInput { replaces, confirm_withdrawn_one_offs: form.confirm_withdrawn_one_offs })
}

// ---------------------------------------------------------------------------------------------
// Versions

/// A draft, blank or cloned (`timetable.cloned` when cloned).
pub async fn create(req: &Request<'_>, id: Uuid, form: &CreateForm) -> Outcome<TimetableRow> {
    let mut errors = Errors::new();
    let kind = Kind::parse(form.kind.trim()).or_else(|| {
        errors.insert("kind", if form.kind.trim().is_empty() { "validation-required" } else { "validation-choice-invalid" });
        None
    });
    let label = rules::label(&form.label).map_err(|key| errors.insert("label", key)).ok();
    let from = calendar_rules::parse_date(&form.effective_from).map_err(|key| errors.insert("effective_from", key)).ok();
    let to = if form.effective_to.trim().is_empty() {
        None
    } else {
        calendar_rules::parse_date(&form.effective_to).map_err(|key| errors.insert("effective_to", key)).ok()
    };
    let clone_from = optional_uuid(&form.clone_from_id, "clone_from_id", &mut errors);
    invalid(errors)?;
    let (Some(kind), Some(label), Some(from)) = (kind, label, from) else { return Err(internal("checked above")) };
    let today = timetable::today(req).await?;
    Ok(versions::create(req, today, &NewTimetable { id, kind, label, effective_from: from, effective_to: to, clone_from }).await?)
}

/// Changes the label or dates of a draft.
pub async fn update(req: &Request<'_>, id: Uuid, form: &UpdateForm) -> Outcome<TimetableRow> {
    let mut errors = Errors::new();
    let label = form.label.as_deref().and_then(|l| rules::label(l).map_err(|key| errors.insert("label", key)).ok());
    let from = form.effective_from.as_deref().and_then(|d| calendar_rules::parse_date(d).map_err(|key| errors.insert("effective_from", key)).ok());
    let to = form.effective_to.as_deref().map(|d| {
        if d.trim().is_empty() { None } else { calendar_rules::parse_date(d).map_err(|key| errors.insert("effective_to", key)).ok() }
    });
    invalid(errors)?;
    let today = timetable::today(req).await?;
    Ok(versions::update(req, today, id, &TimetableChange { label, effective_from: from, effective_to: to }).await?)
}

/// Discards a draft (`timetable.discarded`).
pub async fn discard(req: &Request<'_>, id: Uuid, reason: Option<&str>) -> Outcome<TimetableRow> {
    Ok(versions::discard(req, id, reason).await?)
}

// ---------------------------------------------------------------------------------------------
// Slots

/// The slot's inputs after the checks of what was typed.
/// A slot's typed values: group, weekday, start, end, teacher, room.
type SlotValues = (Uuid, i16, chrono::NaiveTime, chrono::NaiveTime, Option<Uuid>, Option<Uuid>);

fn slot_values(form: &SlotForm) -> Outcome<SlotValues> {
    let mut errors = Errors::new();
    let group = uuid_field(&form.group_id, "group_id", &mut errors);
    let weekday = weekday_field(&form.weekday, &mut errors);
    let times = rules::slot_times(&form.start_time, &form.end_time).map_err(|(field, key)| errors.insert(field, key)).ok();
    let teacher = optional_uuid(&form.teacher_id, "teacher_id", &mut errors);
    let room = optional_uuid(&form.room_id, "room_id", &mut errors);
    invalid(errors)?;
    match (group, weekday, times) {
        (Some(g), Some(d), Some((s, e))) => Ok((g, d, s, e, teacher, room)),
        _ => Err(internal("checked above")),
    }
}

/// Adds a slot to a draft. With `assign_first`, the teacher is first assigned to the group from today (the
/// office's "assign this teacher and continue"), in the same transaction.
pub async fn add_slot(req: &Request<'_>, now_ms: u64, timetable_id: Uuid, form: &SlotForm) -> Outcome<Saved> {
    let (group_id, weekday, start_time, end_time, teacher_id, room_id) = slot_values(form)?;
    let today = timetable::today(req).await?;
    if form.assign_first
        && let Some(staff_id) = teacher_id
    {
        let assignment = crate::groups::AssignForm { staff_id: staff_id.to_string(), starts_on: today.to_string() };
        match crate::groups::assign_teacher(req, uuid_v7(now_ms), group_id, &assignment).await {
            Ok(_) => {}
            Err(crate::groups::Failed::Refused(r)) => return Err(Failed::Refused(r)),
            Err(crate::groups::Failed::CapacityExceeded(_)) => return Err(internal("an assignment has no capacity")),
        }
    }
    let new = NewSlot { id: uuid_v7(now_ms), slot_key: uuid_v7(now_ms), timetable_id, group_id, weekday, start_time, end_time, teacher_id, room_id };
    Ok(slots::create(req, today, &new).await?)
}

/// Changes a slot of a draft (`revision` is the one the caller read; a new group is a new slot).
pub async fn change_slot(req: &Request<'_>, now_ms: u64, id: Uuid, form: &SlotChangeForm) -> Outcome<Saved> {
    let mut errors = Errors::new();
    let revision = revision_field(&form.revision, &mut errors);
    let group_id = form.group_id.as_deref().and_then(|g| uuid_field(g, "group_id", &mut errors));
    let weekday = form.weekday.as_deref().and_then(|d| weekday_field(d, &mut errors));
    let start_time = form.start_time.as_deref().and_then(|t| rules::slot_time(t).map_err(|key| errors.insert("start_time", key)).ok());
    let end_time = form.end_time.as_deref().and_then(|t| rules::slot_time(t).map_err(|key| errors.insert("end_time", key)).ok());
    let teacher_id = form.teacher_id.as_deref().map(|t| optional_uuid(t, "teacher_id", &mut errors));
    let room_id = form.room_id.as_deref().map(|r| optional_uuid(r, "room_id", &mut errors));
    invalid(errors)?;
    let Some(revision) = revision else { return Err(internal("checked above")) };
    let today = timetable::today(req).await?;
    let change = SlotChange { group_id, weekday, start_time, end_time, teacher_id, room_id };
    Ok(slots::update(req, today, id, revision, &change, (uuid_v7(now_ms), uuid_v7(now_ms))).await?)
}

/// Removes a slot from a draft.
pub async fn remove_slot(req: &Request<'_>, id: Uuid, revision: &str) -> Outcome<()> {
    let mut errors = Errors::new();
    let revision = revision_field(revision, &mut errors);
    invalid(errors)?;
    let Some(revision) = revision else { return Err(internal("checked above")) };
    Ok(slots::remove(req, id, revision).await?)
}

// ---------------------------------------------------------------------------------------------
// The editor

/// What the editor shows: the version, its slots, its check and the choices of the slot form.
pub struct Editor {
    pub row: TimetableRow,
    pub slots: Vec<SlotRow>,
    pub check: Check,
    pub today: NaiveDate,
    /// The groups a slot can be given, by term and name.
    pub groups: Vec<GroupRow>,
    /// The staff active on the version's first day: a teacher who has left is not offered.
    pub teachers: Vec<StaffRow>,
    pub rooms: Vec<rooms::Room>,
    /// The weekdays shown, from the school's first teaching day.
    pub week_order: Vec<i16>,
}

/// Why the editor could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    NotFound,
    Db(db::Error),
}

impl From<db::Error> for LoadError {
    fn from(e: db::Error) -> LoadError {
        LoadError::Db(e)
    }
}

/// Loads a version for the editor, with the check and the choices of the slot form.
pub async fn load_editor(req: &Request<'_>, id: Uuid) -> std::result::Result<Editor, LoadError> {
    let today = timetable::today(req).await?;
    let row = versions::get(&req.tx, id).await?.ok_or(LoadError::NotFound)?;
    let slot_rows = slots::list(&req.tx, id).await?;
    let check = check::check(&req.tx, id, today).await?.ok_or(LoadError::NotFound)?;
    let groups = db::groups::list(&req.tx, &GroupQuery { limit: 300, ..GroupQuery::default() }, today).await?;
    let teachers = db::staff::directory::list(
        &req.tx,
        &db::staff::Query { q: None, kind: None, directory: None, active_on: Some(row.effective_from.max(today)), limit: 300, offset: 0 },
        today,
    )
    .await?;
    let room_rows = rooms::list(&req.tx, None, false).await?;
    let mut taught = slots::programme_days(&req.tx).await?;
    taught.extend(slot_rows.iter().map(|s| s.weekday));
    let week_order = calendar_rules::week_order(&req.actor.school.weekend_days, &taught);
    Ok(Editor { row, slots: slot_rows, check, today, groups, teachers, rooms: room_rows, week_order })
}

// ---------------------------------------------------------------------------------------------
// Preview, publish, withdraw

/// The preview of publishing a draft: nothing is written.
pub async fn preview(req: &Request<'_>, id: Uuid, form: &PublishForm) -> Outcome<Plan> {
    let input = publish_input(form)?;
    let today = timetable::today(req).await?;
    Ok(preview_db::preview(req, id, today, &input).await?)
}

/// Publishes a draft, commits, and sends the further generation windows to the queue. The request is consumed:
/// a refusal drops it and nothing is kept.
pub async fn publish(
    req: Request<'_>,
    queue: &dyn TimetableJobs,
    publication_id: Uuid,
    id: Uuid,
    form: &PublishForm,
) -> Outcome<Published> {
    let input = publish_input(form)?;
    let today = timetable::today(&req).await?;
    let published = publish_db::publish(&req, id, publication_id, today, &input).await?;
    finish(req, queue, published).await
}

/// Withdraws a published version that has not started (the reason is required), commits, and queues the
/// generation windows of the dates it gives back.
pub async fn withdraw(req: Request<'_>, queue: &dyn TimetableJobs, publication_id: Uuid, id: Uuid, reason: &str) -> Outcome<Published> {
    let reason = domain::groups::reason(reason).map_err(|key| one("reason", key))?;
    let today = timetable::today(&req).await?;
    let published = publish_db::withdraw(&req, id, publication_id, today, &reason).await?;
    finish(req, queue, published).await
}

async fn finish(req: Request<'_>, queue: &dyn TimetableJobs, published: Published) -> Outcome<Published> {
    let school = req.actor.school_id;
    req.commit().await?;
    // After the commit: the consumer reads committed rows. A failed send leaves the catch-up to repair the gap.
    let _ = send_windows(queue, school, published.publication.id, &published.windows).await;
    Ok(published)
}

/// Whether a publication still has windows to generate (the progress banner keeps polling).
pub fn pending(p: &PublicationRow) -> bool {
    !p.done()
}
