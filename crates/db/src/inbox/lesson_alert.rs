//! 066 FR-031: the one lesson a timetable change's push or email names, for this dispatch's child (or teacher),
//! and the day its link opens. Read from the same rows as the audience (`timetable_change_scope.sql`).

use chrono::{NaiveDate, NaiveTime};
use tokio_postgres::Row;
use tokio_postgres::types::Type;
use uuid::Uuid;

use super::dispatch::TIMETABLE_CHANGE_SCOPE;
use crate::Result;
use crate::context::{Job, Request};

#[derive(Clone, Debug)]
pub struct LessonAlert {
    /// The child's given and family name; `None` for a teacher.
    pub child: Option<String>,
    pub group: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// `Some(from)`: every week from then.
    pub weekly_from: Option<NaiveDate>,
    pub cancelled: bool,
    pub added: bool,
    pub undone: bool,
    /// The room and the teacher, only when they changed.
    pub room: Option<String>,
    pub teacher: Option<String>,
    /// Where it was, only when it moved: a date for one lesson, a weekday for every week.
    pub old_date: Option<NaiveDate>,
    pub old_weekday: Option<i32>,
    pub old_start: Option<NaiveTime>,
    /// The school's way of writing dates.
    pub month_names: String,
    pub calendar_display: String,
}

/// `$1`: the dispatch. The first lesson, by date, of the pupil's group or of the teacher.
fn sql(dispatch_filter: &str) -> String {
    let scope = TIMETABLE_CHANGE_SCOPE.replace("TC_DISPATCH", dispatch_filter);
    format!(
        "WITH d AS (SELECT * FROM inbox_dispatches WHERE school_id = app.current_school_id() AND id = $1), \
         feature_intent AS (SELECT i.school_id, i.id, i.event FROM inbox_alert_intents i JOIN d ON i.school_id = d.school_id AND i.id = d.intent_id \
                             WHERE i.feature_kind = 'timetable_change'), \
         feature_sources AS (SELECT f.* FROM inbox_feature_sources f JOIN feature_intent i ON i.school_id = f.school_id AND i.id = f.intent_id)\n{scope}
         SELECT coalesce(cp.name_ar, cp.name_latin), g.label, l.date, l.start_time, l.end_time, CASE WHEN l.weekly THEN l.effective_from END, \
                l.cancelled, l.added, l.action = 'undo', \
                CASE WHEN l.room_id IS DISTINCT FROM l.old_room_id AND NOT l.added THEN r.name END, \
                CASE WHEN l.teacher_id IS DISTINCT FROM l.old_teacher_id AND NOT l.added THEN coalesce(tp.name_ar, tp.name_latin) END, \
                CASE WHEN NOT l.added AND (l.old_date IS DISTINCT FROM l.date OR l.old_start IS DISTINCT FROM l.start_time) THEN l.old_date END, \
                CASE WHEN NOT l.added AND l.weekly AND (l.old_weekday <> extract(isodow FROM l.date)::int OR l.old_start IS DISTINCT FROM l.start_time) THEN l.old_weekday END, \
                CASE WHEN NOT l.added AND (l.old_date IS DISTINCT FROM l.date OR l.old_start IS DISTINCT FROM l.start_time) THEN l.old_start END, \
                sc.month_names::text, sc.calendar_display::text \
           FROM lesson_told l \
           JOIN d ON d.school_id = l.school_id \
           JOIN schools sc ON sc.id = l.school_id \
           JOIN groups g ON g.school_id = l.school_id AND g.id = l.group_id \
           LEFT JOIN rooms r ON r.school_id = l.school_id AND r.id = l.room_id \
           LEFT JOIN staff ts ON ts.school_id = l.school_id AND ts.id = l.teacher_id \
           LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
           LEFT JOIN students st ON st.school_id = d.school_id AND st.id = d.feature_pupil_id \
           LEFT JOIN persons cp ON cp.school_id = st.school_id AND cp.id = st.person_id \
          WHERE CASE WHEN d.feature_pupil_id IS NULL THEN EXISTS ( \
                    SELECT FROM memberships m JOIN staff s ON s.school_id = m.school_id AND s.person_id = m.person_id \
                     WHERE m.school_id = l.school_id AND m.id = d.feature_membership_id AND s.id IN (l.teacher_id, l.old_teacher_id)) \
                ELSE EXISTS (SELECT FROM group_enrolments e WHERE e.school_id = l.school_id AND e.group_id = l.group_id \
                        AND e.student_id = d.feature_pupil_id AND daterange(e.starts_on, e.ends_on) @> l.date) END \
          ORDER BY l.date, l.start_time LIMIT 1"
    )
}

fn alert(r: &Row) -> Result<LessonAlert> {
    Ok(LessonAlert {
        child: r.try_get(0)?,
        group: r.try_get(1)?,
        date: r.try_get(2)?,
        start: r.try_get(3)?,
        end: r.try_get(4)?,
        weekly_from: r.try_get(5)?,
        cancelled: r.try_get(6)?,
        added: r.try_get(7)?,
        undone: r.try_get(8)?,
        room: r.try_get(9)?,
        teacher: r.try_get(10)?,
        old_date: r.try_get(11)?,
        old_weekday: r.try_get(12)?,
        old_start: r.try_get(13)?,
        month_names: r.try_get(14)?,
        calendar_display: r.try_get(15)?,
    })
}

/// What the line of this dispatch says; `None` when it is not a timetable change.
pub async fn for_dispatch(job: &Job<'_>, dispatch: Uuid) -> Result<Option<LessonAlert>> {
    let rows = job.tx.query_typed(&sql("true"), &[(&dispatch, Type::UUID)]).await?;
    rows.first().map(alert).transpose()
}

/// The day the reader's week opens on when the alert is pressed.
pub async fn linked_date(req: &Request<'_>, dispatch: Uuid) -> Result<Option<NaiveDate>> {
    let rows = req.tx.query_typed(&sql("false"), &[(&dispatch, Type::UUID)]).await?;
    rows.first().map(|r| r.try_get(2).map_err(Into::into)).transpose()
}
