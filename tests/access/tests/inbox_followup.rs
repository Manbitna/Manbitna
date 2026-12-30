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

/// 005 FR-019: a notice that asks for no acknowledgement reminds whoever has not opened it, an opening settles the
/// reminder, and each guardian shows with the pupils it concerns, for a teacher only those within reach. The sent
/// list holds what a person wrote (FR-041).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unopened_recipients_are_reminded_and_show_their_pupils_within_reach() {
    use db::inbox::Refusal;
    use domain::inbox::GroupRecipients;
    use seed::scheduling::groups::ids as groups;

    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let req = db.act_as(&mut conn, director).await;
    let notice = access_tests::inbox::publish(&req, Selection::AllGuardians, Flags::default()).await.id;
    let written = inbox::list_notices(&req, NoticeView::Sent, None, None, 25).await.unwrap().items;
    assert!(written.iter().any(|n| n.reference.id == notice && n.author.is_some()), "a colleague's notice shows its author to the office");
    req.commit().await.unwrap();

    let (karim, fatima) = (family::MEMBERSHIP_SIDR_KARIM, family::MEMBERSHIP_SIDR_FATIMA);
    let req = db.act_as(&mut conn, karim).await;
    inbox::record_receipt(&req, notice, 1, new_id(), ReceiptEvent::Opened).await.unwrap();
    assert!(inbox::get_notice(&req, notice).await.unwrap().unwrap().author.is_none(), "a family never learns who wrote for the office");
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, director).await;
    let status = inbox::recipient_status(&req, notice, None, 25).await.unwrap();
    let of_fatima = status.iter().find(|r| r.label.contains("فاطمة")).unwrap();
    assert!(of_fatima.state == "not_opened" && of_fatima.pupils.iter().any(|p| p.contains("أمين")));
    let everyone = of_fatima.pupils.len();
    assert_eq!(inbox::remind(&req, notice, 1, new_id()).await.unwrap().target_count, 1, "only who has not opened it");
    req.commit().await.unwrap();
    let reminded = async |member| {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, member).await;
        inbox::get_notice(&req, notice).await.unwrap().unwrap().last_reminded_at.is_some()
    };
    assert!(reminded(fatima).await && !reminded(karim).await);
    let req = db.act_as(&mut conn, fatima).await;
    inbox::record_receipt(&req, notice, 1, new_id(), ReceiptEvent::Opened).await.unwrap();
    req.commit().await.unwrap();
    assert!(!reminded(fatima).await, "opening settles it");
    let req = db.act_as(&mut conn, director).await;
    assert_eq!(inbox::remind(&req, notice, 1, new_id()).await.unwrap().target_count, 0);
    req.commit().await.unwrap();

    // The teacher's own notice: the pupil of that class, not the family's other children.
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let req = db.act_as(&mut conn, teacher).await;
    let class = Selection::Groups { ids: vec![groups::SIDR_FIRST_A], recipients: Some(GroupRecipients::Guardians) };
    let own = access_tests::inbox::publish(&req, class, Flags::default()).await.id;
    assert!(matches!(inbox::recipient_status(&req, notice, None, 25).await, Err(Refusal::Missing)), "the office's notice is not theirs to follow");
    let shown: Vec<String> = inbox::recipient_status(&req, own, None, 25).await.unwrap().into_iter().find(|r| r.label.contains("فاطمة")).unwrap().pupils;
    let in_class: Vec<String> = db.owner.query(
        "SELECT DISTINCT coalesce(p.name_ar, p.name_latin) FROM group_enrolments e JOIN students s ON s.id = e.student_id AND s.status = 'enrolled'
         JOIN persons p ON p.id = s.person_id JOIN guardian_links l ON l.student_id = s.id AND l.guardian_id = $2 AND l.verified_at IS NOT NULL
         WHERE e.group_id = $1 AND daterange(e.starts_on, e.ends_on) @> current_date ORDER BY 1", &[&groups::SIDR_FIRST_A, &family::GUARDIAN_FATIMA],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(shown, in_class);
    assert!(shown.len() <= everyone);
}
