//! The office homes in one statement (012 T026, research R7, FR-021, FR-027, FR-040).
//!
//! The director's and the administrator's home read everything they show in one round trip: the
//! decisions (outstanding registers, enrolment requests, uncovered sessions, the latest notice's
//! reach, contracts ending), today's marks, today's sessions and the group tiles. Each part is the
//! fragment its own module uses on its own ([`crate::registers::today_marks`],
//! [`crate::inbox::latest_notice_reach`], [`crate::staff::contracts_ending`]), so a count here is the
//! count that module would give. Every part stays in the request's school (`app.current_school_id()`
//! and row-level security); the notice reach keeps the follow-up guard of `followup.sql`. Only office
//! roles call it (the caller checks): a finance officer's home reads none of it.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::NoticeReach;
use crate::registers::TodayMarks;
use crate::staff::ContractEnd;
use crate::{Error, Result};

/// How far ahead the home looks for contracts ending (FR-021).
pub const CONTRACTS_WINDOW_DAYS: i32 = 120;
/// Rows a home block lists inline (FR-026).
pub const BLOCK_ROWS: i64 = 5;
/// The sessions of today the office home lists, finished ones included (027 view 1).
pub const DAY_ROWS: i64 = 8;
/// Group tiles a home shows (FR-026).
pub const GROUP_TILES: i64 = 8;

/// The oldest register not sent yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterRef {
    pub session_id: Uuid,
    pub group: String,
    pub date: NaiveDate,
    /// `HH:MM`.
    pub start: String,
    pub end: String,
}

/// One session of today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaySession {
    /// The dated session the row opens (027 FR-007).
    pub id: Uuid,
    pub group_id: Uuid,
    pub cancelled: bool,
    pub start: String,
    pub end: String,
    pub group: String,
    pub room: Option<String>,
    pub teacher: Option<String>,
}

/// One group's tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupTile {
    pub id: uuid::Uuid,
    pub label: String,
    pub teacher: Option<String>,
    pub enrolled: i64,
    pub capacity: Option<i64>,
}

/// One of today's sessions: its group and times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRef {
    pub group: String,
    pub start: String,
    pub end: String,
}

/// Everything the office home shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfficeHome {
    /// Registers already due and not sent, in the last seven days and today (FR-044).
    pub outstanding: i64,
    pub oldest_outstanding: Option<RegisterRef>,
    /// Applicants waiting for a decision, the first few names, and how many have an unverified number.
    pub applicants: i64,
    pub applicant_names: Vec<String>,
    pub applicants_unverified: i64,
    /// Today's sessions the cover desk still has open (pending, waiting for confirmation, uncovered).
    pub uncovered: i64,
    /// The earliest of them (012 T080).
    pub first_uncovered: Option<SessionRef>,
    /// Today's marks whose family is still to call: the figure of the menu (FR-021).
    pub absent_to_contact: i64,
    pub marks: TodayMarks,
    pub reach: Option<NoticeReach>,
    pub contracts: Vec<ContractEnd>,
    pub contracts_total: i64,
    /// Today's sessions already over (count and group labels), and the rest in time order.
    pub done: i64,
    pub done_groups: Vec<String>,
    pub upcoming: Vec<DaySession>,
    pub upcoming_total: i64,
    /// All of today's sessions in time order, finished and cancelled ones included (027 view 1), and how many
    /// there are. A session closed by a holiday or closure is not one of them.
    pub day: Vec<DaySession>,
    pub day_total: i64,
    pub groups: Vec<GroupTile>,
    pub groups_total: i64,
    pub seats_taken: i64,
    pub seats_total: i64,
    pub groups_full: i64,
}

/// The registers already due and not sent, `$1` the school's date and `$2` the clock. The home and the menu's
/// count share it (051).
pub(crate) fn outstanding_cte() -> String {
    let overdue = crate::registers::overdue_clause("$2");
    let lookback = crate::registers::OVERDUE_LOOKBACK_DAYS;
    format!(
        "outstanding AS (
            SELECT g.label, e.register_date, s.start_time, s.end_time, s.id AS session_id
              FROM app.expected_registers($1 - {lookback}, $1 + 1) e
              JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id
              JOIN groups g ON g.school_id = s.school_id AND g.id = e.group_id
              JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id
              LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id
             -- The shared definition (027 FR-003): unsubmitted and strictly past the deadline, so a
             -- session still to come today is not late (012 FR-044).
             WHERE {overdue})"
    )
}

/// Today's sessions (`$1`) the cover desk still has open.
pub(crate) const UNCOVERED_CTE: &str = "uncovered AS (
            -- The cover desk's open sessions (004 FR-005): today's sessions whose teacher of record is
            -- away (reported or confirmed), with no decision yet or one that left them uncovered.
            SELECT DISTINCT s.id, s.start_time, s.end_time, g.label
              FROM teacher_absences a
              JOIN schools sc ON sc.id = a.school_id
              JOIN sessions s ON s.school_id = a.school_id AND s.session_date = $1
              JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id
              JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id
              LEFT JOIN cover_decisions d ON d.school_id = s.school_id AND d.session_id = s.id
                                         AND d.absence_id = a.id AND d.superseded_at IS NULL
             WHERE a.school_id = (SELECT app.current_school_id()) AND a.status <> 'withdrawn'
               AND tstzrange(a.starts_at, a.ends_at)
                   && tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone,
                                (s.session_date + s.end_time) AT TIME ZONE sc.timezone)
               AND ((tr.staff_id = a.staff_id AND s.status IN ('scheduled', 'changed')) OR d.id IS NOT NULL)
               AND (d.id IS NULL OR d.kind::text = 'uncovered'))";

fn sql() -> String {
    let reach = crate::inbox::notice_reach_ctes();
    let marks = crate::registers::TODAY_MARKS_CTE;
    let contracts = crate::staff::CONTRACTS_ENDING_CTE;
    let attention = crate::search::ATTENTION;
    let outstanding = outstanding_cte();
    let uncovered = UNCOVERED_CTE;
    format!(
        "{reach}, {marks}, {contracts},
        {outstanding},
        applicants AS (
            SELECT coalesce(p.name_ar, p.name_latin) AS name, a.unverified_phone OR a.unverified_link AS unverified
              FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
              {attention}
             WHERE s.school_id = (SELECT app.current_school_id()) AND s.status = 'applicant'),
        {uncovered},
        day_sessions AS (
            SELECT s.id, s.group_id, s.start_time, s.end_time, g.label, rm.name AS room, coalesce(tp.name_ar, tp.name_latin) AS teacher,
                   (s.session_date + s.end_time) AT TIME ZONE sc.timezone <= $2 AS done, s.status = 'cancelled' AS cancelled
              FROM sessions s JOIN schools sc ON sc.id = s.school_id
              JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id
              LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id
              LEFT JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id
              LEFT JOIN staff st ON st.school_id = s.school_id AND st.id = tr.staff_id
              LEFT JOIN persons tp ON tp.school_id = st.school_id AND tp.id = st.person_id
             WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date = $1
               AND (s.status IN ('scheduled', 'changed', 'taught')
                    OR s.status = 'cancelled' AND s.cancel_reason NOT IN ('holiday', 'closure'))),
        -- What is held today: the done count and the timeline leave cancelled lessons out.
        held AS (SELECT * FROM day_sessions WHERE NOT cancelled),
        group_tiles AS (
            SELECT g.id, g.label, g.capacity::bigint AS capacity,
                   (SELECT count(*) FROM group_enrolments e
                      JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled'
                     WHERE e.school_id = g.school_id AND e.group_id = g.id
                       AND e.starts_on <= $1 AND (e.ends_on IS NULL OR $1 < e.ends_on)) AS enrolled,
                   (SELECT coalesce(p.name_ar, p.name_latin) FROM teaching_assignments a
                      JOIN staff sf ON sf.school_id = a.school_id AND sf.id = a.staff_id
                      JOIN persons p ON p.school_id = sf.school_id AND p.id = sf.person_id
                     WHERE a.school_id = g.school_id AND a.group_id = g.id
                       AND a.starts_on <= $1 AND (a.ends_on IS NULL OR $1 < a.ends_on)
                     ORDER BY a.starts_on, a.id LIMIT 1) AS teacher
              FROM groups g
             WHERE g.school_id = (SELECT app.current_school_id()) AND g.archived_at IS NULL
               AND g.active_from <= $1 AND $1 < g.active_until)
        SELECT
            (SELECT count(*) FROM outstanding),
            (SELECT json_build_object('group', label, 'date', register_date, 'start', to_char(start_time, 'HH24:MI'), 'end', to_char(end_time, 'HH24:MI'), 'session', session_id)
               FROM outstanding ORDER BY register_date, start_time, label LIMIT 1),
            (SELECT count(*) FROM applicants),
            (SELECT coalesce(json_agg(name), '[]') FROM (SELECT name FROM applicants ORDER BY name LIMIT 3) x),
            (SELECT count(*) FILTER (WHERE unverified) FROM applicants),
            (SELECT count(*) FROM uncovered),
            m.present, m.absent, m.late, m.excused, te.expected,
            nr.id, nr.published_at, nr.archived, nr.body, nr.families, nr.opened,
            (SELECT coalesce(json_agg(json_build_object('id', id, 'name', name, 'kind', kind, 'ends_on', ends_on) ORDER BY ends_on, name), '[]')
               FROM (SELECT * FROM contracts_ending ORDER BY ends_on, name LIMIT {rows}) x),
            (SELECT count(*) FROM contracts_ending),
            (SELECT count(*) FROM held WHERE done),
            (SELECT coalesce(json_agg(label ORDER BY label), '[]') FROM (SELECT DISTINCT label FROM held WHERE done) x),
            (SELECT coalesce(json_agg(json_build_object('id', id, 'start', to_char(start_time, 'HH24:MI'), 'end', to_char(end_time, 'HH24:MI'),
                     'group', label, 'group_id', group_id, 'cancelled', cancelled, 'room', room, 'teacher', teacher) ORDER BY start_time, label), '[]')
               FROM (SELECT * FROM held WHERE NOT done ORDER BY start_time, label LIMIT {rows}) x),
            (SELECT count(*) FROM held WHERE NOT done),
            (SELECT coalesce(json_agg(json_build_object('id', id, 'label', label, 'teacher', teacher, 'enrolled', enrolled, 'capacity', capacity) ORDER BY label), '[]')
               FROM (SELECT * FROM group_tiles ORDER BY label LIMIT {tiles}) x),
            (SELECT count(*) FROM group_tiles),
            (SELECT coalesce(sum(enrolled), 0)::bigint FROM group_tiles),
            (SELECT coalesce(sum(capacity), 0)::bigint FROM group_tiles),
            (SELECT count(*) FROM group_tiles WHERE capacity IS NOT NULL AND enrolled >= capacity),
            (SELECT json_build_object('group', label, 'start', to_char(start_time, 'HH24:MI'), 'end', to_char(end_time, 'HH24:MI'))
               FROM uncovered ORDER BY start_time, label LIMIT 1),
            (SELECT coalesce(json_agg(json_build_object('id', id, 'start', to_char(start_time, 'HH24:MI'), 'end', to_char(end_time, 'HH24:MI'),
                     'group', label, 'group_id', group_id, 'cancelled', cancelled, 'room', room, 'teacher', teacher) ORDER BY start_time, label), '[]')
               FROM (SELECT * FROM day_sessions ORDER BY start_time, label LIMIT {day_rows}) x),
            (SELECT count(*) FROM day_sessions),
            {absent}
          FROM today_marks m CROSS JOIN today_expected te LEFT JOIN notice_reach nr ON true",
        absent = crate::menu::absent_to_call(),
        rows = BLOCK_ROWS,
        day_rows = DAY_ROWS,
        tiles = GROUP_TILES,
    )
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn list<T>(v: Value, f: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>> {
    v.as_array()
        .ok_or_else(|| Error::Data("office home: a list is not an array".into()))?
        .iter()
        .map(|x| f(x).ok_or_else(|| Error::Data(format!("office home: unexpected item {x}"))))
        .collect()
}

fn day_session(v: &Value) -> Option<DaySession> {
    Some(DaySession {
        id: text(v, "id")?.parse().ok()?,
        group_id: text(v, "group_id")?.parse().ok()?,
        cancelled: v.get("cancelled")?.as_bool()?,
        start: text(v, "start")?,
        end: text(v, "end")?,
        group: text(v, "group")?,
        room: text(v, "room"),
        teacher: text(v, "teacher"),
    })
}

fn date(v: &Value, key: &str) -> Option<NaiveDate> {
    text(v, key).and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok())
}

/// The office home of the request's school, at `now` (its school date `today`), in one statement.
pub async fn office(req: &Request<'_>, today: NaiveDate, now: DateTime<Utc>) -> Result<OfficeHome> {
    let window = CONTRACTS_WINDOW_DAYS;
    let rows = req
        .tx
        .query_typed(&sql(), &[(&today, Type::DATE), (&now, Type::TIMESTAMPTZ), (&window, Type::INT4)])
        .await?;
    let r = &rows[0];
    let oldest: Option<Value> = r.try_get(1)?;
    let first_uncovered: Option<Value> = r.try_get(28)?;
    Ok(OfficeHome {
        outstanding: r.try_get(0)?,
        oldest_outstanding: oldest.and_then(|v| {
            Some(RegisterRef { group: text(&v, "group")?, date: date(&v, "date")?, start: text(&v, "start")?, end: text(&v, "end")?, session_id: text(&v, "session")?.parse().ok()? })
        }),
        applicants: r.try_get(2)?,
        applicant_names: list(r.try_get(3)?, |v| v.as_str().map(str::to_string))?,
        applicants_unverified: r.try_get(4)?,
        uncovered: r.try_get(5)?,
        first_uncovered: first_uncovered.and_then(|v| Some(SessionRef { group: text(&v, "group")?, start: text(&v, "start")?, end: text(&v, "end")? })),
        marks: TodayMarks { present: r.try_get(6)?, absent: r.try_get(7)?, late: r.try_get(8)?, excused: r.try_get(9)?, expected: r.try_get(10)? },
        reach: NoticeReach::from_row(r, 11)?,
        contracts: list(r.try_get(17)?, |v| {
            Some(ContractEnd {
                staff_id: text(v, "id")?.parse().ok()?,
                name: text(v, "name")?,
                kind: text(v, "kind")?,
                ends_on: date(v, "ends_on")?,
            })
        })?,
        contracts_total: r.try_get(18)?,
        done: r.try_get(19)?,
        done_groups: list(r.try_get(20)?, |v| v.as_str().map(str::to_string))?,
        upcoming: list(r.try_get(21)?, day_session)?,
        upcoming_total: r.try_get(22)?,
        groups: list(r.try_get(23)?, |v| {
            Some(GroupTile {
                id: text(v, "id")?.parse().ok()?,
                label: text(v, "label")?,
                teacher: text(v, "teacher"),
                enrolled: v.get("enrolled")?.as_i64()?,
                capacity: v.get("capacity").and_then(Value::as_i64),
            })
        })?,
        groups_total: r.try_get(24)?,
        seats_taken: r.try_get(25)?,
        seats_total: r.try_get(26)?,
        groups_full: r.try_get(27)?,
        day: list(r.try_get(29)?, day_session)?,
        day_total: r.try_get(30)?,
        absent_to_contact: r.try_get(31)?,
    })
}
