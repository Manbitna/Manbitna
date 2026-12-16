//! Feature 004's part of the relationships (T033; research R7, R10): who coordinates cover, who may open
//! and write a register, and the cover reach of a substitute.
//!
//! - [`is_cover_coordinator`]: the membership holds a designation current on the date (half-open) and is
//!   still an active member of staff. A designation belongs to a membership, so a person's other
//!   memberships carry nothing.
//! - [`register_access`]: **one query** that says whether the membership is the teacher of record of the
//!   session (`app.session_teacher_of_record`: the active substitute, else the planned teacher), whether it
//!   submitted the register, whether the correction window is still open and whether it has a teaching
//!   assignment to the group. Writing is "teacher of record or submitter, while the window is open";
//!   reading adds the teaching assignment. The absent teacher of a covered session is not the teacher of
//!   record; a removed substitute who did not submit has nothing; an expired substitute (assignment ended,
//!   window closed) has nothing.
//! - [`covers_student`] and [`covers_group`]: the cover reach of a substitute, through the same
//!   `app.student_ids_in_reach` the SQL side uses: the roster of the covered session, for its date only.
//!
//! Everything is evaluated per request against the data, never cached, and answers `false` when the
//! database refuses: a failure denies, it never admits.

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// The facts of one membership's access to one register (see the module docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterAccess {
    /// The membership's person is the session's teacher of record.
    pub teacher_of_record: bool,
    /// The membership submitted the register.
    pub submitter: bool,
    /// The correction window of the session's date has not closed.
    pub window_open: bool,
    /// The membership's person teaches the session's group (a teaching assignment current on the date).
    pub teaches_group: bool,
}

impl RegisterAccess {
    /// May write: the teacher of record, or the person who submitted it, while the window is open.
    pub fn can_write(self) -> bool {
        (self.teacher_of_record || self.submitter) && self.window_open
    }

    /// May read: a writer, or a teacher with a teaching assignment to the group.
    pub fn can_read(self) -> bool {
        self.can_write() || self.teaches_group
    }
}

/// Whether the membership is the cover coordinator on `on`. A failure is a denial.
pub async fn is_cover_coordinator(
    tx: &impl GenericClient,
    membership_id: Uuid,
    on: NaiveDate,
) -> bool {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT FROM public.cover_coordinators c \
                 JOIN public.memberships m ON m.school_id = c.school_id AND m.id = c.membership_id \
                WHERE c.school_id = (SELECT app.current_school_id()) \
                  AND c.membership_id = $1 \
                  AND c.starts_on <= $2 AND (c.ends_on IS NULL OR $2 < c.ends_on) \
                  AND m.status = 'active' AND m.role NOT IN ('guardian', 'student') \
                  AND m.starts_on <= $2 AND (m.ends_on IS NULL OR $2 < m.ends_on))",
            &[(&membership_id, Type::UUID), (&on, Type::DATE)],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}

/// The access of a membership to the register of a session, in one query. `now` is the instant the window
/// is judged at; `None` reads the database clock. A session that does not exist in this school, or a
/// membership that is not an active teacher, has no access.
pub async fn register_access(
    tx: &impl GenericClient,
    membership_id: Uuid,
    session_id: Uuid,
    now: Option<DateTime<Utc>>,
) -> Result<RegisterAccess> {
    let rows = tx
        .query_typed(
            "WITH s AS ( \
                 SELECT x.school_id, x.id, x.group_id, x.session_date, \
                        app.correction_window_end(x.school_id, x.session_date) AS window_end \
                   FROM public.sessions x \
                  WHERE x.school_id = (SELECT app.current_school_id()) AND x.id = $2), \
             m AS ( \
                 SELECT mm.id, mm.school_id, mm.person_id \
                   FROM public.memberships mm \
                  WHERE mm.school_id = (SELECT app.current_school_id()) AND mm.id = $1 \
                    AND mm.role = 'teacher' AND mm.status = 'active') \
             SELECT \
               EXISTS (SELECT FROM s JOIN m ON true \
                         JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id \
                         JOIN public.staff st ON st.school_id = tr.school_id AND st.id = tr.staff_id \
                                             AND st.person_id = m.person_id), \
               EXISTS (SELECT FROM s JOIN m ON true \
                         JOIN public.registers r ON r.school_id = s.school_id AND r.session_id = s.id \
                                                AND r.submitted_by = m.id), \
               coalesce((SELECT s.window_end > coalesce($3::timestamptz, now()) FROM s), false), \
               EXISTS (SELECT FROM s JOIN m ON true \
                         JOIN public.staff st ON st.school_id = s.school_id AND st.person_id = m.person_id \
                                             AND st.starts_on <= s.session_date \
                                             AND (st.ends_on IS NULL OR s.session_date < st.ends_on) \
                         JOIN public.teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
                                             AND a.group_id = s.group_id \
                                             AND a.starts_on <= s.session_date \
                                             AND (a.ends_on IS NULL OR s.session_date < a.ends_on))",
            &[(&membership_id, Type::UUID), (&session_id, Type::UUID), (&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let r = &rows[0];
    Ok(RegisterAccess {
        teacher_of_record: r.try_get(0)?,
        submitter: r.try_get(1)?,
        window_open: r.try_get(2)?,
        teaches_group: r.try_get(3)?,
    })
}

/// Whether the role is in the school's `excuse_conversion_roles` (the setting, not the policy). A
/// failure is a denial.
pub async fn excuse_role_listed(tx: &impl GenericClient, role: &str) -> bool {
    let rows = tx
        .query_typed(
            "SELECT coalesce($1::text::public.role = ANY (a.excuse_conversion_roles), false) \
               FROM public.attendance_settings a WHERE a.school_id = (SELECT app.current_school_id())",
            &[(&role, Type::TEXT)],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}

/// Whether a substitute's cover reaches the student on `on`: the student is on the roster of a session
/// of that date the person covers (the assignment is active, or the person submitted the register and
/// the window is open), through `app.student_ids_in_reach`. Any failure is a denial.
pub async fn covers_student(
    tx: &impl GenericClient,
    person_id: Uuid,
    student_id: Uuid,
    on: NaiveDate,
) -> bool {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT FROM public.memberships m \
                 CROSS JOIN LATERAL app.student_ids_in_reach(m.id, $3) AS r (student_id) \
                WHERE m.school_id = (SELECT app.current_school_id()) AND m.person_id = $1 \
                  AND m.role = 'teacher' AND r.student_id = $2)",
            &[
                (&person_id, Type::UUID),
                (&student_id, Type::UUID),
                (&on, Type::DATE),
            ],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}

/// Whether the person covers a session of the group on `on`: an active cover assignment of that date
/// (only the covered session's roster is theirs, never the substitute's other groups).
pub async fn covers_group(
    tx: &impl GenericClient,
    person_id: Uuid,
    group_id: Uuid,
    on: NaiveDate,
) -> bool {
    let rows = tx
        .query_typed(
            "SELECT EXISTS ( \
               SELECT FROM public.staff st \
                 JOIN public.cover_assignments ca ON ca.school_id = st.school_id AND ca.substitute_staff_id = st.id \
                                                 AND ca.ended_at IS NULL \
                 JOIN public.sessions s ON s.school_id = ca.school_id AND s.id = ca.session_id \
                WHERE st.school_id = (SELECT app.current_school_id()) AND st.person_id = $1 \
                  AND s.group_id = $2 AND s.session_date = $3 \
                  AND st.starts_on <= $3 AND (st.ends_on IS NULL OR $3 < st.ends_on))",
            &[(&person_id, Type::UUID), (&group_id, Type::UUID), (&on, Type::DATE)],
        )
        .await;
    rows.ok()
        .and_then(|r| r.first().map(|row| row.get::<_, bool>(0)))
        .unwrap_or(false)
}
