//! The recent changes (066 FR-034): changes to lessons that have not started, newest first, with what the
//! app layer needs to say each as a sentence. Before and after are read from the dated changes and slot rows.

use std::collections::HashMap;

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use serde_json::Value;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::facts::{time, week_of, weekday};
use super::{Action, Scope};
use crate::context::Request;
use crate::timetable::name_of;
use crate::{Error, Result};

/// One side of one lesson: a date for a change made once, a weekday for a weekly one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub date: Option<NaiveDate>,
    pub weekday: Option<i16>,
    pub start: Option<NaiveTime>,
    pub end: Option<NaiveTime>,
    pub teacher: Option<String>,
    pub room: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub session_id: Option<Uuid>,
    pub group: String,
    pub before: Side,
    pub after: Side,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub id: Uuid,
    pub action: Action,
    pub scope: Scope,
    pub effective_from: NaiveDate,
    pub by_name: String,
    pub at: DateTime<Utc>,
    pub notices_at: DateTime<Utc>,
    pub undone: bool,
    pub can_undo: bool,
    pub items: Vec<Item>,
}

/// One change, or the page of those whose lessons have not started. An undo is not listed.
async fn read(req: &Request<'_>, one: Option<Uuid>, of: Option<Uuid>, limit: i64, offset: i64) -> Result<Vec<Change>> {
    let rows = req
        .tx
        .query_typed(
            "WITH sc AS (SELECT id, (now() AT TIME ZONE timezone) AS now FROM schools WHERE id = (SELECT app.current_school_id())), \
             c AS (SELECT c.*, sc.now FROM timetable_changes c JOIN sc ON sc.id = c.school_id \
                    WHERE CASE WHEN $1::uuid IS NOT NULL THEN c.id = $1 \
                        WHEN $4::uuid IS NOT NULL THEN c.action <> 'undo' AND c.scope = 'weekly' AND c.timetable_id = $4 ELSE c.action <> 'undo' AND ( \
                        (c.scope = 'weekly' AND c.effective_from >= sc.now::date) \
                        OR EXISTS (SELECT 1 FROM sessions s WHERE s.school_id = c.school_id AND s.session_date + s.start_time > sc.now \
                              AND s.id IN (SELECT x.session_id FROM session_changes x WHERE x.change_id = c.id \
                                           UNION SELECT k.session_id FROM session_cancellations k WHERE k.id = c.cancellation_id))) END \
                    ORDER BY c.created_at DESC, c.id DESC LIMIT $2 OFFSET $3) \
             SELECT c.id, c.action::text, c.scope::text, c.effective_from, pn.name_ar, pn.name_latin, c.created_at, c.notices_at, c.now, \
                    EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = c.school_id AND u.undoes_id = c.id), \
                    (SELECT coalesce(jsonb_agg(jsonb_build_object('session', x.session_id, 'group', g.label, 'kind', x.kind, 'before', x.applied_before, \
                              'after', x.after, 'date', s.session_date, 'start', s.start_time, 'end', s.end_time) ORDER BY s.session_date, s.start_time, x.session_id), '[]') \
                       FROM session_changes x JOIN sessions s ON s.school_id = x.school_id AND s.id = x.session_id \
                       JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id WHERE x.school_id = c.school_id AND x.change_id = c.id), \
                    (SELECT jsonb_build_object('session', s.id, 'group', g.label, 'date', s.session_date, 'start', s.start_time, 'end', s.end_time) \
                       FROM session_cancellations k JOIN sessions s ON s.school_id = k.school_id AND s.id = k.session_id \
                       JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id WHERE k.school_id = c.school_id AND k.id = c.cancellation_id), \
                    (SELECT coalesce(jsonb_agg(jsonb_build_object('group', g.label, 'before', to_jsonb(o), 'after', (SELECT to_jsonb(n) FROM timetable_slots n \
                                  WHERE n.school_id = c.school_id AND n.change_id = c.id AND n.slot_key = o.slot_key ORDER BY n.valid_from, n.id LIMIT 1), \
                              'session', (SELECT s.id FROM sessions s WHERE s.school_id = c.school_id AND s.slot_key = o.slot_key AND s.slot_date >= c.effective_from \
                                            AND s.status <> 'withdrawn' ORDER BY s.slot_date LIMIT 1)) ORDER BY o.weekday, o.start_time, o.id), '[]') \
                       FROM (SELECT DISTINCT ON (sl.slot_key) sl.* FROM jsonb_array_elements(c.replaced) e \
                               JOIN timetable_slots sl ON sl.school_id = c.school_id AND sl.id = coalesce(e->>'slot', e->>'added')::uuid \
                              WHERE c.action <> 'undo' ORDER BY sl.slot_key, sl.valid_from NULLS FIRST) o \
                       JOIN groups g ON g.school_id = c.school_id AND g.id = o.group_id), \
                    (SELECT coalesce(jsonb_object_agg(n.id, jsonb_build_array(n.ar, n.latin)), '{}') FROM ( \
                        SELECT s.id, p.name_ar AS ar, p.name_latin AS latin FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id WHERE s.school_id = c.school_id \
                        UNION ALL SELECT r.id, r.name, NULL FROM rooms r WHERE r.school_id = c.school_id) n) \
               FROM c \
               LEFT JOIN memberships m ON m.school_id = c.school_id AND m.id = c.created_by \
               LEFT JOIN persons pn ON pn.school_id = m.school_id AND pn.id = m.person_id \
              ORDER BY c.created_at DESC, c.id DESC",
            &[(&one, Type::UUID), (&limit, Type::INT8), (&offset, Type::INT8), (&of, Type::UUID)],
        )
        .await?;
    let week_start = domain::calendar::week_start(&req.actor.school.weekend_days);
    rows.iter()
        .map(|r| {
            let bad = || Error::Data("timetable change".into());
            let action = Action::parse(r.try_get(1)?).ok_or_else(bad)?;
            let scope = Scope::parse(r.try_get(2)?).ok_or_else(bad)?;
            let effective_from: NaiveDate = r.try_get(3)?;
            let now: chrono::NaiveDateTime = r.try_get(8)?;
            let undone: bool = r.try_get(9)?;
            let dated: Value = r.try_get(10)?;
            let cancelled: Option<Value> = r.try_get(11)?;
            let slots: Value = r.try_get(12)?;
            let names: Value = r.try_get(13)?;
            let names: HashMap<&str, String> = names
                .as_object()
                .into_iter()
                .flatten()
                .map(|(id, n)| (id.as_str(), name_of(n[0].as_str().map(str::to_string), n[1].as_str().map(str::to_string))))
                .collect();
            let name = |v: &Value| v.as_str().and_then(|id| names.get(id).cloned());
            let date = |v: &Value| v.as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
            let id = |v: &Value| v.as_str().and_then(|s| Uuid::parse_str(s).ok());

            let mut items: Vec<Item> = Vec::new();
            // The dated rows of one lesson (one for each kind) make one item.
            for row in dated.as_array().into_iter().flatten() {
                let session_id = id(&row["session"]);
                let index = match items.iter().position(|i| i.session_id == session_id) {
                    Some(i) => i,
                    None => {
                        let now_side = Side { date: date(&row["date"]), weekday: None, start: time(&row["start"]).ok(), end: time(&row["end"]).ok(), teacher: None, room: None };
                        items.push(Item { session_id, group: row["group"].as_str().unwrap_or_default().to_string(), before: now_side.clone(), after: now_side });
                        items.len() - 1
                    }
                };
                let item = &mut items[index];
                for (side, values) in [(&mut item.before, &row["before"]), (&mut item.after, &row["after"])] {
                    side.date = date(&values["session_date"]).or(side.date);
                    side.start = time(&values["start_time"]).ok().or(side.start);
                    side.end = time(&values["end_time"]).ok().or(side.end);
                    side.teacher = name(&values["teacher_id"]).or(side.teacher.take());
                    side.room = name(&values["room_id"]).or(side.room.take());
                }
            }
            if let Some(row) = cancelled {
                let side = Side { date: date(&row["date"]), start: time(&row["start"]).ok(), end: time(&row["end"]).ok(), ..Side::default() };
                items.push(Item { session_id: id(&row["session"]), group: row["group"].as_str().unwrap_or_default().to_string(), before: side.clone(), after: side });
            }
            for row in slots.as_array().into_iter().flatten() {
                let side = |v: &Value| Side {
                    date: None,
                    weekday: v["weekday"].as_i64().map(|d| d as i16),
                    start: time(&v["start_time"]).ok(),
                    end: time(&v["end_time"]).ok(),
                    teacher: name(&v["teacher_id"]),
                    room: name(&v["room_id"]),
                };
                let before = side(&row["before"]);
                let after = if row["after"].is_null() { before.clone() } else { side(&row["after"]) };
                items.push(Item { session_id: id(&row["session"]), group: row["group"].as_str().unwrap_or_default().to_string(), before, after });
            }

            let can_undo = !undone
                && action != Action::Undo
                // A lesson added by a published draft is taken back by cancelling it.
                && (action != Action::Add || scope == Scope::Weekly)
                && match scope {
                    // Neither the first lesson at the new time nor at the old one has started.
                    Scope::Weekly => items.iter().all(|i| {
                        [&i.before, &i.after].iter().all(|s| {
                            let (Some(day), Some(start)) = (s.weekday, s.start) else { return true };
                            let mut first = week_of(effective_from, week_start) + Days::new((day - week_start).rem_euclid(7) as u64);
                            if first < effective_from {
                                first = first + Days::new(7);
                            }
                            debug_assert_eq!(weekday(first), day);
                            first.and_time(start) > now
                        })
                    }),
                    Scope::Once => items.iter().all(|i| [&i.before, &i.after].iter().all(|s| s.date.zip(s.start).is_none_or(|(d, t)| d.and_time(t) > now))),
                };
            Ok(Change {
                id: r.try_get(0)?,
                action,
                scope,
                effective_from,
                by_name: name_of(r.try_get(4)?, r.try_get(5)?),
                at: r.try_get(6)?,
                notices_at: r.try_get(7)?,
                undone,
                can_undo,
                items,
            })
        })
        .collect()
}

/// The recent changes; `limit` from `offset`.
pub async fn recent(req: &Request<'_>, limit: i64, offset: i64) -> Result<Vec<Change>> {
    read(req, None, None, limit, offset).await
}

/// The weekly changes made to one timetable, whatever their dates (066 FR-020).
pub async fn of_timetable(req: &Request<'_>, timetable: Uuid, limit: i64) -> Result<Vec<Change>> {
    read(req, None, Some(timetable), limit, 0).await
}

/// One change. For an undo, its items are those of its dated rows.
pub async fn get(req: &Request<'_>, id: Uuid) -> Result<Option<Change>> {
    Ok(read(req, Some(id), None, 1, 0).await?.pop())
}
