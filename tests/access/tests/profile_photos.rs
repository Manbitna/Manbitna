//! 024 FR-004, FR-007. Portrait history is tenant-scoped and append-only.

use access_tests::family::seed_both_schools;
use access_tests::{TestDb, new_id};
use db::profile_photos::{Change, append, current, lock};
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn photo_revisions_are_attributable_and_invisible_to_other_schools() {
    let Some(db) = TestDb::start().await else { return };
    let (sidr, nour) = seed_both_schools(&db.owner).await;
    let mut app = db.app().await;
    let first = new_id();
    let second = new_id();
    let remove = new_id();
    let actor = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let req = db.act_as(&mut app, actor).await;
    assert_eq!(current(&req, sidr.student_person).await.unwrap(), None);
    lock(&req, sidr.student_person).await.unwrap();
    append(&req, sidr.student_person, first, Change::Enrolment).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(current(&req, sidr.student_person).await.unwrap(), None);
    assert_eq!(current(&req, nour.student_person).await.unwrap(), None);
    assert!(append(&req, sidr.student_person, new_id(), Change::ProfileUpdate).await.is_err());
    req.rollback().await.unwrap();

    let req = db.act_as(&mut app, actor).await;
    assert_eq!(current(&req, sidr.student_person).await.unwrap(), Some(first));
    lock(&req, sidr.student_person).await.unwrap();
    append(&req, sidr.student_person, second, Change::ProfileUpdate).await.unwrap();
    assert_eq!(current(&req, sidr.student_person).await.unwrap(), Some(second));
    req.commit().await.unwrap();

    let req = db.act_as(&mut app, actor).await;
    lock(&req, sidr.student_person).await.unwrap();
    append(&req, sidr.student_person, remove, Change::ProfileRemove).await.unwrap();
    assert_eq!(current(&req, sidr.student_person).await.unwrap(), None);
    let rows = req.tx.query(
        "SELECT revision, actor_id, reason FROM profile_photo_revisions ORDER BY position",
        &[],
    ).await.unwrap();
    let observed: Vec<_> = rows.iter().map(|row| (
        row.get::<_, uuid::Uuid>(0), row.get::<_, uuid::Uuid>(1), row.get::<_, String>(2),
    )).collect();
    assert_eq!(observed, [
        (first, actor, "enrolment".to_string()),
        (second, actor, "profile_update".to_string()),
        (remove, actor, "profile_remove".to_string()),
    ]);
    req.commit().await.unwrap();

    let count: i64 = app.query_one("SELECT count(*) FROM profile_photo_revisions", &[]).await.unwrap().get(0);
    assert_eq!(count, 0, "rows require verified request context");
    let req = db.act_as(&mut app, actor).await;
    assert!(req.tx.execute("DELETE FROM profile_photo_revisions WHERE revision = $1", &[&first]).await.is_err());
}
