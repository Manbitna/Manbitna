//! A lesson added every week (064 FR-027): a new slot from the first week that has not started. A lesson added once
//! is 039's extra session. Apart from [`super::preview`] because there is no lesson to start from.

use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use domain::timetable_change::{self as rules, Code};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::apply::{Applied, Confirm, NOTICE_DELAY};
use super::facts::{self, Context, weekday};
use super::preview::{Finding, Place, Preview, ScopePreview, findings_on, named};
use super::tell::{family_event, tell};
use super::{Action, Outcome, Record, Refusal, Scope, lock, replayed};
use crate::changes::publish::settle;
use crate::context::Request;
use crate::timetable::preview::Named;
use crate::timetable::reconcile;

#[derive(Clone, Copy, Debug)]
pub struct AddRequest {
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

struct Added {
    ctx: Context,
    preview: Preview,
    timetable_id: Uuid,
    from: NaiveDate,
    /// Exclusive.
    until: NaiveDate,
}

async fn evaluate(req: &Request<'_>, add: &AddRequest) -> Outcome<Added> {
    if add.end <= add.start {
        return Err(Refusal::Invalid("end", "validation-choice-invalid"));
    }
    let ctx = facts::context(req, add.date, &[]).await?;
    let group = ctx.groups.get(&add.group_id).ok_or(Refusal::NotFound)?;
    let teacher = match add.teacher_id {
        Some(id) => Some(ctx.member(id).ok_or(Refusal::NotFound)?),
        None => None,
    };
    let room = match add.room_id {
        Some(id) => Some(ctx.rooms.iter().find(|r| r.id == id).cloned().ok_or(Refusal::NotFound)?),
        None => None,
    };
    let draft = ctx.draft.as_ref().map(|d| d.0);
    let version = ctx
        .timetables
        .iter()
        .filter(|t| Some(t.id) != draft && t.from <= add.date && t.until.is_none_or(|u| add.date < u))
        .max_by_key(|t| (t.kind == "special", t.from))
        .ok_or(Refusal::Invalid("date", "validation-choice-invalid"))?;
    let at = (weekday(add.date), add.start);
    let from = version.from.max(rules::first_date(ctx.now, ctx.week_start, at, at));
    let until = version.until.map_or(group.active_until, |u| u.min(group.active_until));
    let later = facts::later(&req.tx, from, until, &[(at.0, add.start, add.end)], &[]).await?;
    let others: Vec<rules::Lesson> = later.iter().filter(|l| l.takes_place()).map(|l| l.lesson).collect();

    let place = rules::Lesson { id: Uuid::nil(), group_id: add.group_id, date: add.date, start: add.start, end: add.end, teacher_id: add.teacher_id, room_id: add.room_id };
    let mut day = ctx.day_in(ctx.week_of(from), at.0);
    if day < from {
        day = day + Days::new(7);
    }
    let (mut findings, mut warnings, mut clash_week) = (Vec::new(), Vec::new(), None);
    let mut first = true;
    if day >= until {
        findings.push(Finding { code: Code::OutsidePeriod, session_id: None, who: String::new() });
    }
    for date in std::iter::successors(Some(day), |d| Some(*d + Days::new(7))).take_while(|d| *d < until) {
        // A holiday week has no lesson (spec, edge cases).
        if ctx.day_off(date, group.programme_id).is_some() {
            continue;
        }
        let found = named(&ctx, &others, &findings_on(&ctx, &others, &rules::Lesson { date, ..place }, &[place.id]));
        if first {
            warnings = found.iter().filter(|f| !f.code.blocks()).cloned().collect();
            findings.extend(warnings.iter().cloned());
            first = false;
        }
        if found.iter().any(|f| f.code.blocks()) {
            clash_week = Some(date);
            findings.extend(found.into_iter().filter(|f| f.code.blocks()));
            break;
        }
    }
    let mut weekly = ScopePreview::closed(from);
    weekly.until = version.until.and_then(|u| u.pred_opt());
    weekly.allowed = from < until && !findings.iter().any(|f| f.code.blocks());
    weekly.findings = findings;
    weekly.clash_week = clash_week;
    weekly.teacher_joins_group = add.teacher_id.is_some_and(|t| !group.assigned.contains(&t));
    // shortcut: a lesson added here is not copied into the timetable being prepared; the office is told it keeps its
    // own. Copy it when offices report a lost lesson.
    if version.kind == "regular" && draft.is_some() {
        weekly.prepared = "kept_its_own";
    }
    let preview = Preview {
        before: Vec::new(),
        after: vec![Place { date: day, start: add.start, end: add.end, room, room_changed: add.room_id.is_some(), warnings, swap_with: None }],
        once: ScopePreview::closed(add.date),
        weekly,
        teachers: teacher.map(|s| Named { id: s.id, name: s.name.clone() }).into_iter().collect(),
        groups: vec![Named { id: add.group_id, name: group.name.clone() }],
        pupils: group.pupils,
        leaves_at_once: day.and_time(add.start) <= ctx.now + TimeDelta::hours(2),
        fingerprints: Default::default(),
    };
    let timetable_id = version.id;
    Ok(Added { ctx, preview, timetable_id, from, until })
}

pub async fn preview(req: &Request<'_>, add: &AddRequest) -> Outcome<Preview> {
    Ok(evaluate(req, add).await?.preview)
}

pub async fn apply(req: &Request<'_>, add: &AddRequest, confirm: &Confirm) -> Outcome<Applied> {
    lock(req).await?;
    if let Some(id) = replayed(req, confirm.client_id).await? {
        return Ok(Applied { id, replayed: true, intents: [None; 2], delay: 0 });
    }
    if confirm.scope != Scope::Weekly {
        return Err(Refusal::Invalid("scope", "validation-choice-invalid"));
    }
    let ev = evaluate(req, add).await?;
    if !ev.preview.weekly.allowed {
        return Err(Refusal::PlaceTaken(ev.preview.weekly.clash_week));
    }
    let mut assignment = None;
    if ev.preview.weekly.teacher_joins_group
        && let Some(staff_id) = add.teacher_id
    {
        let new = crate::groups::NewAssignment { id: confirm.assignment_id, group_id: add.group_id, staff_id, starts_on: ev.from };
        crate::groups::assign(req, ev.ctx.today, &new).await?;
        assignment = Some(confirm.assignment_id);
    }
    // Ids of the new row and its key: the change's own id names the row's maker.
    let (slot, key) = (confirm.publication_id, Uuid::from_u128(confirm.change_id.as_u128() ^ 1));
    let mut record = Record::new(confirm.change_id, confirm.client_id, Action::Add, Scope::Weekly, ev.from, confirm.channel);
    record.timetable_id = Some(ev.timetable_id);
    record.replaced = json!([{ "added": slot, "key": key }]);
    record.assignment_id = assignment;
    record.notify_families = confirm.notify_families;
    record.at_once = ev.preview.leaves_at_once;
    record.write(req).await?;
    req.tx
        .execute_typed(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, \
                                          valid_from, change_id, created_by, updated_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $12)",
            &[
                (&slot, Type::UUID), (&ev.timetable_id, Type::UUID), (&key, Type::UUID), (&add.group_id, Type::UUID),
                (&weekday(add.date), Type::INT2), (&add.start, Type::TIME), (&add.end, Type::TIME), (&add.teacher_id, Type::UUID),
                (&add.room_id, Type::UUID), (&ev.from, Type::DATE), (&confirm.change_id, Type::UUID), (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    reconcile::reconcile_slots(&req.tx, ev.from, ev.until, &[key]).await?;
    settle(req).await?;
    let soon = ev.preview.leaves_at_once;
    let mut told = tell(req, &[confirm.change_id], true, Some(family_event(false, soon, true))).await?.into_iter();
    Ok(Applied { id: confirm.change_id, replayed: false, intents: [told.next(), told.next()], delay: if soon { 0 } else { NOTICE_DELAY } })
}
