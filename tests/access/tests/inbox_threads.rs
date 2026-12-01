//! 005 FR-013–FR-016. Participant checks and deliberate office review.

use access_tests::{TestDb, new_id};
use db::inbox::{self, NewThread, Refusal, ThreadAction};
use seed::{ids, students::ids as family};
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_threads_keep_private_replies_scoped_and_freeze_a_review_retry() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA],
    ).await.unwrap();

    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let first = "هل موعد الدرس يوم الأربعاء؟";
    let thread = inbox::start_thread(
        &req,
        NewThread::OfficeEnquiry {
            child: family::STUDENT_AMINE,
        },
        first,
        new_id(),
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    assert!(matches!(
        inbox::review_thread(&req, thread, None, "غير مصرح", new_id()).await,
        Err(Refusal::Forbidden)
    ));
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    req.commit().await.unwrap();

    let assignee: Uuid = db.owner.query_one(
        "SELECT assignee_id FROM inbox_thread_events WHERE school_id = $1 AND thread_id = $2 AND kind = 'assigned'",
        &[&ids::SIDR, &thread],
    ).await.unwrap().get(0);
    let req = db.act_as(&mut conn, assignee).await;
    inbox::change_thread(
        &req,
        thread,
        ThreadAction::Assign(ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        new_id(),
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, assignee).await;
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    req.commit().await.unwrap();

    let req = db
        .act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER)
        .await;
    inbox::change_thread(&req, thread, ThreadAction::Resolve, new_id())
        .await
        .unwrap();
    assert!(
        inbox::get_thread(&req, thread, None, 25)
            .await
            .unwrap()
            .thread
            .resolved
    );
    req.commit().await.unwrap();

    let review_id = new_id();
    let reason = "متابعة استفسار من ولي الأمر";
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    let detail = inbox::review_thread(&req, thread, None, reason, review_id)
        .await
        .unwrap();
    assert!(
        detail
            .entries
            .iter()
            .any(|entry| entry.text.as_deref() == Some(first))
    );
    assert!(!detail.thread.can_reply);
    req.commit().await.unwrap();

    let latest = "أرجو التأكيد مجدداً";
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    inbox::send_thread_message(&req, thread, latest, new_id())
        .await
        .unwrap();
    let guardian_view = inbox::get_thread(&req, thread, None, 25).await.unwrap();
    assert!(!guardian_view.thread.resolved);
    assert!(
        guardian_view
            .entries
            .iter()
            .any(|e| e.kind == "reviewed" && e.text.as_deref() == Some(reason))
    );
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let replay = inbox::review_thread(&req, thread, None, reason, review_id)
        .await
        .unwrap();
    assert!(
        !replay
            .entries
            .iter()
            .any(|e| e.text.as_deref() == Some(latest))
    );
    let count: i64 = req
        .tx
        .query_one(
            "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'thread.reviewed'",
            &[&thread],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backup_sees_only_handover_metadata_until_an_audited_takeover() {
    use db::inbox::{ThreadView, list_thread_view};

    let Some(db) = TestDb::start().await else {
        return;
    };
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA],
    ).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let thread = inbox::start_thread(
        &req,
        NewThread::OfficeEnquiry {
            child: family::STUDENT_AMINE,
        },
        "Private enquiry",
        new_id(),
    )
    .await
    .unwrap();
    req.commit().await.unwrap();
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let req = db.act_as(&mut conn, director).await;
    assert!(
        list_thread_view(&req, ThreadView::Handover, None, 25)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    req.commit().await.unwrap();

    db.owner.execute(
        "UPDATE memberships SET status = 'ended', ends_on = current_date, ended_reason = 'fictional handover'
         WHERE school_id = $1 AND role = 'administrator' AND status = 'active'", &[&ids::SIDR],
    ).await.unwrap();
    let req = db.act_as(&mut conn, director).await;
    let handover = list_thread_view(&req, ThreadView::Handover, None, 25)
        .await
        .unwrap();
    assert_eq!(handover.len(), 1);
    assert_eq!(handover[0].id, thread);
    assert!(handover[0].label.is_empty() && !handover[0].can_reply && !handover[0].can_resolve);
    assert!(matches!(
        inbox::get_thread(&req, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    inbox::change_thread(&req, thread, ThreadAction::Assign(director), new_id())
        .await
        .unwrap();
    assert!(
        inbox::get_thread(&req, thread, None, 25)
            .await
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.text.as_deref() == Some("Private enquiry"))
    );
    assert!(
        list_thread_view(&req, ThreadView::Handover, None, 25)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        list_thread_view(&req, ThreadView::Office, None, 25)
            .await
            .unwrap()[0]
            .id,
        thread
    );
    req.commit().await.unwrap();
    let reason: String = db.owner.query_one(
        "SELECT reason FROM inbox_thread_events WHERE thread_id = $1 ORDER BY sequence DESC LIMIT 1", &[&thread],
    ).await.unwrap().get(0);
    assert_eq!(reason, "backup_takeover");
}
