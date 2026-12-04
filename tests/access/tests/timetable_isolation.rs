//! Tenant isolation of the 003 tables (feature 003 T016; quickstart V22; constitution II).
//!
//! Every 003 table (the calendar, staff, groups and the timetable) holds rows of both fixture schools
//! and each actor sees only its own; with no request context every table is empty; a composite foreign
//! key keeps a Nour slot from pointing at a Sidr group; and the application role cannot change a taught
//! session through any path.

use access_tests::timetable::seed_both_schools;
use access_tests::{ACTIVE_MEMBERSHIPS, ALL_003_TABLES, TestDb, sqlstate};
use seed::ids;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_003_table_holds_rows_of_both_schools_and_each_actor_sees_only_its_own() {
    let Some(db) = TestDb::start().await else { return };
    seed_both_schools(&db.owner).await;

    for table in ALL_003_TABLES {
        for school in [ids::SIDR, ids::NOUR] {
            let n: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE school_id = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            assert!(n > 0, "no `{table}` row of school {school}");
        }
    }

    for (who, membership, school) in ACTIVE_MEMBERSHIPS {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, membership).await;
        for table in ALL_003_TABLES {
            let own: i64 = db
                .owner
                .query_one(&format!("SELECT count(*) FROM {table} WHERE school_id = $1"), &[&school])
                .await
                .unwrap()
                .get(0);
            let row = request
                .tx
                .query_one(&format!("SELECT count(*), count(*) FILTER (WHERE school_id <> $1) FROM {table}"), &[&school])
                .await
                .unwrap();
            let (seen, foreign): (i64, i64) = (row.get(0), row.get(1));
            assert_eq!(foreign, 0, "{who} sees {foreign} row(s) of the other school in `{table}`");
            assert_eq!(seen, own, "{who} sees {seen} of its school's {own} rows in `{table}`");
        }
        // The views over the sessions follow the same wall.
        let seen: i64 = request.tx.query_one("SELECT count(*) FROM app.session_teacher_of_record", &[]).await.unwrap().get(0);
        let own: i64 = db.owner.query_one("SELECT count(*) FROM sessions WHERE school_id = $1", &[&school]).await.unwrap().get(0);
        assert_eq!(seen, own, "{who}: the teacher-of-record view shows exactly its own school's sessions");
        if matches!(request.actor.role, domain::Role::Director | domain::Role::Administrator) {
            let from = request.actor.school.today;
            let calendar = db::timetable::reads::week_calendar(&request, db::timetable::reads::CalendarViewer::Office,
                from, from + chrono::Duration::days(7), None).await.unwrap();
            assert_eq!(calendar.len(), 7, "{who}: seven tenant-local calendar days");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_request_context_every_003_table_is_empty() {
    let Some(db) = TestDb::start().await else { return };
    seed_both_schools(&db.owner).await;
    let app = db.app().await;
    for table in ALL_003_TABLES {
        let n: i64 = app.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
        assert_eq!(n, 0, "`{table}` returned {n} row(s) with no context");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_row_of_one_school_cannot_point_at_a_row_of_the_other() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;

    // A Nour slot of a Sidr group: even the owner role cannot write it, the composite key refuses.
    let slot = db
        .owner
        .execute(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 2, '10:00', '11:00', $4, $4)",
            &[&ids::NOUR, &nour.timetable, &sidr.group, &nour.created_by],
        )
        .await
        .expect_err("a Nour slot of a Sidr group");
    assert_eq!(sqlstate(&slot).as_deref(), Some("23503"), "{slot}");

    // The same for a teacher, a room, a term and a student.
    let cases: [(&str, Vec<&(dyn tokio_postgres::types::ToSql + Sync)>); 4] = [
        (
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, created_by, updated_by) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 3, '10:00', '11:00', $4, $5, $5)",
            vec![&ids::NOUR, &nour.timetable, &nour.group, &sidr.staff, &nour.created_by],
        ),
        (
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, room_id, created_by, updated_by) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 3, '10:00', '11:00', $4, $5, $5)",
            vec![&ids::NOUR, &nour.timetable, &nour.group, &sidr.room, &nour.created_by],
        ),
        (
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, created_by) \
             SELECT app.uuid_v7(), $1, p.id, t.id, 'x', $2 FROM programmes p, terms t WHERE p.school_id = $1 AND t.school_id = $3 LIMIT 1",
            vec![&ids::NOUR, &nour.created_by, &ids::SIDR],
        ),
        (
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, current_date, $4)",
            vec![&ids::NOUR, &nour.group, &sidr.student, &nour.created_by],
        ),
    ];
    for (sql, params) in cases {
        let err = db.owner.execute(sql, &params).await.expect_err(sql);
        assert_eq!(sqlstate(&err).as_deref(), Some("23503"), "{sql}: {err}");
    }

    // As the application, in Nour's context, Sidr's rows cannot be written either.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let err = request
        .tx
        .execute(
            "INSERT INTO rooms (id, school_id, name) VALUES (app.uuid_v7(), $1, 'قاعة دخيلة')",
            &[&ids::SIDR],
        )
        .await
        .expect_err("a Sidr room written from Nour's context");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_application_role_cannot_change_a_taught_session_by_any_path() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let taught: Uuid = sidr.taught_session;

    // Each statement on its own request: a refusal aborts the transaction it is in.
    let attempts: [(&str, &str); 8] = [
        ("UPDATE sessions SET room_id = NULL WHERE id = $1", "23514"),
        ("UPDATE sessions SET start_time = '09:30', end_time = '10:30' WHERE id = $1", "23514"),
        ("UPDATE sessions SET session_date = session_date + 1 WHERE id = $1", "23514"),
        ("UPDATE sessions SET teacher_id = NULL WHERE id = $1", "23514"),
        ("UPDATE sessions SET status = 'cancelled', cancel_reason = 'office' WHERE id = $1", "23514"),
        ("UPDATE sessions SET status = 'scheduled' WHERE id = $1", "23514"),
        // Locking is the one function's job: the columns are not the application's to write.
        ("UPDATE sessions SET taught_at = NULL, locked_at = NULL WHERE id = $1", "42501"),
        ("DELETE FROM sessions WHERE id = $1", "42501"),
    ];
    for (sql, state) in attempts {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = request.tx.execute(sql, &[&taught]).await.expect_err(sql);
        assert_eq!(sqlstate(&err).as_deref(), Some(state), "{sql}: {err}");
    }

    // The locking function leaves a taught session as it is.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for taught_flag in [false, true] {
        let changed: bool = request.tx.query_one("SELECT app.lock_session($1, $2)", &[&taught, &taught_flag]).await.unwrap().get(0);
        assert!(!changed, "lock_session({taught_flag}) changed a taught session");
    }
    let status: String = request.tx.query_one("SELECT status::text FROM sessions WHERE id = $1", &[&taught]).await.unwrap().get(0);
    assert_eq!(status, "taught");

    // Another school's context cannot reach it at all.
    let mut other = db.app().await;
    let request = db.act_as(&mut other, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let n = request.tx.execute("UPDATE sessions SET room_id = NULL WHERE id = $1", &[&taught]).await.unwrap();
    assert_eq!(n, 0, "Nour's context changed a Sidr session");
}
