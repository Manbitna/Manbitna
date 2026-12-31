//! 037 FR-002 and FR-004: preferences belong to one active school membership.
use access_tests::TestDb;
use db::notifications;
use domain::notifications::Category;
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn preferences_default_on_and_are_isolated_by_membership_and_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(notifications::preferences(&req).await.unwrap().is_empty());
    notifications::set_preference(&req, Category::Attendance, false)
        .await
        .unwrap();
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::Attendance, false)]
    );
    assert!(
        notifications::set_preference(&req, Category::EssentialNotices, false)
            .await
            .is_err()
    );
    req.commit().await.unwrap();

    for other in [family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert!(notifications::preferences(&req).await.unwrap().is_empty());
        let visible: i64 = req
            .tx
            .query_one("SELECT count(*) FROM notification_preferences", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(visible, 0);
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::Attendance, false)]
    );
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn optional_notice_is_suppressed_but_urgent_notice_is_not() {
    use access_tests::{inbox as fixtures, new_id};
    use db::{context::begin_job, inbox::dispatch};
    use domain::inbox::{Flags, Selection};

    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(
        &req,
        dispatch::Device::Fcm("fictional-device-037"),
        new_id(),
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    for (flags, expected) in [
        (Flags::default(), false),
        (
            Flags {
                important: true,
                request_acknowledgement: true,
                ..Flags::default()
            },
            true,
        ),
    ] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let notice = fixtures::publish(&req, Selection::AllGuardians, flags).await;
        let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence)
            .await
            .unwrap()
            .unwrap();
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let work = dispatch::expand(&job, intent).await.unwrap();
        assert_eq!(work.dispatches.len(), 1);
        job.commit().await.unwrap();
        // Change the preference after fan-out: dispatch must re-check it at claim time.
        let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
        notifications::set_preference(&req, Category::SchoolNotices, false)
            .await
            .unwrap();
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let claim = dispatch::claim(&job, work.dispatches[0], new_id())
            .await
            .unwrap();
        assert_eq!(claim.target.is_some(), expected);
        job.commit().await.unwrap();
    }
}

/// 037 FR-015, FR-019, FR-022 (amended 2026-12-20): the urgent category cannot be switched off, the
/// optional ones default on and stay per membership and school, and staff categories never show for a
/// guardian.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn categories_038_040_urgent_is_mandatory_optional_ones_stay_per_membership() {
    use domain::Role;
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(
        notifications::set_preference(&req, Category::UrgentPresenceRequests, false)
            .await
            .is_err()
    );
    notifications::set_preference(&req, Category::TeacherNotes, false)
        .await
        .unwrap();
    assert_eq!(
        notifications::preferences(&req).await.unwrap(),
        vec![(Category::TeacherNotes, false)]
    );
    req.commit().await.unwrap();
    // Even written around the app, the mandatory category has no stored row.
    assert!(
        db.owner
            .execute(
                "INSERT INTO notification_preferences (school_id, membership_id, category, enabled)
                 VALUES ($1, $2, 'urgent_presence_requests', false)",
                &[&ids::SIDR, &family::MEMBERSHIP_SIDR_FATIMA],
            )
            .await
            .is_err()
    );

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    notifications::set_preference(&req, Category::ExtraSessions, false)
        .await
        .unwrap();
    req.commit().await.unwrap();
    for other in [family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert!(notifications::preferences(&req).await.unwrap().is_empty());
        for category in [Category::TeacherNotes, Category::ExtraSessions] {
            assert!(category.enabled(None), "on by default");
        }
        req.commit().await.unwrap();
    }
    assert!(!Category::ExtraSessions.reaches(Role::Guardian));
    assert!(Category::UrgentPresenceRequests.reaches(Role::Guardian));
    // 050 FR-002: register reminders are not offered to families.
    assert!(!Category::RegisterReminders.in_settings(Role::Guardian) && !Category::RegisterReminders.in_settings(Role::Student));
    // 037 amendment (2026-12-30): teachers receive 059 announced pupil absences under Attendance.
    assert!(Category::RegisterReminders.in_settings(Role::Teacher) && Category::Attendance.in_settings(Role::Teacher));
    for role in Role::ALL {
        assert_eq!(Category::ExtraSessions.in_settings(role), Category::ExtraSessions.reaches(role));
    }
}

/// Move a window past its closing time without sleeping. Source events and the expiry stay intact.
async fn close_window(db: &TestDb, kind: &str) -> uuid::Uuid {
    db.owner
        .query_one(
            "UPDATE inbox_alert_intents SET feature_ready_at = now() - interval '1 second'
             WHERE school_id = $1 AND feature_kind = $2 RETURNING id",
            &[&ids::SIDR, &kind],
        )
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn suggestion_windows_deduplicate_and_decisions_follow_the_author() {
    use access_tests::new_id;
    use db::{context::begin_job, inbox::dispatch, suggestions};
    use domain::suggestions::State;

    let Some(db) = TestDb::start().await else {
        return;
    };
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let mut conn = db.app().await;
    for member in [
        teacher,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_YUSUF,
        ids::MEMBERSHIP_NOUR_DIRECTOR,
    ] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(
            &req,
            dispatch::Device::Fcm(&format!("fictional-{member}")),
            new_id(),
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
    }

    let first = new_id();
    let req = db.act_as(&mut conn, teacher).await;
    for id in [first, first, new_id()] {
        suggestions::send(&req, id, "اقتراح خيالي", None).await.unwrap();
    }
    let intent: uuid::Uuid = req
        .tx
        .query_one(
            "SELECT id FROM inbox_alert_intents WHERE feature_kind = 'suggestion_submission'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let sources: i64 = req
        .tx
        .query_one("SELECT count(*) FROM inbox_feature_sources", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(sources, 2);
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(
        dispatch::expand(&job, intent)
            .await
            .unwrap()
            .dispatches
            .is_empty()
    );
    job.commit().await.unwrap();
    assert_eq!(close_window(&db, "suggestion_submission").await, intent);
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(
        dispatch::expand(&job, intent)
            .await
            .unwrap()
            .dispatches
            .is_empty()
    );
    job.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    let target = dispatch::claim(&job, work.dispatches[0], new_id())
        .await
        .unwrap()
        .target
        .unwrap();
    assert_eq!(target.membership_id, ids::MEMBERSHIP_SIDR_DIRECTOR);
    // 050: the same claim says what happened.
    let found = db::inbox::facts::for_dispatch(&job, work.dispatches[0], target.membership_id, true).await.unwrap().unwrap();
    assert_eq!(found.kind, domain::message::Kind::NewSuggestion);
    assert_eq!(target.recipient_id, work.dispatches[0]);
    assert!(
        dispatch::expand(&job, intent)
            .await
            .unwrap()
            .dispatches
            .is_empty()
    );
    job.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(
        dispatch::linked_feature(&req, target.recipient_id)
            .await
            .unwrap(),
        Some(("suggestions".into(), None))
    );
    suggestions::act(&req, first, 1, State::Review, "", "")
        .await
        .unwrap();
    suggestions::act(&req, first, 2, State::Adopted, "مقبول", "")
        .await
        .unwrap();
    suggestions::act(&req, first, 3, State::Deferred, "مؤجل", "تصحيح")
        .await
        .unwrap();
    let decisions: Vec<uuid::Uuid> = req.tx.query("SELECT id FROM inbox_alert_intents WHERE feature_kind = 'suggestion_decision' ORDER BY id", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(decisions.len(), 2);
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(
        dispatch::expand(&job, decisions[0])
            .await
            .unwrap()
            .dispatches
            .is_empty()
    );
    let latest = dispatch::expand(&job, decisions[1])
        .await
        .unwrap()
        .dispatches;
    assert_eq!(latest.len(), 1);
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, teacher).await;
    notifications::set_preference(&req, Category::Suggestions, false)
        .await
        .unwrap();
    req.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(
        dispatch::claim(&job, latest[0], new_id())
            .await
            .unwrap()
            .target
            .is_none()
    );
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, teacher).await;
    assert_eq!(
        dispatch::linked_feature(&req, latest[0]).await.unwrap(),
        Some(("suggestions".into(), None))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn progress_window_coalesces_by_pupil_and_rechecks_guardianship() {
    use access_tests::new_id;
    use db::{context::begin_job, inbox::dispatch, progress};
    use domain::progress::{Kind, Lesson, page};
    let Some(db) = TestDb::start().await else {
        return;
    };
    let pupil = family::STUDENT_SALMA;
    let guardian = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    db.owner.execute(
        "UPDATE guardian_links SET verified_at = now(), verified_by = $3, verification_document = 'id_card'
         WHERE school_id = $1 AND student_id = $2",
        &[&ids::SIDR, &pupil, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let mut conn = db.app().await;
    for member in [
        guardian,
        family::MEMBERSHIP_SIDR_FATIMA,
        family::MEMBERSHIP_SIDR_TEACHER2,
    ] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(
            &req,
            dispatch::Device::Fcm(&format!("fictional-{member}")),
            new_id(),
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_TEACHER2).await;
    let mut lesson = Lesson {
        passage: page(1).unwrap(),
        taught_on: req.actor.school.today,
        kind: Kind::New,
        mark: Some(19),
        errors: 1,
        prompts: 0,
        target: 10,
    };
    let root = new_id();
    progress::record(&req, root, pupil, &lesson).await.unwrap();
    progress::correct(&req, new_id(), pupil, root, &lesson, "السبب فقط")
        .await
        .unwrap();
    lesson.mark = Some(18);
    progress::correct(&req, new_id(), pupil, root, &lesson, "تصحيح النتيجة")
        .await
        .unwrap();
    let day = req.actor.school.today;
    progress::practise(&req, new_id(), pupil, root, 1, day, None)
        .await
        .unwrap();
    let exercise = new_id();
    let group = seed::scheduling::groups::ids::SIDR_SECOND_B;
    progress::create(&req, exercise, group, "تمرين", "القراءة", day)
        .await
        .unwrap();
    assert!(
        progress::hand_in(&req, new_id(), group, exercise, pupil, None)
            .await
            .unwrap()
    );
    assert!(
        !progress::hand_in(&req, new_id(), group, exercise, pupil, None)
            .await
            .unwrap()
    );
    let term = req
        .tx
        .query_one(
            "SELECT id FROM terms WHERE school_id = app.current_school_id() LIMIT 1",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let note = progress::Note {
        feedback: "تقدّم ملحوظ".into(),
        home_activity: "القراءة في البيت".into(),
    };
    progress::write_note(&req, new_id(), pupil, term, &note)
        .await
        .unwrap();
    progress::write_note(&req, new_id(), pupil, term, &note)
        .await
        .unwrap();
    let sources: Vec<(String, i64)> = req.tx.query(
        "SELECT source_table, count(*) FROM inbox_feature_sources GROUP BY source_table ORDER BY source_table", &[],
    ).await.unwrap().iter().map(|r| (r.get(0), r.get(1))).collect();
    assert_eq!(
        sources,
        [
            ("progress_exercises".into(), 1),
            ("progress_handins".into(), 1),
            ("progress_lessons".into(), 2),
            ("progress_notes".into(), 1),
            ("progress_practice".into(), 1),
        ]
    );
    req.commit().await.unwrap();

    let intent = close_window(&db, "progress").await;
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    // 050: the push names the pupil.
    let found = db::inbox::facts::for_dispatch(&job, work.dispatches[0], guardian, true).await.unwrap().unwrap();
    assert_eq!(found.kind, domain::message::Kind::Progress);
    assert!(found.facts.child.is_some());
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, guardian).await;
    assert_eq!(
        dispatch::linked_feature(&req, work.dispatches[0])
            .await
            .unwrap(),
        Some(("progress".into(), Some(pupil)))
    );
    req.commit().await.unwrap();
    db.owner
        .execute(
            "UPDATE guardian_links l SET ends_on = greatest(l.starts_on, (now() AT TIME ZONE s.timezone)::date),
             ended_reason = 'انتهى الارتباط' FROM schools s WHERE l.school_id = $1 AND s.id = l.school_id AND l.student_id = $2",
            &[&ids::SIDR, &pupil],
        )
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(
        dispatch::claim(&job, work.dispatches[0], new_id())
            .await
            .unwrap()
            .target
            .is_none()
    );
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, guardian).await;
    assert!(
        dispatch::linked_feature(&req, work.dispatches[0])
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn group_post_notifies_current_room_members_except_the_sender() {
    use access_tests::new_id;
    use db::{context::begin_job, conversations as chat, inbox::dispatch};
    use domain::conversations::SegmentRule;

    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    for member in [
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_YUSUF,
        family::MEMBERSHIP_SIDR_FATIMA,
    ] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(
            &req,
            dispatch::Device::Fcm(&format!("fictional-{member}")),
            new_id(),
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    chat::settings::update(
        &req,
        new_id(),
        chat::settings::Settings {
            group_chat_enabled: true,
            notice_discussions_enabled: true,
        },
        "تفعيل تجريبي",
    )
    .await
    .unwrap();
    let preview = chat::rooms::preview_room(&req, &[SegmentRule::AllStaff], None)
        .await
        .unwrap();
    let room = chat::rooms::create_room(
        &req,
        chat::rooms::CreateRoomInput {
            client_id: new_id(),
            name: "غرفة تجريبية".into(),
            purpose: "تنسيق".into(),
            segments: vec![SegmentRule::AllStaff],
            moderator_membership_id: None,
            preview_token: preview.preview_token,
        },
    )
    .await
    .unwrap();
    let key = new_id();
    for _ in 0..2 {
        chat::posts::create_post(
            &req,
            room.id,
            chat::posts::CreatePostInput {
                client_id: key,
                text: "رسالة خيالية".into(),
                parent_post_id: None,
                quoted_post_id: None,
                poll_options: None,
            },
            "كاتب",
        )
        .await
        .unwrap();
    }
    let intents = req
        .tx
        .query(
            "SELECT id FROM inbox_alert_intents WHERE feature_kind = 'conversation'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(intents.len(), 1);
    let intent = intents[0].get(0);
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    let target = dispatch::claim(&job, work.dispatches[0], new_id())
        .await
        .unwrap()
        .target
        .unwrap();
    assert_eq!(target.membership_id, ids::MEMBERSHIP_SIDR_YUSUF);
    // 050: the same claim says what happened.
    let found = db::inbox::facts::for_dispatch(&job, work.dispatches[0], target.membership_id, true).await.unwrap().unwrap();
    assert_eq!(found.kind, domain::message::Kind::Conversation);
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(
        dispatch::linked_feature(&req, target.recipient_id)
            .await
            .unwrap(),
        Some(("conversation".into(), Some(room.id)))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn enquiry_reply_and_assignment_use_the_current_thread_audience() {
    use access_tests::{inbox as fixtures, new_id};
    use db::{
        context::begin_job,
        inbox::{self, NewThread, ThreadAction, dispatch},
    };
    use uuid::Uuid;
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    for member in [
        family::MEMBERSHIP_SIDR_FATIMA,
        family::MEMBERSHIP_SIDR_KARIM,
        ids::MEMBERSHIP_SIDR_YUSUF,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
    ] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(
            &req,
            dispatch::Device::Fcm(&format!("fictional-{member}")),
            new_id(),
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let thread = inbox::start_thread(
        &req,
        NewThread::OfficeEnquiry {
            child: family::STUDENT_AMINE,
        },
        "استفسار تجريبي", None,
        new_id())
    .await
    .unwrap();
    let intents = req
        .tx
        .query(
            "SELECT id FROM inbox_alert_intents WHERE feature_kind IN ('message', 'assignment')",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        intents.len(),
        1,
        "initial assignment and enquiry share a single notification"
    );
    let enquiry = intents[0].get(0);
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, enquiry).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    let office = dispatch::claim(&job, work.dispatches[0], new_id())
        .await
        .unwrap()
        .target
        .unwrap()
        .membership_id;
    assert_eq!(office, ids::MEMBERSHIP_SIDR_YUSUF);
    let found = db::inbox::facts::for_dispatch(&job, work.dispatches[0], office, true).await.unwrap().unwrap();
    assert_eq!(found.kind, domain::message::Kind::Enquiry);
    job.commit().await.unwrap();

    let req = db.act_as(&mut conn, office).await;
    inbox::send_thread_message(&req, thread, "رد تجريبي", new_id())
        .await
        .unwrap();
    inbox::change_thread(
        &req,
        thread,
        ThreadAction::Assign(ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        new_id(),
    )
    .await
    .unwrap();
    let intents = req.tx.query("SELECT feature_kind, id FROM inbox_alert_intents WHERE feature_kind IN ('message', 'assignment') AND id <> $1", &[&enquiry]).await.unwrap();
    let events: Vec<(String, Uuid)> = intents.iter().map(|r| (r.get(0), r.get(1))).collect();
    req.commit().await.unwrap();
    assert_eq!(events.len(), 2);

    for (event, id) in events {
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let work = dispatch::expand(&job, id).await.unwrap();
        let mut expected = vec![ids::MEMBERSHIP_SIDR_AMINA_TEACHER];
        if event == "message" {
            expected.push(family::MEMBERSHIP_SIDR_FATIMA);
        }
        let mut targets = Vec::new();
        for dispatch_id in work.dispatches {
            let target = dispatch::claim(&job, dispatch_id, new_id())
                .await
                .unwrap()
                .target
                .unwrap();
            let found = db::inbox::facts::for_dispatch(&job, dispatch_id, target.membership_id, true).await.unwrap().unwrap();
            let want = if event == "assignment" { domain::message::Kind::Enquiry } else { domain::message::Kind::ThreadReply };
            assert_eq!(found.kind, want);
            targets.push((target.membership_id, target.recipient_id));
        }
        assert_eq!(targets.len(), expected.len());
        assert!(
            expected
                .iter()
                .all(|member| targets.iter().any(|(actual, _)| actual == member))
        );
        job.commit().await.unwrap();

        for (member, locator) in targets {
            let req = db.act_as(&mut conn, member).await;
            assert_eq!(
                dispatch::linked_feature(&req, locator).await.unwrap(),
                Some(("thread".into(), Some(thread)))
            );
            req.commit().await.unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notice_discussion_requires_an_explicit_opt_in() {
    use access_tests::{inbox as fixtures, new_id};
    use db::{
        context::begin_job,
        conversations as chat,
        inbox::{self, dispatch},
    };
    use domain::inbox::{Flags, Selection};

    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let opted_in = family::MEMBERSHIP_SIDR_FATIMA;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    chat::settings::update(
        &req,
        new_id(),
        chat::settings::Settings {
            group_chat_enabled: true,
            notice_discussions_enabled: true,
        },
        "تفعيل تجريبي",
    )
    .await
    .unwrap();
    let notice = fixtures::publish(
        &req,
        Selection::AllGuardians,
        Flags {
            discussion_enabled: true,
            ..Flags::default()
        },
    )
    .await;
    let discussion = inbox::get_notice(&req, notice.id)
        .await
        .unwrap()
        .unwrap()
        .discussion_conversation_id
        .unwrap();
    req.commit().await.unwrap();

    for member in [opted_in, family::MEMBERSHIP_SIDR_KARIM] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(
            &req,
            dispatch::Device::Fcm(&format!("fictional-{member}")),
            new_id(),
        )
        .await
        .unwrap();
        // Both have opened the room; only one explicitly enables alerts.
        chat::posts::update_participation(
            &req,
            discussion,
            Some(0),
            (member == opted_in).then_some(false),
        )
        .await
        .unwrap();
        req.commit().await.unwrap();
    }
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    chat::posts::create_post(
        &req,
        discussion,
        chat::posts::CreatePostInput {
            client_id: new_id(),
            text: "نقاش تجريبي".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "كاتب",
    )
    .await
    .unwrap();
    let intent = req
        .tx
        .query_one(
            "SELECT id FROM inbox_alert_intents WHERE feature_kind = 'conversation'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    assert_eq!(work.dispatches.len(), 1);
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, opted_in).await;
    chat::posts::update_participation(&req, discussion, None, Some(true))
        .await
        .unwrap();
    req.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(
        dispatch::claim(&job, work.dispatches[0], new_id())
            .await
            .unwrap()
            .target
            .is_none()
    );
}
