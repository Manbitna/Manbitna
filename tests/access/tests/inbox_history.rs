//! FR-012 and FR-022–FR-023. A correction starts a new acknowledgement epoch atomically.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::inbox::{self, Change, ReceiptEvent, Refusal};
use domain::inbox::{Flags, Selection};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_old_acknowledgement_cannot_reach_a_concurrent_corrections_new_epoch() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let (mut office, mut parent) = (db.app().await, db.app().await);
    let req = db.act_as(&mut office, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(
        &req,
        Selection::AllGuardians,
        Flags {
            request_acknowledgement: true,
            ..Flags::default()
        },
    )
    .await;
    req.commit().await.unwrap();

    let parent_id = family::MEMBERSHIP_SIDR_FATIMA;
    let req = db.act_as(&mut parent, parent_id).await;
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Opened)
        .await
        .unwrap();
    req.commit().await.unwrap();
    let correcting = db.act_as(&mut office, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let acknowledging = db.act_as(&mut parent, parent_id).await;
    let (correction, old_ack) = tokio::join!(
        async {
            let correction = inbox::change_notice(
                &correcting,
                notice.id,
                1,
                new_id(),
                "تعديل موعد تجريبي",
                Change::Correct {
                    title: None, body: "الموعد التجريبي الجديد",
                    significant: true,
                    fresh_acknowledgement: true,
                },
            )
            .await
            .unwrap();
            correcting.commit().await.unwrap();
            correction
        },
        async {
            let result = inbox::record_receipt(
                &acknowledging,
                notice.id,
                1,
                new_id(),
                ReceiptEvent::Acknowledged,
            )
            .await;
            if result.is_ok() {
                acknowledging.commit().await.unwrap();
            }
            result
        }
    );
    assert_eq!(correction.sequence, 2);
    assert!(matches!(
        old_ack,
        Ok(ReceiptEvent::Acknowledged) | Err(Refusal::Revision)
    ));
    let req = db.act_as(&mut parent, parent_id).await;
    let current = inbox::get_notice(&req, notice.id).await.unwrap().unwrap();
    assert_eq!(current.state, "not_opened");
    assert_eq!(current.body, "الموعد التجريبي الجديد");
    req.commit().await.unwrap();
    let audits: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'notice.corrected'
           AND reason = 'تعديل موعد تجريبي'",
            &[&notice.id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(audits, 1);
}
