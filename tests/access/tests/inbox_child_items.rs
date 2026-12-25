//! 005 User Story 8 (FR-029 to FR-036, SC-008, Access Boundaries amended 2026-12-20): the guardians of
//! named pupils, one copy per pupil, child-specific items outside الرسائل, and their reach.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::context::{Request, begin_job};
use db::inbox::{self, NoticeView, Refusal, dispatch};
use domain::inbox::{ChildItem, Content, Flags, Selection};
use domain::notifications::{Category, Event};
use seed::{ids, students::ids as family};
use uuid::Uuid;

fn item(event: Event, teachers_may_send: bool) -> ChildItem {
    ChildItem {
        item_type: "test_item".into(),
        urgent: event.category() == Category::UrgentPresenceRequests,
        event,
        attendance_guardians_only: false,
        teachers_may_send,
        reply_to: None,
    }
}

fn pupils(ids: Vec<Uuid>, item: Option<ChildItem>) -> Content {
    Content {
        title: None, body: "طلب تجريبي من المدرسة\nتفاصيل لا تظهر في التنبيه".into(),
        selection: Selection::Pupils { ids, item },
        flags: Flags {
            request_acknowledgement: true,
            ..Flags::default()
        },
    }
}

async fn draft(req: &Request<'_>, content: &Content) -> Uuid {
    inbox::create_draft(req, new_id(), content).await.unwrap().id
}

async fn send(req: &Request<'_>, draft: Uuid) -> Uuid {
    let preview = inbox::preview(req, draft).await.unwrap();
    inbox::publish(req, draft, preview.draft_revision, &preview.audience_digest, new_id())
        .await
        .unwrap()
        .id
}

async fn items_of(db: &TestDb, conn: &mut tokio_postgres::Client, membership: Uuid) -> Vec<(Uuid, Uuid)> {
    let req = db.act_as(conn, membership).await;
    let rows = inbox::child_items(&req, None, false).await.unwrap();
    req.commit().await.unwrap();
    rows.iter().map(|r| (r.notice_id, r.student_id)).collect()
}

async fn copies(db: &TestDb, draft: Uuid) -> Vec<(Uuid, Uuid)> {
    db.owner
        .query("SELECT notice_id, student_id FROM inbox_child_items WHERE draft_id = $1 ORDER BY student_id", &[&draft])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// US8/AC1 and AC3, FR-030, FR-031, FR-033: preview with names, untick recorded, one copy per pupil,
/// no merge, nothing in الرسائل.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn office_preview_untick_and_one_copy_per_pupil_outside_the_inbox() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let before = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let content = pupils(
        vec![family::STUDENT_AMINE, family::STUDENT_LEILA],
        Some(item(Event::NoteToGuardians, false)),
    );
    let id = draft(&req, &content).await;
    let first = inbox::preview(&req, id).await.unwrap();
    // أمين: فاطمة and كريم; ليلى: فاطمة. Three copies in all.
    assert_eq!(first.recipient_count, 3);
    let amine = first.pupils.iter().find(|p| p.student_id == family::STUDENT_AMINE).unwrap();
    let guardians = amine.guardians.as_ref().expect("the office sees names");
    assert_eq!(guardians.len(), 2);
    assert!(guardians.iter().all(|g| g.ticked && !g.label.is_empty() && !g.relationship.is_empty()));
    inbox::choose_guardian(&req, id, family::STUDENT_AMINE, family::GUARDIAN_KARIM, false)
        .await
        .unwrap();
    // A guardian of another pupil cannot be ticked onto this one.
    assert!(matches!(
        inbox::choose_guardian(&req, id, family::STUDENT_LEILA, family::GUARDIAN_KARIM, true).await,
        Err(Refusal::Invalid)
    ));
    // The preview before the untick no longer matches.
    assert!(matches!(
        inbox::publish(&req, id, first.draft_revision, &first.audience_digest, new_id()).await,
        Err(Refusal::AudienceChanged)
    ));
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let second = inbox::preview(&req, id).await.unwrap();
    assert_eq!(second.recipient_count, 2);
    send(&req, id).await;
    req.commit().await.unwrap();
    let choice = db.owner.query_one(
        "SELECT ticked, actor_id FROM inbox_pupil_choices WHERE draft_id = $1 AND guardian_id = $2",
        &[&id, &family::GUARDIAN_KARIM],
    ).await.unwrap();
    assert!(!choice.get::<_, bool>(0));
    assert_eq!(choice.get::<_, Uuid>(1), ids::MEMBERSHIP_SIDR_DIRECTOR);

    // One notice per pupil; each copy's paths name only its own pupil.
    let sent = copies(&db, id).await;
    assert_eq!(sent.len(), 2);
    // The sender announces every copy's alert, not only the first.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(dispatch::publication_intents(&req, sent[1].0).await.unwrap().len(), 2);
    req.commit().await.unwrap();
    for (notice, student) in &sent {
        let others: i64 = db.owner.query_one(
            "SELECT count(*) FROM inbox_recipient_paths p JOIN inbox_recipients r ON r.id = p.recipient_id
             WHERE r.notice_id = $1 AND p.student_id <> $2", &[notice, student],
        ).await.unwrap().get(0);
        assert_eq!(others, 0);
        let roles: Vec<String> = db.owner.query(
            "SELECT DISTINCT addressed_role::text FROM inbox_recipients WHERE notice_id = $1", &[notice],
        ).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(roles, vec!["guardian".to_string()]);
    }

    // Fatima has one item per child, open, and neither is in الرسائل or its unread count.
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let rows = inbox::child_items(&req, None, true).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.open && r.item_type == "test_item" && r.title == "طلب تجريبي من المدرسة"));
    let only_leila = inbox::child_items(&req, Some(family::STUDENT_LEILA), false).await.unwrap();
    assert_eq!(only_leila.len(), 1);
    assert_eq!(only_leila[0].student_id, family::STUDENT_LEILA);
    for (notice, student) in &sent {
        let n = inbox::get_notice(&req, *notice).await.unwrap().expect("the push and Home open the item");
        assert_eq!(&n.children, &vec![*student]);
    }
    let after = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    assert_eq!(after.items.len(), before.items.len());
    assert_eq!(after.unread_count, before.unread_count);
    let filtered = inbox::list_notices(&req, NoticeView::Received, Some(family::STUDENT_AMINE), None, 50).await.unwrap();
    assert!(filtered.items.iter().all(|n| !sent.iter().any(|(id, _)| *id == n.reference.id)));
    req.commit().await.unwrap();
    // The unticked father has nothing.
    assert!(items_of(&db, &mut conn, family::MEMBERSHIP_SIDR_KARIM).await.is_empty());

    // Closing keeps the item on the child's page and drops it from Home; it closes once.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    inbox::close_child_item(&req, sent[0].0).await.unwrap();
    assert!(matches!(inbox::close_child_item(&req, sent[0].0).await, Err(Refusal::Missing)));
    req.commit().await.unwrap();
    assert!(db.owner.execute("UPDATE inbox_child_items SET closed_at = NULL WHERE notice_id = $1", &[&sent[0].0]).await.is_err());
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(inbox::child_items(&req, None, true).await.unwrap().len(), 1);
    let all = inbox::child_items(&req, None, false).await.unwrap();
    assert_eq!(all.len(), 2);
    assert!(all[0].open && !all[1].open, "open first, then past");
    req.commit().await.unwrap();
}

/// FR-036: an ordinary per-pupil notice stays in الرسائل and shows a guardian only their own children.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ordinary_per_pupil_notice_is_one_notice_with_each_familys_own_children() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = draft(&req, &pupils(vec![family::STUDENT_AMINE, family::STUDENT_LEILA], None)).await;
    let preview = inbox::preview(&req, id).await.unwrap();
    assert_eq!(preview.recipient_count, 2, "فاطمة once, كريم once");
    let notice = send(&req, id).await;
    req.commit().await.unwrap();
    assert!(copies(&db, id).await.is_empty());

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    let n = inbox::get_notice(&req, notice).await.unwrap().unwrap();
    assert_eq!(n.children, vec![family::STUDENT_AMINE], "never ليلى, who is not his child");
    let list = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    assert!(list.items.iter().any(|i| i.reference.id == notice));
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let mut children = inbox::get_notice(&req, notice).await.unwrap().unwrap().children;
    children.sort();
    let mut both = vec![family::STUDENT_AMINE, family::STUDENT_LEILA];
    both.sort();
    assert_eq!(children, both);
    req.commit().await.unwrap();
}

/// SC-008, Access Boundaries: unrelated family, sibling under another payer, ended link, dual role,
/// second school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_needs_a_current_link_to_its_own_pupil() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND guardian_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_AMINA],
    ).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = draft(&req, &pupils(
        vec![family::STUDENT_AMINE, family::STUDENT_LEILA, family::STUDENT_SALMA],
        Some(item(Event::UrgentRequestSent, false)),
    )).await;
    send(&req, id).await;
    req.commit().await.unwrap();
    let sent = copies(&db, id).await;
    let copy = |student: Uuid| sent.iter().find(|(_, s)| *s == student).unwrap().0;

    // كريم is أمين's father only: ليلى's copy (her payer is فاطمة) and سلمى's are not his.
    assert_eq!(items_of(&db, &mut conn, family::MEMBERSHIP_SIDR_KARIM).await, vec![(copy(family::STUDENT_AMINE), family::STUDENT_AMINE)]);
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    for student in [family::STUDENT_LEILA, family::STUDENT_SALMA] {
        assert!(inbox::get_notice(&req, copy(student)).await.unwrap().is_none());
    }
    req.commit().await.unwrap();
    // Dual role: آمنة gets سلمى's item as a guardian, never as a teacher.
    assert_eq!(items_of(&db, &mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await, vec![(copy(family::STUDENT_SALMA), family::STUDENT_SALMA)]);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(matches!(inbox::child_items(&req, None, false).await, Err(Refusal::Forbidden)));
    assert!(inbox::get_notice(&req, copy(family::STUDENT_SALMA)).await.unwrap().is_none());
    req.commit().await.unwrap();
    // Another school sees nothing.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    for (notice, _) in &sent {
        assert!(inbox::get_notice(&req, *notice).await.unwrap().is_none());
    }
    let visible: i64 = req.tx.query_one("SELECT count(*) FROM inbox_child_items", &[]).await.unwrap().get(0);
    assert_eq!(visible, 0);
    req.commit().await.unwrap();

    // US8/AC5: فاطمة's link to أمين ends after the send: his item is gone from every entry point.
    db.owner.execute(
        "UPDATE guardian_links SET ends_on = current_date, ended_by = $1, ended_reason = 'fixture link ended'
         WHERE school_id = $2 AND guardian_id = $3 AND student_id = $4",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &family::GUARDIAN_FATIMA, &family::STUDENT_AMINE],
    ).await.unwrap();
    assert_eq!(items_of(&db, &mut conn, family::MEMBERSHIP_SIDR_FATIMA).await, vec![(copy(family::STUDENT_LEILA), family::STUDENT_LEILA)]);
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(inbox::get_notice(&req, copy(family::STUDENT_AMINE)).await.unwrap().is_none());
    req.commit().await.unwrap();
}

/// FR-029, FR-030: a teacher reaches pupils of an assigned group or of a session they currently
/// cover, sees counts only, and cannot change recipients.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reaches_assigned_and_covered_pupils_and_sees_counts_only() {
    let Some(db) = access_tests::attendance::start().await else {
        return;
    };
    let (sidr, _) = access_tests::attendance::seed_both_schools(&db.owner).await;
    fixtures::verify_sidr_guardians(&db).await;
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card'
         WHERE school_id = $2 AND student_id = $3",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR, &sidr.rows.student],
    ).await.unwrap();
    let pupil = sidr.rows.student;
    let mut conn = db.app().await;

    // آمنة teaches the fixture group.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let id = draft(&req, &pupils(vec![pupil], Some(item(Event::NoteToGuardians, true)))).await;
    let preview = inbox::preview(&req, id).await.unwrap();
    assert!(preview.pupils[0].guardians.is_none(), "a teacher sees counts, never names");
    assert!(preview.pupils[0].recipient_count > 0);
    assert!(matches!(
        inbox::choose_guardian(&req, id, pupil, family::GUARDIAN_FATIMA, false).await,
        Err(Refusal::Forbidden)
    ));
    // An item type that teachers may not send.
    assert!(matches!(
        inbox::create_draft(&req, new_id(), &pupils(vec![pupil], Some(item(Event::UrgentRequestSent, false)))).await,
        Err(Refusal::Forbidden)
    ));
    let notice = send(&req, id).await;
    assert!(inbox::get_notice(&req, notice).await.unwrap().unwrap().is_sender);
    req.commit().await.unwrap();

    // خالد reaches the pupil only through today's cover; once it ends, he does not.
    let khaled = seed::attendance::ids::MEMBERSHIP_SIDR_KHALED;
    let req = db.act_as(&mut conn, khaled).await;
    let covered = draft(&req, &pupils(vec![pupil], None)).await;
    inbox::preview(&req, covered).await.expect("a current cover reaches the pupil");
    req.commit().await.unwrap();
    db.owner.execute(
        "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
        &[&sidr.assignment, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let req = db.act_as(&mut conn, khaled).await;
    assert!(matches!(inbox::preview(&req, covered).await, Err(Refusal::GroupUnavailable)));
    req.commit().await.unwrap();
}

/// FR-034, FR-035, 037 FR-015/FR-004: the urgent category ignores in-app preferences, a child item
/// never falls back to email, and the sender is never pushed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn child_item_dispatch_is_mandatory_when_urgent_never_email_and_skips_the_actor() {
    use db::notifications;
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-device-005"), new_id()).await.unwrap();
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    for category in Category::ALL.into_iter().filter(|c| !c.mandatory()) {
        notifications::set_preference(&req, category, false).await.unwrap();
    }
    assert!(notifications::set_preference(&req, Category::UrgentPresenceRequests, false).await.is_err());
    req.commit().await.unwrap();
    // كريم has e-mail consent but no device: a child item must not reach him by e-mail.
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    req.commit().await.unwrap();

    for (event, delivered) in [(Event::UrgentRequestSent, true), (Event::NoteToGuardians, false)] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let id = draft(&req, &pupils(vec![family::STUDENT_AMINE], Some(item(event, false)))).await;
        let notice = send(&req, id).await;
        let intent = dispatch::intent_for_revision(&req, notice, 1).await.unwrap().unwrap();
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let work = dispatch::expand(&job, intent).await.unwrap();
        assert_eq!(work.dispatches.len(), 1, "فاطمة's device only, no e-mail for كريم");
        let claim = dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap();
        assert!(claim.fallback.is_none());
        assert_eq!(claim.target.is_some(), delivered, "{event:?}");
        if let Some(target) = claim.target {
            assert_eq!(target.category, "urgent_presence_requests");
            assert_eq!(target.event.as_deref(), Some("urgent_request_sent"));
        }
        job.commit().await.unwrap();
    }

    // The person who acted is never pushed, whatever the recipients.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = draft(&req, &pupils(vec![family::STUDENT_LEILA], Some(item(Event::UrgentRequestSent, false)))).await;
    let notice = send(&req, id).await;
    let intent = dispatch::intent_for_revision(&req, notice, 1).await.unwrap().unwrap();
    req.commit().await.unwrap();
    db.owner.execute("UPDATE inbox_alert_intents SET actor_id = $2 WHERE id = $1", &[&intent, &family::MEMBERSHIP_SIDR_FATIMA]).await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(dispatch::expand(&job, intent).await.unwrap().dispatches.is_empty());
    job.commit().await.unwrap();
}

/// FR-032: 005's reminders, corrections and private reply work on a child-specific item; the reminder
/// shows on the item, and the reply goes to the participant the item type names (040: the author).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reminders_corrections_and_the_named_reply_participant_reuse_005() {
    use db::inbox::{Change, NewThread};
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut note = item(Event::NoteToGuardians, false);
    note.reply_to = Some(ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let id = draft(&req, &pupils(vec![family::STUDENT_LEILA], Some(note))).await;
    let notice = send(&req, id).await;
    inbox::remind(&req, notice, 1, new_id()).await.unwrap();
    let corrected = inbox::change_notice(&req, notice, 1, new_id(), "تصحيح", Change::Correct {
        title: None, body: "طلب مصحَّح\nتفاصيل", significant: true, fresh_acknowledgement: false,
    }).await.unwrap();
    assert_eq!(corrected.sequence, 2);
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let rows = inbox::child_items(&req, Some(family::STUDENT_LEILA), true).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].last_reminded_at.is_some(), "the reminder shows on the Home card");
    assert_eq!(rows[0].title, "طلب مصحَّح");
    let thread = inbox::start_thread(&req, NewThread::NoticeReply { notice, child: Some(family::STUDENT_LEILA) }, "شكرًا", None, new_id())
        .await
        .unwrap();
    req.commit().await.unwrap();
    let teacher: Option<Uuid> = db.owner.query_one("SELECT teacher_membership_id FROM inbox_threads WHERE id = $1", &[&thread]).await.unwrap().get(0);
    assert_eq!(teacher, Some(ids::MEMBERSHIP_SIDR_AMINA_TEACHER));
    // The correction re-alerts with the item's own category; still no e-mail.
    let category: String = db.owner.query_one(
        "SELECT category FROM inbox_child_items WHERE notice_id = $1", &[&notice],
    ).await.unwrap().get(0);
    assert_eq!(category, "teacher_notes");
}
