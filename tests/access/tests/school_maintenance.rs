//! The school maintenance mark (feature 010 T006; research R4; migration 0027).
//!
//! The append-only and guard triggers protect history from every role. A copy or an erasure of a whole
//! school needs them to stand aside for one school and one transaction, and for nothing else:
//!
//! - the app role can neither open a window nor write the mark;
//! - outside a window every guard behaves as before;
//! - a window for school A lets A's audit rows be deleted and leaves B's protected;
//! - the window ends with the transaction;
//! - every trigger function on a table with a `school_id` that can refuse a write starts with the
//!   `app.in_maintenance` check, read from `pg_proc`, so a later migration that replaces a guard without
//!   it (or adds a guard without it) fails this test.

use access_tests::{TestDb, sqlstate};
use seed::ids;
use tokio_postgres::GenericClient;

/// Trigger functions on tenant tables that can raise but are not write guards of the kind a maintenance
/// window must lift, each with the reason it is safe.
///
/// - `check_self_link`: a deferred consistency check on `guardian_links` (a `self` link needs the guardian
///   to be the student's person). It holds for a consistent copy, and it does not fire on delete.
/// - `check_support_grant_operator`: fires on insert into `support_grants` only, which a copy never
///   carries (platform operators are not part of a demo).
const EXEMPT: [&str; 2] = ["check_self_link", "check_support_grant_operator"];

/// The trigger functions of tenant tables that can raise, as `(name, source)`.
async fn guards(client: &impl GenericClient) -> Vec<(String, String)> {
    client
        .query(
            "SELECT DISTINCT p.proname::text, p.prosrc \
               FROM pg_trigger t \
               JOIN pg_class c ON c.oid = t.tgrelid \
               JOIN pg_namespace n ON n.oid = c.relnamespace \
               JOIN pg_proc p ON p.oid = t.tgfoid \
              WHERE NOT t.tgisinternal AND n.nspname = 'public' \
                AND EXISTS (SELECT FROM pg_attribute a WHERE a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped) \
                AND p.prosrc ~* 'raise\\s+exception' \
              ORDER BY 1",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// The guards that do not start with the check: the check must come before the first statement that
/// decides anything (`raise`, `select`, `perform`).
fn without_the_bypass(guards: &[(String, String)]) -> Vec<String> {
    guards
        .iter()
        .filter(|(name, _)| !EXEMPT.contains(&name.as_str()))
        .filter(|(_, source)| {
            let lower = source.to_lowercase();
            let body = lower.split_once("begin").map_or(lower.as_str(), |(_, body)| body);
            let check = body.find("app.in_maintenance(");
            let first = ["raise", "select ", "perform "].iter().filter_map(|k| body.find(k)).min();
            !matches!((check, first), (Some(c), Some(f)) if c < f)
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_role_cannot_open_a_window_or_write_the_mark() {
    let Some(db) = TestDb::start().await else { return };
    let app = db.app().await;
    for statement in [
        "SELECT app.begin_school_maintenance(gen_random_uuid())",
        "INSERT INTO app.school_maintenance (xid, school_id) VALUES (pg_current_xact_id(), gen_random_uuid())",
        "SELECT * FROM app.school_maintenance",
    ] {
        let err = app.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }
    // The question itself is harmless: false, for any school, with no window.
    let answer: bool = app.query_one("SELECT app.in_maintenance($1)", &[&ids::SIDR]).await.unwrap().get(0);
    assert!(!answer);
    let none: bool = app.query_one("SELECT app.in_maintenance(NULL)", &[]).await.unwrap().get(0);
    assert!(!none);
    // And no role has the right to open a window: not even by name.
    let granted: bool = db
        .owner
        .query_one(
            "SELECT has_function_privilege('manbitna_app', 'app.begin_school_maintenance(uuid)', 'EXECUTE') \
                 OR has_function_privilege('public', 'app.begin_school_maintenance(uuid)', 'EXECUTE')",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(!granted);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outside_a_window_every_guard_behaves_as_before() {
    let Some(db) = TestDb::start().await else { return };
    // The append-only trail and the status history refuse change and deletion, owner included.
    for statement in [
        "DELETE FROM audit_events",
        "UPDATE audit_events SET reason = 'x'",
        "DELETE FROM student_status_changes",
        "UPDATE student_status_changes SET reason = 'xyz'",
        "TRUNCATE audit_events",
    ] {
        let err = db.owner.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }
    // A window for one school is no window for a statement outside any transaction of it.
    let mut owner = db.owner_connection().await;
    let tx = owner.transaction().await.unwrap();
    tx.execute("SELECT app.begin_school_maintenance($1)", &[&ids::SIDR]).await.unwrap();
    tx.commit().await.unwrap();
    let err = owner
        .execute("DELETE FROM audit_events WHERE school_id = $1", &[&ids::SIDR])
        .await
        .expect_err("a window closed with its transaction");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_for_school_a_lets_its_audit_rows_go_and_leaves_school_b_protected() {
    let Some(db) = TestDb::start().await else { return };
    let mut owner = db.owner_connection().await;
    let count = |school: uuid::Uuid| {
        let client = &db.owner;
        async move {
            let n: i64 = client.query_one("SELECT count(*) FROM audit_events WHERE school_id = $1", &[&school]).await.unwrap().get(0);
            n
        }
    };
    let (a_before, b_before) = (count(ids::SIDR).await, count(ids::NOUR).await);
    assert!(a_before > 0 && b_before > 0, "the fixtures hold audit rows of both schools");

    let mut tx = owner.transaction().await.unwrap();
    tx.execute("SELECT app.begin_school_maintenance($1)", &[&ids::SIDR]).await.unwrap();
    let in_window: bool = tx.query_one("SELECT app.in_maintenance($1)", &[&ids::SIDR]).await.unwrap().get(0);
    let other: bool = tx.query_one("SELECT app.in_maintenance($1)", &[&ids::NOUR]).await.unwrap().get(0);
    assert!(in_window && !other);
    // B is refused inside A's window (in a savepoint: the refusal aborts what it is in).
    let nested = tx.transaction().await.unwrap();
    let err = nested
        .execute("DELETE FROM audit_events WHERE school_id = $1", &[&ids::NOUR])
        .await
        .expect_err("school B stays protected inside A's window");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    nested.rollback().await.unwrap();
    // A's own rows go, and so do the status history rows and a session of A.
    let gone = tx.execute("DELETE FROM audit_events WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    assert_eq!(i64::try_from(gone).unwrap(), a_before);
    tx.execute("DELETE FROM student_status_changes WHERE school_id = $1", &[&ids::SIDR]).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(count(ids::SIDR).await, 0);
    assert_eq!(count(ids::NOUR).await, b_before, "B was not touched");
    // The window ended with its transaction: a new row of A is protected again.
    db.owner
        .execute(
            "INSERT INTO audit_events (school_id, actor_kind, action, entity_type, entity_id, request_id) \
             VALUES ($1, 'system', 'x.y', 'school', $1, app.uuid_v7())",
            &[&ids::SIDR],
        )
        .await
        .unwrap();
    let err = db
        .owner
        .execute("DELETE FROM audit_events WHERE school_id = $1", &[&ids::SIDR])
        .await
        .expect_err("the window is over");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finished_windows_are_swept() {
    let Some(db) = TestDb::start().await else { return };
    let mut owner = db.owner_connection().await;
    for _ in 0..12 {
        let tx = owner.transaction().await.unwrap();
        tx.execute("SELECT app.begin_school_maintenance($1)", &[&ids::NOUR]).await.unwrap();
        tx.commit().await.unwrap();
    }
    let rows: i64 = db.owner.query_one("SELECT count(*) FROM app.school_maintenance", &[]).await.unwrap().get(0);
    assert!(rows <= 2, "the table keeps growing: {rows} rows after 12 sequential windows");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_guard_starts_with_the_maintenance_check() {
    let Some(db) = TestDb::start().await else { return };
    let found = guards(&db.owner).await;
    let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
    // The ten guards of data-model.md are among them (and the exemptions are real functions, so the
    // list cannot go stale unseen).
    for expected in [
        "reject_audit_change",
        "reject_append_only_change",
        "calendar_exceptions_guard",
        "groups_guard",
        "teaching_assignments_guard",
        "timetables_guard",
        "timetable_slots_guard",
        "sessions_guard",
        "session_changes_guard",
        "staff_start_guard",
    ] {
        assert!(names.contains(&expected), "{expected} is not a trigger function on a tenant table: {names:?}");
    }
    for exempt in EXEMPT {
        assert!(names.contains(&exempt), "the exemption `{exempt}` names no guard any more: {names:?}");
    }
    let missing = without_the_bypass(&found);
    assert!(
        missing.is_empty(),
        "these trigger functions can refuse a write but do not start with the app.in_maintenance check: {missing:?}. \
         A migration that replaces a guard keeps the first line of 0027; a new guard adds it (or is listed in EXEMPT with its reason)."
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_migration_that_drops_the_check_is_caught() {
    let Some(db) = TestDb::start().await else { return };
    let mut owner = db.owner_connection().await;
    let tx = owner.transaction().await.unwrap();
    // What a later migration might do: replace a guard with its old body, without the first line.
    tx.batch_execute(
        "CREATE OR REPLACE FUNCTION app.groups_guard() RETURNS trigger LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$ \
         BEGIN \
             IF TG_OP = 'INSERT' THEN \
                 RAISE EXCEPTION 'a disabled programme takes no new groups' USING ERRCODE = '23514'; \
             END IF; \
             RETURN NEW; \
         END $$",
    )
    .await
    .unwrap();
    let missing = without_the_bypass(&guards(&tx).await);
    tx.rollback().await.unwrap();
    assert_eq!(missing, vec!["groups_guard".to_string()]);
    // And the real catalog is clean again after the rollback.
    assert!(without_the_bypass(&guards(&db.owner).await).is_empty());
}
