//! What a change would do, for this time only and for every week (066 FR-010, FR-017, FR-018). [`evaluate`] is
//! also the check of the confirmation, so the two cannot disagree (research R6).

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use domain::timetable_change::{self as rules, Code};
use uuid::Uuid;

use super::facts::{self, Context, Later, Lesson, Slot, weekday};
use super::{Action, Outcome, Refusal};
use crate::context::Request;
use crate::timetable::preview::Named;

/// What was asked (openapi `ChangeRequest`).
#[derive(Clone, Debug)]
pub struct ChangeRequest {
    pub action: Action,
    pub session_id: Option<Uuid>,
    pub with_session_id: Option<Uuid>,
    pub date: Option<NaiveDate>,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub teacher_id: Option<Uuid>,
    /// `Some(None)`: no room.
    pub room_id: Option<Option<Uuid>>,
}

impl ChangeRequest {
    pub fn new(action: Action, session_id: Uuid) -> ChangeRequest {
        ChangeRequest { action, session_id: Some(session_id), with_session_id: None, date: None, start: None, end: None, teacher_id: None, room_id: None }
    }
}

/// A finding with the name of who or what is in the way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub code: Code,
    pub session_id: Option<Uuid>,
    pub who: String,
}

/// Where a lesson would be.
#[derive(Clone, Debug)]
pub struct Place {
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room: Option<Named>,
    pub room_changed: bool,
    pub warnings: Vec<Finding>,
    pub swap_with: Option<Box<Lesson>>,
}

#[derive(Clone, Debug)]
pub struct ScopePreview {
    pub allowed: bool,
    pub from: NaiveDate,
    /// The last day, when the version ends.
    pub until: Option<NaiveDate>,
    pub findings: Vec<Finding>,
    pub clash_week: Option<NaiveDate>,
    pub single_changes: Vec<Lesson>,
    pub teacher_joins_group: bool,
    /// `none`, `also_changed` or `kept_its_own`.
    pub prepared: &'static str,
}

impl ScopePreview {
    pub(crate) fn closed(from: NaiveDate) -> ScopePreview {
        ScopePreview { allowed: false, from, until: None, findings: Vec::new(), clash_week: None, single_changes: Vec::new(), teacher_joins_group: false, prepared: "none" }
    }
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub before: Vec<Lesson>,
    pub after: Vec<Place>,
    pub once: ScopePreview,
    pub weekly: ScopePreview,
    pub teachers: Vec<Named>,
    pub groups: Vec<Named>,
    pub pupils: i64,
    pub leaves_at_once: bool,
    pub fingerprints: BTreeMap<String, String>,
}

/// The new values of one lesson.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

/// What a weekly change writes.
#[derive(Debug)]
pub(crate) struct Weekly {
    pub timetable_id: Uuid,
    pub from: NaiveDate,
    /// Exclusive.
    pub until: NaiveDate,
    /// The rows that end on a date, and what follows each from then (`None`: nothing).
    pub rows: Vec<(Slot, Option<Slot>)>,
    /// Every lesson of the slots from `from`.
    pub lessons: Vec<Later>,
    /// The draft rows that follow: before and after (`None`: removed).
    pub draft: Vec<(Slot, Option<Slot>)>,
    pub keys: Vec<Uuid>,
}

pub(crate) struct Evaluation {
    pub ctx: Context,
    pub preview: Preview,
    pub targets: Vec<Target>,
    pub weekly: Option<Weekly>,
    /// The new place has already started.
    pub place_passed: bool,
}

pub async fn preview(req: &Request<'_>, change: &ChangeRequest) -> Outcome<Preview> {
    Ok(evaluate(req, change, None).await?.preview)
}

/// Whether the lesson can still be changed, and why not.
pub(crate) fn editable(l: &Lesson) -> Outcome<()> {
    if l.locked || l.marked {
        Err(Refusal::RegisterMarked)
    } else if l.started {
        Err(Refusal::LessonStarted)
    } else if !l.can_change() {
        Err(Refusal::LessonChanged(Some(Box::new(l.clone()))))
    } else {
        Ok(())
    }
}

/// Whether the lesson can be edited either once or as a future-only weekly change (067 FR-033).
pub(crate) fn editable_any(l: &Lesson) -> Outcome<()> {
    if l.can_edit() { Ok(()) } else { editable(l) }
}

/// What the rules say about putting `place` where it is, among `others` (all on its date).
pub(crate) fn findings_on(ctx: &Context, others: &[rules::Lesson], place: &rules::Lesson, ignore: &[Uuid]) -> Vec<rules::Finding> {
    let group = ctx.groups.get(&place.group_id);
    let share: Vec<Uuid> = others.iter().filter(|o| group.is_some_and(|g| g.share.contains(&o.group_id))).map(|o| o.id).collect();
    let availability = place.teacher_id.and_then(|t| ctx.member(t)).map(|s| s.availability.as_slice()).unwrap_or_default();
    let facts = rules::Facts {
        lessons: others,
        day_off: group.is_some_and(|g| ctx.day_off(place.date, g.programme_id).is_some()),
        active_from: group.map_or(NaiveDate::MIN, |g| g.active_from),
        active_until: group.map_or(NaiveDate::MIN, |g| g.active_until),
        rest_days: &ctx.rest_days,
        teaching_days: group.map_or(&[], |g| &g.teaching_days),
        hours: &ctx.hours,
        availability,
        share_pupils: &share,
    };
    rules::findings(place, ignore, &facts)
}

/// Findings with the name of who is in the way.
pub(crate) fn named(ctx: &Context, others: &[rules::Lesson], found: &[rules::Finding]) -> Vec<Finding> {
    found
        .iter()
        .map(|f| {
            let other = f.session_id.and_then(|id| others.iter().find(|o| o.id == id));
            let group = other.and_then(|o| ctx.groups.get(&o.group_id)).map(|g| g.name.clone()).unwrap_or_default();
            let teacher = other.and_then(|o| o.teacher_id).and_then(|t| ctx.member(t)).map(|s| s.name.clone()).unwrap_or_default();
            let who = match f.code {
                Code::TeacherBusy => format!("{teacher} · {group}"),
                Code::RoomTaken if !teacher.is_empty() => format!("{group} · {teacher}"),
                _ => group,
            };
            Finding { code: f.code, session_id: f.session_id, who }
        })
        .collect()
}

/// The first room free at every one of `places`, given the lessons then.
fn free_room(ctx: &Context, others: &[rules::Lesson], places: &[rules::Lesson], ignore: &[Uuid]) -> Option<Uuid> {
    ctx.rooms
        .iter()
        .map(|r| r.id)
        .find(|r| !others.iter().any(|o| o.room_id == Some(*r) && !ignore.contains(&o.id) && places.iter().any(|p| p.date == o.date && p.start < o.end && o.start < p.end)))
}

fn room_taken(others: &[rules::Lesson], place: &rules::Lesson, ignore: &[Uuid]) -> bool {
    place.room_id.is_some()
        && others.iter().any(|o| o.room_id == place.room_id && !ignore.contains(&o.id) && o.date == place.date && place.start < o.end && o.start < place.end)
}

fn nothing<T>() -> Outcome<T> {
    Err(Refusal::Invalid("action", "change-error-nothing"))
}

fn required<T>(v: Option<T>, field: &'static str) -> Outcome<T> {
    v.ok_or(Refusal::Invalid(field, "validation-required"))
}

/// `seen`: the fingerprints of a confirmation, compared before anything is said about the change itself.
pub(crate) async fn evaluate(req: &Request<'_>, change: &ChangeRequest, seen: Option<&BTreeMap<String, String>>) -> Outcome<Evaluation> {
    let action = change.action;
    if matches!(action, Action::Add | Action::Undo) {
        return Err(Refusal::Invalid("action", "validation-choice-invalid"));
    }
    let mut wanted = vec![required(change.session_id, "sessionId")?];
    if action == Action::Swap {
        wanted.push(required(change.with_session_id, "withSessionId")?);
        if wanted[0] == wanted[1] {
            return nothing();
        }
    }
    let near = change.date.unwrap_or(req.actor.school.today);
    let loaded = facts::lessons(&req.tx, near - Days::new(6), near + Days::new(7), &wanted).await?;
    let mut before = Vec::new();
    for id in &wanted {
        before.push(loaded.iter().find(|l| l.id == *id).cloned().ok_or(Refusal::NotFound)?);
    }
    for l in &before {
        if seen.is_some_and(|s| s.get(&l.id.to_string()) != Some(&l.fingerprint())) {
            return Err(Refusal::LessonChanged(Some(Box::new(l.clone()))));
        }
        editable_any(l)?;
    }
    let once_possible = before.iter().all(Lesson::can_change);
    let keys: Vec<Uuid> = before.iter().filter_map(|l| l.slot_key).collect();
    let ctx = facts::context(req, change.date.unwrap_or(before[0].date), &keys).await?;

    // The new values.
    let mut targets: Vec<Target> = before.iter().map(|l| Target { date: l.date, start: l.start, end: l.end, teacher_id: l.teacher_id(), room_id: l.room_id() }).collect();
    match action {
        Action::Move => {
            let t = &mut targets[0];
            t.date = required(change.date, "date")?;
            t.start = required(change.start, "start")?;
            t.end = required(change.end, "end")?;
            if t.end <= t.start {
                return Err(Refusal::Invalid("end", "validation-choice-invalid"));
            }
            if let Some(room) = change.room_id {
                t.room_id = room;
            }
            let l = &before[0];
            if (t.date, t.start, t.end, t.room_id) == (l.date, l.start, l.end, l.room_id()) {
                return nothing();
            }
        }
        Action::Teacher => {
            let teacher = required(change.teacher_id, "teacherId")?;
            let member = ctx.member(teacher).ok_or(Refusal::NotFound)?;
            let check_date = if once_possible { before[0].date } else { ctx.today.max(before[0].date) };
            if member.from > check_date || member.until.is_some_and(|u| check_date >= u) {
                return Err(Refusal::Invalid("teacherId", "validation-choice-invalid"));
            }
            if before[0].teacher_id() == Some(teacher) {
                return nothing();
            }
            targets[0].teacher_id = Some(teacher);
        }
        Action::Room => {
            let room = required(change.room_id, "roomId")?;
            if before[0].room_id() == room {
                return nothing();
            }
            targets[0].room_id = room;
        }
        Action::Swap => {
            for i in 0..2 {
                let other = &before[1 - i];
                (targets[i].date, targets[i].start, targets[i].end) = (other.date, other.start, other.end);
            }
        }
        Action::Cancel | Action::Add | Action::Undo => {}
    }
    if let Some(r) = targets.iter().filter_map(|t| t.room_id).find(|r| Some(*r) != before[0].room_id() && !ctx.rooms.iter().any(|x| x.id == *r)) {
        // A room the lesson keeps may be archived by now.
        if !before.iter().any(|l| l.room_id() == Some(r)) {
            return Err(Refusal::NotFound);
        }
    }

    let others: Vec<rules::Lesson> = loaded.iter().filter(|l| l.takes_place()).map(Lesson::rules).collect();
    let place = |i: usize, t: &Target| rules::Lesson {
        id: before[i].id,
        group_id: before[i].group.id,
        date: t.date,
        start: t.start,
        end: t.end,
        teacher_id: t.teacher_id,
        room_id: t.room_id,
    };

    // Every week: from when, and what is there then.
    let mut weekly = None;
    let version = before[0].timetable_id.and_then(|id| ctx.timetable(id));
    let rows_of = |l: &Lesson| -> Vec<&Slot> {
        ctx.slots.iter().filter(|s| Some(s.key) == l.slot_key && Some(s.timetable_id) == l.timetable_id && s.to.is_none_or(|t| s.from.is_none_or(|f| t > f))).collect()
    };
    let usual: Vec<Option<&Slot>> = before
        .iter()
        .map(|l| {
            let rows = rows_of(l);
            let on = l.slot_date.unwrap_or(l.date);
            rows.iter().find(|s| s.from.is_none_or(|f| f <= on) && s.to.is_none_or(|t| on < t)).or(rows.last()).copied()
        })
        .collect();
    if let Some(version) = version
        && before.iter().all(|l| l.slot_key.is_some() && l.timetable_id == Some(version.id))
        && usual.iter().all(Option::is_some)
    {
        let mut from = version.from;
        for (t, u) in targets.iter().zip(usual.iter().flatten()) {
            let new = if action == Action::Cancel { (u.weekday, u.start) } else { (weekday(t.date), t.start) };
            from = from.max(rules::first_date(ctx.now, ctx.week_start, (u.weekday, u.start), new));
        }
        for l in before.iter().filter(|l| l.locked || l.marked) {
            from = from.max(ctx.week_of(l.slot_date.unwrap_or(l.date)) + Days::new(7));
        }
        let active = before.iter().filter_map(|l| ctx.groups.get(&l.group.id)).map(|g| g.active_until).max().unwrap_or(from);
        weekly = Some(Weekly { timetable_id: version.id, from, until: version.until.map_or(active, |u| u.min(active)), rows: Vec::new(), lessons: Vec::new(), draft: Vec::new(), keys: keys.clone() });
    }
    if let Some(w) = &mut weekly {
        let at: Vec<(i16, NaiveTime, NaiveTime)> = if action == Action::Cancel { Vec::new() } else { targets.iter().map(|t| (weekday(t.date), t.start, t.end)).collect() };
        w.lessons = facts::later(&req.tx, w.from, w.until, &at, &w.keys).await?;
    }
    let weekly_dates = |w: &Weekly, t: &Target| -> Vec<NaiveDate> {
        let mut day = ctx.day_in(ctx.week_of(w.from), weekday(t.date));
        if day < w.from {
            day = day + Days::new(7);
        }
        std::iter::successors(Some(day), |d| Some(*d + Days::new(7))).take_while(|d| *d < w.until).collect()
    };
    let later_others: Vec<rules::Lesson> = weekly
        .as_ref()
        .map(|w| w.lessons.iter().filter(|l| l.takes_place() && l.slot_key.is_none_or(|k| !w.keys.contains(&k))).map(|l| l.lesson).collect())
        .unwrap_or_default();

    // A taken room that was not chosen: an empty one is proposed, and said (FR-023).
    let ignore: Vec<Uuid> = wanted.clone();
    let mut proposed = None;
    if matches!(action, Action::Move | Action::Swap) && change.room_id.is_none() {
        for (i, target) in targets.iter_mut().enumerate() {
            let here = place(i, target);
            let repeats: Vec<rules::Lesson> = weekly.as_ref().map(|w| weekly_dates(w, target).into_iter().map(|date| rules::Lesson { date, ..here }).collect()).unwrap_or_default();
            if once_possible {
                if !room_taken(&others, &here, &ignore) {
                    continue;
                }
                let all: Vec<rules::Lesson> = others.iter().chain(&later_others).copied().collect();
                let places: Vec<rules::Lesson> = std::iter::once(here).chain(repeats).collect();
                if let Some(room) = free_room(&ctx, &all, &places, &ignore).or_else(|| free_room(&ctx, &others, &[here], &ignore)) {
                    target.room_id = Some(room);
                    proposed = Some(room);
                }
            } else {
                if !repeats.iter().any(|h| room_taken(&later_others, h, &ignore)) {
                    continue;
                }
                if let Some(room) = free_room(&ctx, &later_others, &repeats, &ignore) {
                    target.room_id = Some(room);
                    proposed = Some(room);
                }
            }
        }
    }

    // This time only.
    let mut place_passed = !once_possible;
    let mut once = ScopePreview::closed(targets.iter().map(|t| t.date).min().unwrap_or(before[0].date));
    let mut after = Vec::new();
    if action != Action::Cancel {
        let mut all = Vec::new();
        for (i, t) in targets.iter().enumerate() {
            let here = place(i, t);
            if once_possible {
                let found = findings_on(&ctx, &others, &here, &ignore);
                place_passed |= t.date.and_time(t.start) <= ctx.now;
                let found = named(&ctx, &others, &found);
                after.push(Place {
                    date: t.date,
                    start: t.start,
                    end: t.end,
                    room: t.room_id.and_then(|r| ctx.rooms.iter().find(|x| x.id == r).cloned()).or_else(|| before[i].room.clone().filter(|x| Some(x.id) == t.room_id)),
                    room_changed: t.room_id != before[i].room_id(),
                    warnings: found.iter().filter(|f| !f.code.blocks()).cloned().collect(),
                    swap_with: (action == Action::Swap).then(|| Box::new(before[1 - i].clone())),
                });
                all.extend(found);
            } else {
                let display_date = weekly.as_ref().and_then(|w| weekly_dates(w, t).into_iter().next()).unwrap_or(t.date);
                after.push(Place {
                    date: display_date,
                    start: t.start,
                    end: t.end,
                    room: t.room_id.and_then(|r| ctx.rooms.iter().find(|x| x.id == r).cloned()).or_else(|| before[i].room.clone().filter(|x| Some(x.id) == t.room_id)),
                    room_changed: t.room_id != before[i].room_id(),
                    warnings: Vec::new(),
                    swap_with: (action == Action::Swap).then(|| Box::new(before[1 - i].clone())),
                });
            }
        }
        if once_possible {
            once.allowed = !place_passed && !all.iter().any(|f| f.code.blocks());
            all.dedup();
            once.findings = all;
        }
    }

    // Every week.
    let mut every = ScopePreview::closed(before[0].date);
    if let Some(w) = &mut weekly {
        every.from = w.from;
        every.until = ctx.timetable(w.timetable_id).and_then(|t| t.until).and_then(|u| u.pred_opt());
        every.allowed = w.from < w.until;
        if action != Action::Cancel {
            for (i, t) in targets.iter().enumerate() {
                let Some(group) = ctx.groups.get(&before[i].group.id) else { continue };
                let mut first = true;
                let dates = weekly_dates(w, t);
                if dates.is_empty() {
                    every.findings.push(Finding { code: Code::OutsidePeriod, session_id: None, who: String::new() });
                }
                for date in dates {
                    // A holiday week has no lesson (spec, edge cases).
                    if ctx.day_off(date, group.programme_id).is_some() {
                        continue;
                    }
                    let found = findings_on(&ctx, &later_others, &rules::Lesson { date, ..place(i, t) }, &ignore);
                    let blocked = found.iter().any(|f| f.code.blocks());
                    let found = named(&ctx, &later_others, &found);
                    if first {
                        every.findings.extend(found.iter().filter(|f| !f.code.blocks()).cloned());
                        first = false;
                    }
                    if blocked {
                        every.clash_week = Some(every.clash_week.map_or(date, |d| d.min(date)));
                        every.findings.extend(found.into_iter().filter(|f| f.code.blocks()));
                        break;
                    }
                }
            }
        }
        every.allowed &= !every.findings.iter().any(|f| f.code.blocks());

        // The rows that end, and those that follow.
        for (i, l) in before.iter().enumerate() {
            for row in rows_of(l).into_iter().filter(|s| s.to.is_none_or(|t| t > w.from)) {
                let t = &targets[i];
                let mut new = row.clone();
                match action {
                    Action::Move | Action::Swap => {
                        (new.weekday, new.start, new.end) = (weekday(t.date), t.start, t.end);
                        if t.room_id != l.room_id() {
                            new.room_id = t.room_id;
                        }
                    }
                    Action::Teacher => new.teacher_id = t.teacher_id,
                    Action::Room => new.room_id = t.room_id,
                    _ => {}
                }
                w.rows.push((row.clone(), (action != Action::Cancel).then_some(new)));
            }
        }

        // Single changes already made to later lessons (FR-017).
        let singles: Vec<Uuid> = w
            .lessons
            .iter()
            .filter(|l| l.slot_key.is_some_and(|k| w.keys.contains(&k)) && l.slot_date.is_some_and(|d| d >= w.from))
            .filter(|l| !l.locked && !l.overridden.is_empty() && matches!(l.status.as_str(), "scheduled" | "changed") && !wanted.contains(&l.lesson.id))
            .map(|l| l.lesson.id)
            .collect();
        if !singles.is_empty() && action != Action::Cancel {
            every.single_changes = facts::lessons(&req.tx, w.from, w.from, &singles).await?.into_iter().filter(|l| singles.contains(&l.id)).collect();
        }
        every.teacher_joins_group =
            action == Action::Teacher && targets[0].teacher_id.is_some_and(|t| ctx.groups.get(&before[0].group.id).is_some_and(|g| !g.assigned.contains(&t)));

        // The timetable being prepared follows when the lesson is the same there and fits (FR-018).
        let regular = ctx.timetable(w.timetable_id).is_some_and(|t| t.kind == "regular");
        if regular && let Some((draft_id, draft)) = &ctx.draft {
            let mut follows = Vec::new();
            let mut all_follow = true;
            for (i, l) in before.iter().enumerate() {
                let (Some(u), Some(key)) = (usual[i], l.slot_key) else { continue };
                let Some(row) = draft.iter().find(|s| s.key == key && s.timetable_id == *draft_id) else {
                    all_follow = false;
                    continue;
                };
                let same = match action {
                    Action::Teacher => row.teacher_id == u.teacher_id,
                    Action::Room => row.room_id == u.room_id,
                    _ => (row.weekday, row.start, row.end) == (u.weekday, u.start, u.end),
                };
                let new = w.rows.iter().find(|(r, _)| r.id == u.id).and_then(|(_, n)| n.clone());
                let fits = new.as_ref().is_none_or(|n| {
                    !draft.iter().any(|o| {
                        !w.keys.contains(&o.key)
                            && o.weekday == n.weekday
                            && o.start < n.end
                            && n.start < o.end
                            && (o.group_id == row.group_id
                                || (n.teacher_id.is_some() && o.teacher_id == n.teacher_id)
                                || (n.room_id.is_some() && o.room_id == n.room_id))
                    })
                });
                if same && fits {
                    let next = new.map(|n| {
                        let mut d = row.clone();
                        match action {
                            Action::Teacher => d.teacher_id = n.teacher_id,
                            Action::Room => d.room_id = n.room_id,
                            _ => (d.weekday, d.start, d.end, d.room_id) = (n.weekday, n.start, n.end, if n.room_id != u.room_id { n.room_id } else { d.room_id }),
                        }
                        d
                    });
                    follows.push((row.clone(), next));
                } else {
                    all_follow = false;
                }
            }
            every.prepared = if all_follow { "also_changed" } else { "kept_its_own" };
            if all_follow {
                w.draft = follows;
            }
        }
    }

    // Who is concerned (FR-028, FR-029).
    let teacher_ids: BTreeSet<Uuid> = before.iter().filter_map(Lesson::teacher_id).chain(targets.iter().filter_map(|t| t.teacher_id)).collect();
    let teachers = teacher_ids
        .into_iter()
        .filter_map(|id| ctx.member(id).map(|s| Named { id, name: s.name.clone() }).or_else(|| before.iter().find_map(|l| l.teacher.clone().filter(|t| t.id == id))))
        .collect();
    let mut groups: Vec<Named> = before.iter().map(|l| l.group.clone()).collect();
    groups.dedup();
    let pupils = groups.iter().filter_map(|g| ctx.groups.get(&g.id)).map(|g| g.pupils).sum();
    let soon = ctx.now + TimeDelta::hours(2);
    let leaves_at_once = if once_possible {
        before.iter().map(|l| l.date.and_time(l.start)).chain(targets.iter().map(|t| t.date.and_time(t.start))).any(|s| s <= soon)
    } else if let Some(w) = &weekly {
        targets.iter().filter_map(|t| weekly_dates(w, t).into_iter().next().map(|d| d.and_time(t.start))).any(|s| s <= soon)
    } else {
        false
    };
    let mut fingerprints: BTreeMap<String, String> = before.iter().map(|l| (l.id.to_string(), l.fingerprint())).collect();
    if let Some(room) = proposed {
        // Echoed back with the others, so a different proposal is never applied unseen.
        fingerprints.insert("room".into(), room.to_string());
    }
    let preview = Preview { before, after, once, weekly: every, teachers, groups, pupils, leaves_at_once, fingerprints };
    Ok(Evaluation { ctx, preview, targets, weekly, place_passed })
}
