//! 044 FR-023, plan "Amendment 2026-12-23": what combined roles cost. Three roles of one person, round trips
//! counted on the wire and the server's work timed on a warm database.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::Instant;

use access_tests::attendance::{Who, start};
use access_tests::new_id;

use crate::attendance_budget::WireCounter;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn three_roles_stay_within_the_subrequest_limit() {
    let Some(db) = start().await else { return };
    // Amina: teacher and guardian already; an administrator makes three.
    let third = new_id();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, account_id, person_id, role, starts_on) \
             SELECT $2, school_id, account_id, person_id, 'administrator', starts_on FROM memberships WHERE id = $1",
            &[&Who::Amina.membership(), &third],
        )
        .await
        .expect("a third role");

    let mut wire = WireCounter::connect(db.app_config()).await;
    let trips = wire.trips.clone();
    let now = chrono::Utc::now();
    for q in ["", "غياب مريم"] {
        for roles in ["", "all"] {
            let query = HashMap::from([("q".to_string(), q.to_string()), ("roles".to_string(), roles.to_string())]);
            let params = app::spotlight::Params::read(&query);
            let hash = db.session_for(Who::Amina.membership()).await;
            let req = db::context::begin_request(&mut wire.client, &hash, Who::Amina.membership(), new_id()).await.unwrap().expect("a membership");
            trips.store(0, Ordering::SeqCst);
            let started = Instant::now();
            let pending = app::spotlight::run_roles(req, &hash, &params, now).await.unwrap();
            let answer = pending.finish(&mut wire.client, &hash, &params, now).await.unwrap().expect("answer");
            println!("q={q:?} roles={roles:?}: {} trips, {:.1} ms, {} rows", trips.load(Ordering::SeqCst), started.elapsed().as_secs_f64() * 1000.0, answer.rows.len());
            // The request's own entry (not counted here) takes under 10.
            assert!(trips.load(Ordering::SeqCst) <= 40, "over the Workers limit of 50 subrequests");
        }
    }
}
