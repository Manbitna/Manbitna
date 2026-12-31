//! The schedule reads (feature 003 US6 T110; FR-018 to FR-020; research R14): the teacher's own sessions,
//! a child's week for the family, the office's list and "today", and the sessions that need a teacher.
//! Feature 004 extends this file (cover, `absent_uncovered`) by replacing the view
//! `app.session_teacher_of_record`, which every read here goes through, so cover appears with no change.
//!
//! Each function is **one query** after `begin_request` (the hot reads stay at four round trips with the
//! `BEGIN`, `begin_request` and `COMMIT`): the family week folds its reach check (a guardian's current
//! link, or the student's own record) into that query and answers `None` when it does not hold, so nothing
//! of a child that is not theirs is ever read. Row-level security narrows every read to the school.
//!
//! What differs from the usual timetable is read from the slot the session follows
//! (`sessions.timetable_slot_id`): the usual room, time and teacher, so a page can show "الغرفة ٣ بدل ٢"
//! without keeping a copy of the original (research R5, FR-019).

use chrono::{NaiveDate, NaiveTime};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::name_of;
use crate::Result;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarShade {
    pub kind: String,
    pub name: String,
    pub programme: Option<String>,
    pub programme_id: Option<Uuid>,
}

#[derive(Clone, Debug, Default)]
pub struct CalendarDay {
    pub date: NaiveDate,
    pub rest: bool,
    pub teaching: bool,
    pub exceptions: Vec<CalendarShade>,
}

#[derive(Clone, Copy)]
pub enum CalendarViewer {
    Office,
    Teacher,
    Family { reach: Reach, student: Uuid },
    /// One subject's week (feature 019 research R3): only the programmes the subject meets in shade a day.
    /// The office may ask for any subject, a teacher for a group or a student. This read does not check
    /// reach: the caller has decided it in the same request before asking.
    Subject(Subject),
}

/// What a timetable is about (feature 019 data-model.md "Subject").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Group(Uuid),
    /// A staff record: the teacher of record of its sessions, its teaching assignments.
    Teacher(Uuid),
    Room(Uuid),
    Student(Uuid),
}

impl Subject {
    fn parts(self) -> (&'static str, Uuid) {
        match self {
            Subject::Group(id) => ("group", id),
            Subject::Teacher(id) => ("teacher", id),
            Subject::Room(id) => ("room", id),
            Subject::Student(id) => ("student", id),
        }
    }
}

/// One bounded read of the calendar visible through this request's relationships. A programme-specific
/// exception never escapes its audience, including weeks without materialised sessions.
pub async fn week_calendar(req: &crate::context::Request<'_>, viewer: CalendarViewer, from: NaiveDate, to: NaiveDate, group: Option<Uuid>) -> Result<Vec<CalendarDay>> {
    let office = matches!(req.actor.role, domain::Role::Director | domain::Role::Administrator);
    let (kind, subject) = match viewer {
        CalendarViewer::Subject(s) => {
            let (kind, id) = s.parts();
            (Some(kind), Some(id))
        }
        _ => (None, None),
    };
    let (role, student) = match viewer {
        CalendarViewer::Subject(Subject::Group(_) | Subject::Student(_)) if office || req.actor.role == domain::Role::Teacher => ("subject", None),
        CalendarViewer::Subject(_) if office => ("subject", None),
        CalendarViewer::Office if office => ("office", None),
        CalendarViewer::Teacher if req.actor.role == domain::Role::Teacher => ("teacher", None),
        CalendarViewer::Family { reach: Reach::Guardian, student } if req.actor.role == domain::Role::Guardian => ("guardian", Some(student)),
        CalendarViewer::Family { reach: Reach::Student, student } if req.actor.role == domain::Role::Student => ("student", Some(student)),
        _ => return Ok(Vec::new()),
    };
    let rows = req
        .tx
        .query_typed(
            "WITH dates AS (SELECT d::date AS day FROM generate_series($1::date, $2::date - 1, interval '1 day') d), \
         visible AS (SELECT d.day, p.id, p.name, p.teaching_days FROM dates d CROSS JOIN programmes p \
           WHERE p.school_id = (SELECT app.current_school_id()) AND ( \
             $3::text = 'office' \
             OR ($3 = 'subject' AND EXISTS ( \
               SELECT FROM groups g WHERE g.school_id = p.school_id AND g.programme_id = p.id AND ( \
                 ($8::text = 'group' AND g.id = $9) \
                 OR ($8 = 'student' AND EXISTS (SELECT FROM group_enrolments e WHERE e.school_id = g.school_id AND e.group_id = g.id \
                       AND e.student_id = $9 AND e.starts_on <= d.day AND (e.ends_on IS NULL OR d.day < e.ends_on))) \
                 OR ($8 = 'teacher' AND (EXISTS (SELECT FROM teaching_assignments a WHERE a.school_id = g.school_id AND a.group_id = g.id \
                       AND a.staff_id = $9 AND a.starts_on <= d.day AND (a.ends_on IS NULL OR d.day < a.ends_on)) \
                     OR EXISTS (SELECT FROM sessions s JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
                       WHERE s.school_id = g.school_id AND s.group_id = g.id AND s.session_date = d.day AND s.status <> 'withdrawn' AND sor.staff_id = $9))) \
                 OR ($8 = 'room' AND EXISTS (SELECT FROM sessions s WHERE s.school_id = g.school_id AND s.group_id = g.id \
                       AND s.session_date = d.day AND s.status <> 'withdrawn' AND s.room_id = $9))))) \
             OR EXISTS ( \
               SELECT FROM groups g WHERE g.school_id = p.school_id AND g.programme_id = p.id \
                 AND ($7::uuid IS NULL OR g.id = $7) AND ( \
                   ($3 = 'teacher' AND (EXISTS (SELECT FROM teaching_assignments a JOIN staff st ON st.school_id = a.school_id AND st.id = a.staff_id \
                      WHERE a.school_id = g.school_id AND a.group_id = g.id AND st.person_id = $4 \
                        AND a.starts_on <= d.day AND (a.ends_on IS NULL OR d.day < a.ends_on)) \
                     OR EXISTS (SELECT FROM sessions s JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
                       JOIN staff st ON st.school_id = sor.school_id AND st.id = sor.staff_id \
                       WHERE s.school_id = g.school_id AND s.group_id = g.id AND s.session_date = d.day AND s.status <> 'withdrawn' AND st.person_id = $4))) \
                   OR ($3 IN ('guardian', 'student') AND EXISTS (SELECT FROM group_enrolments e \
                       WHERE e.school_id = g.school_id AND e.group_id = g.id AND e.student_id = $5 AND e.starts_on <= d.day AND (e.ends_on IS NULL OR d.day < e.ends_on)) \
                     AND (($3 = 'student' AND EXISTS (SELECT FROM students st WHERE st.school_id = g.school_id AND st.id = $5 AND st.person_id = $4)) \
                       OR ($3 = 'guardian' AND EXISTS (SELECT FROM guardian_links l JOIN guardians gd ON gd.school_id = l.school_id AND gd.id = l.guardian_id \
                         WHERE l.school_id = g.school_id AND l.student_id = $5 AND gd.person_id = $4 AND l.starts_on <= $6 AND (l.ends_on IS NULL OR $6 < l.ends_on))))) \
                 )))) \
         SELECT d.day, EXTRACT(isodow FROM d.day)::smallint = ANY(sc.weekend_days), \
                COALESCE(EXTRACT(isodow FROM d.day)::smallint = ANY(v.teaching_days), \
                  NOT (EXTRACT(isodow FROM d.day)::smallint = ANY(sc.weekend_days))) AND v.id IS NOT NULL, \
                ce.kind::text, ce.label, CASE WHEN ce.programme_id IS NOT NULL THEN v.name END, ce.programme_id \
           FROM dates d JOIN schools sc ON sc.id = (SELECT app.current_school_id()) \
           LEFT JOIN visible v ON v.day = d.day LEFT JOIN calendar_exceptions ce ON ce.school_id = sc.id \
             AND ce.status = 'published' AND ce.starts_on <= d.day AND d.day < ce.ends_on \
             AND v.id IS NOT NULL AND (ce.programme_id IS NULL OR ce.programme_id = v.id) \
           ORDER BY d.day, v.id, ce.id",
            &[(&from, Type::DATE), (&to, Type::DATE), (&role, Type::TEXT), (&req.actor.person_id, Type::UUID), (&student, Type::UUID), (&req.actor.school.today, Type::DATE), (&group, Type::UUID), (&kind, Type::TEXT), (&subject, Type::UUID)],
        )
        .await?;
    let mut days: Vec<CalendarDay> = Vec::new();
    for r in rows {
        let date = r.try_get(0)?;
        if days.last().is_none_or(|d| d.date != date) {
            days.push(CalendarDay { date, rest: r.try_get(1)?, ..CalendarDay::default() });
        }
        let day = days.last_mut().expect("day inserted");
        day.teaching |= r.try_get::<_, bool>(2)?;
        if let Some(kind) = r.try_get::<_, Option<String>>(3)? {
            let shade = CalendarShade { kind, name: r.try_get(4)?, programme: r.try_get(5)?, programme_id: r.try_get(6)? };
            if !day.exceptions.contains(&shade) {
                day.exceptions.push(shade);
            }
        }
    }
    Ok(days)
}

/// A session as the schedule pages and the API show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// `scheduled`, `changed`, `cancelled` or `taught` (a withdrawn session is never read).
    pub status: String,
    /// `holiday`, `closure`, `office` or `teacher_absence`.
    pub cancel_reason: Option<String>,
    pub cancel_note: Option<String>,
    /// The label of the calendar exception behind a holiday or closure.
    pub holiday_label: Option<String>,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    /// The teacher of record (`app.session_teacher_of_record`).
    pub teacher_id: Option<Uuid>,
    pub teacher_name: Option<String>,
    /// An extra session (039: a one-off session with an `extra_sessions` row).
    pub extra: bool,
    /// 039: the extra session's type and note, when `extra`.
    pub extra_info: Option<ExtraInfo>,
    /// Whether a slot is behind the session, so that the usual values below mean something.
    pub has_slot: bool,
    pub usual_start: Option<NaiveTime>,
    pub usual_end: Option<NaiveTime>,
    pub usual_room_id: Option<Uuid>,
    pub usual_room_name: Option<String>,
    pub usual_teacher_id: Option<Uuid>,
    pub usual_teacher_name: Option<String>,
    /// `none`, `unassigned`, `teacher_ended` or `absent_uncovered` (FR-020; extended by 004 T073).
    pub needs_teacher: String,
    /// Scheduled or changed (or cancelled by the office, which a restore can lift), never locked, never taught: the
    /// office may still change it.
    pub editable: bool,
    /// True when the teacher of record comes from an active cover assignment (`source = 'cover'`, 004 T073).
    pub cover: bool,
    /// 066 FR-032c: the day the lesson was on before it moved; set by `timetable_changes::family::mark`.
    pub moved_from: Option<NaiveDate>,
}

/// 039: what the week views show of an extra session (FR-017).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraInfo {
    /// The default type's code (label from the catalogue) or `None` for a school's own type.
    pub type_key: Option<String>,
    /// The school's label, when renamed or added.
    pub type_label: Option<String>,
    pub note: Option<String>,
}

/// What differs from the usual timetable (FR-019), for the "changed" marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Room { usual: Option<String> },
    Time { usual_start: NaiveTime, usual_end: NaiveTime },
    Teacher { usual: Option<String> },
}

impl SessionView {
    /// The differences from the slot the session follows. Empty for an extra session, which has no usual.
    pub fn marks(&self) -> Vec<Mark> {
        let mut marks = Vec::new();
        if !self.has_slot {
            return marks;
        }
        if self.usual_room_id != self.room_id {
            marks.push(Mark::Room { usual: self.usual_room_name.clone() });
        }
        if let (Some(s), Some(e)) = (self.usual_start, self.usual_end)
            && (s, e) != (self.start, self.end)
        {
            marks.push(Mark::Time { usual_start: s, usual_end: e });
        }
        if self.usual_teacher_id != self.teacher_id {
            marks.push(Mark::Teacher { usual: self.usual_teacher_name.clone() });
        }
        marks
    }

    /// Cancelled by a holiday or a closure: families and teachers see a banner instead of a row.
    pub fn is_holiday(&self) -> bool {
        self.status == "cancelled" && matches!(self.cancel_reason.as_deref(), Some("holiday" | "closure"))
    }
}

const COLUMNS: &str = "s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, s.status::text, s.cancel_reason::text, s.cancel_note, \
        ce.label, s.room_id, rm.name, sor.staff_id, tp.name_ar, tp.name_latin, (xs.session_id IS NOT NULL), (sl.id IS NOT NULL), \
        sl.start_time, sl.end_time, sl.room_id, urm.name, sl.teacher_id, utp.name_ar, utp.name_latin, \
        CASE WHEN s.status NOT IN ('scheduled', 'changed') THEN 'none' \
             WHEN sor.staff_id IS NULL THEN 'unassigned' \
             WHEN ts.ends_on IS NOT NULL AND ts.ends_on <= s.session_date THEN 'teacher_ended' \
             WHEN EXISTS (SELECT 1 FROM teacher_absences ab JOIN schools sc ON sc.id = ab.school_id \
                           WHERE ab.school_id = s.school_id AND ab.staff_id = sor.staff_id AND ab.status = 'confirmed' \
                             AND tstzrange(ab.starts_at, ab.ends_at) \
                                 && tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                              (s.session_date + s.end_time) AT TIME ZONE sc.timezone)) \
             THEN 'absent_uncovered' \
             ELSE 'none' END AS needs, \
        ((s.status IN ('scheduled', 'changed') OR (s.status = 'cancelled' AND s.cancel_reason = 'office')) AND s.locked_at IS NULL AND s.taught_at IS NULL), \
        (sor.source = 'cover'), xt.default_key::text, xt.label, xs.note, \
        (sl.id IS NOT NULL AND (s.slot_date <> s.session_date OR EXISTS (SELECT 1 FROM timetable_changes tc WHERE tc.school_id = s.school_id \
              AND tc.scope = 'weekly' AND tc.action <> 'undo' AND tc.replaced @> jsonb_build_array(jsonb_build_object('key', s.slot_key))))) AS to_mark";

const FROM: &str = "sessions s \
        JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
        JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
        LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
        LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = sor.staff_id \
        LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
        LEFT JOIN timetable_slots sl ON sl.school_id = s.school_id AND sl.id = s.timetable_slot_id \
        LEFT JOIN rooms urm ON urm.school_id = sl.school_id AND urm.id = sl.room_id \
        LEFT JOIN staff uts ON uts.school_id = sl.school_id AND uts.id = sl.teacher_id \
        LEFT JOIN persons utp ON utp.school_id = uts.school_id AND utp.id = uts.person_id \
        LEFT JOIN calendar_exceptions ce ON ce.school_id = s.school_id AND ce.id = s.cancel_exception_id \
        LEFT JOIN extra_sessions xs ON xs.school_id = s.school_id AND xs.session_id = s.id \
        LEFT JOIN extra_session_types xt ON xt.school_id = xs.school_id AND xt.id = xs.type_id";

const ORDER: &str = "ORDER BY s.session_date, s.start_time, g.label, s.id";

/// 066 FR-032c. The lessons to look at are told by the week's own query, so a week with no change costs nothing
/// more. `o` is where `COLUMNS` starts in the rows.
async fn mark_moved(tx: &impl GenericClient, rows: &[tokio_postgres::Row], o: usize, views: &mut [SessionView]) -> Result<()> {
    let mut ids = Vec::new();
    for r in rows {
        if r.try_get::<_, Option<bool>>(o + 30)? == Some(true) {
            ids.push(r.try_get::<_, Uuid>(o)?);
        }
    }
    crate::timetable_changes::family::mark(tx, &ids, views).await
}

fn view_of(r: &tokio_postgres::Row) -> Result<SessionView> {
    Ok(SessionView {
        id: r.try_get(0)?,
        group_id: r.try_get(1)?,
        group_label: r.try_get(2)?,
        date: r.try_get(3)?,
        start: r.try_get(4)?,
        end: r.try_get(5)?,
        status: r.try_get(6)?,
        cancel_reason: r.try_get(7)?,
        cancel_note: r.try_get(8)?,
        holiday_label: r.try_get(9)?,
        room_id: r.try_get(10)?,
        room_name: r.try_get(11)?,
        teacher_id: r.try_get(12)?,
        teacher_name: {
            let name = name_of(r.try_get(13)?, r.try_get(14)?);
            if name.is_empty() { None } else { Some(name) }
        },
        extra: r.try_get(15)?,
        has_slot: r.try_get(16)?,
        usual_start: r.try_get(17)?,
        usual_end: r.try_get(18)?,
        usual_room_id: r.try_get(19)?,
        usual_room_name: r.try_get(20)?,
        usual_teacher_id: r.try_get(21)?,
        usual_teacher_name: {
            let name = name_of(r.try_get(22)?, r.try_get(23)?);
            if name.is_empty() { None } else { Some(name) }
        },
        needs_teacher: r.try_get(24)?,
        editable: r.try_get(25)?,
        cover: r.try_get(26)?,
        moved_from: None,
        extra_info: extra_info(r, 0)?,
    })
}

/// The office's filters of the session list.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub group_id: Option<Uuid>,
    /// The teacher of record.
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub status: Option<String>,
}

/// The sessions of `[from, to)` for the office: every status but `withdrawn`, holiday cancellations
/// included, narrowed by the filters.
pub async fn office_sessions(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, filter: &Filter) -> Result<Vec<SessionView>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS} FROM {FROM} \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date >= $1 AND s.session_date < $2 \
                    AND s.status <> 'withdrawn' \
                    AND ($3::uuid IS NULL OR s.group_id = $3) AND ($4::uuid IS NULL OR sor.staff_id = $4) \
                    AND ($5::uuid IS NULL OR s.room_id = $5) AND ($6::text IS NULL OR s.status::text = $6) \
                  {ORDER} LIMIT 500"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&filter.group_id, Type::UUID), (&filter.teacher_id, Type::UUID), (&filter.room_id, Type::UUID), (&filter.status, Type::TEXT)],
        )
        .await?;
    rows.iter().map(view_of).collect()
}

/// Slot id to session id over `[from, to)`: where a published slot's link leads (027 FR-007). Withdrawn
/// sessions and holiday or closure days have no page to open.
pub async fn slot_sessions(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, slots: &[Uuid]) -> Result<std::collections::HashMap<Uuid, Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT timetable_slot_id, id FROM sessions \
              WHERE school_id = (SELECT app.current_school_id()) AND session_date >= $1 AND session_date < $2 \
                AND timetable_slot_id = ANY($3) AND status <> 'withdrawn' \
                AND (cancel_reason IS NULL OR cancel_reason::text NOT IN ('holiday', 'closure'))",
            &[(&from, Type::DATE), (&to, Type::DATE), (&slots, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}

/// One session, for the office (any), as the API shows it.
pub async fn office_session(tx: &impl GenericClient, id: Uuid) -> Result<Option<SessionView>> {
    let rows = tx.query_typed(&format!("SELECT {COLUMNS} FROM {FROM} WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.status <> 'withdrawn'"), &[(&id, Type::UUID)]).await?;
    rows.first().map(view_of).transpose()
}

/// The sessions of the teacher whose person is `person_id` over `[from, to)`, through
/// `app.session_teacher_of_record` (so cover appears with no change once 004 replaces it), in time
/// order. Holiday cancellations are in the rows (`is_holiday`): the page shows them as a banner.
pub async fn teacher_sessions(tx: &impl GenericClient, person_id: Uuid, from: NaiveDate, to: NaiveDate) -> Result<Vec<SessionView>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS} FROM {FROM} \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date >= $1 AND s.session_date < $2 \
                    AND s.status <> 'withdrawn' \
                    AND sor.staff_id IN (SELECT st.id FROM staff st WHERE st.school_id = s.school_id AND st.person_id = $3) \
                  {ORDER}"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&person_id, Type::UUID)],
        )
        .await?;
    let mut views: Vec<SessionView> = rows.iter().map(view_of).collect::<Result<_>>()?;
    mark_moved(tx, &rows, 0, &mut views).await?;
    Ok(views)
}

/// How the reader reaches a child's schedule (decided by the access policy before the read): the office reads
/// any child of the school; a guardian needs a current link; a student needs the record to be their own; a
/// teacher needs the child, enrolled, on the roster of a group they teach (feature 019, the same rule as
/// `relationships::teacher::reaches_student`). Cover gives no reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Office,
    Guardian,
    Student,
    Teacher,
}

impl Reach {
    fn as_str(self) -> &'static str {
        match self {
            Reach::Office => "office",
            Reach::Guardian => "guardian",
            Reach::Student => "student",
            Reach::Teacher => "teacher",
        }
    }
}

/// A child's week for the family, with the holidays of those days apart.
#[derive(Clone, Debug, Default)]
pub struct FamilyWeek {
    /// The student's name, for the page title.
    pub student_name: String,
    /// Published sessions of the groups the student belongs to on each date, without the holiday
    /// cancellations.
    pub sessions: Vec<SessionView>,
    /// The holidays and closures of those days: `(kind, label, date)`.
    pub holidays: Vec<(String, String, NaiveDate)>,
}

/// The week of `student_id` over `[from, to)`, or `None` when the person has no right to it: the reach is
/// folded into the query and re-checked on every read. A guardian needs a link to the child that covers
/// `today`; a student needs the record to be their own; a teacher needs a staff stint, a teaching assignment
/// and the child's enrolment in that group, all covering `today`, and the child enrolled. Another family
/// never reaches it through this function.
pub async fn family_week(tx: &impl GenericClient, person_id: Uuid, reach: Reach, student_id: Uuid, today: NaiveDate, from: NaiveDate, to: NaiveDate) -> Result<Option<FamilyWeek>> {
    let rows = tx
        .query_typed(
            &format!(
                "WITH reach AS ( \
                    SELECT CASE WHEN $3::text = 'office' THEN true WHEN $3::text = 'guardian' THEN EXISTS ( \
                              SELECT FROM guardian_links l JOIN guardians gd ON gd.school_id = l.school_id AND gd.id = l.guardian_id \
                               WHERE l.school_id = (SELECT app.current_school_id()) AND gd.person_id = $2 AND l.student_id = $1 \
                                 AND l.starts_on <= $4 AND (l.ends_on IS NULL OR $4 < l.ends_on)) \
                           WHEN $3::text = 'teacher' THEN EXISTS ( \
                              SELECT FROM staff st \
                                JOIN teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
                                JOIN group_enrolments e ON e.school_id = a.school_id AND e.group_id = a.group_id \
                                JOIN students sd ON sd.school_id = e.school_id AND sd.id = e.student_id AND sd.status = 'enrolled' \
                               WHERE st.school_id = (SELECT app.current_school_id()) AND st.person_id = $2 AND e.student_id = $1 \
                                 AND st.starts_on <= $4 AND (st.ends_on IS NULL OR $4 < st.ends_on) \
                                 AND a.starts_on <= $4 AND (a.ends_on IS NULL OR $4 < a.ends_on) \
                                 AND e.starts_on <= $4 AND (e.ends_on IS NULL OR $4 < e.ends_on)) \
                           ELSE EXISTS ( \
                              SELECT FROM students st WHERE st.school_id = (SELECT app.current_school_id()) AND st.id = $1 AND st.person_id = $2) \
                           END AS ok) \
                 SELECT r.ok, (SELECT p.name_ar FROM students st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = $1), \
                        (SELECT p.name_latin FROM students st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id WHERE st.id = $1), \
                        v.* \
                   FROM reach r \
                   LEFT JOIN LATERAL ( \
                     SELECT {COLUMNS} FROM {FROM} \
                      WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date >= $5 AND s.session_date < $6 \
                        AND s.status <> 'withdrawn' \
                        AND EXISTS (SELECT FROM group_enrolments e WHERE e.school_id = s.school_id AND e.group_id = s.group_id AND e.student_id = $1 \
                                       AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on)) \
                      {ORDER}) v ON r.ok"
            ),
            &[(&student_id, Type::UUID), (&person_id, Type::UUID), (&reach.as_str(), Type::TEXT), (&today, Type::DATE), (&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    if !first.try_get::<_, bool>(0)? {
        return Ok(None);
    }
    let mut week = FamilyWeek { student_name: name_of(first.try_get(1)?, first.try_get(2)?), ..FamilyWeek::default() };
    for r in &rows {
        // `v.*` starts at column 3; a reachable student with no session has one row of nulls.
        if r.try_get::<_, Option<Uuid>>(3)?.is_none() {
            continue;
        }
        let view = view_of_offset(r, 3)?;
        if view.is_holiday() {
            let kind = view.cancel_reason.clone().unwrap_or_default();
            week.holidays.push((kind, view.holiday_label.clone().unwrap_or_default(), view.date));
        } else {
            week.sessions.push(view);
        }
    }
    week.holidays.dedup();
    mark_moved(tx, &rows, 3, &mut week.sessions).await?;
    // 038 FR-050: why a session was cancelled is for the direction and its teacher, never for a family.
    if !matches!(reach, Reach::Office) {
        for s in &mut week.sessions {
            s.cancel_note = None;
        }
    }
    Ok(Some(week))
}

fn extra_info(r: &tokio_postgres::Row, o: usize) -> Result<Option<ExtraInfo>> {
    let extra: bool = r.try_get(o + 15)?;
    Ok(extra.then(|| ExtraInfo { type_key: r.get(o + 27), type_label: r.get(o + 28), note: r.get(o + 29) }))
}

fn view_of_offset(r: &tokio_postgres::Row, o: usize) -> Result<SessionView> {
    Ok(SessionView {
        id: r.try_get(o)?,
        group_id: r.try_get(o + 1)?,
        group_label: r.try_get(o + 2)?,
        date: r.try_get(o + 3)?,
        start: r.try_get(o + 4)?,
        end: r.try_get(o + 5)?,
        status: r.try_get(o + 6)?,
        cancel_reason: r.try_get(o + 7)?,
        cancel_note: r.try_get(o + 8)?,
        holiday_label: r.try_get(o + 9)?,
        room_id: r.try_get(o + 10)?,
        room_name: r.try_get(o + 11)?,
        teacher_id: r.try_get(o + 12)?,
        teacher_name: {
            let name = name_of(r.try_get(o + 13)?, r.try_get(o + 14)?);
            if name.is_empty() { None } else { Some(name) }
        },
        extra: r.try_get(o + 15)?,
        has_slot: r.try_get(o + 16)?,
        usual_start: r.try_get(o + 17)?,
        usual_end: r.try_get(o + 18)?,
        usual_room_id: r.try_get(o + 19)?,
        usual_room_name: r.try_get(o + 20)?,
        usual_teacher_id: r.try_get(o + 21)?,
        usual_teacher_name: {
            let name = name_of(r.try_get(o + 22)?, r.try_get(o + 23)?);
            if name.is_empty() { None } else { Some(name) }
        },
        needs_teacher: r.try_get(o + 24)?,
        editable: r.try_get(o + 25)?,
        cover: r.try_get(o + 26)?,
        moved_from: None,
        extra_info: extra_info(r, o)?,
    })
}

/// The office's view of one day: every session of the date (holiday cancellations included, so the
/// banner can be built), in time order.
pub async fn office_today(tx: &impl GenericClient, date: NaiveDate) -> Result<Vec<SessionView>> {
    let next = date.succ_opt().unwrap_or(date);
    office_sessions(tx, date, next, &Filter::default()).await
}

/// The sessions of `[from, to)` that need a teacher (FR-020): none of record (`unassigned`) or a teacher
/// whose stint ended on or before the session date (`teacher_ended`). Cancelled sessions are left out.
/// 004 adds `absent_uncovered` here.
pub async fn needs_teacher(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> Result<Vec<SessionView>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT * FROM ( SELECT {COLUMNS} FROM {FROM} \
                  WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date >= $1 AND s.session_date < $2 \
                    AND s.status IN ('scheduled', 'changed') {ORDER}) x WHERE x.needs IN ('unassigned', 'teacher_ended') LIMIT 200"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter().map(view_of).collect()
}

/// How many sessions of `[from, to)` need a teacher, for a home section (one query).
pub async fn needs_teacher_count(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> Result<i64> {
    let rows = tx
        .query_typed(
            "SELECT count(*) FROM sessions s \
               JOIN app.session_teacher_of_record sor ON sor.school_id = s.school_id AND sor.session_id = s.id \
               LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = sor.staff_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.session_date >= $1 AND s.session_date < $2 \
                AND s.status IN ('scheduled', 'changed') \
                AND (sor.staff_id IS NULL OR (ts.ends_on IS NOT NULL AND ts.ends_on <= s.session_date))",
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// The upcoming sessions of a teacher for the home page: those that have not ended yet, in the school's
/// clock, within the next `days` days, cancelled ones included (marked) and holiday cancellations left out
/// (the page shows a banner). The first non-cancelled row is "the next session". One query; at most 12 rows.
pub async fn teacher_upcoming(tx: &impl GenericClient, person_id: Uuid, days: i32) -> Result<Vec<SessionView>> {
    let rows = tx
        .query_typed(
            &format!(
                "SELECT {COLUMNS} FROM {FROM} JOIN schools sc ON sc.id = s.school_id \
                  WHERE s.school_id = (SELECT app.current_school_id()) \
                    AND (s.session_date + s.end_time) > (now() AT TIME ZONE sc.timezone) \
                    AND s.session_date < (now() AT TIME ZONE sc.timezone)::date + $2::int \
                    AND s.status <> 'withdrawn' \
                    AND NOT (s.status = 'cancelled' AND s.cancel_reason IN ('holiday', 'closure')) \
                    AND sor.staff_id IN (SELECT st.id FROM staff st WHERE st.school_id = s.school_id AND st.person_id = $1) \
                  {ORDER} LIMIT 12"
            ),
            &[(&person_id, Type::UUID), (&days, Type::INT4)],
        )
        .await?;
    rows.iter().map(view_of).collect()
}

/// A subject's name and whether it is active today (feature 019 data-model.md "Subject week"): a group
/// not archived, a staff stint covering today, a room not archived, an enrolled student. A room's name
/// carries its campus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectHeading {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub active: bool,
}

/// The school's today in `timezone` and the subject's heading, in one query; the heading is `None` when
/// the id is not one of the current school's.
pub async fn subject_heading(tx: &impl GenericClient, subject: Subject, timezone: &str) -> Result<(NaiveDate, Option<SubjectHeading>)> {
    let (inner, id) = match subject {
        Subject::Group(id) => ("SELECT g.label, NULL::text, g.archived_at IS NULL FROM groups g \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = $1", id),
        Subject::Teacher(id) => ("SELECT p.name_ar, p.name_latin, st.starts_on <= t.d AND (st.ends_on IS NULL OR t.d < st.ends_on) \
               FROM staff st JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
              WHERE st.school_id = (SELECT app.current_school_id()) AND st.id = $1", id),
        Subject::Room(id) => ("SELECT r.name || coalesce(' · ' || c.name, ''), NULL::text, r.archived_at IS NULL \
               FROM rooms r LEFT JOIN campuses c ON c.school_id = r.school_id AND c.id = r.campus_id \
              WHERE r.school_id = (SELECT app.current_school_id()) AND r.id = $1", id),
        Subject::Student(id) => ("SELECT p.name_ar, p.name_latin, s.status = 'enrolled' \
               FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1", id),
    };
    let sql = format!("SELECT t.d, x.a, x.b, x.c FROM (SELECT (now() AT TIME ZONE $2)::date AS d) t LEFT JOIN LATERAL ({inner}) x(a, b, c) ON true");
    let rows = tx.query_typed(&sql, &[(&id, Type::UUID), (&timezone, Type::TEXT)]).await?;
    let row = &rows[0];
    let active: Option<bool> = row.get(3);
    Ok((row.get(0), active.map(|active| SubjectHeading { name_ar: row.get(1), name_latin: row.get(2), active })))
}

/// What a teacher may open from a subject week's cells, at `today` (feature 019 research R7): the groups
/// they teach (a teaching assignment and a staff stint covering today; cover gives none) and their own
/// staff records, whose sessions' registers they write.
pub async fn teacher_links(tx: &impl GenericClient, person_id: Uuid, today: NaiveDate) -> Result<(Vec<Uuid>, Vec<Uuid>)> {
    let row = tx
        .query_typed(
            "SELECT coalesce(array_agg(DISTINCT a.group_id) FILTER (WHERE a.group_id IS NOT NULL), '{}'), coalesce(array_agg(DISTINCT st.id), '{}') \
               FROM staff st \
               LEFT JOIN teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
                    AND a.starts_on <= $2 AND (a.ends_on IS NULL OR $2 < a.ends_on) \
                    AND st.starts_on <= $2 AND (st.ends_on IS NULL OR $2 < st.ends_on) \
              WHERE st.school_id = (SELECT app.current_school_id()) AND st.person_id = $1",
            &[(&person_id, Type::UUID), (&today, Type::DATE)],
        )
        .await?;
    Ok(row.first().map(|r| (r.get(0), r.get(1))).unwrap_or_default())
}
