//! Taking a change back, as a new record (064 FR-035; data-model.md "Undoing a weekly change"). A closed slot
//! row is never reopened: a copy of it takes its place from the same date.

use chrono::{Days, NaiveDate};
use domain::extra_sessions::Channel;
use domain::timetable_change::{UndoState, UndoRefusal, undo_refusal};
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::apply::{Next, SessionWrite, Split, Touch, publication, split_slots, touch_sessions, write_draft, write_sessions};
use super::facts::{self, Lesson, Slot, time};
use super::tell::{family_event, tell};
use super::{Action, Outcome, Record, Refusal, Scope, lock, replayed};
use crate::changes::publish::settle;
use crate::context::Request;
use crate::session_cancel;
use crate::sessions::{self, CancelReason};
use crate::timetable::preview::Named;
use crate::timetable::reconcile;

#[derive(Clone, Debug)]
pub struct Undo<'a> {
    pub client_id: Uuid,
    pub change_id: Uuid,
    pub publication_id: Uuid,
    pub channel: Channel,
    /// Why the assignment the change made ends, in the person's language.
    pub reason: &'a str,
}

/// What was written, and what is left to announce after the commit (038).
#[derive(Default)]
pub struct Done {
    pub id: Uuid,
    pub replayed: bool,
    /// What 038 has to announce, when the change was a cancellation.
    pub restored: Option<session_cancel::Done>,
    /// The alerts to announce after the commit: who was told of the change is told of the undo (FR-030).
    pub intents: Vec<Uuid>,
}

/// The change to take back, with what was done since.
struct Original {
    id: Uuid,
    action: Action,
    scope: Scope,
    from: NaiveDate,
    timetable_id: Option<Uuid>,
    replaced: Vec<Value>,
    assignment_id: Option<Uuid>,
    cancelled_session: Option<Uuid>,
    notify_families: bool,
    undone: bool,
    /// A later change, not undone, touched the same lessons.
    later: bool,
    marked: bool,
    /// `(session, kind, applied_before)`.
    dated: Vec<(Uuid, String, Value)>,
}

async fn original(req: &Request<'_>, id: Uuid) -> Outcome<Original> {
    let rows = req
        .tx
        .query_typed(
            "WITH c AS (SELECT * FROM timetable_changes WHERE school_id = (SELECT app.current_school_id()) AND id = $1), \
             mine AS (SELECT x.session_id AS id FROM session_changes x, c WHERE x.school_id = c.school_id AND x.change_id = c.id), \
             keys AS (SELECT (e->>'key')::uuid AS key FROM c, jsonb_array_elements(c.replaced) e WHERE e ? 'key' \
                      UNION SELECT s.slot_key FROM sessions s, mine WHERE s.id = mine.id AND s.slot_key IS NOT NULL), \
             after AS (SELECT y.id, y.scope FROM timetable_changes y, c WHERE y.school_id = c.school_id AND y.id <> c.id AND y.action <> 'undo' \
                        AND y.created_at > c.created_at \
                        AND NOT EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = y.school_id AND u.undoes_id = y.id)) \
             SELECT c.action::text, c.scope::text, c.effective_from, c.timetable_id, c.replaced, c.assignment_id, \
                    (SELECT session_id FROM session_cancellations k WHERE k.school_id = c.school_id AND k.id = c.cancellation_id), \
                    c.notify_families, \
                    EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = c.school_id AND u.undoes_id = c.id), \
                    EXISTS (SELECT 1 FROM after y WHERE \
                        (c.scope = 'once' AND EXISTS (SELECT 1 FROM session_changes x WHERE x.change_id = y.id AND x.session_id IN (SELECT id FROM mine))) \
                        OR (y.scope = 'weekly' AND EXISTS (SELECT 1 FROM timetable_slots sl WHERE sl.school_id = c.school_id \
                              AND (sl.change_id = y.id OR sl.closed_by_change_id = y.id) AND sl.slot_key IN (SELECT key FROM keys)))), \
                    c.scope = 'weekly' AND EXISTS (SELECT 1 FROM sessions s WHERE s.school_id = c.school_id AND s.slot_key IN (SELECT key FROM keys) \
                        AND s.slot_date >= c.effective_from AND (s.locked_at IS NOT NULL OR s.taught_at IS NOT NULL \
                          OR EXISTS (SELECT 1 FROM registers r WHERE r.school_id = s.school_id AND r.session_id = s.id AND (r.status = 'submitted' OR r.scope = 'day' \
                                OR EXISTS (SELECT 1 FROM attendance_marks m WHERE m.school_id = r.school_id AND m.register_id = r.id AND m.mark IS NOT NULL))))), \
                    (SELECT coalesce(jsonb_agg(jsonb_build_array(x.session_id, x.kind, x.applied_before) ORDER BY x.session_id, x.kind), '[]') \
                       FROM session_changes x WHERE x.school_id = c.school_id AND x.change_id = c.id) \
               FROM c",
            &[(&id, Type::UUID)],
        )
        .await?;
    let r = rows.first().ok_or(Refusal::NotFound)?;
    let array = |v: Value| v.as_array().cloned().unwrap_or_default();
    Ok(Original {
        id,
        action: Action::parse(r.try_get(0)?).ok_or(Refusal::NotFound)?,
        scope: Scope::parse(r.try_get(1)?).ok_or(Refusal::NotFound)?,
        from: r.try_get(2)?,
        timetable_id: r.try_get(3)?,
        replaced: array(r.try_get(4)?),
        assignment_id: r.try_get(5)?,
        cancelled_session: r.try_get(6)?,
        notify_families: r.try_get(7)?,
        undone: r.try_get(8)?,
        later: r.try_get(9)?,
        marked: r.try_get(10)?,
        dated: array(r.try_get(11)?)
            .into_iter()
            .filter_map(|e| Some((Uuid::parse_str(e[0].as_str()?).ok()?, e[1].as_str()?.to_string(), e[2].clone())))
            .collect(),
    })
}

fn refuse(state: UndoState) -> Outcome<()> {
    match undo_refusal(state) {
        None => Ok(()),
        Some(UndoRefusal::AlreadyUndone) => Err(Refusal::AlreadyUndone),
        Some(UndoRefusal::RegisterMarked) => Err(Refusal::RegisterMarked),
        Some(UndoRefusal::LessonStarted) => Err(Refusal::LessonStarted),
        Some(UndoRefusal::PlaceTaken) => Err(Refusal::PlaceTaken(None)),
    }
}

fn record(o: &Original, undo: &Undo<'_>) -> Record {
    let mut record = Record::new(undo.change_id, undo.client_id, Action::Undo, o.scope, o.from, undo.channel.as_str());
    record.undoes_id = Some(o.id);
    record.timetable_id = o.timetable_id;
    record.notify_families = o.notify_families;
    record
}

pub async fn undo(req: &Request<'_>, change_id: Uuid, undo: &Undo<'_>) -> Outcome<Done> {
    lock(req).await?;
    if let Some(id) = replayed(req, undo.client_id).await? {
        return Ok(Done { id, replayed: true, ..Done::default() });
    }
    let o = original(req, change_id).await?;
    if o.action == Action::Undo {
        return Err(Refusal::AlreadyUndone);
    }
    refuse(UndoState { undone: o.undone, ..UndoState::default() })?;
    let mut done = Done { id: undo.change_id, ..Done::default() };
    match o.scope {
        Scope::Weekly => weekly(req, &o, undo).await?,
        Scope::Once if o.cancelled_session.is_some() => cancelled(req, &o, undo, &mut done).await?,
        Scope::Once => once(req, &o, undo).await?,
    }
    // A restored cancellation has 038's own notices; a lesson added once, 039's.
    if done.restored.is_none() {
        let family = family_event(true, false, o.scope == Scope::Weekly);
        done.intents = tell(req, &[undo.change_id], true, Some(family)).await?;
    }
    Ok(done)
}

/// A cancellation of 038: restored by 038.
async fn cancelled(req: &Request<'_>, o: &Original, undo: &Undo<'_>, done: &mut Done) -> Outcome<()> {
    let session = o.cancelled_session.ok_or(Refusal::NotFound)?;
    let state = sessions::state(&req.tx, session, true).await?.ok_or(Refusal::NotFound)?;
    refuse(UndoState { new_time_started: !state.not_started, place_taken: o.later, ..UndoState::default() })?;
    record(o, undo).write(req).await?;
    let restored = session_cancel::restore(req, session, undo.channel).await.map_err(|e| {
        use domain::session_cancel::Refusal as Rule;
        match e {
            session_cancel::Refusal::Db(e) => Refusal::Db(e),
            session_cancel::Refusal::NotFound => Refusal::NotFound,
            session_cancel::Refusal::Rule(Rule::Started) => Refusal::LessonStarted,
            session_cancel::Refusal::Rule(Rule::HasMarks) => Refusal::RegisterMarked,
            _ => Refusal::PlaceTaken(None),
        }
    })?;
    done.restored = Some(restored);
    Ok(())
}

/// Dated changes: the values before come back as new dated changes.
async fn once(req: &Request<'_>, o: &Original, undo: &Undo<'_>) -> Outcome<()> {
    let ids: Vec<Uuid> = o.dated.iter().map(|d| d.0).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    if ids.is_empty() {
        return Err(Refusal::Invalid("action", "validation-choice-invalid"));
    }
    // A lesson added by a published draft (003) is taken back by cancelling it.
    if o.action == Action::Add {
        return Err(Refusal::Invalid("action", "validation-choice-invalid"));
    }
    let today = req.actor.school.today;
    let lessons: Vec<Lesson> = facts::lessons(&req.tx, today, today, &ids).await?.into_iter().filter(|l| ids.contains(&l.id)).collect();
    if lessons.len() != ids.len() {
        return Err(Refusal::PlaceTaken(None));
    }
    let now = facts::context(req, today, &[]).await?.now;
    let mut writes = Vec::new();
    let mut state = UndoState { place_taken: o.later, ..UndoState::default() };
    for l in &lessons {
        let mut w = SessionWrite {
            id: l.id,
            date: l.date,
            start: l.start,
            end: l.end,
            teacher_id: l.teacher_id(),
            room_id: l.room_id(),
            overridden: l.overridden.clone(),
            status: String::new(),
            kinds: Vec::new(),
        };
        let mut status = None;
        let mut overridden = None;
        for (_, kind, before) in o.dated.iter().filter(|d| d.0 == l.id) {
            if let Some(d) = before["session_date"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
                w.date = d;
            }
            if let (Ok(start), Ok(end)) = (time(&before["start_time"]), time(&before["end_time"])) {
                (w.start, w.end) = (start, end);
            }
            let id = |key: &str| before.get(key).map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()));
            if let Some(t) = id("teacher_id") {
                w.teacher_id = t;
            }
            if let Some(r) = id("room_id") {
                w.room_id = r;
            }
            status = status.or(before["status"].as_str().map(str::to_string));
            overridden = overridden.or(before["overridden"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()));
            let kind = match kind.as_str() {
                "time" => "time",
                "teacher" => "teacher",
                "room" => "room",
                // Cancelled by a published draft: restored as 003 restores.
                "cancel" => {
                    sessions::reinstate(req, l.id, CancelReason::Office).await?;
                    continue;
                }
                _ => continue,
            };
            w.kinds.push(kind);
        }
        w.overridden = overridden.unwrap_or_else(|| l.overridden.iter().filter(|f| !w.kinds.contains(&f.as_str())).cloned().collect());
        w.status = status.unwrap_or_else(|| if w.overridden.is_empty() { "scheduled" } else { "changed" }.to_string());
        state.register_marked |= l.locked || l.marked;
        state.new_time_started |= l.started;
        state.old_time_passed |= w.date.and_time(w.start) <= now;
        if !w.kinds.is_empty() {
            writes.push(w);
        }
    }
    refuse(state)?;
    let mut groups: Vec<Named> = lessons.iter().map(|l| l.group.clone()).collect();
    groups.dedup();
    let teachers: Vec<Named> = lessons.iter().filter_map(|l| l.teacher.clone()).collect();
    let dates: Vec<NaiveDate> = lessons.iter().map(|l| l.date).chain(writes.iter().map(|w| w.date)).collect();
    let mut record = record(o, undo);
    if !writes.is_empty() {
        publication(req, undo.publication_id, &dates, &groups, &teachers, writes.len() as i64).await?;
        record.publication_id = Some(undo.publication_id);
    }
    record.write(req).await?;
    if !writes.is_empty() {
        write_sessions(req, undo.change_id, undo.publication_id, &writes).await?;
    }
    settle(req).await?;
    Ok(())
}

fn date_of(v: &Value) -> Option<NaiveDate> {
    v.as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
}

fn id_of(v: &Value) -> Option<Uuid> {
    v.as_str().and_then(|s| Uuid::parse_str(s).ok())
}

async fn weekly(req: &Request<'_>, o: &Original, undo: &Undo<'_>) -> Outcome<()> {
    let keys: Vec<Uuid> = o.replaced.iter().filter_map(|e| id_of(&e["key"])).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let ctx = facts::context(req, o.from, &keys).await?;
    let version = o.timetable_id.and_then(|id| ctx.timetable(id)).ok_or(Refusal::NotFound)?;
    // The rows the change ended, as they were: their values never changed.
    let ended: Vec<(&Value, &Slot)> = o.replaced.iter().filter_map(|e| Some((e, id_of(&e["slot"]).and_then(|id| ctx.slots.iter().find(|s| s.id == id))?))).collect();
    let first_on = |from: NaiveDate, day: i16| {
        let date = ctx.day_in(ctx.week_of(from), day);
        if date < from { date + Days::new(7) } else { date }
    };
    let state = UndoState {
        register_marked: o.marked,
        new_time_started: ctx.slots.iter().filter(|s| s.added_by == Some(o.id)).any(|s| first_on(s.from.unwrap_or(o.from), s.weekday).and_time(s.start) <= ctx.now),
        old_time_passed: ended.iter().any(|(_, s)| first_on(o.from, s.weekday).and_time(s.start) <= ctx.now),
        place_taken: o.later,
        undone: false,
    };
    refuse(state)?;

    let mut splits = Vec::new();
    // The groups of the rows it made: a lesson added every week ended none.
    let mut groups: Vec<Uuid> = ctx.slots.iter().filter(|s| s.added_by == Some(o.id)).map(|s| s.group_id).collect();
    for s in ctx.slots.iter().filter(|s| s.timetable_id == version.id) {
        let at = s.from.map_or(o.from, |f| f.max(o.from));
        if s.to.is_none_or(|t| t > at) {
            splits.push(Split { id: s.id, at, end: true, next: None });
        }
    }
    for (entry, row) in &ended {
        let to = date_of(&entry["to"]);
        let at = date_of(&entry["from"]).map_or(o.from, |f| f.max(o.from));
        groups.push(row.group_id);
        if to.is_none_or(|t| at < t) {
            splits.push(Split { id: row.id, at, end: false, next: Some(Next { values: (*row).clone(), to, closed_by: id_of(&entry["closedBy"]) }) });
        }
    }

    let touched: Vec<Touch> = o
        .replaced
        .iter()
        .filter_map(|e| {
            Some(Touch {
                id: id_of(&e["session"])?,
                slot_date: date_of(&e["slotDate"])?,
                date: date_of(&e["date"])?,
                start: time(&e["start"]).ok()?,
                end: time(&e["end"]).ok()?,
                teacher_id: id_of(&e["teacher"]),
                room_id: id_of(&e["room"]),
                overridden: e["overridden"].as_array()?.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                status: e["status"].as_str()?.to_string(),
            })
        })
        .collect();

    // The timetable being prepared gets its values back, unless someone changed it since.
    let mut draft = Vec::new();
    for e in &o.replaced {
        let Some(id) = id_of(&e["draft"]) else { continue };
        let current = ctx.draft.as_ref().and_then(|(_, rows)| rows.iter().find(|s| s.id == id));
        if current.is_some_and(|s| i64::from(s.revision) != e["revision"].as_i64().unwrap_or(0) + 1) {
            continue;
        }
        let (Ok(start), Ok(end), Some(day)) = (time(&e["start"]), time(&e["end"]), e["weekday"].as_i64()) else { continue };
        let Some(any) = ended.first().map(|(_, s)| (*s).clone()) else { continue };
        draft.push(Slot { id, weekday: day as i16, start, end, teacher_id: id_of(&e["teacher"]), room_id: id_of(&e["room"]), ..any });
    }

    let mut record = record(o, undo);
    record.replaced = json!([]);
    record.write(req).await?;
    split_slots(req, undo.change_id, &splits).await?;
    touch_sessions(req, &touched).await?;
    let until = groups.iter().filter_map(|g| ctx.groups.get(g)).map(|g| g.active_until).max().unwrap_or(o.from);
    let until = version.until.map_or(until, |u| u.min(until));
    reconcile::reconcile_slots(&req.tx, o.from, until, &keys).await?;
    write_draft(req, &draft.iter().map(|s| (s.id, Some(s))).collect::<Vec<_>>()).await?;
    if let Some(assignment) = o.assignment_id {
        end_assignment(req, assignment, ctx.today, undo.reason).await?;
    }
    settle(req).await?;
    Ok(())
}

/// The assignment the change made ends on its first day, unless another lesson of the group needs it (FR-019).
async fn end_assignment(req: &Request<'_>, id: Uuid, today: NaiveDate, reason: &str) -> Outcome<()> {
    let rows = req
        .tx
        .query_typed(
            "SELECT a.starts_on FROM teaching_assignments a \
              WHERE a.school_id = (SELECT app.current_school_id()) AND a.id = $1 AND a.ends_on IS NULL \
                AND NOT EXISTS (SELECT 1 FROM timetable_slots sl JOIN timetables t ON t.school_id = sl.school_id AND t.id = sl.timetable_id \
                      WHERE sl.school_id = a.school_id AND sl.group_id = a.group_id AND sl.teacher_id = a.staff_id AND sl.removed_at IS NULL \
                        AND t.status IN ('draft', 'published') AND (sl.valid_to IS NULL OR sl.valid_to > greatest(coalesce(sl.valid_from, a.starts_on), a.starts_on)))",
            &[(&id, Type::UUID)],
        )
        .await?;
    if let Some(r) = rows.first() {
        let starts: NaiveDate = r.try_get(0)?;
        if starts >= today {
            crate::groups::end_assignment(req, id, today, starts, reason).await?;
        }
    }
    Ok(())
}

