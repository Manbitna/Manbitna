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
use db::timetable::publish::{self as publish_db, PublicationRow, Published};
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
            Refusal::EffectiveDateInPast => {
                code(ProblemCode::EffectiveDateInPast, Some("effective_from"))
            }
            Refusal::DraftExists => code(ProblemCode::DraftExists, None),
            Refusal::TimetableStarted => code(ProblemCode::TimetableStarted, None),
            Refusal::TimetableOverlap => code(ProblemCode::TimetableOverlap, None),
            Refusal::TimetableStale => code(ProblemCode::TimetableStale, None),
            Refusal::SlotClash(rows) if rows.is_empty() => code(ProblemCode::SlotClash, None),
            Refusal::SlotClash(rows) => Failed::Clash(rows),
            Refusal::TeacherNotAssigned => {
                code(ProblemCode::TeacherNotAssigned, Some("teacher_id"))
            }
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
    if errors.is_empty() {
        Ok(())
    } else {
        Err(Failed::Refused(Refused::Invalid(errors)))
    }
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
    Uuid::parse_str(text)
        .map_err(|_| errors.insert(field, "validation-choice-invalid"))
        .ok()
}

/// An optional choice: blank is none.
fn optional_uuid(text: &str, field: &'static str, errors: &mut Errors) -> Option<Uuid> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Uuid::parse_str(text)
        .map_err(|_| errors.insert(field, "validation-choice-invalid"))
        .ok()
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
    text.trim()
        .parse::<i32>()
        .ok()
        .filter(|r| *r >= 1)
        .or_else(|| {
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
        Some(text) => {
            Some(Some(Uuid::parse_str(text).map_err(|_| {
                one("replaces_id", "validation-choice-invalid")
            })?))
        }
    };
    Ok(PublishInput {
        replaces,
        confirm_withdrawn_one_offs: form.confirm_withdrawn_one_offs,
    })
}

// ---------------------------------------------------------------------------------------------
// Versions

/// A draft, blank or cloned (`timetable.cloned` when cloned).
pub async fn create(req: &Request<'_>, id: Uuid, form: &CreateForm) -> Outcome<TimetableRow> {
    let mut errors = Errors::new();
    let kind = Kind::parse(form.kind.trim()).or_else(|| {
        errors.insert(
            "kind",
            if form.kind.trim().is_empty() {
                "validation-required"
            } else {
                "validation-choice-invalid"
            },
        );
        None
    });
    let label = rules::label(&form.label)
        .map_err(|key| errors.insert("label", key))
        .ok();
    let from = calendar_rules::parse_date(&form.effective_from)
        .map_err(|key| errors.insert("effective_from", key))
        .ok();
    let to = if form.effective_to.trim().is_empty() {
        None
    } else {
        calendar_rules::parse_date(&form.effective_to)
            .map_err(|key| errors.insert("effective_to", key))
            .ok()
    };
    let clone_from = optional_uuid(&form.clone_from_id, "clone_from_id", &mut errors);
    invalid(errors)?;
    let (Some(kind), Some(label), Some(from)) = (kind, label, from) else {
        return Err(internal("checked above"));
    };
    let today = timetable::today(req).await?;
    Ok(versions::create(
        req,
        today,
        &NewTimetable {
            id,
            kind,
            label,
            effective_from: from,
            effective_to: to,
            clone_from,
        },
    )
    .await?)
}

/// Changes the label or dates of a draft.
pub async fn update(req: &Request<'_>, id: Uuid, form: &UpdateForm) -> Outcome<TimetableRow> {
    let mut errors = Errors::new();
    let label = form.label.as_deref().and_then(|l| {
        rules::label(l)
            .map_err(|key| errors.insert("label", key))
            .ok()
    });
    let from = form.effective_from.as_deref().and_then(|d| {
        calendar_rules::parse_date(d)
            .map_err(|key| errors.insert("effective_from", key))
            .ok()
    });
    let to = form.effective_to.as_deref().map(|d| {
        if d.trim().is_empty() {
            None
        } else {
            calendar_rules::parse_date(d)
                .map_err(|key| errors.insert("effective_to", key))
                .ok()
        }
    });
    invalid(errors)?;
    let today = timetable::today(req).await?;
    Ok(versions::update(
        req,
        today,
        id,
        &TimetableChange {
            label,
            effective_from: from,
            effective_to: to,
        },
    )
    .await?)
}

/// Discards a draft (`timetable.discarded`).
pub async fn discard(req: &Request<'_>, id: Uuid, reason: Option<&str>) -> Outcome<TimetableRow> {
    Ok(versions::discard(req, id, reason).await?)
}

// ---------------------------------------------------------------------------------------------
// Slots

/// The slot's inputs after the checks of what was typed.
/// A slot's typed values: group, weekday, start, end, teacher, room.
type SlotValues = (
    Uuid,
    i16,
    chrono::NaiveTime,
    chrono::NaiveTime,
    Option<Uuid>,
    Option<Uuid>,
);

fn slot_values(form: &SlotForm) -> Outcome<SlotValues> {
    let mut errors = Errors::new();
    let group = uuid_field(&form.group_id, "group_id", &mut errors);
    let weekday = weekday_field(&form.weekday, &mut errors);
    let times = rules::slot_times(&form.start_time, &form.end_time)
        .map_err(|(field, key)| errors.insert(field, key))
        .ok();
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
pub async fn add_slot(
    req: &Request<'_>,
    now_ms: u64,
    timetable_id: Uuid,
    form: &SlotForm,
) -> Outcome<Saved> {
    let (group_id, weekday, start_time, end_time, teacher_id, room_id) = slot_values(form)?;
    let today = timetable::today(req).await?;
    if form.assign_first
        && let Some(staff_id) = teacher_id
    {
        let assignment = crate::groups::AssignForm {
            staff_id: staff_id.to_string(),
            starts_on: today.to_string(),
        };
        match crate::groups::assign_teacher(req, uuid_v7(now_ms), group_id, &assignment).await {
            Ok(_) => {}
            Err(crate::groups::Failed::Refused(r)) => return Err(Failed::Refused(r)),
            Err(crate::groups::Failed::CapacityExceeded(_)) => {
                return Err(internal("an assignment has no capacity"));
            }
        }
    }
    let new = NewSlot {
        id: uuid_v7(now_ms),
        slot_key: uuid_v7(now_ms),
        timetable_id,
        group_id,
        weekday,
        start_time,
        end_time,
        teacher_id,
        room_id,
    };
    Ok(slots::create(req, today, &new).await?)
}

/// Changes a slot of a draft (`revision` is the one the caller read; a new group is a new slot).
pub async fn change_slot(
    req: &Request<'_>,
    now_ms: u64,
    id: Uuid,
    form: &SlotChangeForm,
) -> Outcome<Saved> {
    let mut errors = Errors::new();
    let revision = revision_field(&form.revision, &mut errors);
    let group_id = form
        .group_id
        .as_deref()
        .and_then(|g| uuid_field(g, "group_id", &mut errors));
    let weekday = form
        .weekday
        .as_deref()
        .and_then(|d| weekday_field(d, &mut errors));
    let start_time = form.start_time.as_deref().and_then(|t| {
        rules::slot_time(t)
            .map_err(|key| errors.insert("start_time", key))
            .ok()
    });
    let end_time = form.end_time.as_deref().and_then(|t| {
        rules::slot_time(t)
            .map_err(|key| errors.insert("end_time", key))
            .ok()
    });
    let teacher_id = form
        .teacher_id
        .as_deref()
        .map(|t| optional_uuid(t, "teacher_id", &mut errors));
    let room_id = form
        .room_id
        .as_deref()
        .map(|r| optional_uuid(r, "room_id", &mut errors));
    invalid(errors)?;
    let Some(revision) = revision else {
        return Err(internal("checked above"));
    };
    let today = timetable::today(req).await?;
    let change = SlotChange {
        group_id,
        weekday,
        start_time,
        end_time,
        teacher_id,
        room_id,
    };
    Ok(slots::update(
        req,
        today,
        id,
        revision,
        &change,
        (uuid_v7(now_ms), uuid_v7(now_ms)),
    )
    .await?)
}

/// Removes a slot from a draft.
pub async fn remove_slot(req: &Request<'_>, id: Uuid, revision: &str) -> Outcome<()> {
    let mut errors = Errors::new();
    let revision = revision_field(revision, &mut errors);
    invalid(errors)?;
    let Some(revision) = revision else {
        return Err(internal("checked above"));
    };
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
    let row = versions::get(&req.tx, id)
        .await?
        .ok_or(LoadError::NotFound)?;
    let slot_rows = slots::list(&req.tx, id).await?;
    let check = check::check(&req.tx, id, today)
        .await?
        .ok_or(LoadError::NotFound)?;
    let groups = db::groups::list(
        &req.tx,
        &GroupQuery {
            limit: 300,
            ..GroupQuery::default()
        },
        today,
    )
    .await?;
    let teachers = db::staff::directory::list(
        &req.tx,
        &db::staff::Query {
            q: None,
            kind: None,
            directory: None,
            active_on: Some(row.effective_from.max(today)),
            limit: 300,
            offset: 0,
        },
        today,
    )
    .await?;
    let room_rows = rooms::list(&req.tx, None, false).await?;
    let mut taught = slots::programme_days(&req.tx).await?;
    taught.extend(slot_rows.iter().map(|s| s.weekday));
    let week_order = calendar_rules::week_order(&req.actor.school.weekend_days, &taught);
    Ok(Editor {
        row,
        slots: slot_rows,
        check,
        today,
        groups,
        teachers,
        rooms: room_rows,
        week_order,
    })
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
pub async fn withdraw(
    req: Request<'_>,
    queue: &dyn TimetableJobs,
    publication_id: Uuid,
    id: Uuid,
    reason: &str,
) -> Outcome<Published> {
    let reason = domain::groups::reason(reason).map_err(|key| one("reason", key))?;
    let today = timetable::today(&req).await?;
    let published = publish_db::withdraw(&req, id, publication_id, today, &reason).await?;
    finish(req, queue, published).await
}

async fn finish(
    req: Request<'_>,
    queue: &dyn TimetableJobs,
    published: Published,
) -> Outcome<Published> {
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

// ---------------------------------------------------------------------------------------------
// One week as the timetable versions lay it out (feature 019 T017; research R4)

/// The version that governs `date`: a special period over the regular timetable, the latest start first.
pub fn governing(rows: &[TimetableRow], date: NaiveDate) -> Option<&TimetableRow> {
    rows.iter()
        .filter(|t| {
            matches!(t.status.as_str(), "published" | "superseded")
                && t.effective_from <= date
                && t.effective_to.is_none_or(|to| date < to)
        })
        .max_by_key(|t| (t.kind == "special", t.effective_from, t.id))
}

/// What narrows a projected week to one subject (feature 019): a student follows their enrolments per date.
pub enum Narrow<'a> {
    Group(Uuid),
    Teacher(Uuid),
    Room(Uuid),
    Student(&'a [db::groups::EnrolmentRow]),
}

/// The version rows with `draft` read as published from its planned start.
fn with_draft(rows: &[TimetableRow], draft: Option<Uuid>) -> std::borrow::Cow<'_, [TimetableRow]> {
    match draft {
        None => rows.into(),
        Some(id) => rows
            .iter()
            .cloned()
            .map(|mut t| {
                if t.id == id {
                    t.status = "published".into();
                }
                t
            })
            .collect::<Vec<_>>()
            .into(),
    }
}

/// The versions governing a day of the seven from `from`: the slots [`project_week`] needs.
pub fn week_versions(rows: &[TimetableRow], draft: Option<Uuid>, from: NaiveDate) -> Vec<Uuid> {
    let rows = with_draft(rows, draft);
    let mut ids: Vec<_> = (0..7)
        .filter_map(|d| governing(&rows, from + chrono::Duration::days(d)).map(|t| t.id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The week's slots, day by day: the governing version's slots for the weekday, inside the group's term and
/// not on a holiday or closure of its programme, narrowed to the subject when there is one.
pub fn project_week(
    rows: &[TimetableRow],
    draft: Option<Uuid>,
    slots: &[slots::PreviewSlot],
    calendar: &[db::timetable::reads::CalendarDay],
    from: NaiveDate,
    subject: Option<&Narrow>,
) -> Vec<(NaiveDate, SlotRow)> {
    use chrono::Datelike;
    let rows = with_draft(rows, draft);
    let mut out = Vec::new();
    for offset in 0..7 {
        let date = from + chrono::Duration::days(offset);
        let Some(version) = governing(&rows, date) else {
            continue;
        };
        let closed = |p: Uuid| {
            calendar
                .iter()
                .filter(|d| d.date == date)
                .flat_map(|d| &d.exceptions)
                .any(|e| e.programme_id.is_none_or(|x| x == p))
        };
        let keep = |s: &SlotRow| match subject {
            None => true,
            Some(Narrow::Group(id)) => s.group_id == *id,
            Some(Narrow::Teacher(id)) => s.teacher_id == Some(*id),
            Some(Narrow::Room(id)) => s.room_id == Some(*id),
            Some(Narrow::Student(enrolments)) => enrolments.iter().any(|e| {
                e.group_id == s.group_id
                    && e.starts_on <= date
                    && e.ends_on.is_none_or(|end| date < end)
            }),
        };
        out.extend(
            slots
                .iter()
                .filter(|s| {
                    s.slot.timetable_id == version.id
                        && s.slot.weekday == date.weekday().number_from_monday() as i16
                        && s.term_from <= date
                        && date < s.term_to
                        && !closed(s.programme_id)
                        && keep(&s.slot)
                })
                .map(|s| (date, s.slot.clone())),
        );
    }
    out
}

/// The versions a window `[from, to)` reads, week by week from `from` (019 JSON API "projection"): one list for
/// a single slot read.
pub fn window_versions(
    rows: &[TimetableRow],
    draft: Option<Uuid>,
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<Uuid> {
    let mut ids = Vec::new();
    let mut week = from;
    while week < to {
        for id in week_versions(rows, draft, week) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        week += chrono::Duration::days(7);
    }
    ids
}

/// [`project_week`] over a window of up to 31 days: each week from `from`, the dates before `to` only.
pub fn project_window(
    rows: &[TimetableRow],
    draft: Option<Uuid>,
    slots: &[slots::PreviewSlot],
    calendar: &[db::timetable::reads::CalendarDay],
    from: NaiveDate,
    to: NaiveDate,
    subject: Option<&Narrow>,
) -> Vec<(NaiveDate, SlotRow)> {
    let mut out = Vec::new();
    let mut week = from;
    while week < to {
        out.extend(
            project_week(rows, draft, slots, calendar, week, subject)
                .into_iter()
                .filter(|(date, _)| *date < to),
        );
        week += chrono::Duration::days(7);
    }
    out
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    use chrono::{Datelike, NaiveTime};
    use db::groups::EnrolmentRow;
    use db::timetable::reads::{CalendarDay, CalendarShade};
    use db::timetable::slots::PreviewSlot;

    // 2027-01-03 is a Sunday.
    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 1, day).unwrap()
    }
    fn version(id: u128, kind: &str, status: &str, from: u32, to: Option<u32>) -> TimetableRow {
        TimetableRow {
            id: Uuid::from_u128(id),
            kind: kind.into(),
            status: status.into(),
            label: id.to_string(),
            effective_from: date(from),
            effective_to: to.map(date),
            based_on_id: None,
            replaces_id: None,
            publication_id: None,
            published_at: None,
            closed_reason: None,
            slot_count: 0,
        }
    }
    /// A slot of `version` for `group` on `weekday` (1 = Monday, 7 = Sunday), teacher 50, room 60, programme 7.
    fn slot(version: u128, group: u128, weekday: i16) -> PreviewSlot {
        PreviewSlot {
            slot: SlotRow {
                id: Uuid::from_u128(version * 100 + group * 10 + weekday as u128),
                timetable_id: Uuid::from_u128(version),
                slot_key: Uuid::nil(),
                group_id: Uuid::from_u128(group),
                group_label: group.to_string(),
                weekday,
                start_time: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
                end_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                teacher_id: Some(Uuid::from_u128(50)),
                teacher_name: None,
                room_id: Some(Uuid::from_u128(60)),
                room_name: None,
                revision: 1,
            },
            programme_id: Uuid::from_u128(7),
            term_from: date(1),
            term_to: date(31),
        }
    }
    /// (day of month, version) per projected slot.
    fn days(week: &[(NaiveDate, SlotRow)]) -> Vec<(u32, u128)> {
        week.iter()
            .map(|(d, s)| (d.day(), s.timetable_id.as_u128()))
            .collect()
    }

    #[test]
    fn a_special_draft_lies_over_the_regular_timetable_only_on_its_dates() {
        // Regular Sunday, Monday, Tuesday; an exam draft for Monday 4 only, with a Wednesday class instead.
        let rows = vec![
            version(1, "regular", "published", 1, None),
            version(2, "special", "draft", 4, Some(5)),
        ];
        let slots = vec![slot(1, 3, 7), slot(1, 3, 1), slot(1, 3, 2), slot(2, 3, 3)];
        assert_eq!(
            days(&project_week(&rows, None, &slots, &[], date(3), None)),
            [(3, 1), (4, 1), (5, 1)],
            "published: the draft is not there"
        );
        let draft = Some(Uuid::from_u128(2));
        assert_eq!(
            week_versions(&rows, draft, date(3)),
            [Uuid::from_u128(1), Uuid::from_u128(2)]
        );
        assert_eq!(
            days(&project_week(&rows, draft, &slots, &[], date(3), None)),
            [(3, 1), (5, 1)],
            "Monday is the draft's, which has no Monday class; Wednesday is not its date"
        );
    }

    #[test]
    fn a_regular_draft_replaces_the_regular_timetable_from_its_start_and_a_straddling_week_mixes_both()
     {
        let rows = vec![
            version(1, "regular", "published", 1, None),
            version(2, "regular", "draft", 5, None),
        ];
        let slots = vec![slot(1, 3, 7), slot(1, 3, 3), slot(2, 3, 7), slot(2, 3, 4)];
        let draft = Some(Uuid::from_u128(2));
        assert_eq!(
            days(&project_week(&rows, draft, &slots, &[], date(3), None)),
            [(3, 1), (7, 2)],
            "Sunday before the start, Thursday after"
        );
        assert_eq!(
            days(&project_week(&rows, draft, &slots, &[], date(10), None)),
            [(10, 2), (14, 2)]
        );
    }

    #[test]
    fn a_closure_of_the_programme_and_a_term_not_started_drop_the_slot() {
        let rows = vec![version(1, "regular", "published", 1, None)];
        let mut late = slot(1, 4, 1);
        late.term_from = date(5);
        let slots = vec![slot(1, 3, 7), slot(1, 3, 1), late];
        let shade = |programme: u128| CalendarShade {
            kind: "closure".into(),
            name: "x".into(),
            programme: None,
            programme_id: Some(Uuid::from_u128(programme)),
        };
        let calendar = vec![
            CalendarDay {
                date: date(3),
                rest: false,
                teaching: false,
                exceptions: vec![shade(7)],
            },
            CalendarDay {
                date: date(4),
                rest: false,
                teaching: true,
                exceptions: vec![shade(8)],
            },
        ];
        assert_eq!(
            days(&project_week(&rows, None, &slots, &calendar, date(3), None)),
            [(4, 1)],
            "another programme's closure leaves Monday; the late group has not started"
        );
    }

    #[test]
    fn a_student_subject_follows_the_enrolments_per_date() {
        let rows = vec![version(1, "regular", "published", 1, None)];
        let slots = vec![
            slot(1, 3, 7),
            slot(1, 4, 7),
            slot(1, 3, 2),
            slot(1, 4, 2),
            slot(1, 5, 2),
        ];
        let enrolment = |group: u128, from: u32, to: Option<u32>| EnrolmentRow {
            id: Uuid::nil(),
            group_id: Uuid::from_u128(group),
            group_label: String::new(),
            programme_name: String::new(),
            student_id: Uuid::nil(),
            student_name: String::new(),
            starts_on: date(from),
            ends_on: to.map(date),
            ended_reason: None,
            transferred_from_id: None,
            capacity_override_reason: None,
        };
        // In group 3 until Monday, in group 4 from Monday, never in group 5.
        let enrolments = [enrolment(3, 1, Some(4)), enrolment(4, 4, None)];
        let week = project_week(
            &rows,
            None,
            &slots,
            &[],
            date(3),
            Some(&Narrow::Student(&enrolments)),
        );
        let groups: Vec<_> = week
            .iter()
            .map(|(d, s)| (d.day(), s.group_id.as_u128()))
            .collect();
        assert_eq!(groups, [(3, 3), (5, 4)]);
        assert_eq!(
            project_week(
                &rows,
                None,
                &slots,
                &[],
                date(3),
                Some(&Narrow::Room(Uuid::from_u128(60)))
            )
            .len(),
            5,
            "every slot is in room 60"
        );
        assert!(
            project_week(
                &rows,
                None,
                &slots,
                &[],
                date(3),
                Some(&Narrow::Teacher(Uuid::from_u128(51)))
            )
            .is_empty()
        );
        assert_eq!(
            project_week(
                &rows,
                None,
                &slots,
                &[],
                date(3),
                Some(&Narrow::Group(Uuid::from_u128(5)))
            )
            .len(),
            1
        );
    }
}
