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
        first, None,
        new_id())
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
        "Private enquiry", None,
        new_id())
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
    let row = &handover[0];
    assert!(row.counterpart.is_none() && row.child.is_none() && row.subject.is_none() && row.last_message.is_none() && row.unread == 0, "a hand-over names nobody");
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

/// 005 FR-015, FR-043: the office sees who is in charge, the family never does, and giving a thread to the
/// person who has it changes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_assignee_shows_to_the_office_only_and_the_same_person_again_changes_nothing() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let thread = inbox::start_thread(&req, NewThread::OfficeEnquiry { child: family::STUDENT_AMINE }, "سؤال", None, new_id()).await.unwrap();
    let own = inbox::get_thread(&req, thread, None, 25).await.unwrap().thread;
    assert!(own.assignee.is_none() && own.assignee_id.is_none(), "a family never learns who is in charge");
    req.commit().await.unwrap();
    let assigned = async || -> (Uuid, i64) {
        let row = db.owner.query_one(
            "SELECT (array_agg(assignee_id ORDER BY sequence DESC))[1], count(*) FROM inbox_thread_events WHERE thread_id = $1 AND kind = 'assigned'",
            &[&thread],
        ).await.unwrap();
        (row.get(0), row.get(1))
    };
    let (assignee, events) = assigned().await;

    let req = db.act_as(&mut conn, assignee).await;
    let shown = inbox::get_thread(&req, thread, None, 25).await.unwrap().thread;
    assert_eq!(shown.assignee_id, Some(assignee));
    assert!(shown.assignee.is_some_and(|name| !name.is_empty()));
    inbox::change_thread(&req, thread, ThreadAction::Assign(assignee), new_id()).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(assigned().await, (assignee, events), "no event for the same person");

    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let req = db.act_as(&mut conn, assignee).await;
    inbox::change_thread(&req, thread, ThreadAction::Assign(teacher), new_id()).await.unwrap();
    assert!(inbox::assigned_to(&req, thread).await.unwrap().is_some_and(|name| name.contains("أمينة")));
    req.commit().await.unwrap();
    for other in [teacher, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_NOUR_DIRECTOR, family::MEMBERSHIP_SIDR_FATIMA] {
        let req = db.act_as(&mut conn, other).await;
        assert_eq!(inbox::assigned_to(&req, thread).await.unwrap(), None, "only who gave it away is told");
        req.commit().await.unwrap();
    }
}

/// 005 FR-042, FR-043, 054 FR-017, FR-019, FR-020: two replies make one thread; each participant's row names
/// the other party, the child, the notice and the last message with their own unread count; nobody else in the
/// school or in another school learns any of it, and nobody at all can see somebody else's reading.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_private_thread_shows_everything_to_its_participants_and_nothing_to_anyone_else() {
    use db::conversations::{messages::{self, Item, Kind, Only}, rooms};
    use db::inbox::{ThreadView, list_thread_view};

    let Some(db) = TestDb::start().await else {
        return;
    };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = access_tests::inbox::publish(&req, domain::inbox::Selection::AllGuardians, Default::default()).await.id;
    req.commit().await.unwrap();

    let fatima = family::MEMBERSHIP_SIDR_FATIMA;
    let reply = || NewThread::NoticeReply { notice, child: Some(family::STUDENT_AMINE) };
    let req = db.act_as(&mut conn, fatima).await;
    let first_key = new_id();
    let thread = inbox::start_thread(&req, reply(), "سؤال أول", None, first_key).await.unwrap();
    assert_eq!(inbox::reply_threads(&req, notice).await.unwrap(), [(Some(family::STUDENT_AMINE), thread)]);
    req.commit().await.unwrap();
    // The second reply, its retry and the first one's retry all land in that thread, once each.
    let second_key = new_id();
    for (body, key) in [("سؤال ثانٍ سرّي", second_key), ("سؤال ثانٍ سرّي", second_key), ("سؤال أول", first_key)] {
        let req = db.act_as(&mut conn, fatima).await;
        assert_eq!(inbox::start_thread(&req, reply(), body, None, key).await.unwrap(), thread);
        req.commit().await.unwrap();
    }
    let count = async |sql: &str| -> i64 { db.owner.query_one(sql, &[&thread]).await.unwrap().get(0) };
    assert_eq!(count("SELECT count(*) FROM inbox_messages WHERE thread_id = $1").await, 2);
    assert_eq!(count("SELECT count(*) FROM inbox_threads WHERE notice_id = (SELECT notice_id FROM inbox_threads WHERE id = $1)").await, 1);

    // The family: the administration, the child, the notice, their own last message, nothing to read.
    let req = db.act_as(&mut conn, fatima).await;
    let own = inbox::list_threads(&req, None, 25).await.unwrap().remove(0);
    assert!(own.own && own.guardian && own.counterpart.is_none() && own.assignee.is_none());
    assert_eq!((own.kind.as_str(), own.unread), ("reply", 0));
    assert!(own.child.as_deref().is_some_and(|c| c.contains("أمين")) && own.subject.is_some());
    assert_eq!(own.last_message.as_deref(), Some("سؤال ثانٍ سرّي"));
    let read = inbox::get_thread(&req, thread, None, 25).await.unwrap();
    assert!(read.entries.iter().all(|e| e.kind == "message" && e.mine), "no opening or assignment for the family");
    assert_eq!(read.thread.notice, Some(notice), "the notice opens from the thread");
    req.commit().await.unwrap();

    // The member in charge: who, about whom, two to read, then none.
    let assignee: Uuid = db.owner.query_one(
        "SELECT assignee_id FROM inbox_thread_events WHERE thread_id = $1 AND kind = 'assigned'", &[&thread],
    ).await.unwrap().get(0);
    let req = db.act_as(&mut conn, assignee).await;
    let row = list_thread_view(&req, ThreadView::Office, None, 25).await.unwrap().remove(0);
    assert!(row.counterpart.as_deref().is_some_and(|name| name.contains("فاطمة")) && !row.own && row.unread == 2);
    assert_eq!(rooms::unread_total(&req).await.unwrap(), 1, "one conversation, not two messages");
    let unread = messages::list(&req, Kind::Private, Some(Only::Unread), None).await.unwrap().items;
    assert!(matches!(&unread[..], [Item::Thread(t)] if t.id == thread));
    for query in ["أمين", "فاطمة"] {
        assert!(messages::search(&req, query, "").await.unwrap().conversations.iter().any(|i| matches!(i, Item::Thread(t) if t.id == thread)), "{query}");
    }
    let read = inbox::get_thread(&req, thread, None, 25).await.unwrap();
    assert!(read.entries.iter().any(|e| e.kind == "assigned") && read.entries.iter().all(|e| !e.mine));
    assert_eq!(rooms::unread_total(&req).await.unwrap(), 0);
    inbox::send_thread_message(&req, thread, "الجواب", new_id()).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, fatima).await;
    assert_eq!(inbox::list_threads(&req, None, 25).await.unwrap()[0].unread, 1, "the answer is waiting");
    req.commit().await.unwrap();

    // Two people have read it; each sees only their own position and can write no one else's.
    assert_eq!(count("SELECT count(*) FROM inbox_thread_reads WHERE thread_id = $1").await, 2);
    let everyone = [fatima, assignee, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_NOUR_DIRECTOR];
    for member in everyone {
        let participant = member == fatima || member == assignee;
        let req = db.act_as(&mut conn, member).await;
        let seen: Vec<Uuid> = req.tx.query("SELECT membership_id FROM inbox_thread_reads", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(seen, if participant { vec![member] } else { vec![] }, "a reading position is its owner's alone");
        if !participant {
            assert_eq!(rooms::unread_total(&req).await.unwrap(), 0);
            assert!(inbox::reply_threads(&req, notice).await.unwrap().is_empty());
            assert!(matches!(inbox::get_thread(&req, thread, None, 25).await, Err(Refusal::Missing)));
            for view in [ThreadView::Mine, ThreadView::Office] {
                assert!(list_thread_view(&req, view, None, 25).await.unwrap().is_empty());
            }
            for only in [None, Some(Only::Unread)] {
                assert!(!messages::list(&req, Kind::All, only, None).await.unwrap().items.iter().any(|i| matches!(i, Item::Thread(_))));
            }
            for query in ["أمين", "فاطمة", "سرّي"] {
                assert!(messages::search(&req, query, "").await.unwrap().conversations.is_empty(), "{query}");
            }
        }
        req.commit().await.unwrap();
        let req = db.act_as(&mut conn, member).await;
        let other = if member == fatima { assignee } else { fatima };
        assert!(req.tx.execute(
            "INSERT INTO inbox_thread_reads (school_id, thread_id, membership_id, read_at) VALUES (app.current_school_id(), $1, $2, now())
             ON CONFLICT (school_id, thread_id, membership_id) DO UPDATE SET read_at = now()", &[&thread, &other],
        ).await.is_err(), "nobody marks it read for somebody else");
        drop(req);
        conn = db.app().await;
    }

    // A review under FR-014 leaves no reading and shows to the family with its reason.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    inbox::review_thread(&req, thread, None, "شكوى", new_id()).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(count("SELECT count(*) FROM inbox_thread_reads WHERE thread_id = $1").await, 2);
    let req = db.act_as(&mut conn, fatima).await;
    let kinds: Vec<String> = inbox::get_thread(&req, thread, None, 25).await.unwrap().entries.into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, ["reviewed", "message", "message", "message"], "newest first, without the office's handling");
}
