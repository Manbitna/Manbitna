//! Unset context for the student and family tables (feature 002 T023; extends 001 T034).
//!
//! With no request context (no entry function called), every 002 tenant table returns zero rows,
//! `app.reveal_contact_number` returns none, and the family functions answer nothing. The context
//! belongs to the transaction, so it never leaks to the next transaction of a pooled connection,
//! and forging the old settings does not create one.

use access_tests::family::{date, seed_both_schools};
use access_tests::{STUDENT_TABLES, TestDb, new_id, sqlstate};
use seed::ids;
use tokio_postgres::GenericClient;
use uuid::Uuid;

async fn assert_all_empty(client: &impl GenericClient, what: &str) {
    for (table, _) in STUDENT_TABLES {
        let n: i64 = client.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
        assert_eq!(n, 0, "{what}: `{table}` returned {n} row(s)");
    }
    let n: i64 = client.query_one("SELECT count(*) FROM student_enrolment_periods", &[]).await.unwrap().get(0);
    assert_eq!(n, 0, "{what}: `student_enrolment_periods` returned {n} row(s)");
}

async fn assert_functions_empty(client: &impl GenericClient, person: Uuid, membership: Uuid, what: &str) {
    let on = date(2026, 11, 30);
    let n = client
        .query("SELECT * FROM app.reveal_contact_number($1, $2)", &[&person, &on])
        .await
        .unwrap()
        .len();
    assert_eq!(n, 0, "{what}: reveal_contact_number returned a number");
    let n = client.query("SELECT * FROM app.guardian_student_ids($1, $2)", &[&person, &on]).await.unwrap().len();
    assert_eq!(n, 0, "{what}: guardian_student_ids returned a student");
    let n = client.query("SELECT * FROM app.student_ids_in_reach($1, $2)", &[&membership, &on]).await.unwrap().len();
    assert_eq!(n, 0, "{what}: student_ids_in_reach returned a student");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_context_means_no_student_rows_and_no_number() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let app = db.app().await;
    let unset: Option<Uuid> = app.query_one("SELECT app.current_school_id()", &[]).await.unwrap().get(0);
    assert_eq!(unset, None);
    assert_all_empty(&app, "no context").await;
    assert_functions_empty(&app, sidr.guardian_person, ids::MEMBERSHIP_SIDR_DIRECTOR, "no context (Sidr)").await;
    assert_functions_empty(&app, nour.guardian_person, ids::MEMBERSHIP_NOUR_DIRECTOR, "no context (Nour)").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_forged_or_unknown_school_setting_means_no_rows() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    for value in [String::new(), new_id().to_string(), ids::SIDR.to_string()] {
        let tx = app.transaction().await.unwrap();
        for (name, v) in [
            ("app.school_id", value.as_str()),
            ("app.person_id", &sidr.guardian_person.to_string()),
            ("app.role", "director"),
            ("app.permissions", "contact_visibility,tuition,manage_roles"),
            ("app.actor_kind", "user"),
        ] {
            tx.execute("SELECT set_config($1, $2, true)", &[&name, &v]).await.unwrap();
        }
        assert_all_empty(&tx, &format!("settings forged to `{value}`")).await;
        assert_functions_empty(&tx, sidr.guardian_person, ids::MEMBERSHIP_SIDR_DIRECTOR, "forged settings").await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_context_nothing_can_be_written() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let app = db.app().await;
    // Each statement on its own transaction: an error aborts the one it is in.
    for statement in [
        "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
         VALUES (gen_random_uuid(), $1, $2, 'Z1', 'male', DATE '2015-01-01', DATE '2026-09-01', $3)",
        "INSERT INTO student_number_counters (school_id, next_value) VALUES ($1, 5)",
    ] {
        let mut conn = db.app().await;
        let tx = conn.transaction().await.unwrap();
        let params: [&(dyn tokio_postgres::types::ToSql + Sync); 3] = [&sidr.school, &sidr.guardian_person, &sidr.created_by];
        let n = statement.matches('$').count();
        let err = tx.execute(statement, &params[..n]).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }
    let err = app
        .query("SELECT app.next_school_number($1)", &[&sidr.school])
        .await
        .expect_err("a counter without a context");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    // Updates match nothing.
    let touched = app.execute("UPDATE students SET adult_learner = true", &[]).await.unwrap();
    assert_eq!(touched, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_context_does_not_outlive_its_transaction_for_family_data() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    {
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let n: i64 = request.tx.query_one("SELECT count(*) FROM guardian_links", &[]).await.unwrap().get(0);
        let own: i64 = db.owner.query_one("SELECT count(*) FROM guardian_links WHERE school_id = $1", &[&ids::SIDR]).await.unwrap().get(0);
        assert_eq!(n, own, "the context shows this school's links");
        let shown = request
            .tx
            .query("SELECT * FROM app.reveal_contact_number($1, $2)", &[&sidr.guardian_person, &date(2026, 11, 30)])
            .await
            .unwrap();
        assert_eq!(shown.len(), 1);
        request.commit().await.unwrap();
    }
    // The same connection, as a pooled connection would be reused by another request.
    assert_all_empty(&app, "after COMMIT on a reused connection").await;
    assert_functions_empty(&app, sidr.guardian_person, ids::MEMBERSHIP_SIDR_DIRECTOR, "after COMMIT").await;
    {
        let request = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
        drop(request); // rollback
    }
    assert_all_empty(&app, "after ROLLBACK on a reused connection").await;
}

// ---------------------------------------------------------------------------------------------
// The import tables and functions (feature 002 T077)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_context_means_no_staged_import_rows_and_the_import_functions_refuse() {
    use access_tests::imports::{IMPORT_TABLES, seed_batch};
    let Some(db) = TestDb::start().await else { return };
    let (batch, _) = seed_batch(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    seed_batch(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let mut app = db.app().await;
    for (table, _) in IMPORT_TABLES {
        let n: i64 = app.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
        assert_eq!(n, 0, "`{table}` returned {n} row(s) with no context");
    }
    // The context is the transaction's, never a setting: forged settings give nothing either.
    {
        let tx = app.transaction().await.unwrap();
        for (name, v) in [("app.school_id", ids::SIDR.to_string()), ("app.role", "director".to_string()), ("app.actor_kind", "user".to_string())] {
            tx.execute("SELECT set_config($1, $2, true)", &[&name, &v]).await.unwrap();
        }
        for (table, _) in IMPORT_TABLES {
            let n: i64 = tx.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0);
            assert_eq!(n, 0, "`{table}` with forged settings");
        }
    }
    // The set-based functions need a context: analyse and apply refuse, nothing is read or written.
    for statement in ["SELECT * FROM app.analyse_import($1)", "SELECT * FROM app.apply_import_chunk($1, 50)"] {
        let tx = app.transaction().await.unwrap();
        let err = tx.query(statement, &[&batch]).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("55000"), "{statement}: {err}");
    }
    // Nothing can be written without a context.
    let tx = app.transaction().await.unwrap();
    let err = tx
        .execute(
            "INSERT INTO import_batches (id, school_id, file_name, source_format, date_format, rows_expected, created_by) \
             VALUES ($1, $2, 'x.csv', 'csv', 'auto', 1, $3)",
            &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .expect_err("a batch without a context");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    drop(tx);
    // The batch of the owner's seed is intact.
    let payload: i64 = db.owner.query_one("SELECT count(*) FROM import_rows WHERE batch_id = $1 AND input IS NOT NULL", &[&batch]).await.unwrap().get(0);
    assert_eq!(payload, 1);
}
