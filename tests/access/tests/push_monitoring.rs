//! Push monitoring database functions (032 FR-045/FR-046, 037 FR-033/FR-034).
//! Verifies access boundaries, owner-only open stamping, system-only rollups, and operator-only aggregates.

use access_tests::{TestDb, new_id, sqlstate};
use chrono::Utc;
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn push_monitoring_functions_enforce_boundaries() {
    let Some(db) = TestDb::start().await else {
        return;
    };

    // Regular member request cannot call system rollup or operator console functions.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = Utc::now().date_naive();

    let err = req
        .tx
        .query_one("SELECT app.rollup_push_daily_stats($1)", &[&today])
        .await
        .expect_err("member cannot run rollup");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
    drop(req);

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .query("SELECT * FROM app.operator_push_summary(NULL, 7)", &[])
        .await
        .expect_err("member cannot call operator_push_summary");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
    drop(req);

    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let err = req
        .tx
        .query("SELECT * FROM app.operator_push_reachability(NULL)", &[])
        .await
        .expect_err("member cannot call operator_push_reachability");
    assert_eq!(sqlstate(&err).as_deref(), Some("42501"));
    drop(req);

    // System job can run rollup_push_daily_stats.
    let mut app = db.app().await;
    let job = db::context::begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    let rolled: i64 = job
        .tx
        .query_one("SELECT app.rollup_push_daily_stats($1)", &[&today])
        .await
        .unwrap()
        .get(0);
    assert!(rolled >= 0);
    job.commit().await.unwrap();

    // Unknown/spoofed dispatch returns zero rows from record_push_open.
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let rows = req
        .tx
        .query("SELECT * FROM app.record_push_open($1, $2)", &[&new_id(), &new_id()])
        .await
        .unwrap();
    assert!(rows.is_empty());
}
