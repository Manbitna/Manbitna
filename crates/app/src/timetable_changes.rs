//! 066 timetable changes as every surface says them: the JSON of contracts/openapi.yaml, the findings and the
//! sentence of a change, over `db::timetable_changes`.

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use db::context::Request;
use db::timetable::preview::Named;
use db::timetable_changes::facts::{self, Lesson};
use db::timetable_changes::list::{Change, Item, Side};
use db::timetable_changes::options::{Block, Choice, Options};
use db::timetable_changes::preview::{Finding, Place, Preview, ScopePreview};
use db::timetable_changes::{Action, Scope};
use db::tokio_postgres::types::Type;
use domain::timetable_change::Code;
use i18n::{Args, Translator};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::render::SchoolFormat;

fn hm(t: NaiveTime) -> String {
    domain::timetable::format_time(t)
}

fn named(n: &Named) -> Value {
    json!({ "id": n.id, "name": n.name })
}

fn put(object: &mut Value, key: &str, value: Option<Value>) {
    if let (Value::Object(map), Some(value)) = (object, value) {
        map.insert(key.into(), value);
    }
}

/// openapi `Lesson`.
pub fn lesson_json(tr: Translator, l: &Lesson) -> Value {
    let mut body = json!({
        "sessionId": l.id, "date": l.date.to_string(), "start": hm(l.start), "end": hm(l.end), "group": named(&l.group),
        // A withdrawn lesson is never read; 004 takes a register on the others.
        "status": l.status, "weekly": l.slot_key.is_some(), "canChange": l.can_edit(), "fingerprint": l.fingerprint(),
    });
    put(&mut body, "teacher", l.teacher.as_ref().map(named));
    put(&mut body, "room", l.room.as_ref().map(named));
    put(&mut body, "movedFrom", l.moved_from().map(|d| json!(d.to_string())));
    put(&mut body, "mark", (l.status == "changed" || !l.overridden.is_empty()).then(|| json!(tr.t("change-mark"))));
    body
}

/// openapi `Finding`.
pub fn finding_text(tr: Translator, f: &Finding) -> String {
    let key = format!("change-{}", f.code.as_str().replace('_', "-"));
    tr.t_args(&key, &Args::new().str("who", f.who.clone()))
}

fn severity(code: Code) -> &'static str {
    // A taken room never stops a move: an empty one is proposed (FR-023).
    if code.blocks() { "block" } else { "warn" }
}

fn finding_json(tr: Translator, f: &Finding) -> Value {
    json!({ "code": f.code.as_str(), "severity": severity(f.code), "text": finding_text(tr, f) })
}

fn findings(tr: Translator, list: &[Finding]) -> Value {
    Value::Array(list.iter().map(|f| finding_json(tr, f)).collect())
}

fn place_json(tr: Translator, p: &Place) -> Value {
    let mut body = json!({
        "date": p.date.to_string(), "start": hm(p.start), "end": hm(p.end), "roomChanged": p.room_changed,
        "warnings": findings(tr, &p.warnings),
    });
    put(&mut body, "room", p.room.as_ref().map(named));
    put(&mut body, "swapWith", p.swap_with.as_ref().map(|l| lesson_json(tr, l)));
    body
}

fn scope_json(tr: Translator, s: &ScopePreview) -> Value {
    let mut body = json!({
        "allowed": s.allowed, "from": s.from.to_string(), "findings": findings(tr, &s.findings),
        "singleChanges": s.single_changes.iter().map(|l| lesson_json(tr, l)).collect::<Vec<_>>(),
        "teacherJoinsGroup": s.teacher_joins_group, "prepared": s.prepared,
    });
    put(&mut body, "until", s.until.map(|d| json!(d.to_string())));
    put(&mut body, "clashWeek", s.clash_week.map(|d| json!(d.to_string())));
    body
}

/// openapi `Preview`.
pub fn preview_json(tr: Translator, p: &Preview) -> Value {
    json!({
        "before": p.before.iter().map(|l| lesson_json(tr, l)).collect::<Vec<_>>(),
        "after": p.after.iter().map(|a| place_json(tr, a)).collect::<Vec<_>>(),
        "once": scope_json(tr, &p.once),
        "weekly": scope_json(tr, &p.weekly),
        "audience": {
            "teachers": p.teachers.iter().map(named).collect::<Vec<_>>(),
            "groups": p.groups.iter().map(named).collect::<Vec<_>>(),
            "pupils": p.pupils,
            "leavesAtOnce": p.leaves_at_once,
        },
        "fingerprints": p.fingerprints.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<Map<_, _>>(),
    })
}

fn block_json(tr: Translator, b: &Block) -> Value {
    let mut body = finding_json(tr, &b.finding);
    put(&mut body, "date", Some(json!(b.date.to_string())));
    put(&mut body, "start", Some(json!(hm(b.start))));
    put(&mut body, "end", Some(json!(hm(b.end))));
    put(&mut body, "sessionId", b.finding.session_id.map(|id| json!(id)));
    put(&mut body, "swap", b.swap.then(|| json!(true)));
    // A taken room is a warning while dragging: the drop proposes another.
    put(&mut body, "severity", (b.finding.code == Code::RoomTaken).then(|| json!("warn")));
    body
}

fn choice_json(c: &Choice) -> Value {
    let mut body = json!({ "id": c.id, "name": c.name, "section": c.section });
    put(&mut body, "subject", c.subject.as_ref().map(|s| json!(s)));
    put(&mut body, "busyWith", c.busy_with.as_ref().map(|s| json!(s)));
    put(&mut body, "busyUntil", c.busy_until.map(|t| json!(hm(t))));
    body
}

/// openapi `Options`.
pub fn options_json(tr: Translator, o: &Options) -> Value {
    json!({
        "lesson": lesson_json(tr, &o.lesson),
        "times": o.times.iter().map(|p| place_json(tr, p)).collect::<Vec<_>>(),
        "swaps": o.swaps.iter().map(|p| place_json(tr, p)).collect::<Vec<_>>(),
        "blocks": o.blocks.iter().map(|b| block_json(tr, b)).collect::<Vec<_>>(),
        "teachers": o.teachers.iter().map(|c| choice_json(c)).collect::<Vec<_>>(),
        "rooms": o.rooms.iter().map(|c| choice_json(c)).collect::<Vec<_>>(),
    })
}

/// When a side of a change is: its date for one lesson, its weekday for every week.
fn when(tr: Translator, fmt: &SchoolFormat, s: &Side) -> String {
    let day = s.date.map(|d| fmt.session_day(d)).or_else(|| s.weekday.map(|d| tr.t(&format!("weekday-{d}")))).unwrap_or_default();
    match s.start.zip(s.end) {
        Some((start, end)) => format!("{day} {}", fmt.time_range(start, end)),
        None => day,
    }
}

/// «الأولى أ: نُقلت من … إلى …» (FR-034).
pub fn sentence(tr: Translator, fmt: &SchoolFormat, c: &Change) -> String {
    let or = |v: &Option<String>, none: &str| v.clone().unwrap_or_else(|| tr.t(none));
    let one = |i: &Item| {
        let key = match c.action {
            Action::Teacher => "change-sentence-teacher",
            Action::Room => "change-sentence-room",
            Action::Cancel => "change-sentence-cancel",
            Action::Add => "change-sentence-add",
            _ => "change-sentence-move",
        };
        let (before, after) = match c.action {
            Action::Teacher => (or(&i.before.teacher, "change-nobody"), or(&i.after.teacher, "change-nobody")),
            Action::Room => (or(&i.before.room, "change-no-room"), or(&i.after.room, "change-no-room")),
            _ => (when(tr, fmt, &i.before), when(tr, fmt, &i.after)),
        };
        tr.t_args(key, &Args::new().str("group", i.group.clone()).str("when", when(tr, fmt, &i.before)).str("before", before).str("after", after))
    };
    let text = match (c.action, c.items.as_slice()) {
        (Action::Swap, [a, b, ..]) => tr.t_args("change-sentence-swap", &Args::new().str("group", a.group.clone()).str("other", b.group.clone())),
        (_, [first, ..]) => one(first),
        (_, []) => tr.t("change-undone"),
    };
    if c.scope == Scope::Weekly {
        tr.t_args("change-sentence-weekly", &Args::new().str("date", fmt.session_day(c.effective_from)).str("text", text))
    } else {
        text
    }
}

fn stamp(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// openapi `Change`.
pub fn change_json(tr: Translator, fmt: &SchoolFormat, c: &Change) -> Value {
    json!({
        "id": c.id, "action": c.action.as_str(), "scope": c.scope.as_str(), "sentence": sentence(tr, fmt, c), "byName": c.by_name,
        "at": stamp(c.at), "noticesAt": stamp(c.notices_at), "undone": c.undone, "canUndo": c.can_undo,
        "sessionIds": c.items.iter().filter_map(|i| i.session_id).collect::<Vec<_>>(),
    })
}

/// Whose week is shown.
#[derive(Clone, Copy, Debug)]
pub enum Subject {
    School,
    Group(Uuid),
    Teacher(Uuid),
    Room(Uuid),
}

impl Subject {
    /// Whether the lesson is in this week.
    pub fn shows(self, l: &Lesson) -> bool {
        match self {
            Subject::School => true,
            Subject::Group(id) => l.group.id == id,
            Subject::Teacher(id) => l.cover.or(l.teacher_id()) == Some(id),
            Subject::Room(id) => l.room_id() == Some(id),
        }
    }
}

/// The governing published or superseded regular timetable, ignoring special timetables and drafts.
/// Prefers the version covering `on`; when none covers `on` yet, falls back to the earliest upcoming one.
pub fn governing_regular<'a>(ctx: &'a facts::Context, on: NaiveDate) -> Option<&'a facts::Timetable> {
    let regular = |t: &&facts::Timetable| t.kind == "regular" && ctx.draft.as_ref().is_none_or(|(d, _)| *d != t.id);
    ctx.timetables
        .iter()
        .filter(regular)
        .filter(|t| t.from <= on && t.until.is_none_or(|u| on < u))
        .max_by_key(|t| (t.from, t.id))
        .or_else(|| {
            ctx.timetables
                .iter()
                .filter(regular)
                .filter(|t| t.from > on && t.until.is_none_or(|u| on < u))
                .min_by_key(|t| (t.from, t.id))
        })
}

/// openapi `Week`; `None` when the school has no such group, teacher or room.
pub async fn week(req: &Request<'_>, tr: Translator, week: Option<NaiveDate>, subject: Subject) -> db::Result<Option<Value>> {
    week_with_mode(req, tr, week, subject, false).await
}

/// openapi `Week` with optional recurring regular mode (067 FR-019, FR-025).
pub async fn week_with_mode(
    req: &Request<'_>,
    tr: Translator,
    week: Option<NaiveDate>,
    subject: Subject,
    regular: bool,
) -> db::Result<Option<Value>> {
    let today = req.actor.school.today;
    let near = if regular { today } else { week.unwrap_or(today) };
    let ctx = facts::context(req, facts::week_of(near, domain::calendar::week_start(&req.actor.school.weekend_days)), &[]).await?;
    let from = ctx.week_of(near);
    let to = from + Days::new(7);
    let known = match subject {
        Subject::School => true,
        Subject::Group(id) => ctx.groups.contains_key(&id),
        Subject::Teacher(id) => ctx.member(id).is_some(),
        Subject::Room(id) => ctx.rooms.iter().any(|r| r.id == id),
    };
    if !known {
        return Ok(None);
    }
    let mine = |l: &Lesson| subject.shows(l);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let programme = match subject {
        Subject::Group(id) => ctx.groups.get(&id).map(|g| g.programme_id),
        _ => None,
    };
    let is_holiday = |d: NaiveDate| {
        !regular && ctx.days_off.iter().any(|o| o.from <= d && d < o.to && (o.programme_id.is_none() || o.programme_id == programme))
    };
    let off = |d: NaiveDate| {
        let holiday = (!regular)
            .then(|| ctx.days_off.iter().find(|o| o.from <= d && d < o.to && (o.programme_id.is_none() || o.programme_id == programme)))
            .flatten();
        holiday.map(|o| o.label.clone()).or_else(|| ctx.rest_days.contains(&facts::weekday(d)).then(|| tr.t("change-rest-day")))
    };
    let days: Vec<(NaiveDate, Option<String>)> = (0..7).map(|i| from + Days::new(i)).map(|d| (d, off(d))).collect();
    let teaching = |d: &&(NaiveDate, Option<String>)| d.1.is_none();
    let open = days.iter().filter(teaching).find(|d| d.0 == today).or_else(|| days.iter().find(teaching)).map(|d| d.0);

    let (lessons_data, lessons, moved, hours, timetable) = if regular {
        let tt = governing_regular(&ctx, today);
        let mut built: Vec<(Lesson, Value)> = Vec::new();
        let mut hours: Vec<(NaiveTime, NaiveTime)> = Vec::new();
        if let Some(tt) = tt {
            let slot_on = today.max(tt.from);
            let slots = db::timetable::slots::list(&req.tx, tt.id, slot_on).await?;
            let keys: Vec<Uuid> = slots.iter().map(|s| s.slot_key).collect();
            let mut matched: std::collections::HashMap<Uuid, (Uuid, String)> = std::collections::HashMap::new();
            if !keys.is_empty() {
                let rows = req
                    .tx
                    .query_typed(
                        "SELECT DISTINCT ON (s.slot_key) s.slot_key, s.id, s.session_date, s.start_time, s.end_time, \
                                s.teacher_id, s.room_id, s.status::text, coalesce(sl.revision, 0) \
                           FROM sessions s \
                           JOIN timetable_slots sl ON sl.school_id = s.school_id AND sl.id = s.timetable_slot_id \
                          WHERE s.school_id = (SELECT app.current_school_id()) \
                            AND sl.timetable_id = $1 \
                            AND s.slot_key = ANY ($2) \
                            AND s.session_date >= $3 \
                            AND s.status IN ('scheduled', 'changed') \
                          ORDER BY s.slot_key, (cardinality(s.overridden) > 0), s.session_date, s.id",
                        &[(&tt.id, Type::UUID), (&keys, Type::UUID_ARRAY), (&today, Type::DATE)],
                    )
                    .await?;
                for r in rows {
                    let key: Uuid = r.try_get(0)?;
                    let id: Uuid = r.try_get(1)?;
                    let date: NaiveDate = r.try_get(2)?;
                    let start: NaiveTime = r.try_get(3)?;
                    let end: NaiveTime = r.try_get(4)?;
                    let teacher_id: Option<Uuid> = r.try_get(5)?;
                    let room_id: Option<Uuid> = r.try_get(6)?;
                    let status: String = r.try_get(7)?;
                    let revision: i32 = r.try_get(8)?;
                    let fid = |v: Option<Uuid>| v.map_or(String::new(), |u| u.simple().to_string());
                    let fp = format!(
                        "{}.{}.{}.{}.{}.{}.{}",
                        date.format("%Y%m%d"),
                        start.format("%H%M"),
                        end.format("%H%M"),
                        fid(teacher_id),
                        fid(room_id),
                        status,
                        revision
                    );
                    matched.insert(key, (id, fp));
                }
            }
            for s in slots {
                hours.push((s.start_time, s.end_time));
                let (session_id, fp) = matched.get(&s.slot_key).cloned().unzip();
                let lesson = Lesson {
                    id: session_id.unwrap_or(s.id),
                    group: Named { id: s.group_id, name: s.group_label },
                    date: ctx.day_in(from, s.weekday),
                    start: s.start_time,
                    end: s.end_time,
                    teacher: s.teacher_id.map(|id| Named { id, name: s.teacher_name.unwrap_or_default() }),
                    cover: None,
                    room: s.room_id.map(|id| Named { id, name: s.room_name.unwrap_or_default() }),
                    status: "scheduled".into(),
                    slot_key: Some(s.slot_key),
                    slot_date: None,
                    timetable_id: Some(s.timetable_id),
                    revision: s.revision,
                    overridden: Vec::new(),
                    locked: false,
                    marked: false,
                    started: false,
                };
                if mine(&lesson) {
                    let mut val = lesson_json(tr, &lesson);
                    if let Some(fp) = fp {
                        val["fingerprint"] = json!(fp);
                    }
                    built.push((lesson, val));
                }
            }
            hours.sort();
            hours.dedup();
        }
        let (lessons_data, lessons): (Vec<Lesson>, Vec<Value>) = built.into_iter().unzip();
        (lessons_data, lessons, Vec::new(), hours, tt)
    } else {
        let loaded = facts::lessons(&req.tx, from, to, &[]).await?;
        let here = |d: NaiveDate| d >= from && d < to;
        let lessons_data: Vec<Lesson> = loaded.iter().filter(|l| here(l.date) && mine(l)).cloned().collect();
        let lessons: Vec<Value> = lessons_data.iter().map(|l| lesson_json(tr, l)).collect();
        let moved: Vec<Value> =
            loaded.iter().filter(|l| l.moved_from().is_some_and(here) && mine(l)).map(|l| lesson_json(tr, l)).collect();
        let timetable = ctx.governing(open.unwrap_or(from));
        (lessons_data, lessons, moved, ctx.hours.clone(), timetable)
    };

    let mut body = json!({
        "from": from.to_string(),
        "days": days.iter().map(|(d, off)| {
            let count = if is_holiday(*d) {
                0
            } else {
                lessons_data.iter().filter(|l| l.date == *d && (regular || l.takes_place())).count()
            };
            let mut day = json!({ "date": d.to_string(), "name": fmt.session_day(*d), "lessonCount": count });
            put(&mut day, "off", off.as_ref().map(|o| json!(o)));
            day
        }).collect::<Vec<_>>(),
        "hours": hours.iter().map(|(s, e)| json!({ "start": hm(*s), "end": hm(*e) })).collect::<Vec<_>>(),
        "lessons": lessons,
        "movedAway": moved,
        "preparing": ctx.draft.is_some(),
    });
    if regular {
        body["scopeLocked"] = json!("weekly");
    }
    put(&mut body, "openDay", open.map(|d| json!(d.to_string())));
    // The version of the first teaching day: a temporary one that starts in the week says so from its days.
    put(
        &mut body,
        "timetable",
        timetable.map(|t| {
            let mut v = json!({ "label": t.label });
            put(&mut v, "endsOn", t.until.and_then(|u| u.pred_opt()).map(|d| json!(d.to_string())));
            v
        }),
    );
    Ok(Some(body))
}

/// After the commit: the alerts of a change, `delay` seconds from now (066 FR-030). What is lost here, or sent
/// before its time, is picked up by the inbox sweep.
pub async fn announce(queue: Option<&crate::jobs::EventsQueue>, school: uuid::Uuid, intents: impl IntoIterator<Item = uuid::Uuid>, delay: u32) {
    let intents: Vec<uuid::Uuid> = intents.into_iter().collect();
    if delay == 0 {
        crate::inbox::delivery::announce_all(queue, school, intents).await;
    } else if let Some(queue) = queue.filter(|_| !intents.is_empty()) {
        let work: Vec<_> = intents.into_iter().map(|intent_id| crate::inbox::delivery::Work::InboxFanout { school_id: school, intent_id }).collect();
        let _ = queue.send_inbox_delayed(&work, delay).await;
    }
}
