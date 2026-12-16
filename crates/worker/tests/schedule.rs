#![cfg_attr(feature = "demo", allow(unused_imports, dead_code))]
//! The real dispatch table against PostgreSQL (feature 001 T030, research R16): the daily jobs
//! run in the 02:00 UTC tick and only there. Skips without `DATABASE_URL_OWNER` unless
//! `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::{TestDb, seed::ids};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::MemoryTimetableQueue;
use db::tokio_postgres::Client;
use manbitna_worker::schedule::{JOBS, JobContext, NoUsage, run_jobs};

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

const DAY: u64 = 24 * 60 * 60 * 1000;

// A demo build (feature 010) adds an every-tick cleanup that needs a demo database, so an ordinary tick
// is not empty there; the product table is what this test covers.
#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daily_jobs_run_in_the_0200_tick_and_only_there() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));

    // Something for each job to do: an old sign-in code, and a revoked invitation still labelled queued.
    test_db
        .owner
        .execute(
            "INSERT INTO sign_in_codes (id, email, code_hmac, created_at, expires_at) \
             VALUES (app.uuid_v7(), 'old@example.test', sha256('x'::bytea), now() - interval '2 days', now() - interval '2 days' + interval '10 minutes')",
            &[],
        )
        .await
        .unwrap();
    test_db
        .owner
        .execute(
            "UPDATE invitations SET status = 'revoked', revoked_at = now(), queued_until = now() + interval '1 hour' WHERE id = $1",
            &[&ids::INVITATION_SIDR],
        )
        .await
        .unwrap();
    let count = |sql: &'static str| {
        let test_db = test_db.clone();
        async move {
            test_db
                .owner
                .query_one(sql, &[])
                .await
                .unwrap()
                .get::<_, i64>(0)
        }
    };

    // An ordinary tick (03:00): nothing is due.
    let base = 20_000 * DAY;
    let ordinary = base + 3 * 3_600_000;
    let queue = MemoryTimetableQueue::default();
    let ctx = JobContext {
        db: db.clone(),
        now_ms: ordinary,
        timetable: Arc::new(queue.clone()),
        events: Arc::new(app::jobs::MemoryEventsQueue::default()),
        usage: Arc::new(NoUsage),
    };
    // Only the every-tick outbox sweep (004) runs, and it has nothing to send.
    let ordinary_results = run_jobs(&JOBS, &ctx, ordinary).await;
    let ordinary_names: Vec<_> = ordinary_results.iter().map(|(n, _)| *n).collect();
    assert_eq!(ordinary_names, vec!["outbox_sweep"]);
    assert_eq!(count("SELECT count(*) FROM sign_in_codes").await, 1);

    // The 02:00 tick runs all five (002 adds the import purge, 003 the timetable catch-up), and each succeeds.
    let daily = base + 2 * 3_600_000;
    let ctx = JobContext {
        db,
        now_ms: daily,
        timetable: Arc::new(queue.clone()),
        events: Arc::new(app::jobs::MemoryEventsQueue::default()),
        usage: Arc::new(NoUsage),
    };
    let results = run_jobs(&JOBS, &ctx, daily).await;
    let names: Vec<_> = results.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        vec![
            "email_quota_release",
            "sign_in_code_purge",
            "usage_daily",
            "import_purge",
            "timetable.catch_up",
            "register_syncs_purge",
            "outbox_sweep"
        ]
    );
    for (name, result) in &results {
        assert!(result.is_ok(), "{name}: {result:?}");
    }
    assert_eq!(count("SELECT count(*) FROM sign_in_codes").await, 0);
    assert_eq!(
        count("SELECT count(*) FROM invitations WHERE queued_until IS NOT NULL").await,
        0
    );
    // The catch-up sent one message per active school in one batch, and did no reconcile work in the tick.
    assert_eq!(queue.batches().len(), 1);
    assert_eq!(
        queue.messages().len() as i64,
        count("SELECT count(*) FROM schools WHERE status IN ('active', 'suspended')").await
    );
    assert_eq!(count("SELECT count(*) FROM sessions").await, 0);
}
