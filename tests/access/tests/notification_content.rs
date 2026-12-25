//! 050 FR-019: a claimed dispatch says what its source is, from names, titles and states only.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::context::begin_job;
use db::inbox::{dispatch, facts};
use domain::inbox::{Flags, Selection};
use domain::message::{Kind, Sender, Variant};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_notice_dispatch_reads_its_title_and_sender_and_only_in_its_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-device-050"), new_id()).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let flags = Flags { important: true, request_acknowledgement: true, ..Flags::default() };
    let notice = fixtures::publish(&req, Selection::AllGuardians, flags).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    let target = dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap().target.unwrap();
    let found = facts::for_dispatch(&job, work.dispatches[0], target.membership_id, false).await.unwrap().unwrap();
    assert_eq!(found.kind, Kind::UrgentNotice);
    assert_eq!(found.facts.variant, Variant::Published);
    assert_eq!(found.facts.sender, Some(Sender::Office));
    assert!(found.facts.child.is_none());
    job.commit().await.unwrap();

    // The same dispatch id means nothing to a job of another school.
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(facts::for_dispatch(&job, work.dispatches[0], target.membership_id, false).await.unwrap().is_none());
    job.commit().await.unwrap();
}
