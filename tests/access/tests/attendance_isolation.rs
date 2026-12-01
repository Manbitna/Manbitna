//! Tenant isolation of the 004 tables (feature 004 T010; constitution II; research R17 case 8).
//!
//! Every one of the twelve 004 tables and the three views holds rows of both fixture schools and each actor
//! sees only its own; with no request context every one of them is empty; a composite foreign key keeps a row
//! of one school from pointing at the other's; the application role has no `DELETE` on any of them; and it
//! creates neither a school's settings nor its mode periods.

use access_tests::attendance::{ATTENDANCE_TABLES, ATTENDANCE_VIEWS, Who, act_as, seed_both_schools, start};
use access_tests::{new_id, sqlstate};
use seed::ids;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_every_004_table_holds_rows_of_both_schools_and_each_actor_sees_only_its_own() {
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;

    for (table, key) in ATTENDANCE_TABLES {
        for school in [ids::SIDR, ids::NOUR] {
            let n: i64 = db.owner.query_one(&format!("SELECT count(*) FROM {table} WHERE {key} = $1"), &[&school]).await.unwrap().get(0);
            assert!(n > 0, "no `{table}` row of school {school}");
        }
    }
    for view in ATTENDANCE_VIEWS {
        for school in [ids::SIDR, ids::NOUR] {
            let n: i64 = db.owner.query_one(&format!("SELECT count(*) FROM {view} WHERE school_id = $1"), &[&school]).await.unwrap().get(0);
            assert!(n > 0, "no `{view}` row of school {school}: the view must show something for the wall to mean anything");
        }
    }

    for who in [Who::Director, Who::Coordinator, Who::Amina, Who::Fatima, Who::NourDirector, Who::NourAdmin, Who::NourYusuf] {
        let mut app = db.app().await;
        let request = act_as(&db, &mut app, who).await;
        let school = who.school();
        for (name, key) in ATTENDANCE_TABLES.iter().copied().chain(ATTENDANCE_VIEWS.iter().map(|v| (*v, "school_id"))) {
            let own: i64 = db.owner.query_one(&format!("SELECT count(*) FROM {name} WHERE {key} = $1"), &[&school]).await.unwrap().get(0);
            let row = request
                .tx
                .query_one(&format!("SELECT count(*), count(*) FILTER (WHERE {key} <> $1) FROM {name}"), &[&school])
                .await
                .unwrap();
            let (seen, foreign): (i64, i64) = (row.get(0), row.get(1));
            assert_eq!(foreign, 0, "{who:?} sees {foreign} row(s) of the other school in `{name}`");
            assert_eq!(seen, own, "{who:?} sees {seen} of its school's {own} rows in `{name}`");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_with_no_request_context_every_004_table_and_view_is_empty() {
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;
    let app = db.app().await;
    for name in ATTENDANCE_TABLES.iter().map(|(t, _)| *t).chain(ATTENDANCE_VIEWS) {
        let n: i64 = app.query_one(&format!("SELECT count(*) FROM {name}"), &[]).await.unwrap().get(0);
        assert_eq!(n, 0, "`{name}` returned {n} row(s) with no context");
    }
    // The functions that read for the caller's school answer nothing without one.
    let expected: i64 = app.query_one("SELECT count(*) FROM app.expected_registers(current_date - 30, current_date + 30)", &[]).await.unwrap().get(0);
    assert_eq!(expected, 0);
    let mode: Option<String> = app.query_one("SELECT app.mode_on($1, current_date)::text", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(mode, None, "another school's mode is not readable with no context");
    // An empty or unknown context reads nothing either, and does not leak to the next transaction.
    let mut app = db.app().await;
    for value in ["", &new_id().to_string()] {
        let tx = app.transaction().await.unwrap();
        tx.execute("SELECT set_config('app.school_id', $1, true)", &[&value]).await.unwrap();
        for name in ATTENDANCE_TABLES.iter().map(|(t, _)| *t).chain(ATTENDANCE_VIEWS) {
            let n: i64 = tx.query_one(&format!("SELECT count(*) FROM {name}"), &[]).await.unwrap().get(0);
            assert_eq!(n, 0, "context `{value}`: `{name}` returned {n} row(s)");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_no_delete_is_granted_on_any_004_table_to_the_app_role() {
    let Some(db) = start().await else { return };
    for (table, _) in ATTENDANCE_TABLES {
        let row = db
            .owner
            .query_one(
                "SELECT has_table_privilege('manbitna_app', $1, 'DELETE'), has_table_privilege('manbitna_app', $1, 'TRUNCATE'), \
                        has_table_privilege('public', $1, 'DELETE')",
                &[&format!("public.{table}")],
            )
            .await
            .unwrap();
        assert!(!row.get::<_, bool>(0), "`{table}`: the app role may DELETE (constitution II)");
        assert!(!row.get::<_, bool>(1), "`{table}`: the app role may TRUNCATE");
        assert!(!row.get::<_, bool>(2), "`{table}`: PUBLIC may DELETE");
    }
    // The views are read-only: nothing is granted but SELECT.
    for view in ATTENDANCE_VIEWS {
        let writes: bool = db
            .owner
            .query_one(
                "SELECT has_table_privilege('manbitna_app', $1, 'INSERT') OR has_table_privilege('manbitna_app', $1, 'UPDATE') \
                     OR has_table_privilege('manbitna_app', $1, 'DELETE')",
                &[&format!("public.{view}")],
            )
            .await
            .unwrap()
            .get(0);
        assert!(!writes, "`{view}` must be read-only");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_composite_key_keeps_a_row_inside_its_school() {
    let Some(db) = start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let owner = &db.owner;
    // A Nour register that names a Sidr session, group or membership does not exist: the foreign key is
    // (school_id, x_id), so another school's id is not a valid reference whatever the caller's rights.
    for (what, sql, params) in [
        (
            "a register of Nour on a Sidr session",
            "INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
             VALUES ($1, $2, $3, $4, current_date, 'session', $5, now())",
            vec![&new_id() as &(dyn tokio_postgres::types::ToSql + Sync), &ids::NOUR, &sidr.rows.session, &nour.rows.group, &ids::MEMBERSHIP_NOUR_DIRECTOR],
        ),
        (
            "an absence of Nour for a Sidr teacher",
            "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reported_by) \
             VALUES ($1, $2, $3, now() + interval '10 days', now() + interval '11 days', $4)",
            vec![&new_id(), &ids::NOUR, &sidr.rows.staff, &ids::MEMBERSHIP_NOUR_DIRECTOR],
        ),
        (
            "a decision of Nour answering a Sidr absence",
            "INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, note, decided_by) \
             VALUES ($1, $2, $3, $4, 'uncovered', 'x', $5)",
            vec![&new_id(), &ids::NOUR, &nour.rows.taught_session, &sidr.absence, &ids::MEMBERSHIP_NOUR_DIRECTOR],
        ),
        (
            "an assignment of Nour on a Sidr decision, to a Sidr substitute",
            "INSERT INTO cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id) VALUES ($1, $2, $3, $4, $5)",
            vec![&new_id(), &ids::NOUR, &sidr.decision, &sidr.rows.session, &sidr.substitute],
        ),
        (
            "a mark of Nour on a Sidr register",
            "INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id) \
             VALUES ($1, $2, $3, $4, 'present', $5, now(), $6)",
            vec![&new_id(), &ids::NOUR, &sidr.register, &nour.rows.student, &ids::MEMBERSHIP_NOUR_DIRECTOR, &new_id()],
        ),
        (
            "a contact attempt of Nour about a Sidr pupil",
            "INSERT INTO family_contact_attempts (id, school_id, student_id, guardian_id, contact_number_id, purpose, started_by) \
             SELECT $1, $2, $3, g.id, n.id, 'other', $4 FROM guardians g JOIN contact_numbers n ON n.school_id = g.school_id AND n.person_id = g.person_id \
              WHERE g.school_id = $2 LIMIT 1",
            vec![&new_id(), &ids::NOUR, &sidr.rows.student, &ids::MEMBERSHIP_NOUR_DIRECTOR],
        ),
    ] {
        // Refused by the foreign key (23503) or, where a guard reads the other row first, by the guard (23514).
        let err = owner.execute(sql, &params).await.expect_err(what);
        assert!(matches!(sqlstate(&err).as_deref(), Some("23503" | "23514")), "{what}: {err} {:?}", err.as_db_error());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_a_write_into_another_school_fails_and_the_settings_are_the_offices_alone() {
    let Some(db) = start().await else { return };
    seed_both_schools(&db.owner).await;

    // An outbox row of Nour written as Sidr's director: the policy's WITH CHECK refuses it.
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    let err = request
        .tx
        .execute(
            "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) VALUES ($1, $2, 'cover.decided', 'k', '{}')",
            &[&new_id(), &ids::NOUR],
        )
        .await
        .expect_err("insert into another school");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    drop(request);

    // Nour's settings are invisible to Sidr's director: an update reaches 0 rows.
    let mut app = db.app().await;
    let request = act_as(&db, &mut app, Who::Director).await;
    let touched = request.tx.execute("UPDATE attendance_settings SET session_grace_minutes = 99 WHERE school_id = $1", &[&ids::NOUR]).await.unwrap();
    assert_eq!(touched, 0);
    // Her own: one row, for the director.
    let touched = request.tx.execute("UPDATE attendance_settings SET session_grace_minutes = 30 WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    assert_eq!(touched, 1);
    drop(request);

    // A teacher, even the coordinator, may not change the settings: the row-level policy keeps them to the
    // office, behind the policy crate.
    for who in [Who::Amina, Who::Coordinator] {
        let mut app = db.app().await;
        let request = act_as(&db, &mut app, who).await;
        let touched = request.tx.execute("UPDATE attendance_settings SET session_grace_minutes = 99 WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
        assert_eq!(touched, 0, "{who:?} changed the settings");
    }
    let grace: i16 = db.owner.query_one("SELECT session_grace_minutes FROM attendance_settings WHERE school_id = $1", &[&ids::NOUR]).await.unwrap().get(0);
    assert_eq!(grace, 15, "Nour's settings are untouched");

    // The row and the periods are made by the trigger on `schools`, never by the application.
    for (what, sql) in [
        ("insert a settings row", "INSERT INTO attendance_settings (school_id) VALUES (gen_random_uuid())"),
        (
            "insert a mode period",
            "INSERT INTO attendance_mode_periods (id, school_id, mode, starts_on) VALUES (gen_random_uuid(), app.current_school_id(), 'daily', DATE '2030-01-01')",
        ),
        ("update a mode period", "UPDATE attendance_mode_periods SET mode = 'daily'"),
    ] {
        let mut app = db.app().await;
        let request = act_as(&db, &mut app, Who::Director).await;
        let err = request.tx.batch_execute(sql).await.expect_err(what);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{what}: {err}");
    }
    let _: Uuid = ids::SIDR;
}
