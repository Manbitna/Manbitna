use tokio_postgres::Transaction;

use super::{ANCHOR, SCHOOL, ts};
use crate::Result;

pub async fn write(tx: &Transaction<'_>) -> Result<()> {
    tx.execute(
        "INSERT INTO voice_policies (school_id, enabled) VALUES ($1, false)",
        &[&SCHOOL],
    )
    .await?;
    let at = ts(ANCHOR, "09:00:00");
    tx.execute(
        "WITH example AS (
            SELECT a.id AS assignment_id, g.id AS group_id, g.programme_id, m.person_id,
                   m.id AS host_id, e.id AS enrolment_id, e.student_id, gm.id AS guardian_member, l.id AS link_id
              FROM teaching_assignments a
              JOIN groups g ON (g.school_id, g.id) = (a.school_id, a.group_id)
              JOIN staff f ON (f.school_id, f.id) = (a.school_id, a.staff_id)
              JOIN memberships m ON (m.school_id, m.person_id) = (f.school_id, f.person_id)
              JOIN group_enrolments e ON (e.school_id, e.group_id) = (g.school_id, g.id)
              JOIN guardian_links l ON (l.school_id, l.student_id) = (e.school_id, e.student_id)
              JOIN guardians u ON (u.school_id, u.id) = (l.school_id, l.guardian_id)
              JOIN memberships gm ON (gm.school_id, gm.person_id) = (u.school_id, u.person_id)
             WHERE a.school_id = $1 AND m.role = 'teacher' AND gm.role = 'guardian'
               AND l.verified_at IS NOT NULL AND m.status = 'active' AND gm.status = 'active'
               AND a.starts_on <= $3 AND (a.ends_on IS NULL OR a.ends_on > $3)
               AND e.starts_on <= $3 AND (e.ends_on IS NULL OR e.ends_on > $3)
               AND l.starts_on <= $3 AND (l.ends_on IS NULL OR l.ends_on > $3)
             ORDER BY a.id, e.id, gm.id LIMIT 1
        ), lesson AS (
            INSERT INTO voice_lessons
              (id, school_id, group_id, programme_id, host_person_id, host_membership_id,
               teaching_assignment_id, roster_revision, audience_mode, created_at, started_at,
               deadline, closed_at, close_reason, seeded)
            SELECT app.uuid_v7(), $1, group_id, programme_id, person_id, host_id, assignment_id,
                   'seed', 'selected', $2::text::timestamptz, $2::text::timestamptz,
                   $2::text::timestamptz + interval '30 minutes',
                   $2::text::timestamptz + interval '20 minutes', 'teacher_ended', true
              FROM example RETURNING id
        ), invitation AS (
            INSERT INTO voice_invitees (school_id, lesson_id, pupil_id, enrolment_id, selected_at)
            SELECT $1, lesson.id, student_id, enrolment_id, $2::text::timestamptz FROM example, lesson
            RETURNING lesson_id, pupil_id
        )
        INSERT INTO voice_recipients (school_id, lesson_id, pupil_id, membership_id, guardian_link_id)
        SELECT $1, lesson_id, pupil_id, guardian_member, link_id FROM invitation, example",
        &[&SCHOOL, &at, &ANCHOR],
    ).await?;
    Ok(())
}
