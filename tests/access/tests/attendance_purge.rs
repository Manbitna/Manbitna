//! Daily purge of `register_syncs` receipts (> 30 days, current school only, through `app.begin_job`)
//! (feature 004 US3 T086; research R19; data-model.md `Register sync receipt`).

use access_tests::attendance::{seed_both_schools, start};
use access_tests::new_id;
use db::context::begin_job;
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attendance_purge_removes_only_expired_receipts_of_current_school() {
    let Some(db) = start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;

    // Insert one expired (40 days) and one fresh (5 days) receipt in Sidr, plus one expired in Nour.
    let sidr_old = new_id();
    let sidr_new = new_id();
    let nour_old = new_id();
    for (school, batch, sess, by, age) in [
        (ids::SIDR, sidr_old, sidr.rows.session, sidr.rows.created_by, "40 days"),
        (ids::SIDR, sidr_new, sidr.rows.session, sidr.rows.created_by, "5 days"),
        (ids::NOUR, nour_old, nour.rows.session, nour.rows.created_by, "40 days"),
    ] {
        db.owner
            .execute(
                &format!(
                    "INSERT INTO register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_at, received_by) \
                     VALUES ($1, $2, $3, 'marks', sha256('x'::bytea), '{{}}'::jsonb, now() - interval '{age}', $4)"
                ),
                &[&school, &batch, &sess, &by],
            )
            .await
            .unwrap();
    }

    // Run purge only in Sidr's system job context.
    let mut app = db.app().await;
    let job = begin_job(&mut app, ids::SIDR, new_id()).await.unwrap();
    let removed = db::registers::purge_register_syncs(&job.tx).await.unwrap();
    job.commit().await.unwrap();
    assert_eq!(removed, 1, "only Sidr's expired receipt is purged");

    let exists = |batch: uuid::Uuid| {
        let owner = &db.owner;
        async move {
            owner
                .query_one("SELECT EXISTS (SELECT 1 FROM register_syncs WHERE batch_id = $1)", &[&batch])
                .await
                .unwrap()
                .get::<_, bool>(0)
        }
    };
    assert!(!exists(sidr_old).await, "Sidr expired receipt removed");
    assert!(exists(sidr_new).await, "Sidr fresh receipt kept");
    assert!(exists(nour_old).await, "Nour expired receipt untouched by Sidr's job");
}
