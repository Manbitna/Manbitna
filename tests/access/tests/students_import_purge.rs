//! The purge of stale imports (feature 002 T071; research R10): `app.purge_stale_imports()` cancels the
//! batches left unconfirmed for 7 days, erases the payload and every derived key of ended batches, handles
//! at most 50 batches per call, touches only the school entered through `app.begin_job`, and the job
//! `import_purge` is in the dispatch table of `crates/worker/src/schedule.rs` and runs in the 02:00 UTC
//! tick.

use access_tests::imports::{apply_all, confirm, row, seed_batch, upload};
use access_tests::{TestDb, new_id, sqlstate};
use db::context::begin_job;
use domain::import::DateFormat;
use seed::ids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

/// Runs the purge as the system job of `school`; returns how many batches it handled.
async fn purge(db: &TestDb, school: Uuid) -> i32 {
    let mut conn = db.app().await;
    let job = begin_job(&mut conn, school, new_id()).await.unwrap();
    let n = db::imports::purge_stale(&job.tx).await.unwrap();
    job.commit().await.unwrap();
    n
}

async fn leftovers(db: &TestDb, batch: Uuid) -> i64 {
    db.owner
        .query_one(
            "SELECT count(*) FROM import_rows WHERE batch_id = $1 AND (input IS NOT NULL OR student_name_key IS NOT NULL \
              OR student_dob IS NOT NULL OR cardinality(guardian_name_keys) > 0 OR cardinality(guardian_phones) > 0)",
            &[&batch],
        )
        .await
        .unwrap()
        .get(0)
}

async fn status(db: &TestDb, batch: Uuid) -> String {
    db.owner.query_one("SELECT status::text FROM import_batches WHERE id = $1", &[&batch]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_batch_unconfirmed_for_seven_days_is_cancelled_and_erased_and_a_younger_one_is_left_alone() {
    let Some(db) = TestDb::start().await else { return };
    let stale = upload(&db, DIRECTOR, &[row(2, "طالب قديم", "2014-01-01", "ذكر", &[("ولي", "أب", "+213555840001")])], DateFormat::Auto, true).await;
    db.owner.execute("UPDATE import_batches SET created_at = now() - interval '7 days 1 minute' WHERE id = $1", &[&stale]).await.unwrap();
    assert_eq!(purge(&db, ids::SIDR).await, 1);
    assert_eq!(status(&db, stale).await, "cancelled");
    assert_eq!(leftovers(&db, stale).await, 0, "input, name keys, student_dob and guardian_phones are erased");
    let (purged, students): (bool, i64) = {
        let r = db
            .owner
            .query_one("SELECT payload_purged_at IS NOT NULL, (SELECT count(*) FROM import_rows WHERE batch_id = $1 AND student_id IS NOT NULL) FROM import_batches WHERE id = $1", &[&stale])
            .await
            .unwrap();
        (r.get(0), r.get(1))
    };
    assert!(purged);
    assert_eq!(students, 0, "nothing was created");
    // The cancellation is recorded by the system.
    let event: (String, Option<String>) = {
        let r = db.owner.query_one("SELECT actor_kind::text, reason FROM audit_events WHERE action = 'import.cancelled' AND entity_id = $1", &[&stale]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(event, ("system".to_string(), Some("stale_after_7_days".to_string())));

    // A batch 6 days old keeps its payload: the clock has not run out.
    let young = upload(&db, DIRECTOR, &[row(2, "طالب حديث", "2014-01-01", "ذكر", &[("ولي", "أب", "")])], DateFormat::Auto, true).await;
    db.owner.execute("UPDATE import_batches SET created_at = now() - interval '6 days 23 hours' WHERE id = $1", &[&young]).await.unwrap();
    assert_eq!(purge(&db, ids::SIDR).await, 0);
    assert_eq!(status(&db, young).await, "analysed");
    assert!(leftovers(&db, young).await > 0);
    // Nothing is repeated on the next run.
    assert_eq!(purge(&db, ids::SIDR).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_confirmed_batch_is_never_cancelled_and_an_ended_batch_with_leftovers_is_erased() {
    let Some(db) = TestDb::start().await else { return };
    let applying = upload(&db, DIRECTOR, &[row(2, "طالب قيد التطبيق", "2014-01-01", "ذكر", &[("ولي", "أب", "")])], DateFormat::Auto, true).await;
    confirm(&db, DIRECTOR, applying, false).await.unwrap();
    db.owner.execute("UPDATE import_batches SET created_at = now() - interval '30 days' WHERE id = $1", &[&applying]).await.unwrap();
    assert_eq!(purge(&db, ids::SIDR).await, 0, "a batch being applied is not stale");
    assert_eq!(status(&db, applying).await, "applying");
    apply_all(&db, DIRECTOR, applying).await;

    // A completed batch whose payload came back (a restore, a bug) is erased by the purge.
    db.owner
        .execute(
            "UPDATE import_rows SET input = '{}'::jsonb, student_name_key = 'x', student_dob = DATE '2014-01-01', \
                    guardian_name_keys = ARRAY['y'], guardian_phones = ARRAY['+213555840002'] WHERE batch_id = $1",
            &[&applying],
        )
        .await
        .unwrap();
    assert!(leftovers(&db, applying).await > 0);
    assert_eq!(purge(&db, ids::SIDR).await, 1);
    assert_eq!(leftovers(&db, applying).await, 0);
    assert_eq!(status(&db, applying).await, "completed", "an ended batch keeps its status");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn at_most_fifty_batches_are_handled_per_call() {
    let Some(db) = TestDb::start().await else { return };
    // 55 ended batches that still hold a payload (inserted as the owner; one open batch per school does not apply to them).
    for _ in 0..55 {
        let (batch, _) = seed_batch(&db.owner, ids::SIDR, DIRECTOR).await;
        db.owner.execute("UPDATE import_batches SET status = 'completed', completed_at = now() WHERE id = $1", &[&batch]).await.unwrap();
    }
    assert_eq!(purge(&db, ids::SIDR).await, 50);
    assert_eq!(purge(&db, ids::SIDR).await, 5);
    assert_eq!(purge(&db, ids::SIDR).await, 0);
    let left: i64 = db.owner.query_one("SELECT count(*) FROM import_rows WHERE school_id = $1 AND input IS NOT NULL", &[&ids::SIDR]).await.unwrap().get(0);
    assert_eq!(left, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_purge_touches_only_the_school_entered_through_begin_job() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, _) = seed_batch(&db.owner, ids::SIDR, DIRECTOR).await;
    let (nour, _) = seed_batch(&db.owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    for b in [sidr, nour] {
        db.owner.execute("UPDATE import_batches SET status = 'uploading', created_at = now() - interval '9 days' WHERE id = $1", &[&b]).await.unwrap();
    }
    assert_eq!(purge(&db, ids::SIDR).await, 1);
    assert_eq!(status(&db, sidr).await, "cancelled");
    assert_eq!(status(&db, nour).await, "uploading", "the other school is untouched");
    assert!(leftovers(&db, nour).await > 0);
    assert_eq!(purge(&db, ids::NOUR).await, 1);
    assert_eq!(status(&db, nour).await, "cancelled");
    assert_eq!(leftovers(&db, nour).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_system_job_may_call_it() {
    let Some(db) = TestDb::start().await else { return };
    // A member's request is refused, and so is a connection with no context.
    {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, DIRECTOR).await;
        let err = req.tx.query_one("SELECT app.purge_stale_imports()", &[]).await.expect_err("a member's request");
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
    }
    let conn = db.app().await;
    let err = conn.query_one("SELECT app.purge_stale_imports()", &[]).await.expect_err("no context");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{err}");
}

#[test]
fn the_job_is_in_the_dispatch_table_and_runs_in_the_daily_tick() {
    let source = include_str!("../../../crates/worker/src/schedule.rs");
    let at = source.find("name: \"import_purge\"").expect("the job `import_purge` is in the dispatch table");
    let row = &source[at..source.len().min(at + 120)];
    assert!(row.contains("Cadence::Daily"), "import_purge runs in the 02:00 UTC tick: {row}");
    assert!(!source.contains("0 2 * * *"), "no cron trigger of its own");
}
