//! Isolation between copies (feature 010 T026; FR-008, SC-003; constitution II).
//!
//! A copy is a school like any other, so everything the product proves about tenants holds between two
//! copies. These tests run the product's own entry path (`app.demo_enter`, then `app.begin_request`) for
//! every persona of one copy and look at everything of another:
//!
//! - a session of copy A reads nothing of copy B, in every tenant table of the access suite's matrix;
//! - no account has memberships in two copies;
//! - an entry with a visit of copy A and a persona key cannot open copy B.

use access_tests::demo::{day_in_week, enter, new_copy, visit};
use access_tests::{CONVERSATION_TABLES, DEMO_TENANT_TABLES, PROFILE_PHOTO_TABLES, PAPER_TABLES, PRIVATE_TABLES, PROGRESS_TABLES, TENANT_TABLES, TIMETABLE_TABLES, TestDb, new_id, new_token_hash};
use db::context::begin_request;
use uuid::Uuid;

const PERSONAS: [&str; 7] = ["director", "administrator", "finance_officer", "teacher", "guardian", "student", "adult_learner"];

async fn ready() -> Option<TestDb> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    Some(db)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_of_one_copy_reads_nothing_of_another_in_any_tenant_table() {
    let Some(db) = ready().await else { return };
    let a = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    let b = new_copy(&db.owner, &visit(2), day_in_week(0)).await;
    let tables: Vec<(&str, &str)> = TENANT_TABLES
        .iter()
        .chain(TIMETABLE_TABLES.iter())
        .chain(access_tests::imports::IMPORT_TABLES.iter())
        .chain(access_tests::attendance::ATTENDANCE_TABLES.iter())
        .chain(access_tests::inbox::INBOX_TABLES.iter())
        .chain(access_tests::tuition::TUITION_TABLES.iter())
        .chain(PROFILE_PHOTO_TABLES.iter())
        .chain(PROGRESS_TABLES.iter())
        .chain(PAPER_TABLES.iter())
        .chain(CONVERSATION_TABLES.iter())
        .chain(PRIVATE_TABLES.iter())
        .chain(DEMO_TENANT_TABLES.iter())
        .copied()
        .collect();
    for persona in PERSONAS {
        let session = new_token_hash();
        let (status, membership) = enter(&db.owner, &visit(1), persona, &session).await;
        assert_eq!(status, "ok", "{persona}");
        let mut app = db.app().await;
        let request = begin_request(&mut app, &session, membership.unwrap(), new_id()).await.unwrap().expect("a persona session opens its copy");
        assert_eq!(request.actor.school_id, a);
        for (table, key) in &tables {
            // Demo tables with no grant to the app role are read through functions only; skip the ones
            // the product role may not select (demo_personas), and ask the rest.
            if *table == "demo_personas" {
                continue;
            }
            let (all, of_b, of_a): (i64, i64, i64) = {
                let row = request
                    .tx
                    .query_one(
                        &format!("SELECT count(*), count(*) FILTER (WHERE {key} = $1), count(*) FILTER (WHERE {key} = $2) FROM {table}"),
                        &[&b, &a],
                    )
                    .await
                    .unwrap_or_else(|e| panic!("{persona}: {table}: {e}"));
                (row.get(0), row.get(1), row.get(2))
            };
            assert_eq!(of_b, 0, "{persona} reads {of_b} rows of copy B in `{table}`");
            assert_eq!(all, of_a, "{persona} sees rows of no copy of its own in `{table}`");
        }
        // The functions that read the school's data read only the school of the context.
        let sessions: i64 = request
            .tx
            .query_one("SELECT count(*) FROM app.desired_sessions(DATE '2026-11-29', DATE '2026-12-06') WHERE school_id <> $1", &[&a])
            .await
            .unwrap()
            .get(0);
        assert_eq!(sessions, 0);
        request.commit().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_persona_session_of_one_copy_cannot_open_the_memberships_of_another() {
    let Some(db) = ready().await else { return };
    let a = new_copy(&db.owner, &visit(1), day_in_week(0)).await;
    let b = new_copy(&db.owner, &visit(2), day_in_week(0)).await;
    let session = new_token_hash();
    let (status, membership_a) = enter(&db.owner, &visit(1), "director", &session).await;
    assert_eq!(status, "ok");
    let membership_b: Uuid = db
        .owner
        .query_one("SELECT m.id FROM memberships m WHERE m.school_id = $1 AND m.role = 'director'", &[&b])
        .await
        .unwrap()
        .get(0);
    let mut app = db.app().await;
    // The entry function opens only the visit's own copy, whatever persona key is asked.
    let school: Uuid = db.owner.query_one("SELECT school_id FROM memberships WHERE id = $1", &[&membership_a.unwrap()]).await.unwrap().get(0);
    assert_eq!(school, a);
    // The product's entry function refuses the other copy's membership for this session.
    let refused = begin_request(&mut app, &session, membership_b, new_id()).await.unwrap();
    assert!(refused.is_none(), "a session of copy A opened a membership of copy B");
    drop(refused);
    // An unknown visit has no copy, and an unknown persona is no persona.
    assert_eq!(enter(&db.owner, &visit(77), "director", &new_token_hash()).await.0, "copy_ended");
    assert_eq!(enter(&db.owner, &visit(1), "operator", &new_token_hash()).await.0, "unknown_persona");
    assert_eq!(enter(&db.owner, &visit(1), "../b", &new_token_hash()).await.0, "unknown_persona");
    // A role change revokes the earlier session of the same copy, and no session of copy B.
    let _ = enter(&db.owner, &visit(2), "teacher", &new_token_hash()).await;
    let second = new_token_hash();
    assert_eq!(enter(&db.owner, &visit(1), "teacher", &second).await.0, "ok");
    let revoked = begin_request(&mut app, &session, membership_a.unwrap(), new_id()).await.unwrap();
    assert!(revoked.is_none(), "a role change must revoke the previous session");
    drop(revoked);
    let reason: Option<String> =
        db.owner.query_one("SELECT revoked_reason FROM auth_sessions WHERE token_hash = $1", &[&session]).await.unwrap().get(0);
    assert_eq!(reason.as_deref(), Some("demo role change"));
    let b_live: i64 = db
        .owner
        .query_one(
            "SELECT count(DISTINCT s.id) FROM auth_sessions s JOIN memberships m ON m.account_id = s.account_id WHERE m.school_id = $1 AND s.revoked_at IS NULL",
            &[&b],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(b_live, 1, "copy B keeps its own session");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_account_has_memberships_in_two_copies() {
    let Some(db) = ready().await else { return };
    for n in 1..=3 {
        new_copy(&db.owner, &visit(n), day_in_week(0)).await;
    }
    let shared: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM (SELECT m.account_id FROM memberships m \
               WHERE m.account_id IS NOT NULL \
                 AND (m.school_id IN (SELECT school_id FROM demo_copies) OR m.school_id IN (SELECT school_id FROM demo_template)) \
               GROUP BY m.account_id HAVING count(DISTINCT m.school_id) > 1) x",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(shared, 0, "an account has memberships in two demo schools");
    let emails: i64 = db
        .owner
        .query_one("SELECT count(*) FROM accounts WHERE email::text LIKE '%@demo.manbitna.invalid'", &[])
        .await
        .unwrap()
        .get(0);
    // The template's accounts (the seven personas', and the guardians who opened the latest notice) and as
    // many for each of the three copies, each with its own address.
    let template_accounts: i64 = db
        .owner
        .query_one("SELECT count(DISTINCT account_id) FROM memberships WHERE school_id IN (SELECT school_id FROM demo_template)", &[])
        .await
        .unwrap()
        .get(0);
    assert!(template_accounts >= 7);
    // And the fictional platform support account of the past access (053), copied through its audit events.
    let template_accounts = template_accounts + 1;
    assert_eq!(emails, 4 * template_accounts);
    let distinct: i64 = db.owner.query_one("SELECT count(DISTINCT email) FROM accounts WHERE email::text LIKE '%@demo.manbitna.invalid'", &[]).await.unwrap().get(0);
    assert_eq!(distinct, 4 * template_accounts);
}
