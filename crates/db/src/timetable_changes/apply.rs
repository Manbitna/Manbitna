//! Confirming a change (066 FR-012, FR-016, FR-025): one at a time in the school, checked again against the
//! timetable as it is, and applied completely or not at all (the caller drops the request on a refusal).

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate, NaiveTime};
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::facts::{Later, Slot};
use super::preview::{ChangeRequest, Evaluation, Weekly, evaluate};
use super::tell::{family_event, tell};
use super::{Action, Outcome, Record, Refusal, Scope, lock, replayed};
use crate::changes::publish::{settle, write_publication};
use crate::context::Request;
use crate::timetable::preview::{Named, audience_counts};
use crate::timetable::reconcile::{self, Counts};

/// One confirmation (openapi `ConfirmRequest`).
#[derive(Clone, Debug)]
pub struct Confirm {
    pub client_id: Uuid,
    pub scope: Scope,
    pub notify_families: bool,
    /// Replace the single changes of later lessons instead of keeping them.
    pub replace: bool,
    pub fingerprints: BTreeMap<String, String>,
    pub channel: &'static str,
    /// New ids, chosen by the caller.
    pub change_id: Uuid,
    pub publication_id: Uuid,
    pub assignment_id: Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Applied {
    pub id: Uuid,
    /// This `client_id` was applied before: nothing was written.
    pub replayed: bool,
    /// The alerts to announce to the queue after the commit, `delay` seconds from now.
    pub intents: [Option<Uuid>; 2],
    pub delay: u32,
}

pub async fn apply(req: &Request<'_>, change: &ChangeRequest, confirm: &Confirm) -> Outcome<Applied> {
    lock(req).await?;
    if let Some(id) = replayed(req, confirm.client_id).await? {
        return Ok(Applied { id, replayed: true, intents: [None; 2], delay: 0 });
    }
    if confirm.scope == Scope::Once && change.action == Action::Cancel {
        // Cancelling one lesson is 038's.
        return Err(Refusal::Invalid("scope", "validation-choice-invalid"));
    }
    let ev = evaluate(req, change, Some(&confirm.fingerprints)).await?;
    if confirm.fingerprints.get("room") != ev.preview.fingerprints.get("room") {
        return Err(Refusal::PlaceTaken(None));
    }
    match confirm.scope {
        Scope::Once => once(req, change, confirm, &ev).await?,
        Scope::Weekly => weekly(req, change, confirm, &ev).await?,
    }
    let soon = ev.preview.leaves_at_once;
    let family = family_event(false, soon, confirm.scope == Scope::Weekly);
    let mut told = tell(req, &[confirm.change_id], true, Some(family)).await?.into_iter();
    Ok(Applied { id: confirm.change_id, replayed: false, intents: [told.next(), told.next()], delay: if soon { 0 } else { NOTICE_DELAY } })
}

/// FR-030: how long the notices wait, so that an undo stays silent.
pub const NOTICE_DELAY: u32 = 300;

/// The values one dated lesson takes, and the rows of `session_changes` that say so.
pub(crate) struct SessionWrite {
    pub id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub overridden: Vec<String>,
    pub status: String,
    /// `time`, `teacher` or `room`.
    pub kinds: Vec<&'static str>,
}

/// Writes dated lessons and their published changes of one publication, in one statement.
pub(crate) async fn write_sessions(req: &Request<'_>, change_id: Uuid, publication_id: Uuid, writes: &[SessionWrite]) -> Outcome<()> {
    let hm = |t: NaiveTime| t.format("%H:%M").to_string();
    let rows: Value = writes
        .iter()
        .map(|w| {
            json!({ "id": w.id, "d": w.date.to_string(), "f": hm(w.start), "t": hm(w.end), "teacher": w.teacher_id, "room": w.room_id,
                    "overridden": w.overridden, "status": w.status, "kinds": w.kinds })
        })
        .collect();
    let done = req
        .tx
        .query_typed(
            "WITH x AS (SELECT * FROM jsonb_to_recordset($1) AS x(id uuid, d date, f time, t time, teacher uuid, room uuid, overridden text[], status text, kinds text[])), \
             old AS (SELECT s.* FROM sessions s JOIN x ON x.id = s.id), \
             upd AS (UPDATE sessions s SET session_date = x.d, start_time = x.f, end_time = x.t, teacher_id = x.teacher, room_id = x.room, \
                            overridden = x.overridden::override_field[], status = x.status::session_status, updated_at = now() \
                       FROM x WHERE s.id = x.id AND s.locked_at IS NULL AND s.taught_at IS NULL RETURNING s.id), \
             ins AS (INSERT INTO session_changes (id, school_id, kind, session_id, after, reason, status, created_by, publication_id, applied_before, change_id) \
                     SELECT app.uuid_v7(), old.school_id, k::change_kind, x.id, \
                            jsonb_build_object('session_date', x.d, 'start_time', to_char(x.f, 'HH24:MI'), 'end_time', to_char(x.t, 'HH24:MI'), 'teacher_id', x.teacher, 'room_id', x.room), \
                            '', 'published', $2, $3, \
                            jsonb_build_object('session_date', old.session_date, 'start_time', to_char(old.start_time, 'HH24:MI'), 'end_time', to_char(old.end_time, 'HH24:MI'), \
                                               'teacher_id', old.teacher_id, 'room_id', old.room_id, 'overridden', to_jsonb(old.overridden), 'status', old.status), $4 \
                       FROM x JOIN old ON old.id = x.id CROSS JOIN LATERAL unnest(x.kinds) k RETURNING 1) \
             SELECT (SELECT count(*) FROM upd), (SELECT count(*) FROM ins)",
            &[(&rows, Type::JSONB), (&req.actor.membership_id, Type::UUID), (&publication_id, Type::UUID), (&change_id, Type::UUID)],
        )
        .await?;
    if done[0].try_get::<_, i64>(0)? != writes.len() as i64 {
        return Err(Refusal::RegisterMarked);
    }
    Ok(())
}

/// Writes the publication of dated changes and counts who is concerned.
pub(crate) async fn publication(req: &Request<'_>, id: Uuid, dates: &[NaiveDate], groups: &[Named], teachers: &[Named], updated: i64) -> Outcome<()> {
    let from = dates.iter().copied().min().unwrap_or(req.actor.school.today);
    let to = dates.iter().copied().max().unwrap_or(from) + Days::new(1);
    let group_ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
    let (students, guardians) = audience_counts(&req.tx, &group_ids, from, to).await?;
    write_publication(req, id, from, to, groups, teachers, students, guardians, Counts { updated, ..Counts::default() }, to).await?;
    Ok(())
}

async fn once(req: &Request<'_>, change: &ChangeRequest, confirm: &Confirm, ev: &Evaluation) -> Outcome<()> {
    for l in &ev.preview.before {
        super::preview::editable(l)?;
    }
    if ev.place_passed {
        return Err(Refusal::LessonStarted);
    }
    if !ev.preview.once.allowed {
        return Err(Refusal::PlaceTaken(None));
    }
    let writes: Vec<SessionWrite> = ev
        .preview
        .before
        .iter()
        .zip(&ev.targets)
        .map(|(l, t)| {
            let changed = [
                ("date", t.date != l.date),
                ("time", (t.start, t.end) != (l.start, l.end)),
                ("teacher", t.teacher_id != l.teacher_id()),
                ("room", t.room_id != l.room_id()),
            ];
            let mut overridden = l.overridden.clone();
            overridden.extend(changed.iter().filter(|(f, c)| *c && !l.overridden.iter().any(|o| o == f)).map(|(f, _)| f.to_string()));
            let kinds = [("time", changed[0].1 || changed[1].1), ("teacher", changed[2].1), ("room", changed[3].1)];
            SessionWrite {
                id: l.id,
                date: t.date,
                start: t.start,
                end: t.end,
                teacher_id: t.teacher_id,
                room_id: t.room_id,
                overridden,
                status: "changed".into(),
                kinds: kinds.into_iter().filter(|(_, c)| *c).map(|(k, _)| k).collect(),
            }
        })
        .collect();
    let dates: Vec<NaiveDate> = ev.preview.before.iter().map(|l| l.date).chain(ev.targets.iter().map(|t| t.date)).collect();
    publication(req, confirm.publication_id, &dates, &ev.preview.groups, &ev.preview.teachers, writes.len() as i64).await?;
    let from = dates.iter().copied().min().unwrap_or(req.actor.school.today);
    let mut record = Record::new(confirm.change_id, confirm.client_id, change.action, Scope::Once, from, confirm.channel);
    record.publication_id = Some(confirm.publication_id);
    record.notify_families = confirm.notify_families;
    record.at_once = ev.preview.leaves_at_once;
    record.write(req).await?;
    write_sessions(req, confirm.change_id, confirm.publication_id, &writes).await?;
    settle(req).await?;
    Ok(())
}

/// One slot row that ends on `at`, and the row that follows it, if any.
pub(crate) struct Split {
    pub id: Uuid,
    pub at: NaiveDate,
    /// The row ends; false when it is only the source of the row that follows (an undo).
    pub end: bool,
    pub next: Option<Next>,
}

pub(crate) struct Next {
    pub values: Slot,
    pub to: Option<NaiveDate>,
    pub closed_by: Option<Uuid>,
}

/// Ends slot rows and adds the rows that follow them, in one statement: the constraints are checked when both
/// are written.
pub(crate) async fn split_slots(req: &Request<'_>, change_id: Uuid, splits: &[Split]) -> Outcome<()> {
    let hm = |t: NaiveTime| t.format("%H:%M").to_string();
    let rows: Value = splits
        .iter()
        .map(|s| {
            let mut row = json!({ "id": s.id, "at": s.at.to_string(), "add": s.next.is_some(), "stop": s.end });
            if let Some(n) = &s.next {
                row["weekday"] = json!(n.values.weekday);
                row["f"] = json!(hm(n.values.start));
                row["t"] = json!(hm(n.values.end));
                row["teacher"] = json!(n.values.teacher_id);
                row["room"] = json!(n.values.room_id);
                row["until"] = json!(n.to.map(|d| d.to_string()));
                row["closed_by"] = json!(n.closed_by);
            }
            row
        })
        .collect();
    req.tx
        .execute_typed(
            "WITH x AS (SELECT * FROM jsonb_to_recordset($1) AS x(id uuid, at date, add boolean, stop boolean, weekday int2, f time, t time, teacher uuid, room uuid, until date, closed_by uuid)), \
             ended AS (UPDATE timetable_slots s SET valid_to = x.at, closed_by_change_id = $2, updated_by = $3 FROM x \
                        WHERE s.id = x.id AND x.stop AND s.valid_to IS DISTINCT FROM x.at RETURNING s.id) \
             INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, \
                                          valid_from, valid_to, change_id, closed_by_change_id, created_by, updated_by) \
             SELECT app.uuid_v7(), s.school_id, s.timetable_id, s.slot_key, s.group_id, x.weekday, x.f, x.t, x.teacher, x.room, x.at, x.until, $2, x.closed_by, $3, $3 \
               FROM x JOIN timetable_slots s ON s.id = x.id WHERE x.add",
            &[(&rows, Type::JSONB), (&change_id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// What a weekly change did to one dated lesson before the slots are reconciled, and what it was.
pub(crate) struct Touch {
    pub id: Uuid,
    pub slot_date: NaiveDate,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub overridden: Vec<String>,
    pub status: String,
}

/// Moves lessons to their planned day and sets their single changes, in one statement.
/// shortcut: a lesson whose new planned day already holds a withdrawn row of its slot stays where it is, and
/// reconcile brings that row back instead; swap the two planned days when a school meets it.
pub(crate) async fn touch_sessions(req: &Request<'_>, touches: &[Touch]) -> Outcome<()> {
    if touches.is_empty() {
        return Ok(());
    }
    let hm = |t: NaiveTime| t.format("%H:%M").to_string();
    let rows: Value = touches
        .iter()
        .map(|w| {
            json!({ "id": w.id, "slot_date": w.slot_date.to_string(), "d": w.date.to_string(), "f": hm(w.start), "t": hm(w.end),
                    "teacher": w.teacher_id, "room": w.room_id, "overridden": w.overridden, "status": w.status })
        })
        .collect();
    req.tx
        .execute_typed(
            "WITH x AS (SELECT * FROM jsonb_to_recordset($1) AS x(id uuid, slot_date date, d date, f time, t time, teacher uuid, room uuid, overridden text[], status text)) \
             UPDATE sessions s SET slot_date = x.slot_date, session_date = x.d, start_time = x.f, end_time = x.t, teacher_id = x.teacher, room_id = x.room, \
                    overridden = x.overridden::override_field[], status = x.status::session_status, updated_at = now() \
               FROM x WHERE s.id = x.id AND s.locked_at IS NULL AND s.taught_at IS NULL \
                AND (s.slot_date = x.slot_date OR NOT EXISTS (SELECT 1 FROM sessions o WHERE o.school_id = s.school_id AND o.slot_key = s.slot_key AND o.slot_date = x.slot_date))",
            &[(&rows, Type::JSONB)],
        )
        .await?;
    Ok(())
}

fn before_of(l: &Later) -> Value {
    json!({ "session": l.lesson.id, "slotDate": l.slot_date.map(|d| d.to_string()), "date": l.lesson.date.to_string(), "start": l.lesson.start.format("%H:%M").to_string(),
            "end": l.lesson.end.format("%H:%M").to_string(), "teacher": l.lesson.teacher_id, "room": l.lesson.room_id,
            "overridden": l.overridden, "status": l.status })
}

/// What happens to each later lesson of the slots before reconcile (FR-017, research R4).
fn touches(ev: &Evaluation, w: &Weekly, replace: bool) -> (Vec<Touch>, Vec<Value>) {
    let mut out = Vec::new();
    let mut before = Vec::new();
    for l in &w.lessons {
        let (Some(key), Some(slot_date)) = (l.slot_key, l.slot_date) else { continue };
        if !w.keys.contains(&key) || slot_date < w.from || l.locked {
            continue;
        }
        let day = w
            .rows
            .iter()
            .find(|(r, _)| r.key == key && r.from.is_none_or(|f| f <= slot_date) && r.to.is_none_or(|t| slot_date < t))
            .and_then(|(r, n)| n.as_ref().map(|n| (r.weekday, n.weekday)));
        let planned = match day {
            Some((old, new)) if old != new => ev.ctx.day_in(ev.ctx.week_of(slot_date), new),
            _ => slot_date,
        };
        let target = ev.preview.before.iter().any(|b| b.id == l.lesson.id);
        let single = !l.overridden.is_empty() && matches!(l.status.as_str(), "scheduled" | "changed");
        let cleared = target || (single && replace);
        let (date, overridden, status) = if cleared {
            (planned, Vec::new(), "scheduled".to_string())
        } else if planned != slot_date && (single || l.status == "cancelled") {
            (if l.overridden.iter().any(|o| o == "date") { l.lesson.date } else { planned }, l.overridden.clone(), l.status.clone())
        } else {
            continue;
        };
        before.push(before_of(l));
        out.push(Touch {
            id: l.lesson.id,
            slot_date: planned,
            date,
            start: l.lesson.start,
            end: l.lesson.end,
            teacher_id: l.lesson.teacher_id,
            room_id: l.lesson.room_id,
            overridden,
            status,
        });
    }
    (out, before)
}

/// The rows of a draft as they become (`None`: removed), in one statement.
pub(crate) async fn write_draft(req: &Request<'_>, rows: &[(Uuid, Option<&Slot>)]) -> Outcome<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let hm = |t: NaiveTime| t.format("%H:%M").to_string();
    let rows: Value = rows
        .iter()
        .map(|(id, s)| match s {
            Some(s) => json!({ "id": id, "gone": false, "weekday": s.weekday, "f": hm(s.start), "t": hm(s.end), "teacher": s.teacher_id, "room": s.room_id }),
            None => json!({ "id": id, "gone": true }),
        })
        .collect();
    req.tx
        .execute_typed(
            "WITH x AS (SELECT * FROM jsonb_to_recordset($1) AS x(id uuid, gone boolean, weekday int2, f time, t time, teacher uuid, room uuid)) \
             UPDATE timetable_slots s SET weekday = coalesce(x.weekday, s.weekday), start_time = coalesce(x.f, s.start_time), end_time = coalesce(x.t, s.end_time), \
                    teacher_id = CASE WHEN x.gone THEN s.teacher_id ELSE x.teacher END, room_id = CASE WHEN x.gone THEN s.room_id ELSE x.room END, \
                    removed_at = CASE WHEN x.gone THEN now() END, updated_by = $2 \
               FROM x, timetables t WHERE s.id = x.id AND t.school_id = s.school_id AND t.id = s.timetable_id AND t.status = 'draft'",
            &[(&rows, Type::JSONB), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    Ok(())
}

async fn weekly(req: &Request<'_>, change: &ChangeRequest, confirm: &Confirm, ev: &Evaluation) -> Outcome<()> {
    let every = &ev.preview.weekly;
    let Some(w) = &ev.weekly else {
        return Err(Refusal::Invalid("scope", "validation-choice-invalid"));
    };
    if !every.allowed {
        return Err(Refusal::PlaceTaken(every.clash_week));
    }
    let mut assignment = None;
    if every.teacher_joins_group
        && let (Some(staff_id), Some(lesson)) = (ev.targets[0].teacher_id, ev.preview.before.first())
    {
        // FR-019: the new teacher joins the group from that date; the other teacher's assignment stays.
        let new = crate::groups::NewAssignment { id: confirm.assignment_id, group_id: lesson.group.id, staff_id, starts_on: w.from };
        crate::groups::assign(req, ev.ctx.today, &new).await?;
        assignment = Some(confirm.assignment_id);
    }
    let (touched, sessions_before) = touches(ev, w, confirm.replace);
    let mut splits = Vec::new();
    let mut replaced = sessions_before;
    for (row, new) in &w.rows {
        let at = row.from.map_or(w.from, |f| f.max(w.from));
        replaced.push(json!({ "slot": row.id, "key": row.key, "from": row.from.map(|d| d.to_string()), "to": row.to.map(|d| d.to_string()), "closedBy": row.closed_by }));
        splits.push(Split {
            id: row.id,
            at,
            end: true,
            next: new.as_ref().filter(|_| row.to.is_none_or(|t| at < t)).map(|n| Next { values: n.clone(), to: row.to, closed_by: row.closed_by }),
        });
    }
    for (row, _) in &w.draft {
        replaced.push(json!({ "draft": row.id, "revision": row.revision, "weekday": row.weekday, "start": row.start.format("%H:%M").to_string(),
                              "end": row.end.format("%H:%M").to_string(), "teacher": row.teacher_id, "room": row.room_id }));
    }
    let mut record = Record::new(confirm.change_id, confirm.client_id, change.action, Scope::Weekly, w.from, confirm.channel);
    record.timetable_id = Some(w.timetable_id);
    record.replaced = Value::Array(replaced);
    record.assignment_id = assignment;
    record.notify_families = confirm.notify_families;
    record.at_once = ev.preview.leaves_at_once;
    record.write(req).await?;
    split_slots(req, confirm.change_id, &splits).await?;
    touch_sessions(req, &touched).await?;
    reconcile::reconcile_slots(&req.tx, w.from, w.until, &w.keys).await?;
    write_draft(req, &w.draft.iter().map(|(r, n)| (r.id, n.as_ref())).collect::<Vec<_>>()).await?;
    settle(req).await?;
    Ok(())
}

