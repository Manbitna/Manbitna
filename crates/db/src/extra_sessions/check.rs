//! The availability check in one round trip (FR-011 to FR-014; research R4).
//!
//! [`run`] calls `app.extra_session_check` (security invoker: row-level security keeps it in the school)
//! together with the names the lines need. It returns the office's words; `domain::extra_sessions::check`
//! redacts them for a teacher. [`teacher_choices`] is the office's picker: every staff member active on
//! the date, free ones first, the others with why they are not free.

use chrono::{Datelike, NaiveDate, NaiveTime};
use domain::extra_sessions::check::Finding;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::staff::directory::TEACHING;
use crate::timetable::name_of;

/// What is checked.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    /// The session itself, when an edit is checked.
    pub ignore: Option<Uuid>,
}

/// The findings, with the names of what the form chose.
#[derive(Clone, Debug, Default)]
pub struct Checked {
    pub findings: Vec<Finding>,
    pub group_label: String,
    pub room_name: Option<String>,
    pub teacher_name: Option<String>,
}

impl Checked {
    pub fn blocked(&self) -> bool {
        self.findings.iter().any(|f| f.severity == "block")
    }
}

/// Runs the check. An unknown group answers no row of names and no finding.
pub async fn run(tx: &impl GenericClient, input: &Input) -> Result<Checked> {
    let rows = tx
        .query_typed(
            "SELECT n.group_label, n.room_name, n.ar, n.latin, c.kind, c.severity, c.ref_id, c.name, c.detail \
               FROM (SELECT (SELECT label FROM groups WHERE id = $1) AS group_label, \
                            (SELECT name FROM rooms WHERE id = $6) AS room_name, \
                            (SELECT p.name_ar FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = $5) AS ar, \
                            (SELECT p.name_latin FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = $5) AS latin) n \
               LEFT JOIN LATERAL app.extra_session_check($1, $2, $3, $4, $5, $6, $7) c ON true",
            &[
                (&input.group_id, Type::UUID),
                (&input.date, Type::DATE),
                (&input.start, Type::TIME),
                (&input.end, Type::TIME),
                (&input.teacher_id, Type::UUID),
                (&input.room_id, Type::UUID),
                (&input.ignore, Type::UUID),
            ],
        )
        .await?;
    let mut out = Checked::default();
    for (i, r) in rows.iter().enumerate() {
        if i == 0 {
            out.group_label = r.try_get::<_, Option<String>>(0)?.unwrap_or_default();
            out.room_name = r.try_get(1)?;
            let (ar, latin): (Option<String>, Option<String>) = (r.try_get(2)?, r.try_get(3)?);
            if ar.is_some() || latin.is_some() {
                out.teacher_name = Some(name_of(ar, latin));
            }
        }
        if let Some(kind) = r.try_get::<_, Option<String>>(4)? {
            out.findings.push(Finding {
                kind,
                severity: r.try_get::<_, Option<String>>(5)?.unwrap_or_default(),
                ref_id: r.try_get(6)?,
                name: r.try_get(7)?,
                detail: r.try_get(8)?,
            });
        }
    }
    Ok(out)
}

/// One teacher of the office's picker (FR-014).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeacherChoice {
    pub staff_id: Uuid,
    pub name: String,
    pub free: bool,
    /// `busy` (another session) or `availability` (outside declared hours); `None` when free.
    pub why_not: Option<&'static str>,
    /// A teacher (018 FR-002), before the school's other employees (003 FR-026).
    pub teaching: bool,
    /// Assigned to the group on the date: the picker's preselection.
    pub group_teacher: bool,
}

/// Every staff member active on the date: teachers first, free ones before the others, each by name.
pub async fn teacher_choices(tx: &impl GenericClient, group: Option<Uuid>, on: NaiveDate, start: NaiveTime, end: NaiveTime, ignore: Option<Uuid>) -> Result<Vec<TeacherChoice>> {
    let weekday = on.weekday().number_from_monday() as i16;
    let rows = tx
        .query_typed(
            &format!("SELECT s.id, pn.name_ar, pn.name_latin, \
                    EXISTS (SELECT 1 FROM sessions se \
                              LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = se.school_id AND tor.session_id = se.id \
                             WHERE (se.teacher_id = s.id OR tor.staff_id = s.id) AND se.session_date = $1 \
                               AND se.status IN ('scheduled', 'changed', 'taught') AND se.id IS DISTINCT FROM $5 \
                               AND se.start_time < $3 AND $2 < se.end_time) AS busy, \
                    (EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = s.id AND av.removed_at IS NULL) \
                     AND NOT EXISTS (SELECT 1 FROM staff_availability av WHERE av.staff_id = s.id AND av.removed_at IS NULL \
                                       AND av.weekday = $4 AND av.start_time <= $2 AND $3 <= av.end_time)) AS outside, \
                    ({TEACHING}), \
                    EXISTS (SELECT 1 FROM teaching_assignments a WHERE a.school_id = s.school_id AND a.staff_id = s.id AND a.group_id = $6 \
                               AND a.starts_on <= $1 AND (a.ends_on IS NULL OR $1 < a.ends_on)) \
               FROM staff s \
               JOIN persons pn ON pn.school_id = s.school_id AND pn.id = s.person_id \
              WHERE s.starts_on <= $1 AND (s.ends_on IS NULL OR $1 < s.ends_on) \
              ORDER BY pn.name_search, s.id"),
            &[(&on, Type::DATE), (&start, Type::TIME), (&end, Type::TIME), (&weekday, Type::INT2), (&ignore, Type::UUID), (&group, Type::UUID)],
        )
        .await?;
    let mut out: Vec<TeacherChoice> = rows
        .iter()
        .map(|r| {
            let busy: bool = r.try_get(3)?;
            let outside: bool = r.try_get(4)?;
            let why_not = if busy { Some("busy") } else if outside { Some("availability") } else { None };
            Ok(TeacherChoice { staff_id: r.try_get(0)?, name: name_of(r.try_get(1)?, r.try_get(2)?), free: why_not.is_none(), why_not, teaching: r.try_get(5)?, group_teacher: r.try_get(6)? })
        })
        .collect::<Result<_>>()?;
    out.sort_by_key(|t| (!t.teaching, !t.free));
    Ok(out)
}
