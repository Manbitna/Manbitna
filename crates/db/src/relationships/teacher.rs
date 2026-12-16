//! The teacher side of the relationships (feature 003 US3, T058; research R8): teaching-assignment
//! reach.
//!
//! [`reaches_group`] and [`reaches_student`] are what `domain::RelationshipProvider::teacher_reaches_group`
//! and `teacher_reaches_student` answer (the provider is [`super::Family`], one type for the family and
//! the teacher sides). Both are read **at the date asked for, never at "now"**: a staff stint, an
//! assignment and a membership each count only if they cover that day (half-open, `ends_on` is the first
//! day not covered), so an ended assignment removes reach the same day (constitution III). They read
//! inside the request's transaction, whose context decides the school; a failed read is a refusal.
//!
//! The same reach, as a set, is `app.student_ids_in_reach` (migration 0022); 004 extends both with cover
//! reach for the covered session only.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

/// Whether the person has a staff stint covering `on` with a teaching assignment to the group covering
/// `on`. Any failure is a denial.
pub async fn reaches_group(
    tx: &impl GenericClient,
    person_id: Uuid,
    group_id: Uuid,
    on: NaiveDate,
) -> bool {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT FROM public.staff st \
                 JOIN public.teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
                WHERE st.school_id = (SELECT app.current_school_id()) \
                  AND st.person_id = $1 AND a.group_id = $2 \
                  AND st.starts_on <= $3 AND (st.ends_on IS NULL OR $3 < st.ends_on) \
                  AND a.starts_on <= $3 AND (a.ends_on IS NULL OR $3 < a.ends_on))",
            &[(&person_id, Type::UUID), (&group_id, Type::UUID), (&on, Type::DATE)],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}

/// Whether the student, a 002 `enrolled` student, is on the roster on `on` of a group the person
/// teaches on `on`. Any failure is a denial.
pub async fn reaches_student(
    tx: &impl GenericClient,
    person_id: Uuid,
    student_id: Uuid,
    on: NaiveDate,
) -> bool {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT FROM public.staff st \
                 JOIN public.teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
                 JOIN public.group_enrolments e ON e.school_id = a.school_id AND e.group_id = a.group_id \
                 JOIN public.students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
                WHERE st.school_id = (SELECT app.current_school_id()) \
                  AND st.person_id = $1 AND e.student_id = $2 \
                  AND st.starts_on <= $3 AND (st.ends_on IS NULL OR $3 < st.ends_on) \
                  AND a.starts_on <= $3 AND (a.ends_on IS NULL OR $3 < a.ends_on) \
                  AND e.starts_on <= $3 AND (e.ends_on IS NULL OR $3 < e.ends_on))",
            &[(&person_id, Type::UUID), (&student_id, Type::UUID), (&on, Type::DATE)],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}
