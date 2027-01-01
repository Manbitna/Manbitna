//! Where a lesson fits and who is free, for the sheet and the drag of the week (066 FR-008, FR-014, FR-021 to
//! FR-024). The same rules as the preview ([`super::preview`]), over the week asked for.

use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use domain::timetable_change::{self as rules, Code, HOURS_MARGIN};
use uuid::Uuid;

use super::facts::{self, Context, Lesson, weekday};
use super::preview::{Finding, Place, editable_any, findings_on, named};
use super::{Outcome, Refusal};
use crate::context::Request;
use crate::timetable::preview::Named;

/// A range of the week where the lesson cannot go, or goes with a warning.
#[derive(Clone, Debug)]
pub struct Block {
    pub finding: Finding,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// Dropping there can exchange the two lessons.
    pub swap: bool,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub id: Uuid,
    pub name: String,
    /// `free`, `outside_hours`, `busy` or `other_staff`.
    pub section: &'static str,
    pub subject: Option<String>,
    pub busy_with: Option<String>,
    pub busy_until: Option<NaiveTime>,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub lesson: Lesson,
    pub times: Vec<Place>,
    pub swaps: Vec<Place>,
    pub blocks: Vec<Block>,
    pub teachers: Vec<Choice>,
    pub rooms: Vec<Choice>,
}

fn overlaps(a: &rules::Lesson, date: NaiveDate, start: NaiveTime, end: NaiveTime) -> bool {
    a.date == date && a.start < end && start < a.end
}

/// What is left of a day outside `inside`.
fn gaps(mut inside: Vec<(NaiveTime, NaiveTime)>) -> Vec<(NaiveTime, NaiveTime)> {
    inside.sort();
    let day_end = NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default();
    let mut from = NaiveTime::MIN;
    let mut out = Vec::new();
    for (start, end) in inside {
        if start > from {
            out.push((from, start));
        }
        from = from.max(end);
    }
    if from < day_end {
        out.push((from, day_end));
    }
    out
}

fn room(ctx: &Context, id: Option<Uuid>, lesson: &Lesson) -> Option<Named> {
    id.and_then(|r| ctx.rooms.iter().find(|x| x.id == r).cloned()).or_else(|| lesson.room.clone().filter(|x| Some(x.id) == id))
}

/// Where `lesson` would be at a time, with the room it would have (FR-023); `None` when it does not fit.
fn fit(ctx: &Context, others: &[rules::Lesson], lesson: &Lesson, date: NaiveDate, start: NaiveTime, end: NaiveTime, ignore: &[Uuid]) -> Option<Place> {
    if date.and_time(start) <= ctx.now {
        return None;
    }
    let mut here = rules::Lesson { date, start, end, ..lesson.rules() };
    let mut found = findings_on(ctx, others, &here, ignore);
    if found.iter().any(|f| f.code == Code::RoomTaken) {
        here.room_id = ctx.rooms.iter().map(|r| r.id).find(|r| !others.iter().any(|o| o.room_id == Some(*r) && !ignore.contains(&o.id) && overlaps(o, date, start, end)));
        here.room_id?;
        found = findings_on(ctx, others, &here, ignore);
    }
    if found.iter().any(|f| f.code.blocks()) {
        return None;
    }
    Some(Place {
        date,
        start,
        end,
        room: room(ctx, here.room_id, lesson),
        room_changed: here.room_id != lesson.room_id(),
        warnings: named(ctx, others, &found),
        swap_with: None,
    })
}

pub async fn options(req: &Request<'_>, session: Uuid, week: Option<NaiveDate>) -> Outcome<Options> {
    let near = week.unwrap_or(req.actor.school.today);
    let loaded = facts::lessons(&req.tx, near - Days::new(6), near + Days::new(7), &[session]).await?;
    let lesson = loaded.iter().find(|l| l.id == session).cloned().ok_or(Refusal::NotFound)?;
    editable_any(&lesson)?;
    let ctx = facts::context(req, week.unwrap_or(lesson.date), &[]).await?;
    let display_week = ctx.week_of(week.unwrap_or(lesson.date));
    let weekly_only = !lesson.can_change() && lesson.can_change_weekly();
    let eval_week = if weekly_only {
        let mut w = display_week.max(ctx.week_of(ctx.today) + Days::new(7));
        if lesson.locked || lesson.marked {
            w = w.max(ctx.week_of(lesson.slot_date.unwrap_or(lesson.date)) + Days::new(7));
        }
        w
    } else {
        display_week
    };
    let shift_days = (eval_week - display_week).num_days();
    let unshift = |d: NaiveDate| if shift_days > 0 { d - Days::new(shift_days as u64) } else { d };
    // The lessons of the evaluated week, when different from the prefetched range.
    let eval_loaded = if !weekly_only && loaded.iter().any(|l| l.date >= eval_week && l.date < eval_week + Days::new(7)) && near >= eval_week && near < eval_week + Days::new(7) {
        loaded
    } else {
        facts::lessons(&req.tx, eval_week, eval_week + Days::new(7), &[session]).await?
    };
    let eval_lesson = if weekly_only {
        eval_loaded
            .iter()
            .find(|l| l.slot_key == lesson.slot_key && l.slot_key.is_some())
            .cloned()
            .unwrap_or_else(|| {
                let offset = (eval_week - ctx.week_of(lesson.date)).num_days();
                let date = if offset >= 0 { lesson.date + Days::new(offset as u64) } else { lesson.date - Days::new((-offset) as u64) };
                Lesson { date, ..lesson.clone() }
            })
    } else {
        lesson.clone()
    };
    let ignore: Vec<Uuid> = if eval_lesson.id == session { vec![session] } else { vec![session, eval_lesson.id] };
    let others: Vec<rules::Lesson> = eval_loaded.iter().filter(|l| l.takes_place()).map(Lesson::rules).collect();
    let group = ctx.groups.get(&lesson.group.id);
    let length = lesson.end - lesson.start;
    let mut days: Vec<NaiveDate> = (0..7).map(|i| eval_week + Days::new(i)).collect();
    days.sort_by_key(|d| (*d != eval_lesson.date, *d));

    let mut times = Vec::new();
    let mut swaps: Vec<Place> = Vec::new();
    for date in &days {
        for (start, _) in &ctx.hours {
            let (end, wrapped) = start.overflowing_add_signed(length);
            if wrapped != 0 || (*date, *start) == (eval_lesson.date, eval_lesson.start) {
                continue;
            }
            if let Some(mut place) = fit(&ctx, &others, &eval_lesson, *date, *start, end, &ignore) {
                place.date = unshift(place.date);
                times.push(place);
                continue;
            }
            // Or the two exchange their times (FR-024).
            let here = rules::Lesson { date: *date, start: *start, end, ..eval_lesson.rules() };
            let found = findings_on(&ctx, &others, &here, &ignore);
            let Some(other) = rules::swap_partner(&found).and_then(|id| eval_loaded.iter().find(|l| l.id == id)) else { continue };
            let swap_ok = if weekly_only {
                other.slot_key.is_some() && other.timetable_id == lesson.timetable_id
            } else {
                other.can_change()
            };
            if !swap_ok || swaps.iter().any(|s| s.swap_with.as_ref().is_some_and(|w| w.id == other.id)) {
                continue;
            }
            let mut swap_ignore = ignore.clone();
            swap_ignore.push(other.id);
            let mine = fit(&ctx, &others, &eval_lesson, other.date, other.start, other.end, &swap_ignore);
            if let Some(mut mine) = mine
                && fit(&ctx, &others, other, eval_lesson.date, eval_lesson.start, eval_lesson.end, &swap_ignore).is_some()
            {
                mine.date = unshift(mine.date);
                swaps.push(Place { swap_with: Some(Box::new(other.clone())), ..mine });
            }
        }
    }

    let mut blocks = Vec::new();
    let mine = eval_lesson.rules();
    let block = |code, date, start, end| Block { finding: Finding { code, session_id: None, who: String::new() }, date: unshift(date), start, end, swap: false };
    let margin = TimeDelta::minutes(HOURS_MARGIN);
    let teacher = mine.teacher_id.and_then(|t| ctx.member(t));
    for date in &days {
        let day = weekday(*date);
        let end_of_day = NaiveTime::from_hms_opt(23, 59, 0).unwrap_or_default();
        let whole = |code| block(code, *date, NaiveTime::MIN, end_of_day);
        if let Some(group) = group {
            if ctx.day_off(*date, group.programme_id).is_some() {
                blocks.push(whole(Code::DayOff));
            }
            if *date < group.active_from || *date >= group.active_until {
                blocks.push(whole(Code::OutsidePeriod));
            }
            if ctx.rest_days.contains(&day) {
                blocks.push(whole(Code::RestDay));
            } else if !group.teaching_days.contains(&day) {
                blocks.push(whole(Code::ProgrammeDayOff));
            }
        }
        if !ctx.hours.is_empty() {
            let inside = ctx.hours.iter().map(|(s, e)| (s.overflowing_sub_signed(margin).0.min(*s), e.overflowing_add_signed(margin).0.max(*e))).collect();
            blocks.extend(gaps(inside).into_iter().map(|(s, e)| block(Code::OutsideHours, *date, s, e)));
        }
        if let Some(teacher) = teacher.filter(|t| !t.availability.is_empty()) {
            let inside = teacher.availability.iter().filter(|a| a.0 == day).map(|a| (a.1, a.2)).collect();
            blocks.extend(gaps(inside).into_iter().map(|(s, e)| block(Code::OutsideAvailability, *date, s, e)));
        }
    }
    for other in others.iter().filter(|o| !ignore.contains(&o.id) && o.date >= eval_week && o.date < eval_week + Days::new(7)) {
        let probe = rules::Lesson { date: other.date, start: other.start, end: other.end, ..mine };
        let found: Vec<rules::Finding> = findings_on(&ctx, std::slice::from_ref(other), &probe, &ignore)
            .into_iter()
            .filter(|f| f.session_id == Some(other.id))
            .collect();
        let swap = swaps.iter().any(|s| s.swap_with.as_ref().is_some_and(|w| w.id == other.id));
        blocks.extend(named(&ctx, &others, &found).into_iter().map(|finding| Block { finding, date: unshift(other.date), start: other.start, end: other.end, swap }));
    }

    // Who is free then (FR-014, FR-050).
    let then: Vec<&Lesson> = eval_loaded.iter().filter(|l| !ignore.contains(&l.id) && l.takes_place() && overlaps(&l.rules(), eval_lesson.date, eval_lesson.start, eval_lesson.end)).collect();
    let day = weekday(eval_lesson.date);
    let teachers = ctx
        .staff
        .iter()
        .filter(|s| Some(s.id) != lesson.teacher_id() && s.from <= eval_lesson.date && s.until.is_none_or(|u| eval_lesson.date < u))
        .map(|s| {
            let busy = then.iter().find(|l| l.rules().teacher_id == Some(s.id));
            let inside = s.availability.is_empty() || s.availability.iter().any(|a| a.0 == day && a.1 <= lesson.start && lesson.end <= a.2);
            let section = match (s.teaching, busy, inside) {
                (false, ..) => "other_staff",
                (_, Some(_), _) => "busy",
                (_, None, false) => "outside_hours",
                _ => "free",
            };
            Choice { id: s.id, name: s.name.clone(), section, subject: s.title.clone(), busy_with: busy.map(|l| l.group.name.clone()), busy_until: busy.map(|l| l.end) }
        })
        .collect();
    let rooms = ctx
        .rooms
        .iter()
        .filter(|r| Some(r.id) != lesson.room_id())
        .map(|r| {
            let busy = then.iter().find(|l| l.room_id() == Some(r.id));
            let with = busy.map(|l| match &l.teacher {
                Some(t) => format!("{} · {}", l.group.name, t.name),
                None => l.group.name.clone(),
            });
            Choice { id: r.id, name: r.name.clone(), section: if busy.is_some() { "busy" } else { "free" }, subject: None, busy_with: with, busy_until: busy.map(|l| l.end) }
        })
        .collect();
    Ok(Options { lesson, times, swaps, blocks, teachers, rooms })
}
