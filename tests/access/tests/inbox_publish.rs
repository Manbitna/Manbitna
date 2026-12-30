//! 005 FR-002–FR-006 and FR-008. Exercise the same publish transaction as both clients.

use access_tests::{TestDb, new_id};
use db::inbox::{self, Refusal};
use domain::inbox::{Content, GroupRecipients, Selection};
use seed::{ids, scheduling::groups::ids as groups, students::ids as family};
use uuid::Uuid;

fn draft(group_ids: Vec<Uuid>) -> Content {
    Content {
        title: None, body: "درس الأربعاء في القاعة 3".into(),
        selection: Selection::Groups {
            ids: group_ids,
            recipients: Some(GroupRecipients::Guardians),
        },
        flags: Default::default(),
    }
}

async fn verify(db: &TestDb, guardian: Uuid) {
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &guardian],
    ).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_preview_publish_and_replay_are_tied_to_the_exact_saved_revision() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    verify(&db, family::GUARDIAN_FATIMA).await;
    db.owner.execute(
        "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by)
         VALUES ($1, $2, $3, $4, current_date, $5)",
        &[&new_id(), &ids::SIDR, &groups::SIDR_THIRD_A, &family::STUDENT_LEILA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let owner = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let content = draft(vec![groups::SIDR_FIRST_A, groups::SIDR_THIRD_A]);
    let req = db.act_as(&mut conn, owner).await;
    let created = inbox::create_draft(&req, new_id(), &content).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, owner).await;
    assert_eq!(inbox::get_draft(&req, created.id).await.unwrap(), created);
    let stale = inbox::preview(&req, created.id).await.unwrap();
    assert_eq!(stale.class_labels.len(), 2);
    assert!(stale.recipient_count > 0);
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, owner).await;
    let mut next = content;
    next.body.push('!');
    inbox::save_draft(&req, created.id, created.revision, new_id(), &next)
        .await
        .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, owner).await;
    assert!(matches!(
        inbox::publish(
            &req,
            created.id,
            stale.draft_revision,
            &stale.audience_digest,
            new_id()
        )
        .await,
        Err(Refusal::Revision)
    ));
    drop(req);

    let req = db.act_as(&mut conn, owner).await;
    let current = inbox::preview(&req, created.id).await.unwrap();
    let command = new_id();
    let notice = inbox::publish(
        &req,
        created.id,
        current.draft_revision,
        &current.audience_digest,
        command,
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, owner).await;
    assert_eq!(
        inbox::publish(
            &req,
            created.id,
            current.draft_revision,
            &current.audience_digest,
            command
        )
        .await
        .unwrap(),
        notice
    );
    let count: i64 = req
        .tx
        .query_one(
            "SELECT count(*) FROM inbox_recipients WHERE notice_id = $1",
            &[&notice.id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, current.recipient_count);
    let intents: i64 = req
        .tx
        .query_one(
            "SELECT count(*) FROM inbox_alert_intents WHERE notice_id = $1",
            &[&notice.id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(intents, 1);
    let audits: i64 = req.tx.query_one("SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'notice.published'", &[&notice.id]).await.unwrap().get(0);
    assert_eq!(audits, 1);
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let item = inbox::get_notice(&req, notice.id)
        .await
        .unwrap()
        .expect("one delivery");
    assert_eq!(item.class_labels, ["الأولى أ", "الثالثة أ"]);
    assert_eq!(item.attribution_label, "أمينة بوزيد");
    let list = inbox::list_notices(&req, inbox::NoticeView::Received, None, None, 25)
        .await
        .unwrap();
    assert_eq!(list.items.len(), 1);
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(inbox::get_notice(&req, notice.id).await.unwrap().is_none());
    assert!(
        inbox::list_notices(&req, inbox::NoticeView::Received, None, None, 25)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    req.commit().await.unwrap();

    db.owner.execute(
        "UPDATE guardian_links SET ends_on = current_date, ended_by = $1, ended_reason = 'fixture link ended'
         WHERE school_id = $2 AND guardian_id = $3 AND student_id = $4",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA, &family::STUDENT_LEILA],
    ).await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(
        inbox::get_notice(&req, notice.id)
            .await
            .unwrap()
            .unwrap()
            .class_labels,
        ["الأولى أ"]
    );
    assert!(
        inbox::list_notices(
            &req,
            inbox::NoticeView::Received,
            Some(family::STUDENT_LEILA),
            None,
            25
        )
        .await
        .unwrap()
        .items
        .is_empty()
    );
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_context_does_not_expose_another_members_draft_or_another_schools_group() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let req = db
        .act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER)
        .await;
    let created = inbox::create_draft(&req, new_id(), &draft(vec![groups::SIDR_SECOND_B]))
        .await
        .unwrap();
    assert!(matches!(
        inbox::preview(&req, created.id).await,
        Err(Refusal::GroupUnavailable)
    ));
    req.commit().await.unwrap();

    for membership in [
        ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
        ids::MEMBERSHIP_NOUR_DIRECTOR,
    ] {
        let req = db.act_as(&mut conn, membership).await;
        assert!(matches!(
            inbox::get_draft(&req, created.id).await,
            Err(Refusal::Missing)
        ));
        assert!(inbox::get_notice(&req, created.id).await.unwrap().is_none());
        req.commit().await.unwrap();
    }

    let visible: i64 = conn
        .query_one("SELECT count(*) FROM inbox_drafts", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(visible, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_rejects_an_equal_count_audience_swap() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let owner = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    verify(&db, family::GUARDIAN_FATIMA).await;
    let req = db.act_as(&mut conn, owner).await;
    let saved = inbox::create_draft(&req, new_id(), &draft(vec![groups::SIDR_FIRST_A]))
        .await
        .unwrap();
    let snapshot = inbox::preview(&req, saved.id).await.unwrap();
    req.commit().await.unwrap();

    db.owner.execute(
        "UPDATE guardian_links SET ends_on = current_date, ended_by = $1, ended_reason = 'fixture link ended'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA],
    ).await.unwrap();
    verify(&db, family::GUARDIAN_KARIM).await;
    let req = db.act_as(&mut conn, owner).await;
    let changed = inbox::preview(&req, saved.id).await.unwrap();
    assert_eq!(snapshot.recipient_count, changed.recipient_count);
    assert_ne!(snapshot.audience_digest, changed.audience_digest);
    assert!(matches!(
        inbox::publish(
            &req,
            saved.id,
            snapshot.draft_revision,
            &snapshot.audience_digest,
            new_id()
        )
        .await,
        Err(Refusal::AudienceChanged)
    ));
    drop(req);
    let req = db.act_as(&mut conn, owner).await;
    assert!(
        inbox::list_notices(&req, inbox::NoticeView::Sent, None, None, 25)
            .await
            .unwrap()
            .items
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audience_includes_a_verified_parent_before_that_parent_has_an_account() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    verify(&db, family::GUARDIAN_FATIMA).await;
    db.owner
        .execute(
            "UPDATE memberships SET status = 'ended', account_id = NULL, ends_on = current_date,
                ended_reason = 'fictional account pending'
         WHERE id = $1",
            &[&family::MEMBERSHIP_SIDR_FATIMA],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice =
        access_tests::inbox::publish(&req, Selection::AllGuardians, Default::default()).await;
    let status = inbox::recipient_status(&req, notice.id, None, 25)
        .await
        .unwrap();
    assert!(
        status
            .iter()
            .any(|r| r.label.contains("فاطمة") && !r.active && r.state == "not_opened")
    );
    assert!(
        !status.iter().any(|r| r.label.contains("كريم")),
        "the other parent's unverified link confers no addressability"
    );
    req.commit().await.unwrap();
}

/// 005 FR-037: an audience of guardians with unverified links reaches nobody, the preview counts them, and
/// publishing is refused until one link is verified. A named pupil left without a recipient keeps its
/// own confirmation (FR-030).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_notice_is_never_published_to_nobody_and_the_preview_counts_unverified_guardians() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = NULL, verified_by = NULL, verification_document = NULL WHERE school_id = $1",
        &[&ids::SIDR],
    ).await.unwrap();
    let expected: i64 = db.owner.query_one(
        "SELECT count(DISTINCT g.person_id) FROM guardian_links l JOIN guardians g ON g.id = l.guardian_id
         JOIN students s ON s.id = l.student_id AND s.status = 'enrolled'
         JOIN persons p ON p.id = g.person_id AND p.archived_at IS NULL
         WHERE l.school_id = $1 AND daterange(l.starts_on, l.ends_on) @> current_date",
        &[&ids::SIDR],
    ).await.unwrap().get(0);
    assert!(expected > 0);
    let everyone = Content { title: None, body: "اجتماع الأولياء".into(), selection: Selection::AllGuardians, flags: Default::default() };
    let mut conn = db.app().await;

    let req = db.act_as(&mut conn, director).await;
    let saved = inbox::create_draft(&req, new_id(), &everyone).await.unwrap();
    let preview = inbox::preview(&req, saved.id).await.unwrap();
    assert_eq!((preview.recipient_count, preview.excluded_unverified), (0, expected));
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, director).await;
    assert!(matches!(
        inbox::publish_confirmed(&req, saved.id, preview.draft_revision, &preview.audience_digest, new_id(), true).await,
        Err(Refusal::NoRecipients)
    ));
    req.rollback().await.unwrap();

    verify(&db, family::GUARDIAN_FATIMA).await;
    let req = db.act_as(&mut conn, director).await;
    let preview = inbox::preview(&req, saved.id).await.unwrap();
    assert_eq!((preview.recipient_count, preview.excluded_unverified), (1, expected - 1));
    inbox::publish(&req, saved.id, preview.draft_revision, &preview.audience_digest, new_id()).await.unwrap();
    req.commit().await.unwrap();

    // Named pupils: still possible with nobody, once confirmed.
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = NULL, verified_by = NULL, verification_document = NULL WHERE school_id = $1",
        &[&ids::SIDR],
    ).await.unwrap();
    let named = Content { selection: Selection::Pupils { ids: vec![family::STUDENT_AMINE], item: None }, ..everyone };
    let req = db.act_as(&mut conn, director).await;
    let saved = inbox::create_draft(&req, new_id(), &named).await.unwrap();
    let preview = inbox::preview(&req, saved.id).await.unwrap();
    assert!(preview.recipient_count == 0 && preview.excluded_unverified > 0);
    inbox::publish_confirmed(&req, saved.id, preview.draft_revision, &preview.audience_digest, new_id(), true).await.unwrap();
    req.commit().await.unwrap();

    // A staff audience leaves no guardian out.
    let staff = Content { title: None, body: "اجتماع الموظفين".into(), selection: Selection::AllStaff, flags: Default::default() };
    let req = db.act_as(&mut conn, director).await;
    let saved = inbox::create_draft(&req, new_id(), &staff).await.unwrap();
    assert_eq!(inbox::preview(&req, saved.id).await.unwrap().excluded_unverified, 0);
}
