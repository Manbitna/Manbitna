//! What a change needs to know, in few round trips (066 FR-052): the lessons of a week, the school's facts
//! around them, and the later weeks a weekly change touches.

use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime};
use domain::timetable_change as rules;
use serde_json::Value;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::staff::directory::TEACHING;
use crate::timetable::name_of;
use crate::timetable::preview::Named;
use crate::{Error, Result};

/// A dated lesson as the week shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    pub id: Uuid,
    pub group: Named,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher: Option<Named>,
    /// The substitute who takes it (004), when there is one.
    pub cover: Option<Uuid>,
    pub room: Option<Named>,
    pub status: String,
    pub slot_key: Option<Uuid>,
    pub slot_date: Option<NaiveDate>,
    pub timetable_id: Option<Uuid>,
    pub revision: i32,
    pub overridden: Vec<String>,
    /// Locked or taught.
    pub locked: bool,
    pub marked: bool,
    pub started: bool,
}

impl Lesson {
    pub fn teacher_id(&self) -> Option<Uuid> {
        self.teacher.as_ref().map(|t| t.id)
    }

    pub fn room_id(&self) -> Option<Uuid> {
        self.room.as_ref().map(|r| r.id)
    }

    pub fn takes_place(&self) -> bool {
        matches!(self.status.as_str(), "scheduled" | "changed" | "taught")
    }

    pub fn can_change(&self) -> bool {
        matches!(self.status.as_str(), "scheduled" | "changed") && !self.locked && !self.marked && !self.started
    }

    /// True when the lesson belongs to a recurring slot and can still drive a future-only `Scope::Weekly` change (067 FR-033).
    pub fn can_change_weekly(&self) -> bool {
        self.slot_key.is_some() && self.timetable_id.is_some() && self.status != "withdrawn"
    }

    /// True when either this occurrence or its future recurring series can be edited.
    pub fn can_edit(&self) -> bool {
        self.can_change() || self.can_change_weekly()
    }

    /// The planned date, when the lesson is now on another day (FR-011).
    pub fn moved_from(&self) -> Option<NaiveDate> {
        self.slot_date.filter(|d| *d != self.date)
    }

    /// The lesson as it was shown: a confirmation carries it back (research R12).
    pub fn fingerprint(&self) -> String {
        let id = |v: Option<Uuid>| v.map_or(String::new(), |u| u.simple().to_string());
        format!(
            "{}.{}.{}.{}.{}.{}.{}",
            self.date.format("%Y%m%d"),
            self.start.format("%H%M"),
            self.end.format("%H%M"),
            id(self.teacher_id()),
            id(self.room_id()),
            self.status,
            self.revision
        )
    }

    pub(crate) fn rules(&self) -> rules::Lesson {
        rules::Lesson {
            id: self.id,
            group_id: self.group.id,
            date: self.date,
            start: self.start,
            end: self.end,
            teacher_id: self.cover.or(self.teacher_id()),
            room_id: self.room_id(),
        }
    }
}

const LESSONS: &str = "SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, s.teacher_id, tp.name_ar, tp.name_latin, \
        sor.staff_id, s.room_id, rm.name, s.status::text, s.slot_key, s.slot_date, sl.timetable_id, coalesce(sl.revision, 0), s.overridden::text[], \
        (s.locked_at IS NOT NULL OR s.taught_at IS NOT NULL), \
        EXISTS (SELECT 1 FROM registers r WHERE r.school_id = s.school_id AND r.session_id = s.id \
                  AND (r.status = 'submitted' OR r.scope = 'day' \
                       OR EXISTS (SELECT 1 FROM attendance_marks m WHERE m.school_id = r.school_id AND m.register_id = r.id AND m.mark IS NOT NULL))), \
        (s.session_date + s.start_time) <= (now() AT TIME ZONE sc.timezone) \
   FROM sessions s \
   JOIN schools sc ON sc.id = s.school_id \
   JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
   JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
   LEFT JOIN staff st ON st.school_id = s.school_id AND st.id = s.teacher_id \
   LEFT JOIN persons tp ON tp.school_id = st.school_id AND tp.id = st.person_id \
   LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
   LEFT JOIN timetable_slots sl ON sl.school_id = s.school_id AND sl.id = s.timetable_slot_id";

fn lesson_of(r: &tokio_postgres::Row) -> Result<Lesson> {
    let teacher: Option<Uuid> = r.try_get(6)?;
    let room: Option<Uuid> = r.try_get(10)?;
    Ok(Lesson {
        id: r.try_get(0)?,
        group: Named { id: r.try_get(1)?, name: r.try_get(2)? },
        date: r.try_get(3)?,
        start: r.try_get(4)?,
        end: r.try_get(5)?,
        teacher: match teacher {
            Some(id) => Some(Named { id, name: name_of(r.try_get(7)?, r.try_get(8)?) }),
            None => None,
        },
        cover: r.try_get::<_, Option<Uuid>>(9)?.filter(|c| Some(*c) != teacher),
        room: match room {
            Some(id) => Some(Named { id, name: r.try_get::<_, Option<String>>(11)?.unwrap_or_default() }),
            None => None,
        },
        status: r.try_get(12)?,
        slot_key: r.try_get(13)?,
        slot_date: r.try_get(14)?,
        timetable_id: r.try_get(15)?,
        revision: r.try_get(16)?,
        overridden: r.try_get(17)?,
        locked: r.try_get(18)?,
        marked: r.try_get(19)?,
        started: r.try_get(20)?,
    })
}

/// The lessons planned or taking place in `[from, to)`, those of `ids`, and those on the days of `ids`.
pub async fn lessons(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, ids: &[Uuid]) -> Result<Vec<Lesson>> {
    let rows = tx
        .query_typed(
            &format!(
                "{LESSONS} WHERE s.school_id = (SELECT app.current_school_id()) AND s.status <> 'withdrawn' \
                   AND ((s.session_date >= $1 AND s.session_date < $2) OR (s.slot_date >= $1 AND s.slot_date < $2) OR s.id = ANY ($3) \
                        OR s.session_date IN (SELECT t.session_date FROM sessions t WHERE t.id = ANY ($3))) \
                 ORDER BY s.session_date, s.start_time, g.label, s.id"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(lesson_of).collect()
}

#[derive(Clone, Debug)]
pub struct Staff {
    pub id: Uuid,
    pub name: String,
    pub title: Option<String>,
    pub teaching: bool,
    pub from: NaiveDate,
    pub until: Option<NaiveDate>,
    pub availability: Vec<(i16, NaiveTime, NaiveTime)>,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub programme_id: Uuid,
    pub name: String,
    pub active_from: NaiveDate,
    /// Exclusive.
    pub active_until: NaiveDate,
    pub teaching_days: Vec<i16>,
    pub pupils: i64,
    /// Groups that share a pupil with this one today.
    pub share: Vec<Uuid>,
    /// Teachers with an assignment from today on.
    pub assigned: Vec<Uuid>,
}

#[derive(Clone, Debug)]
pub struct Timetable {
    pub id: Uuid,
    pub kind: String,
    pub label: String,
    pub from: NaiveDate,
    /// Exclusive.
    pub until: Option<NaiveDate>,
}

/// One row of a slot.
#[derive(Clone, Debug)]
pub struct Slot {
    pub id: Uuid,
    pub key: Uuid,
    pub timetable_id: Uuid,
    pub group_id: Uuid,
    pub weekday: i16,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// The change that added the row.
    pub added_by: Option<Uuid>,
    pub closed_by: Option<Uuid>,
    pub revision: i32,
}

/// A published holiday or closure.
#[derive(Clone, Debug)]
pub struct DayOff {
    pub programme_id: Option<Uuid>,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub label: String,
}

/// The school around a week.
#[derive(Clone, Debug)]
pub struct Context {
    pub today: NaiveDate,
    /// The school's clock.
    pub now: NaiveDateTime,
    pub week_start: i16,
    pub rest_days: Vec<i16>,
    pub staff: Vec<Staff>,
    /// Not archived, by name.
    pub rooms: Vec<Named>,
    pub groups: HashMap<Uuid, Group>,
    pub days_off: Vec<DayOff>,
    /// Published, superseded and draft versions.
    pub timetables: Vec<Timetable>,
    /// The lesson hours of the timetable shown, over the week asked for (FR-003).
    pub hours: Vec<(NaiveTime, NaiveTime)>,
    /// Every row of the keys asked for, in any version.
    pub slots: Vec<Slot>,
    /// The regular timetable being prepared and its slots (FR-018).
    pub draft: Option<(Uuid, Vec<Slot>)>,
}

impl Context {
    pub fn timetable(&self, id: Uuid) -> Option<&Timetable> {
        self.timetables.iter().find(|t| t.id == id)
    }

    /// The version that governs a day: a temporary one first, then the latest to start.
    pub fn governing(&self, on: NaiveDate) -> Option<&Timetable> {
        self.timetables
            .iter()
            .filter(|t| self.draft.as_ref().is_none_or(|(d, _)| *d != t.id))
            .filter(|t| t.from <= on && t.until.is_none_or(|u| on < u))
            .max_by_key(|t| (t.kind == "special", t.from))
    }

    pub fn day_off(&self, on: NaiveDate, programme: Uuid) -> Option<&DayOff> {
        self.days_off.iter().find(|d| d.from <= on && on < d.to && d.programme_id.is_none_or(|p| p == programme))
    }

    pub fn member(&self, id: Uuid) -> Option<&Staff> {
        self.staff.iter().find(|s| s.id == id)
    }

    /// The school's first day of the week that holds `on`.
    pub fn week_of(&self, on: NaiveDate) -> NaiveDate {
        week_of(on, self.week_start)
    }

    /// The day of `weekday` in the week of `week`.
    pub fn day_in(&self, week: NaiveDate, weekday: i16) -> NaiveDate {
        week + Days::new((weekday - self.week_start).rem_euclid(7) as u64)
    }
}

pub fn week_of(on: NaiveDate, week_start: i16) -> NaiveDate {
    on - Days::new((weekday(on) - week_start).rem_euclid(7) as u64)
}

pub fn weekday(date: NaiveDate) -> i16 {
    date.weekday().number_from_monday() as i16
}

fn bad() -> Error {
    Error::Data("timetable change context".into())
}

fn uuid(v: &Value) -> Result<Uuid> {
    v.as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(bad)
}
fn date(v: &Value) -> Result<NaiveDate> {
    v.as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).ok_or_else(bad)
}
pub(crate) fn time(v: &Value) -> Result<NaiveTime> {
    v.as_str().and_then(|s| NaiveTime::parse_from_str(s, "%H:%M:%S").or_else(|_| NaiveTime::parse_from_str(s, "%H:%M")).ok()).ok_or_else(bad)
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
fn days(v: &Value) -> Vec<i16> {
    v.as_array().into_iter().flatten().filter_map(Value::as_i64).map(|d| d as i16).collect()
}
fn ids(v: &Value) -> Result<Vec<Uuid>> {
    v.as_array().into_iter().flatten().map(uuid).collect()
}
fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v[key].as_array().into_iter().flatten()
}

pub(crate) fn slot_of(v: &Value) -> Result<Slot> {
    Ok(Slot {
        id: uuid(&v["id"])?,
        key: uuid(&v["slot_key"])?,
        timetable_id: uuid(&v["timetable_id"])?,
        group_id: uuid(&v["group_id"])?,
        weekday: v["weekday"].as_i64().ok_or_else(bad)? as i16,
        start: time(&v["start_time"])?,
        end: time(&v["end_time"])?,
        teacher_id: uuid(&v["teacher_id"]).ok(),
        room_id: uuid(&v["room_id"]).ok(),
        from: date(&v["valid_from"]).ok(),
        to: date(&v["valid_to"]).ok(),
        added_by: uuid(&v["change_id"]).ok(),
        closed_by: uuid(&v["closed_by_change_id"]).ok(),
        revision: v["revision"].as_i64().ok_or_else(bad)? as i32,
    })
}

/// The school around the week that starts on `week`; `keys` are the slots a change is about.
pub async fn context(req: &Request<'_>, week: NaiveDate, keys: &[Uuid]) -> Result<Context> {
    let sql = format!(
        "WITH sc AS (SELECT id, weekend_days, (now() AT TIME ZONE timezone) AS now FROM schools WHERE id = (SELECT app.current_school_id())), \
         tt AS (SELECT t.id, t.kind::text AS kind, t.label, t.effective_from, t.effective_to, t.status::text AS status FROM timetables t, sc \
                 WHERE t.school_id = sc.id AND (t.status IN ('published', 'superseded') OR (t.status = 'draft' AND t.kind = 'regular'))), \
         days AS (SELECT g::date AS day FROM generate_series($1::date::timestamp, $1::date::timestamp + interval '6 days', interval '1 day') g), \
         gov AS (SELECT d.day, v.id FROM days d CROSS JOIN LATERAL (SELECT tt.id FROM tt WHERE tt.status <> 'draft' AND tt.effective_from <= d.day \
                   AND (tt.effective_to IS NULL OR d.day < tt.effective_to) ORDER BY (tt.kind = 'special') DESC, tt.effective_from DESC, tt.id LIMIT 1) v) \
         SELECT jsonb_build_object( \
           'today', sc.now::date, 'now', to_char(sc.now, 'YYYY-MM-DD\"T\"HH24:MI:SS'), 'weekend', to_jsonb(sc.weekend_days), \
           'staff', (SELECT coalesce(jsonb_agg(jsonb_build_object('id', s.id, 'ar', p.name_ar, 'latin', p.name_latin, 'title', s.title, 'teaching', ({TEACHING}), \
                        'from', s.starts_on, 'until', s.ends_on, \
                        'availability', (SELECT coalesce(jsonb_agg(jsonb_build_array(a.weekday, a.start_time, a.end_time)), '[]') FROM staff_availability a \
                                          WHERE a.staff_id = s.id AND a.removed_at IS NULL)) ORDER BY p.name_search, s.id), '[]') \
                       FROM staff s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                      WHERE s.school_id = sc.id AND (s.ends_on IS NULL OR s.ends_on > sc.now::date)), \
           'rooms', (SELECT coalesce(jsonb_agg(jsonb_build_object('id', r.id, 'name', r.name) ORDER BY r.name, r.id), '[]') FROM rooms r \
                      WHERE r.school_id = sc.id AND r.archived_at IS NULL), \
           'groups', (SELECT coalesce(jsonb_agg(jsonb_build_object('id', g.id, 'name', g.label, 'programme', g.programme_id, 'from', g.active_from, \
                        'until', g.active_until, \
                        'teaching', to_jsonb(coalesce(pg.teaching_days, ARRAY(SELECT d::smallint FROM generate_series(1, 7) d WHERE NOT d = ANY (sc.weekend_days)))), \
                        'pupils', (SELECT count(*) FROM group_enrolments e WHERE e.group_id = g.id AND daterange(e.starts_on, e.ends_on) @> sc.now::date), \
                        'share', (SELECT coalesce(jsonb_agg(DISTINCT o.group_id), '[]') FROM group_enrolments e \
                                    JOIN group_enrolments o ON o.school_id = e.school_id AND o.student_id = e.student_id AND o.group_id <> e.group_id \
                                     AND daterange(o.starts_on, o.ends_on) @> sc.now::date \
                                   WHERE e.group_id = g.id AND daterange(e.starts_on, e.ends_on) @> sc.now::date), \
                        'assigned', (SELECT coalesce(jsonb_agg(DISTINCT a.staff_id), '[]') FROM teaching_assignments a \
                                      WHERE a.group_id = g.id AND (a.ends_on IS NULL OR a.ends_on > sc.now::date)))), '[]') \
                        FROM groups g JOIN programmes pg ON pg.school_id = g.school_id AND pg.id = g.programme_id \
                       WHERE g.school_id = sc.id AND g.archived_at IS NULL AND g.active_until > sc.now::date), \
           'days_off', (SELECT coalesce(jsonb_agg(jsonb_build_object('programme', e.programme_id, 'from', e.starts_on, 'to', e.ends_on, 'label', e.label) \
                           ORDER BY e.starts_on, e.id), '[]') FROM calendar_exceptions e \
                         WHERE e.school_id = sc.id AND e.status = 'published' AND e.ends_on > least($1::date, sc.now::date)), \
           'timetables', (SELECT coalesce(jsonb_agg(to_jsonb(tt)), '[]') FROM tt), \
           'hours', (SELECT coalesce(jsonb_agg(DISTINCT jsonb_build_array(sl.start_time, sl.end_time)), '[]') FROM gov \
                       JOIN timetable_slots sl ON sl.school_id = sc.id AND sl.timetable_id = gov.id AND sl.removed_at IS NULL \
                        AND (sl.valid_from IS NULL OR sl.valid_from <= gov.day) AND (sl.valid_to IS NULL OR gov.day < sl.valid_to)), \
           'slots', (SELECT coalesce(jsonb_agg(to_jsonb(sl) ORDER BY sl.valid_from NULLS FIRST, sl.id), '[]') FROM timetable_slots sl \
                      WHERE sl.school_id = sc.id AND sl.slot_key = ANY ($2) AND sl.removed_at IS NULL), \
           'draft', (SELECT coalesce(jsonb_agg(to_jsonb(sl)), '[]') FROM timetable_slots sl JOIN tt ON tt.id = sl.timetable_id AND tt.status = 'draft' \
                      WHERE sl.school_id = sc.id AND sl.removed_at IS NULL AND cardinality($2) > 0), \
           'draft_id', (SELECT id FROM tt WHERE status = 'draft' LIMIT 1)) FROM sc"
    );
    let rows = req.tx.query_typed(&sql, &[(&week, Type::DATE), (&keys, Type::UUID_ARRAY)]).await?;
    let v: Value = rows.first().ok_or_else(bad)?.try_get(0)?;
    let rest_days = days(&v["weekend"]);
    let mut groups = HashMap::new();
    for g in list(&v, "groups") {
        groups.insert(
            uuid(&g["id"])?,
            Group {
                programme_id: uuid(&g["programme"])?,
                name: text(&g["name"]),
                active_from: date(&g["from"])?,
                active_until: date(&g["until"])?,
                teaching_days: days(&g["teaching"]),
                pupils: g["pupils"].as_i64().unwrap_or(0),
                share: ids(&g["share"])?,
                assigned: ids(&g["assigned"])?,
            },
        );
    }
    let draft = match uuid(&v["draft_id"]) {
        Ok(id) => Some((id, list(&v, "draft").map(slot_of).collect::<Result<_>>()?)),
        Err(_) => None,
    };
    Ok(Context {
        today: date(&v["today"])?,
        now: v["now"].as_str().and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok()).ok_or_else(bad)?,
        week_start: domain::calendar::week_start(&rest_days),
        rest_days,
        staff: list(&v, "staff")
            .map(|s| {
                Ok(Staff {
                    id: uuid(&s["id"])?,
                    name: name_of(s["ar"].as_str().map(str::to_string), s["latin"].as_str().map(str::to_string)),
                    title: s["title"].as_str().map(str::to_string),
                    teaching: s["teaching"].as_bool().unwrap_or(false),
                    from: date(&s["from"])?,
                    until: date(&s["until"]).ok(),
                    availability: list(s, "availability")
                        .map(|a| Ok((a[0].as_i64().ok_or_else(bad)? as i16, time(&a[1])?, time(&a[2])?)))
                        .collect::<Result<_>>()?,
                })
            })
            .collect::<Result<_>>()?,
        rooms: list(&v, "rooms").map(|r| Ok(Named { id: uuid(&r["id"])?, name: text(&r["name"]) })).collect::<Result<_>>()?,
        groups,
        days_off: list(&v, "days_off")
            .map(|d| Ok(DayOff { programme_id: uuid(&d["programme"]).ok(), from: date(&d["from"])?, to: date(&d["to"])?, label: text(&d["label"]) }))
            .collect::<Result<_>>()?,
        timetables: list(&v, "timetables")
            .map(|t| Ok(Timetable { id: uuid(&t["id"])?, kind: text(&t["kind"]), label: text(&t["label"]), from: date(&t["effective_from"])?, until: date(&t["effective_to"]).ok() }))
            .collect::<Result<_>>()?,
        hours: list(&v, "hours").map(|h| Ok((time(&h[0])?, time(&h[1])?))).collect::<Result<_>>()?,
        slots: list(&v, "slots").map(slot_of).collect::<Result<_>>()?,
        draft,
    })
}

/// One lesson of a later week, as little as the rules and a weekly change need.
#[derive(Clone, Debug)]
pub struct Later {
    pub lesson: rules::Lesson,
    pub slot_key: Option<Uuid>,
    pub slot_date: Option<NaiveDate>,
    pub status: String,
    pub overridden: Vec<String>,
    pub locked: bool,
}

impl Later {
    pub fn takes_place(&self) -> bool {
        matches!(self.status.as_str(), "scheduled" | "changed" | "taught")
    }
}

/// The later weeks of `[from, to)`: the lessons at any of the new `(weekday, start, end)`, and every lesson
/// of the slots `keys`.
pub async fn later(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, at: &[(i16, NaiveTime, NaiveTime)], keys: &[Uuid]) -> Result<Vec<Later>> {
    let days: Vec<i16> = at.iter().map(|a| a.0).collect();
    let starts: Vec<NaiveTime> = at.iter().map(|a| a.1).collect();
    let ends: Vec<NaiveTime> = at.iter().map(|a| a.2).collect();
    let rows = tx
        .query_typed(
            "SELECT s.id, s.group_id, s.session_date, s.start_time, s.end_time, s.teacher_id, s.room_id, s.slot_key, s.slot_date, \
                    s.status::text, s.overridden::text[], (s.locked_at IS NOT NULL OR s.taught_at IS NOT NULL) \
               FROM sessions s \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.status <> 'withdrawn' \
                AND ((s.slot_key = ANY ($6) AND s.slot_date >= $1) \
                     OR (s.session_date >= $1 AND s.session_date < $2 AND EXISTS (SELECT 1 FROM unnest($3::int2[], $4::time[], $5::time[]) a(d, f, t) \
                           WHERE a.d = extract(isodow FROM s.session_date) AND s.start_time < a.t AND a.f < s.end_time))) \
              ORDER BY s.session_date, s.start_time, s.id",
            &[
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&days, Type::INT2_ARRAY),
                (&starts, Type::TIME_ARRAY),
                (&ends, Type::TIME_ARRAY),
                (&keys, Type::UUID_ARRAY),
            ],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Later {
                lesson: rules::Lesson {
                    id: r.try_get(0)?,
                    group_id: r.try_get(1)?,
                    date: r.try_get(2)?,
                    start: r.try_get(3)?,
                    end: r.try_get(4)?,
                    teacher_id: r.try_get(5)?,
                    room_id: r.try_get(6)?,
                },
                slot_key: r.try_get(7)?,
                slot_date: r.try_get(8)?,
                status: r.try_get(9)?,
                overridden: r.try_get(10)?,
                locked: r.try_get(11)?,
            })
        })
        .collect()
}
