//! 005 FR-018 and FR-019. Reminders use the current acknowledgement epoch.

use access_tests::{TestDb, new_id};
use db::inbox::{self, NoticeView, ReceiptEvent};
use domain::inbox::{Content, Flags, Selection};
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outstanding_reminders_appear_in_app_and_stop_after_acknowledgement() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let draft = inbox::create_draft(
        &req,
        new_id(),
        &Content {
            title: None, body: "إعلان يحتاج إلى تأكيد".into(),
            flags: Flags {
                request_acknowledgement: true,
                ..Flags::default()
            },
            selection: Selection::AllGuardians,
        },
    )
    .await
    .unwrap();
    let preview = inbox::preview(&req, draft.id).await.unwrap();
    let notice = inbox::publish(
        &req,
        draft.id,
        draft.revision,
        &preview.audience_digest,
        new_id(),
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Opened)
        .await
        .unwrap();
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Acknowledged)
        .await
        .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let key = new_id();
    let first = inbox::remind(&req, notice.id, 1, key).await.unwrap();
    let replay = inbox::remind(&req, notice.id, 1, key).await.unwrap();
    assert_eq!(first, replay);
    assert_eq!(first.target_count, 1);
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    assert!(
        inbox::get_notice(&req, notice.id)
            .await
            .unwrap()
            .unwrap()
            .last_reminded_at
            .is_none()
    );
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let page = inbox::list_notices(&req, NoticeView::Received, None, None, 25)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(page.items[0].last_reminded_at.is_some());
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Opened)
        .await
        .unwrap();
    inbox::record_receipt(&req, notice.id, 1, new_id(), ReceiptEvent::Acknowledged)
        .await
        .unwrap();
    assert!(
        inbox::get_notice(&req, notice.id)
            .await
            .unwrap()
            .unwrap()
            .last_reminded_at
            .is_none()
    );
    req.commit().await.unwrap();
}
