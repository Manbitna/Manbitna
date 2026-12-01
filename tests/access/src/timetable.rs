//! Rows of the 003 tables that the fixtures do not fill yet, for the 003 access suites (feature 003
//! T016). The calendar rows come from `seed::scheduling::calendar`; [`seed_both_schools`] adds, as the
//! owner (row-level security has an owner policy), one staff member with availability, a group with
//! its teaching assignment and one enrolled student, a draft timetable with one slot, a taught and a
//! scheduled session, a changes publication and a draft session change, in **both** schools. Everything
//! is invented.

use seed::ids;
use seed::scheduling::calendar::ids as cal;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::new_id;

/// The ids of one school's rows.
#[derive(Clone, Copy, Debug)]
pub struct SchoolRows {
    pub school: Uuid,
    pub created_by: Uuid,
    pub staff: Uuid,
    pub group: Uuid,
    pub room: Uuid,
    pub timetable: Uuid,
    pub slot: Uuid,
    /// A scheduled session of the group, today.
    pub session: Uuid,
    /// A locked, taught session of the group, yesterday.
    pub taught_session: Uuid,
    pub student: Uuid,
}

/// Writes the rows into Sidr and Nour. Call once per database, after `seed::fixtures`.
pub async fn seed_both_schools(owner: &Client) -> (SchoolRows, SchoolRows) {
    let sidr = seed_school(owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::PERSON_SIDR_AMINA, cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, cal::SIDR_ROOM_1).await;
    let nour = seed_school(owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, ids::PERSON_NOUR_YUSUF, cal::NOUR_PROGRAMME, cal::NOUR_TERM_1, cal::NOUR_ROOM).await;
    (sidr, nour)
}

async fn seed_school(owner: &Client, school: Uuid, created_by: Uuid, person: Uuid, programme: Uuid, term: Uuid, room: Uuid) -> SchoolRows {
    let r = SchoolRows {
        school,
        created_by,
        staff: new_id(),
        group: new_id(),
        room,
        timetable: new_id(),
        slot: new_id(),
        session: new_id(),
        taught_session: new_id(),
        student: owner
            .query_one("SELECT id FROM students WHERE school_id = $1 ORDER BY id LIMIT 1", &[&school])
            .await
            .expect("the 002 fixtures hold a student")
            .get(0),
    };
    let publication = new_id();
    let statements: Vec<(&str, Vec<&(dyn tokio_postgres::types::ToSql + Sync)>)> = vec![
        (
            "INSERT INTO staff (id, school_id, person_id, kind, starts_on, created_by) VALUES ($1, $2, $3, 'regular', current_date - 30, $4)",
            vec![&r.staff, &school, &person, &created_by],
        ),
        (
            "INSERT INTO staff_availability (id, school_id, staff_id, weekday, start_time, end_time, created_by) \
             VALUES (app.uuid_v7(), $1, $2, 1, '08:00', '12:00', $3)",
            vec![&school, &r.staff, &created_by],
        ),
        (
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, capacity, created_by) VALUES ($1, $2, $3, $4, 'مجموعة الاختبار', 25, $5)",
            vec![&r.group, &school, &programme, &term, &created_by],
        ),
        (
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
            vec![&school, &r.group, &r.staff, &created_by],
        ),
        (
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
            vec![&school, &r.group, &r.student, &created_by],
        ),
        (
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, created_by) VALUES ($1, $2, 'regular', 'جدول الاختبار', current_date + 7, $3)",
            vec![&r.timetable, &school, &created_by],
        ),
        (
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
             VALUES ($1, $2, $3, app.uuid_v7(), $4, 1, '08:00', '09:00', $5, $6, $7, $7)",
            vec![&r.slot, &school, &r.timetable, &r.group, &r.staff, &r.room, &created_by],
        ),
        (
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source) \
             VALUES ($1, $2, $3, current_date, '08:00', '09:00', $4, $5, 'one_off')",
            vec![&r.session, &school, &r.group, &r.staff, &r.room],
        ),
        (
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source, status, locked_at, taught_at) \
             VALUES ($1, $2, $3, current_date - 1, '10:00', '11:00', $4, $5, 'one_off', 'taught', now(), now())",
            vec![&r.taught_session, &school, &r.group, &r.staff, &r.room],
        ),
        (
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) \
             VALUES ($1, $2, 'changes', $3, current_date, current_date + 1)",
            vec![&publication, &school, &created_by],
        ),
        (
            "INSERT INTO session_changes (id, school_id, kind, session_id, reason, created_by) \
             VALUES (app.uuid_v7(), $1, 'cancel', $2, 'سبب الاختبار', $3)",
            vec![&school, &r.session, &created_by],
        ),
    ];
    for (sql, params) in statements {
        owner.execute(sql, &params).await.unwrap_or_else(|e| panic!("seeding `{sql}`: {e}"));
    }
    r
}
