//! Real teacher reach for the 002 access suites (feature 002 T048-T050; replaces the test-only
//! fake of T026 now that feature 003's `app.student_ids_in_reach` exists).
//!
//! [`give_reach`] writes, as the owner, what 003's function reads: a staff stint for the teacher's
//! person, a group in the school's first term, the teacher's assignment to it and one enrolment
//! per student. Nothing else is touched, so a teacher who is given no reach reaches nobody.
//!
//! The fixtures (003 T064) give teachers real assignments, so a test that reasons about exactly the reach
//! it gives calls [`clear_fixture_reach`] first.

use seed::scheduling::calendar::ids as cal;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::new_id;

/// The school-local date of the database server, which the rows below are relative to.
pub async fn today(owner: &Client) -> chrono::NaiveDate {
    owner.query_one("SELECT current_date", &[]).await.expect("current_date").get(0)
}

/// Makes `teacher` (a membership with the role `teacher`) teach a new group holding `students`,
/// from 30 days ago. Reuses the teacher's staff stint if there is one.
pub async fn give_reach(owner: &Client, school: Uuid, created_by: Uuid, teacher: Uuid, students: &[Uuid]) -> Uuid {
    let (programme, term) = if school == seed::ids::SIDR { (cal::SIDR_FULL_TIME, cal::SIDR_TERM_1) } else { (cal::NOUR_PROGRAMME, cal::NOUR_TERM_1) };
    let person: Uuid = owner.query_one("SELECT person_id FROM memberships WHERE id = $1", &[&teacher]).await.expect("the teacher").get(0);
    let staff: Uuid = match owner.query_opt("SELECT id FROM staff WHERE school_id = $1 AND person_id = $2", &[&school, &person]).await.expect("staff lookup") {
        Some(row) => row.get(0),
        None => {
            let id = new_id();
            owner
                .execute(
                    "INSERT INTO staff (id, school_id, person_id, kind, starts_on, created_by) VALUES ($1, $2, $3, 'regular', current_date - 60, $4)",
                    &[&id, &school, &person, &created_by],
                )
                .await
                .expect("insert staff");
            id
        }
    };
    let group = new_id();
    let label = format!("مجموعة {group}");
    owner
        .execute(
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, capacity, created_by) VALUES ($1, $2, $3, $4, $5, 25, $6)",
            &[&group, &school, &programme, &term, &label, &created_by],
        )
        .await
        .expect("insert group");
    owner
        .execute(
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
            &[&school, &group, &staff, &created_by],
        )
        .await
        .expect("insert assignment");
    for student in students {
        owner
            .execute(
                "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
                &[&school, &group, student, &created_by],
            )
            .await
            .expect("insert enrolment");
    }
    group
}

/// Ends every open teaching assignment of the school, from its own start (an empty period kept for
/// history, as `app.end_staff` does for one that has not started), so that no teacher reaches anyone
/// until the test gives them reach with [`give_reach`]. The fixture groups and memberships stay.
pub async fn clear_fixture_reach(owner: &Client, school: Uuid) {
    owner
        .execute(
            "UPDATE teaching_assignments SET ends_on = starts_on, ended_reason = 'test' WHERE school_id = $1 AND ends_on IS NULL",
            &[&school],
        )
        .await
        .expect("clear the fixture assignments");
}
