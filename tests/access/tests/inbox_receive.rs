//! FR-006 and FR-009–FR-014. Role-scoped reading and explicit receipt commands.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::inbox::{self, NewThread, NoticeView, ReceiptEvent, Refusal};
use domain::inbox::{Flags, GroupRecipients, Selection};
use seed::{ids, scheduling::groups::ids as group, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn child_filters_and_concurrent_receipts_use_the_current_verified_relationship() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    db.owner.execute(
        "UPDATE group_enrolments SET ends_on = current_date, ended_reason = 'fictional test roster'
         WHERE school_id = $1 AND group_id = $2 AND student_id = $3 AND ends_on IS NULL",
        &[&ids::SIDR, &group::SIDR_FIRST_A, &family::STUDENT_LEILA],
    ).await.unwrap();

    let subject = family::MEMBERSHIP_SIDR_FATIMA;
    let flags = Flags {
        request_acknowledgement: true,
        ..Flags::default()
    };
    let mut conn = db.app().await;
    let teacher = db
        .act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER)
        .await;
    let families = inbox::family_options(&teacher, Some(group::SIDR_FIRST_A), None, 25)
        .await
        .unwrap();
    assert!(
        families
            .iter()
            .any(|option| option.child.id == family::STUDENT_AMINE
                && option.guardian.id == family::GUARDIAN_FATIMA)
    );
    assert!(
        families
            .iter()
            .all(|option| option.child.id != family::STUDENT_LEILA)
    );
    let notice = fixtures::publish(
        &teacher,
        Selection::Groups {
            ids: vec![group::SIDR_FIRST_A],
            recipients: Some(GroupRecipients::Guardians),
        },
        flags,
    )
    .await;
    let thread = inbox::start_thread(
        &teacher,
        NewThread::TeacherContact {
            child: family::STUDENT_AMINE,
            guardian: family::GUARDIAN_FATIMA,
        },
        "موعد تجريبي",
        new_id(),
    )
    .await
    .unwrap();
    teacher.commit().await.unwrap();
    let unrelated = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    assert!(matches!(
        inbox::get_thread(&unrelated, thread, None, 25).await,
        Err(Refusal::Missing)
    ));
    let sibling_filter = inbox::list_notices(
        &unrelated,
        NoticeView::Received,
        Some(family::STUDENT_LEILA),
        None,
        25,
    )
    .await
    .unwrap();
    assert!(sibling_filter.items.is_empty() && sibling_filter.unread_count == 0);
    unrelated.commit().await.unwrap();

    let recipient = db.act_as(&mut conn, subject).await;
    for (child, count) in [(family::STUDENT_AMINE, 1), (family::STUDENT_LEILA, 0)] {
        let page = inbox::list_notices(&recipient, NoticeView::Received, Some(child), None, 25)
            .await
            .unwrap();
        assert_eq!(page.unread_count, count);
        assert_eq!(page.items.len() as i64, count);
    }
    assert!(matches!(
        inbox::record_receipt(
            &recipient,
            notice.id,
            1,
            new_id(),
            ReceiptEvent::Acknowledged
        )
        .await,
        Err(Refusal::AcknowledgementUnavailable)
    ));
    drop(recipient);

    let mut second = db.app().await;
    for event in [ReceiptEvent::Opened, ReceiptEvent::Acknowledged] {
        let one = db.act_as(&mut conn, subject).await;
        let two = db.act_as(&mut second, subject).await;
        let (first, duplicate) = tokio::join!(
            async {
                let r = inbox::record_receipt(&one, notice.id, 1, new_id(), event)
                    .await
                    .unwrap();
                one.commit().await.unwrap();
                r
            },
            async {
                let r = inbox::record_receipt(&two, notice.id, 1, new_id(), event)
                    .await
                    .unwrap();
                two.commit().await.unwrap();
                r
            },
        );
        assert_eq!(first, duplicate);
    }
    let count: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM inbox_recipient_receipts r JOIN inbox_recipients p
           ON p.school_id = r.school_id AND p.id = r.recipient_id
         WHERE p.notice_id = $1 AND p.person_id = $2",
            &[&notice.id, &family::PERSON_FATIMA],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);

    db.owner.execute(
        "WITH closed AS (
            UPDATE guardian_links SET ends_on = current_date, ended_reason = 'fictional replacement'
            WHERE guardian_id = $1 AND student_id = $2 RETURNING *
         )
         INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority,
             starts_on, reason, verified_at, verified_by, verification_document, created_by)
         SELECT app.uuid_v7(), school_id, guardian_id, student_id, relationship, priority, current_date,
             'fictional verified replacement', now(), verified_by, verification_document, created_by FROM closed",
        &[&family::GUARDIAN_FATIMA, &family::STUDENT_AMINE],
    ).await.unwrap();
    let recipient = db.act_as(&mut conn, subject).await;
    let read = inbox::get_notice(&recipient, notice.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.state, "acknowledged");
    recipient.commit().await.unwrap();
}
