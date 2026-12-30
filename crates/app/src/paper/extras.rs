//! Exercises, end-of-term and availability sheets (061 US5): planning what is printed and saving
//! what the office enters. Shared by the web and the API.

use std::collections::HashSet;

use chrono::{NaiveDate, NaiveTime};
use db::calendar::terms;
use db::context::Request;
use db::paper::{self, Enrolment};
use db::progress::{self, Note, SheetExercise};
use db::staff::availability;
use domain::paper::{Kind, compose_term_note};
use domain::progress::{Goals, MAX_NEW_TARGET, MAX_REVISION_TARGET, PeriodKind};
use domain::staff::Window;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::recitation::{Errors, Refused, close, derived, open, refuse};
use super::{Planned, Standing, students_of};

/// Weekdays printed on an availability sheet, Sunday through Saturday (ISO numbers: 7, 1..6).
pub const AVAIL_DAYS: [i16; 7] = [7, 1, 2, 3, 4, 5, 6];

/// Hourly slots printed on an availability sheet (`08:00`..`20:00`, 12 slots).
pub const AVAIL_HOURS: std::ops::Range<u32> = 8..20;

/// Maximum printed exercises per sheet column matrix.
pub const MAX_PRINTED_EXERCISES: usize = 5;

/// Maximum new handwritten exercises accepted per save.
pub const MAX_NEW_EXERCISES: usize = 5;

/// Converts selected `(weekday, hour)` cells into minimal contiguous `Window`s.
pub fn slots_to_windows(selected: &[(i16, u32)]) -> Vec<Window> {
    let mut windows = Vec::new();
    for &day in &AVAIL_DAYS {
        let mut hours: Vec<u32> = selected.iter().filter(|(d, h)| *d == day && AVAIL_HOURS.contains(h)).map(|(_, h)| *h).collect();
        hours.sort_unstable();
        hours.dedup();
        let mut iter = hours.into_iter();
        let Some(mut start) = iter.next() else { continue };
        let mut end = start + 1;
        for h in iter {
            if h == end {
                end = h + 1;
            } else {
                if let (Some(s), Some(e)) = (NaiveTime::from_hms_opt(start, 0, 0), NaiveTime::from_hms_opt(end, 0, 0)) {
                    windows.push(Window { weekday: day, start: s, end: e });
                }
                start = h;
                end = h + 1;
            }
        }
        if let (Some(s), Some(e)) = (NaiveTime::from_hms_opt(start, 0, 0), NaiveTime::from_hms_opt(end, 0, 0)) {
            windows.push(Window { weekday: day, start: s, end: e });
        }
    }
    windows
}

/// Expands existing weekly windows into selected `(weekday, hour)` cells for the printed grid.
pub fn windows_to_slots(windows: &[Window]) -> Vec<(i16, u32)> {
    let mut out = Vec::new();
    for &day in &AVAIL_DAYS {
        for hour in AVAIL_HOURS {
            let (Some(slot_start), Some(slot_end)) = (NaiveTime::from_hms_opt(hour, 0, 0), NaiveTime::from_hms_opt(hour + 1, 0, 0)) else { continue };
            if windows.iter().any(|w| w.weekday == day && w.start < slot_end && w.end > slot_start) {
                out.push((day, hour));
            }
        }
    }
    out
}

/// The term covering `day`, falling back to the latest term of the school if none covers `day`.
pub async fn term_for(req: &Request<'_>, day: NaiveDate) -> db::Result<Option<terms::Term>> {
    let all = terms::list(&req.tx).await?;
    Ok(all.iter().find(|t| t.starts_on <= day && day < t.ends_on).cloned().or_else(|| all.into_iter().last()))
}

fn dedup_students(enrolments: Vec<Enrolment>, group: Uuid, week_end: NaiveDate) -> Vec<Enrolment> {
    let mut seen = HashSet::new();
    enrolments
        .into_iter()
        .filter(|e| e.group_id == group && e.starts_on <= week_end && e.ends_on.is_none_or(|end| week_end < end) && seen.insert(e.student_id))
        .collect()
}

/// Plans exercise sheets for the teacher's active groups in `groups`.
pub async fn plan_exercises(req: &Request<'_>, staff: Uuid, week: (NaiveDate, NaiveDate), groups: &[Uuid]) -> db::Result<Vec<Planned>> {
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let classes = paper::classes(&req.tx, &[staff], week.0).await?;
    let taught: Vec<(Uuid, String)> = classes.into_iter().filter(|(id, _, _)| groups.contains(id)).map(|(id, label, _)| (id, label)).collect();
    if taught.is_empty() {
        return Ok(Vec::new());
    }
    let group_ids: Vec<Uuid> = taught.iter().map(|(id, _)| *id).collect();
    let enrolments = paper::enrolments(&req.tx, &group_ids, week.0, week.1).await?;
    let mut out = Vec::new();
    for (group_id, group_label) in taught {
        let mut ex = progress::exercises(&req.tx, group_id).await?;
        ex.truncate(MAX_PRINTED_EXERCISES);
        let students = dedup_students(enrolments.clone(), group_id, week.1);
        if students.is_empty() {
            continue;
        }
        let mut extra = Map::new();
        extra.insert("exercises".into(), json!(ex.iter().map(|e| e.root_id).collect::<Vec<_>>()));
        out.push(Planned {
            kind: Kind::Exercises,
            staff_id: staff,
            group_id: Some(group_id),
            group_label,
            session_id: None,
            term_id: None,
            sessions: Vec::new(),
            students,
            rows: Value::Null,
            extra,
        });
    }
    Ok(out)
}

/// Plans end-of-term sheets for the teacher's active groups in `groups`.
pub async fn plan_term(req: &Request<'_>, staff: Uuid, week: (NaiveDate, NaiveDate), groups: &[Uuid]) -> db::Result<Vec<Planned>> {
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let Some(term) = term_for(req, week.0).await? else {
        return Ok(Vec::new());
    };
    let classes = paper::classes(&req.tx, &[staff], week.0).await?;
    let taught: Vec<(Uuid, String)> = classes.into_iter().filter(|(id, _, _)| groups.contains(id)).map(|(id, label, _)| (id, label)).collect();
    if taught.is_empty() {
        return Ok(Vec::new());
    }
    let labels = paper::choices(&req.tx).await?;
    let group_ids: Vec<Uuid> = taught.iter().map(|(id, _)| *id).collect();
    let enrolments = paper::enrolments(&req.tx, &group_ids, week.0, week.1).await?;
    let mut out = Vec::new();
    for (group_id, group_label) in taught {
        let students = dedup_students(enrolments.clone(), group_id, week.1);
        if students.is_empty() {
            continue;
        }
        let mut extra = Map::new();
        extra.insert("labels".into(), json!(labels));
        out.push(Planned {
            kind: Kind::Term,
            staff_id: staff,
            group_id: Some(group_id),
            group_label,
            session_id: None,
            term_id: Some(term.id),
            sessions: Vec::new(),
            students,
            rows: Value::Null,
            extra,
        });
    }
    Ok(out)
}

/// Plans one weekly availability sheet for `staff`.
pub async fn plan_availability(req: &Request<'_>, staff: Uuid, week: (NaiveDate, NaiveDate)) -> db::Result<Planned> {
    let term_id = term_for(req, week.0).await?.map(|t| t.id);
    Ok(Planned {
        kind: Kind::Availability,
        staff_id: staff,
        group_id: None,
        group_label: String::new(),
        session_id: None,
        term_id,
        sessions: Vec::new(),
        students: Vec::new(),
        rows: Value::Null,
        extra: Map::new(),
    })
}

pub fn printed_exercises(content: &Value) -> Vec<Uuid> {
    content["exercises"].as_array().into_iter().flatten().filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect()
}

pub fn printed_labels(content: &Value) -> Option<[String; 9]> {
    let items: Vec<String> = content["labels"].as_array()?.iter().filter_map(|v| v.as_str().map(String::from)).collect();
    <[String; 9]>::try_from(items).ok()
}

#[derive(Clone, Debug)]
pub struct NewExerciseInput {
    pub title: String,
    pub subject: String,
    pub due_on: NaiveDate,
}

#[derive(Clone, Debug)]
pub struct ExerciseRow {
    pub student: Uuid,
    pub handed_in: Vec<Uuid>,
}

/// Saves hand-ins and up to 5 new handwritten exercises from an exercises sheet (061 US5).
#[allow(clippy::too_many_arguments)]
pub async fn save_exercises(
    req: &Request<'_>,
    standing: &Standing,
    rows: &[ExerciseRow],
    new_exercises: &[NewExerciseInput],
    batch: Uuid,
    keep_open: bool,
    from_photo: bool,
    uuid: impl Fn() -> Uuid,
) -> Result<(), Refused> {
    paper::lock(req, standing.sheet.id).await?;
    open(standing, Kind::Exercises)?;
    let Some(group) = standing.sheet.group_id else {
        return Err(refuse("paper-error-not-allowed"));
    };
    if !paper::teacher_assigned_to_group(&req.tx, standing.sheet.staff_id, group, standing.sheet.starts_on).await? {
        return Err(refuse("paper-error-not-allowed"));
    }
    if new_exercises.len() > MAX_NEW_EXERCISES {
        return Err(refuse("paper-error-exercise"));
    }
    let mut errors = Errors::new();
    let mut to_create = Vec::with_capacity(new_exercises.len());
    for (idx, ex) in new_exercises.iter().enumerate() {
        let title = ex.title.trim();
        let subject = ex.subject.trim();
        if title.is_empty() || title.chars().count() > 120 || subject.is_empty() || subject.chars().count() > 60 {
            errors.push((None, "paper-error-exercise"));
            continue;
        }
        to_create.push(SheetExercise {
            id: derived(batch, idx, 100),
            title: title.to_string(),
            subject: subject.to_string(),
            due_on: ex.due_on,
        });
    }
    let listed = students_of(&standing.sheet);
    let printed = printed_exercises(&standing.sheet.content);
    let mut hand_ins = Vec::new();
    for row in rows {
        let Some(at) = listed.iter().position(|s| *s == row.student) else {
            if !row.handed_in.is_empty() {
                errors.push((Some(row.student), "paper-error-roster"));
            }
            continue;
        };
        for (ex_idx, ex_id) in row.handed_in.iter().enumerate() {
            if !printed.contains(ex_id) {
                errors.push((Some(row.student), "paper-error-exercise"));
                continue;
            }
            hand_ins.push((derived(batch, at, ex_idx as u128 + 1), *ex_id, row.student));
        }
    }
    if !errors.is_empty() {
        return Err(Refused::Rows(errors));
    }
    if to_create.is_empty() && hand_ins.is_empty() {
        return Err(refuse("paper-error-nothing"));
    }
    progress::create_from_sheet(req, standing.sheet.id, from_photo, group, &to_create).await?;
    progress::hand_in_many(req, standing.sheet.id, from_photo, group, &hand_ins).await?;
    close(req, standing, keep_open, from_photo, &uuid).await?;
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct TermRow {
    pub student: Uuid,
    pub choices: Vec<usize>,
    pub feedback: String,
    pub home_activity: String,
    pub goal_new: Option<u32>,
    pub goal_review: Option<u32>,
}

impl TermRow {
    fn has_note(&self) -> bool {
        !self.choices.is_empty() || !self.feedback.trim().is_empty() || !self.home_activity.trim().is_empty()
    }

    fn has_goals(&self) -> bool {
        self.goal_new.is_some() || self.goal_review.is_some()
    }
}

/// Saves end-of-term composed notes and optional goals from a term sheet (061 US5, FR-028, FR-029).
#[allow(clippy::too_many_arguments)]
pub async fn save_term(
    req: &Request<'_>,
    standing: &Standing,
    prefixes: [&str; 2],
    rows: &[TermRow],
    batch: Uuid,
    keep_open: bool,
    from_photo: bool,
    uuid: impl Fn() -> Uuid,
) -> Result<(), Refused> {
    paper::lock(req, standing.sheet.id).await?;
    open(standing, Kind::Term)?;
    let (Some(group), Some(term_id)) = (standing.sheet.group_id, standing.sheet.term_id) else {
        return Err(refuse("paper-error-not-allowed"));
    };
    if !paper::teacher_assigned_to_group(&req.tx, standing.sheet.staff_id, group, standing.sheet.starts_on).await? {
        return Err(refuse("paper-error-not-allowed"));
    }
    let labels = printed_labels(&standing.sheet.content).unwrap_or_else(|| domain::paper::DEFAULT_CHOICES.map(String::from));
    let listed = students_of(&standing.sheet);
    let mut errors = Errors::new();
    let mut notes = Vec::new();
    let mut goals_items = Vec::new();
    for row in rows.iter().filter(|r| r.has_note() || r.has_goals()) {
        let Some(at) = listed.iter().position(|s| *s == row.student) else {
            errors.push((Some(row.student), "paper-error-roster"));
            continue;
        };
        if row.choices.iter().any(|&c| c >= 9) {
            errors.push((Some(row.student), "paper-error-not-allowed"));
            continue;
        }
        if row.has_note() {
            match compose_term_note(&labels, prefixes, &row.choices, &row.feedback, &row.home_activity) {
                Some((feedback, home_activity)) => {
                    if !feedback.is_empty() || !home_activity.is_empty() {
                        notes.push((derived(batch, at, 1), row.student, Note { feedback, home_activity }));
                    }
                }
                None => errors.push((Some(row.student), "paper-error-note-long")),
            }
        }
        if row.has_goals() {
            let gn = row.goal_new.unwrap_or(0);
            let gr = row.goal_review.unwrap_or(0);
            if gn > MAX_NEW_TARGET || gr > MAX_REVISION_TARGET {
                errors.push((Some(row.student), "paper-error-mark"));
                continue;
            }
            goals_items.push((derived(batch, at, 2), row.student, Goals { new: gn, revision: gr }));
        }
    }
    if !errors.is_empty() {
        return Err(Refused::Rows(errors));
    }
    if notes.is_empty() && goals_items.is_empty() {
        return Err(refuse("paper-error-nothing"));
    }
    progress::write_notes(req, standing.sheet.id, from_photo, term_id, &notes).await?;
    progress::set_goals_from_sheet(req, standing.sheet.id, from_photo, PeriodKind::Term, &goals_items).await?;
    close(req, standing, keep_open, from_photo, &uuid).await?;
    Ok(())
}

/// Replaces the teacher's weekly availability windows from an availability sheet (061 US5).
pub async fn save_availability(
    req: &Request<'_>,
    standing: &Standing,
    windows: &[Window],
    keep_open: bool,
    from_photo: bool,
    uuid: impl Fn() -> Uuid,
) -> Result<(), Refused> {
    paper::lock(req, standing.sheet.id).await?;
    open(standing, Kind::Availability)?;
    availability::replace(req, standing.sheet.staff_id, windows).await.map_err(|e| match e {
        db::staff::Refusal::Db(err) => Refused::Db(err),
        _ => refuse("paper-error-availability"),
    })?;
    close(req, standing, keep_open, from_photo, &uuid).await?;
    Ok(())
}
