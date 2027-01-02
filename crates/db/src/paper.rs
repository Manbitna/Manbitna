//! Teachers on paper (061; data-model.md): sheets, what happened to them and who works on paper.
//! Insert-only. The caller has already asked the policy.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::paper::{Event, Kind};
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::{Error, Result};

pub mod actions {
    pub const MODE_SET: &str = "paper_mode_set";
    pub const PRINTED: &str = "paper_sheets_printed";
    pub const RETURNED: &str = "paper_returned";
    pub const ENTERED: &str = "paper_entered";
    pub const CHOICES_CHANGED: &str = "paper_choices_changed";
}

/// A teacher of the school and how they work.
#[derive(Clone, Debug)]
pub struct Teacher {
    pub staff_id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    pub on_paper: bool,
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub id: Uuid,
    pub number: i32,
    pub kind: Kind,
    pub layout: i16,
    pub staff_id: Uuid,
    pub person_id: Uuid,
    pub teacher: String,
    pub group_id: Option<Uuid>,
    pub group_label: String,
    pub session_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub content: Value,
    pub events: Vec<Event>,
}

pub struct NewSheet<'a> {
    pub id: Uuid,
    pub kind: Kind,
    pub staff_id: Uuid,
    pub group_id: Option<Uuid>,
    pub session_id: Option<Uuid>,
    pub term_id: Option<Uuid>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub content: &'a Value,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    pub id: Option<Uuid>,
    pub number: Option<i32>,
    pub staff: Option<Uuid>,
    /// Periods that touch this day or later.
    pub from: Option<NaiveDate>,
    pub starts_on: Option<NaiveDate>,
}

/// One session a teacher takes, and where its register stands.
#[derive(Clone, Debug)]
pub struct Session {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// Scheduled, changed or taught; otherwise the column is closed.
    pub held: bool,
    pub submitted: bool,
    /// Who actually takes it: the substitute of a covered session.
    pub staff_id: Uuid,
    /// The substitute takes this session only (FR-037).
    pub cover: bool,
    /// Its end has passed, school time.
    pub over: bool,
}

/// A pupil's stay in a group.
#[derive(Clone, Debug)]
pub struct Enrolment {
    pub group_id: Uuid,
    pub student_id: Uuid,
    pub name: String,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
}

impl Enrolment {
    pub fn on(&self, day: NaiveDate) -> bool {
        self.starts_on <= day && self.ends_on.is_none_or(|end| day < end)
    }
}

const NAME: &str = "coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, '')";

/// Everyone with a teacher's staff record that has not ended, by name.
pub async fn teachers(tx: &impl GenericClient, on: NaiveDate) -> Result<Vec<Teacher>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT s.id, s.person_id, {NAME}, coalesce(w.on_paper, false) \
                   FROM staff s \
                   JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                   LEFT JOIN LATERAL (SELECT m.on_paper FROM staff_work_marks m \
                         WHERE m.school_id = s.school_id AND m.person_id = s.person_id \
                         ORDER BY m.set_at DESC, m.id DESC LIMIT 1) w ON true \
                  WHERE (s.ends_on IS NULL OR $1 < s.ends_on) \
                    AND EXISTS (SELECT FROM teaching_assignments ta WHERE ta.school_id = s.school_id AND ta.staff_id = s.id) \
                  ORDER BY 3, 1"
            ),
            &[(&on, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| Ok(Teacher { staff_id: r.try_get(0)?, person_id: r.try_get(1)?, name: r.try_get(2)?, on_paper: r.try_get(3)? }))
        .collect()
}

pub async fn on_paper(tx: &impl GenericClient, person: Uuid) -> Result<bool> {
    let rows = tx
        .query_typed(
            "SELECT on_paper FROM staff_work_marks WHERE person_id = $1 ORDER BY set_at DESC, id DESC LIMIT 1",
            &[(&person, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.unwrap_or(false))
}

/// Sets how a teacher works and audits it (FR-001). Setting the same again writes nothing.
pub async fn set_work(req: &Request<'_>, id: Uuid, person: Uuid, paper: bool) -> Result<()> {
    if on_paper(&req.tx, person).await? == paper {
        return Ok(());
    }
    req.tx
        .execute_typed(
            "INSERT INTO staff_work_marks (id, school_id, person_id, on_paper, set_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4)",
            &[(&id, Type::UUID), (&person, Type::UUID), (&paper, Type::BOOL), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let event = AuditEvent::new(actions::MODE_SET, "person", person).change("on_paper", json!(!paper), json!(paper));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// Two sheets that are copies of one piece of work: `o` against `h` (FR-052).
const SAME: &str = "o.kind = h.kind AND o.staff_id = h.staff_id AND o.starts_on = h.starts_on AND o.group_id IS NOT DISTINCT FROM h.group_id \
                    AND o.session_id IS NOT DISTINCT FROM h.session_id AND o.term_id IS NOT DISTINCT FROM h.term_id";

/// Without an id or a number, only the newest copy of each.
pub async fn sheets(tx: &impl GenericClient, filter: Filter) -> Result<Vec<Sheet>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT h.id, h.number, h.kind, h.layout, h.staff_id, s.person_id, {NAME}, h.group_id, coalesce(g.label, ''), \
                        h.session_id, h.term_id, h.starts_on, h.ends_on, h.content, \
                        coalesce((SELECT jsonb_agg(jsonb_build_array(e.kind, e.page) ORDER BY e.at, e.id) FROM paper_sheet_events e \
                                    JOIN paper_sheets o ON o.school_id = e.school_id AND o.id = e.sheet_id \
                                   WHERE o.school_id = h.school_id AND {SAME} AND (o.content->'students') @> (h.content->'students')), '[]'::jsonb) \
                   FROM paper_sheets h \
                   JOIN staff s ON s.school_id = h.school_id AND s.id = h.staff_id \
                   JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                   LEFT JOIN groups g ON g.school_id = h.school_id AND g.id = h.group_id \
                  WHERE ($1::uuid IS NULL OR h.id = $1) AND ($2::int IS NULL OR h.number = $2) \
                    AND ($3::uuid IS NULL OR h.staff_id = $3) AND ($4::date IS NULL OR h.ends_on >= $4) \
                    AND ($5::date IS NULL OR h.starts_on = $5) \
                    AND ($1::uuid IS NOT NULL OR $2::int IS NOT NULL OR NOT EXISTS (SELECT FROM paper_sheets o \
                          WHERE o.school_id = h.school_id AND {SAME} AND o.number > h.number)) \
                  ORDER BY h.number DESC LIMIT 500"
            ),
            &[
                (&filter.id, Type::UUID),
                (&filter.number, Type::INT4),
                (&filter.staff, Type::UUID),
                (&filter.from, Type::DATE),
                (&filter.starts_on, Type::DATE),
            ],
        )
        .await?;
    rows.iter().map(sheet_of).collect()
}

fn sheet_of(r: &Row) -> Result<Sheet> {
    let events: Value = r.try_get(14)?;
    let events = events
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            Some(match e[0].as_str()? {
                "printed" => Event::Printed,
                "returned" => Event::Returned(u8::try_from(e[1].as_u64()?).ok()?),
                "return_undone" => Event::ReturnUndone,
                "entered" => Event::Entered,
                "finished" => Event::Finished,
                _ => return None,
            })
        })
        .collect();
    let kind: String = r.try_get(2)?;
    Ok(Sheet {
        id: r.try_get(0)?,
        number: r.try_get(1)?,
        kind: Kind::parse(&kind).ok_or_else(|| Error::Data("unknown sheet kind".into()))?,
        layout: r.try_get(3)?,
        staff_id: r.try_get(4)?,
        person_id: r.try_get(5)?,
        teacher: r.try_get(6)?,
        group_id: r.try_get(7)?,
        group_label: r.try_get(8)?,
        session_id: r.try_get(9)?,
        term_id: r.try_get(10)?,
        starts_on: r.try_get(11)?,
        ends_on: r.try_get(12)?,
        content: r.try_get(13)?,
        events,
    })
}

/// A new sheet with the next number of the school (research R3).
pub async fn create(req: &Request<'_>, new: &NewSheet<'_>) -> Result<i32> {
    req.tx
        .execute_typed("SELECT pg_advisory_xact_lock(hashtextextended((SELECT app.current_school_id())::text, 59))", &[])
        .await?;
    let row = req
        .tx
        .query_typed(
            "INSERT INTO paper_sheets (id, school_id, number, kind, layout, staff_id, group_id, session_id, term_id, \
                                       starts_on, ends_on, content, created_by) \
             SELECT $1, (SELECT app.current_school_id()), coalesce(max(number), 0) + 1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11 \
               FROM paper_sheets \
             RETURNING number",
            &[
                (&new.id, Type::UUID),
                (&new.kind.as_str(), Type::TEXT),
                (&i16::from(domain::paper::LAYOUT), Type::INT2),
                (&new.staff_id, Type::UUID),
                (&new.group_id, Type::UUID),
                (&new.session_id, Type::UUID),
                (&new.term_id, Type::UUID),
                (&new.starts_on, Type::DATE),
                (&new.ends_on, Type::DATE),
                (new.content, Type::JSONB),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(row.first().ok_or_else(|| Error::Data("no sheet number".into()))?.try_get(0)?)
}

/// Appends the same event to several sheets, in one statement.
pub async fn record(req: &Request<'_>, events: &[(Uuid, Uuid, Event)]) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    let mut ids = Vec::with_capacity(events.len());
    let mut sheets = Vec::with_capacity(events.len());
    let mut kinds = Vec::with_capacity(events.len());
    let mut pages: Vec<Option<i16>> = Vec::with_capacity(events.len());
    for (id, sheet, event) in events {
        ids.push(*id);
        sheets.push(*sheet);
        let (kind, page) = match event {
            Event::Printed => ("printed", None),
            Event::Returned(page) => ("returned", Some(i16::from(*page))),
            Event::ReturnUndone => ("return_undone", None),
            Event::Entered => ("entered", None),
            Event::Finished => ("finished", None),
        };
        kinds.push(kind);
        pages.push(page);
    }
    req.tx
        .execute_typed(
            "INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, page, actor_membership_id) \
             SELECT t.id, (SELECT app.current_school_id()), t.sheet, t.kind, t.page, $5 \
               FROM unnest($1, $2, $3, $4) AS t (id, sheet, kind, page)",
            &[
                (&ids, Type::UUID_ARRAY),
                (&sheets, Type::UUID_ARRAY),
                (&kinds, Type::TEXT_ARRAY),
                (&pages, Type::INT2_ARRAY),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

/// Appends an `entered` event recording whether the entry came from a photo reading (060 FR-024).
pub async fn record_entered(req: &Request<'_>, id: Uuid, sheet: Uuid, from_photo: bool) -> Result<()> {
    req.tx
        .execute_typed(
            "INSERT INTO paper_sheet_events (id, school_id, sheet_id, kind, page, from_photo, actor_membership_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, 'entered', NULL, $3, $4)",
            &[(&id, Type::UUID), (&sheet, Type::UUID), (&from_photo, Type::BOOL), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// Held until the transaction ends, so a sheet is typed by one request at a time.
pub async fn lock(req: &Request<'_>, sheet: Uuid) -> Result<()> {
    req.tx.query_typed("SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 61))", &[(&sheet, Type::UUID)]).await?;
    Ok(())
}

pub async fn audit_sheet(req: &Request<'_>, action: &'static str, sheet: Uuid, number: i32) -> Result<()> {
    let event = AuditEvent::new(action, "paper_sheet", sheet).change("number", Value::Null, json!(number));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

pub async fn audit_entered(req: &Request<'_>, sheet: Uuid, number: i32, from_photo: bool) -> Result<()> {
    let event = AuditEvent::new(actions::ENTERED, "paper_sheet", sheet)
        .change("number", Value::Null, json!(number))
        .change("from_photo", Value::Null, json!(from_photo));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// The sessions of a period: those of one teacher, or those named.
pub async fn sessions(
    tx: &impl GenericClient,
    teacher: Option<Uuid>,
    ids: Option<&[Uuid]>,
    from: NaiveDate,
    to: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Vec<Session>> {
    let rows = tx
        .query_typed(
            "SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, \
                    s.status::text IN ('scheduled', 'changed', 'taught'), coalesce(r.status::text = 'submitted', false), \
                    sor.staff_id, sor.source = 'cover', \
                    ((s.session_date + s.end_time) AT TIME ZONE sc.timezone) <= $5 \
               FROM sessions s \
               JOIN schools sc ON sc.id = s.school_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
               LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
              WHERE s.status <> 'withdrawn' AND ($1::uuid IS NULL OR sor.staff_id = $1) \
                AND CASE WHEN $2::uuid[] IS NULL THEN s.session_date BETWEEN $3 AND $4 \
                         ELSE s.id = ANY($2) END \
              ORDER BY s.session_date, s.start_time, s.id",
            &[
                (&teacher, Type::UUID),
                (&ids, Type::UUID_ARRAY),
                (&from, Type::DATE),
                (&to, Type::DATE),
                (&now, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Session {
                id: r.try_get(0)?,
                group_id: r.try_get(1)?,
                group_label: r.try_get(2)?,
                date: r.try_get(3)?,
                start: r.try_get(4)?,
                end: r.try_get(5)?,
                held: r.try_get(6)?,
                submitted: r.try_get(7)?,
                staff_id: r.try_get(8)?,
                cover: r.try_get(9)?,
                over: r.try_get(10)?,
            })
        })
        .collect()
}

/// The classes of these teachers, and whether anyone in them already has a unit or a recitation:
/// the memorisation sheets offered ticked.
pub async fn classes(tx: &impl GenericClient, staff: &[Uuid], on: NaiveDate) -> Result<Vec<(Uuid, String, bool)>> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT g.id, g.label, EXISTS (SELECT FROM group_enrolments e \
                    WHERE e.school_id = g.school_id AND e.group_id = g.id AND e.ends_on IS NULL \
                      AND (EXISTS (SELECT FROM progress_preferences p WHERE p.school_id = e.school_id AND p.student_id = e.student_id) \
                        OR EXISTS (SELECT FROM progress_lessons l WHERE l.school_id = e.school_id AND l.student_id = e.student_id))) \
               FROM teaching_assignments ta \
               JOIN groups g ON g.school_id = ta.school_id AND g.id = ta.group_id \
              WHERE ta.staff_id = ANY($1) AND (ta.ends_on IS NULL OR $2 < ta.ends_on) \
              ORDER BY 2, 1",
            &[(&staff, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?))).collect()
}

/// [`classes`] told apart by teacher, for the teachers tab and its print dialogs (068):
/// `(staff, group, label, ticked)`, in one query however many teachers.
pub async fn teacher_classes(tx: &impl GenericClient, staff: &[Uuid], on: NaiveDate) -> Result<Vec<(Uuid, Uuid, String, bool)>> {
    let rows = tx
        .query_typed(
            "SELECT DISTINCT ta.staff_id, g.id, g.label, EXISTS (SELECT FROM group_enrolments e \
                    WHERE e.school_id = g.school_id AND e.group_id = g.id AND e.ends_on IS NULL \
                      AND (EXISTS (SELECT FROM progress_preferences p WHERE p.school_id = e.school_id AND p.student_id = e.student_id) \
                        OR EXISTS (SELECT FROM progress_lessons l WHERE l.school_id = e.school_id AND l.student_id = e.student_id))) \
               FROM teaching_assignments ta \
               JOIN groups g ON g.school_id = ta.school_id AND g.id = ta.group_id \
              WHERE ta.staff_id = ANY($1) AND (ta.ends_on IS NULL OR $2 < ta.ends_on) \
              ORDER BY 3, 2",
            &[(&staff, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?, r.try_get(3)?))).collect()
}

/// The sessions that expect a register in a period, and whether each is a whole day's (004 FR-019).
pub async fn expected(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> Result<Vec<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT session_id FROM app.expected_registers($1, $2 + 1)",
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    Ok(rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<_, _>>()?)
}

/// Every stay of the enrolled pupils of these groups that touches the period, by name.
pub async fn enrolments(tx: &impl GenericClient, groups: &[Uuid], from: NaiveDate, to: NaiveDate) -> Result<Vec<Enrolment>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT e.group_id, st.id, {NAME}, e.starts_on, e.ends_on \
                   FROM group_enrolments e \
                   JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
                   JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
                  WHERE e.group_id = ANY($1) AND e.starts_on <= $3 AND (e.ends_on IS NULL OR $2 < e.ends_on) \
                  ORDER BY 3, 2"
            ),
            &[(&groups, Type::UUID_ARRAY), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Enrolment {
                group_id: r.try_get(0)?,
                student_id: r.try_get(1)?,
                name: r.try_get(2)?,
                starts_on: r.try_get(3)?,
                ends_on: r.try_get(4)?,
            })
        })
        .collect()
}

/// The school's nine end-of-term choice labels; falls back to the built-in defaults if none saved.
pub async fn choices(tx: &impl GenericClient) -> Result<[String; 9]> {
    let rows = tx
        .query_typed("SELECT labels FROM paper_choices ORDER BY recorded_at DESC, id DESC LIMIT 1", &[])
        .await?;
    if let Some(row) = rows.first() {
        let labels: Vec<String> = row.try_get(0)?;
        if let Ok(arr) = <[String; 9]>::try_from(labels) {
            return Ok(arr);
        }
    }
    Ok(domain::paper::DEFAULT_CHOICES.map(String::from))
}

/// Saves the school's nine end-of-term choice labels and audits the change. Identical labels write nothing.
pub async fn set_choices(req: &Request<'_>, id: Uuid, labels: &[String; 9]) -> Result<()> {
    req.tx
        .execute_typed("SELECT pg_advisory_xact_lock(hashtextextended((SELECT app.current_school_id())::text, 62))", &[])
        .await?;
    let old = choices(&req.tx).await?;
    if &old == labels {
        return Ok(());
    }
    let slice: Vec<String> = labels.iter().cloned().collect();
    req.tx
        .execute_typed(
            "INSERT INTO paper_choices (id, school_id, labels, actor_membership_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3)",
            &[(&id, Type::UUID), (&slice, Type::TEXT_ARRAY), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let event = AuditEvent::new(actions::CHOICES_CHANGED, "paper_choices", req.actor.school_id).change("labels", json!(old), json!(labels));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}

/// Whether `staff_id` is assigned to `group_id` on `on`.
pub async fn teacher_assigned_to_group(tx: &impl GenericClient, staff_id: Uuid, group_id: Uuid, on: NaiveDate) -> Result<bool> {
    let rows = tx
        .query_typed(
            "SELECT 1 FROM teaching_assignments \
              WHERE staff_id = $1 AND group_id = $2 AND starts_on <= $3 AND (ends_on IS NULL OR $3 < ends_on) \
              LIMIT 1",
            &[(&staff_id, Type::UUID), (&group_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    Ok(!rows.is_empty())
}
