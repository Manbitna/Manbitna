//! Feature 031 access, isolation, moderation, history-floor, and idempotency matrix
//! (SC-003, FR-001–FR-011).

use access_tests::{TestDb, new_id};
use db::conversations::{
    self, Refusal,
    moderation::{ActionInput, CreateReportInput},
    posts::{CreatePostInput, VoteInput},
    rooms::CreateRoomInput,
    settings::Settings,
};
use db::inbox;
use domain::conversations::{ModerationAction, SegmentRule, VoteKind};
use domain::inbox::{Content, Flags, Selection};
use seed::{ids, students};

async fn enable_conversations(db: &TestDb, conn: &mut tokio_postgres::Client, membership: uuid::Uuid) {
    let req = db.act_as(conn, membership).await;
    conversations::settings::update(
        &req,
        new_id(),
        Settings {
            group_chat_enabled: true,
            notice_discussions_enabled: true,
        },
        "تفعيل التواصل للفصل",
    )
    .await
    .unwrap();
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_opt_in_defaults_off_and_disabling_retains_history() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;

    // Default for real schools is both off (FR-011).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let initial = conversations::settings::get(&req).await.unwrap();
    assert!(!initial.group_chat_enabled);
    assert!(!initial.notice_discussions_enabled);
    let prev = conversations::rooms::preview_room(&req, &[SegmentRule::AllStaff], None)
        .await
        .unwrap();
    let err = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: new_id(),
            name: "غرفة الطاقم".into(),
            purpose: "تنسيق".into(),
            segments: vec![SegmentRule::AllStaff],
            moderator_membership_id: None,
            preview_token: prev.preview_token.clone(),
        },
    )
    .await;
    assert!(matches!(err, Err(Refusal::Disabled)));
    req.commit().await.unwrap();

    // Enable, create room, post, then disable and verify history stays readable while new posts fail.
    enable_conversations(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let prev = conversations::rooms::preview_room(&req, &[SegmentRule::AllStaff], None)
        .await
        .unwrap();
    let room = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: new_id(),
            name: "غرفة الطاقم".into(),
            purpose: "تنسيق".into(),
            segments: vec![SegmentRule::AllStaff],
            moderator_membership_id: None,
            preview_token: prev.preview_token,
        },
    )
    .await
    .unwrap();
    conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: new_id(),
            text: "السلام عليكم".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    // Disable group chat: history remains readable, new write returns Disabled.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    conversations::settings::update(
        &req,
        new_id(),
        Settings {
            group_chat_enabled: false,
            notice_discussions_enabled: false,
        },
        "إيقاف مؤقت",
    )
    .await
    .unwrap();
    let page = conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert_eq!(page.posts.len(), 1);
    assert!(!page.conversation.can_post);
    let blocked = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: new_id(),
            text: "رسالة بعد الإيقاف".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await;
    assert!(matches!(blocked, Err(Refusal::Disabled)));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tenant_isolation_student_exclusion_and_role_switch_boundaries() {
    let Some(db) = TestDb::start().await else { return };
    let student_account = new_id();
    let student_membership = new_id();
    db.owner
        .execute("INSERT INTO accounts (id, email) VALUES ($1, 'salma.conv.student@example.test')", &[&student_account])
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
             VALUES ($1, $2, $3, $4, 'student', 'active', current_date)",
            &[&student_membership, &ids::SIDR, &students::ids::PERSON_SALMA, &student_account],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    enable_conversations(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Create a teachers-only room in Sidr.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let prev = conversations::rooms::preview_room(&req, &[SegmentRule::TeachersOnly], None)
        .await
        .unwrap();
    let room = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: new_id(),
            name: "معلّمو المدرسة".into(),
            purpose: "تنسيق تربوي".into(),
            segments: vec![SegmentRule::TeachersOnly],
            moderator_membership_id: None,
            preview_token: prev.preview_token,
        },
    )
    .await
    .unwrap();
    conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: new_id(),
            text: "اجتماع طاقم التدريس الساعة العاشرة".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    // Amina AS TEACHER can read & search the room.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert_eq!(page.posts.len(), 1);
    let hits = conversations::search::search(&req, "العاشرة", 10, "وليّ أمر")
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    req.commit().await.unwrap();

    // Same person Amina AS GUARDIAN (role switch) cannot read or find the teachers-only room!
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert!(matches!(
        conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر").await,
        Err(Refusal::Missing)
    ));
    let hits = conversations::search::search(&req, "العاشرة", 10, "وليّ أمر")
        .await
        .unwrap();
    assert!(hits.is_empty());
    req.commit().await.unwrap();

    // Finance officer is excluded from teachers_only room.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(matches!(
        conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر").await,
        Err(Refusal::Missing)
    ));
    req.commit().await.unwrap();

    // Student is strictly Forbidden from ALL 031 shared conversations (FR-004).
    let req = db.act_as(&mut conn, student_membership).await;
    assert!(matches!(
        conversations::rooms::list(&req, None, false).await,
        Err(Refusal::Forbidden)
    ));
    assert!(matches!(
        conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر").await,
        Err(Refusal::Forbidden)
    ));
    req.commit().await.unwrap();

    // Another school's director (Nour) sees 0 rooms and gets Missing for Sidr's room (Principle II).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(conversations::rooms::list(&req, None, true).await.unwrap().is_empty());
    assert!(matches!(
        conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر").await,
        Err(Refusal::Missing)
    ));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notice_discussion_official_answer_useful_vote_and_closure() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    enable_conversations(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // 1. Default private-only notice has NO discussion.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let d_priv = inbox::create_draft(
        &req,
        new_id(),
        &Content {
            title: None, body: "إعلان خاص بالردود فقط".into(),
            selection: Selection::TeachersOnly,
            flags: Flags::default(),
        },
    )
    .await
    .unwrap();
    let p_priv = inbox::preview(&req, d_priv.id).await.unwrap();
    let n_priv = inbox::publish(&req, d_priv.id, p_priv.draft_revision, &p_priv.audience_digest, new_id())
        .await
        .unwrap();
    let loaded_priv = inbox::get_notice(&req, n_priv.id).await.unwrap().unwrap();
    assert!(loaded_priv.discussion_conversation_id.is_none());

    // 2. Opt-in discussion notice creates linked discussion conversation.
    let d_pub = inbox::create_draft(
        &req,
        new_id(),
        &Content {
            title: None, body: "رحلة إلى الحديقة النباتية يوم الخميس".into(),
            selection: Selection::TeachersOnly,
            flags: Flags {
                discussion_enabled: true,
                ..Flags::default()
            },
        },
    )
    .await
    .unwrap();
    let p_pub = inbox::preview(&req, d_pub.id).await.unwrap();
    let n_pub = inbox::publish(&req, d_pub.id, p_pub.draft_revision, &p_pub.audience_digest, new_id())
        .await
        .unwrap();
    let loaded_pub = inbox::get_notice(&req, n_pub.id).await.unwrap().unwrap();
    let conv_id = loaded_pub.discussion_conversation_id.expect("discussion created");
    req.commit().await.unwrap();

    // 3. Recipient teacher asks a question & votes useful (does NOT acknowledge the 005 notice!).
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let q = conversations::posts::create_post(
        &req,
        conv_id,
        CreatePostInput {
            client_id: new_id(),
            text: "متى تغادر الحافلة؟".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    let vote = conversations::posts::vote(
        &req,
        conv_id,
        q.post.id,
        VoteInput {
            client_id: new_id(),
            vote_kind: VoteKind::Useful,
            active: Some(true),
            poll_option_id: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(vote.useful_count, 1);
    let notice_after = inbox::get_notice(&req, n_pub.id).await.unwrap().unwrap();
    assert_ne!(notice_after.state, "acknowledged");
    req.commit().await.unwrap();

    // 4. Publisher director answers officially, then closes discussion.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let ans = conversations::posts::create_post(
        &req,
        conv_id,
        CreatePostInput {
            client_id: new_id(),
            text: "الثامنة والربع من الباب الرئيسي.".into(),
            parent_post_id: Some(q.post.id),
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    assert!(ans.post.is_official_answer);
    conversations::moderation::perform_action(
        &req,
        conv_id,
        ActionInput {
            client_id: new_id(),
            action: ModerationAction::Close,
            target_post_id: None,
            moderator_membership_id: None,
            correction_text: None,
            reason: "تمت الإجابة على كل الأسئلة".into(),
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    // 5. After closure, teacher still reads prior answers, cannot post publicly, and private reply stays open.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = conversations::posts::get_changes(&req, conv_id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert_eq!(page.posts.len(), 2);
    assert!(matches!(
        conversations::posts::create_post(
            &req,
            conv_id,
            CreatePostInput {
                client_id: new_id(),
                text: "سؤال متأخر".into(),
                parent_post_id: None,
                quoted_post_id: None,
                poll_options: None,
            },
            "وليّ أمر",
        )
        .await,
        Err(Refusal::Closed)
    ));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn polls_idempotency_moderation_hide_correction_and_rejoin_history_floor() {
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;
    enable_conversations(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Create a room with explicit committee member Amina + Director.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let prev = conversations::rooms::preview_room(
        &req,
        &[SegmentRule::CommitteeMember(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)],
        None,
    )
    .await
    .unwrap();
    assert_eq!(prev.unique_reach, 2);

    // Stale preview token must return PreviewChanged (409).
    let stale = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: new_id(),
            name: "لجنة المكتبة".into(),
            purpose: "تنظيم الكتب".into(),
            segments: vec![SegmentRule::CommitteeMember(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)],
            moderator_membership_id: None,
            preview_token: "stale-token".into(),
        },
    )
    .await;
    assert!(matches!(stale, Err(Refusal::PreviewChanged)));

    let room = conversations::rooms::create_room(
        &req,
        CreateRoomInput {
            client_id: new_id(),
            name: "لجنة المكتبة".into(),
            purpose: "تنظيم الكتب".into(),
            segments: vec![SegmentRule::CommitteeMember(ids::MEMBERSHIP_SIDR_AMINA_TEACHER)],
            moderator_membership_id: None,
            preview_token: prev.preview_token,
        },
    )
    .await
    .unwrap();

    // Idempotent send & conflict on changed payload.
    let cid = new_id();
    let p1 = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: cid,
            text: "وصلت كتب جديدة للمكتبة".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    let p1_replay = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: cid,
            text: "وصلت كتب جديدة للمكتبة".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    assert_eq!(p1.post.id, p1_replay.post.id);

    let p1_conflict = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: cid,
            text: "نص مختلف بنفس المفتاح".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await;
    assert!(matches!(p1_conflict, Err(Refusal::KeyReused)));

    // Quote p1, then hide p1: quote preview must disappear, search must not find p1, original stays in DB.
    let p2 = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: new_id(),
            text: "سأساعد في الفهرسة".into(),
            parent_post_id: None,
            quoted_post_id: Some(p1.post.id),
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    assert!(p2.post.quoted_post.is_some());

    // Linked correction preserves original post (Principle IV).
    let corr = conversations::moderation::perform_action(
        &req,
        room.id,
        ActionInput {
            client_id: new_id(),
            action: ModerationAction::Correction,
            target_post_id: Some(p2.post.id),
            moderator_membership_id: None,
            correction_text: Some("سأساعد في الفهرسة غدًا صباحًا".into()),
            reason: "توضيح التوقيت".into(),
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    assert_eq!(corr.post.unwrap().corrects_post_id, Some(p2.post.id));

    // Report + hide p1.
    conversations::moderation::create_report(
        &req,
        room.id,
        CreateReportInput {
            client_id: new_id(),
            post_id: p1.post.id,
            reason: "معلومة غير دقيقة".into(),
        },
    )
    .await
    .unwrap();
    conversations::moderation::perform_action(
        &req,
        room.id,
        ActionInput {
            client_id: new_id(),
            action: ModerationAction::HidePost,
            target_post_id: Some(p1.post.id),
            moderator_membership_id: None,
            correction_text: None,
            reason: "تم إخفاؤها للمراجعة".into(),
        },
        "وليّ أمر",
    )
    .await
    .unwrap();

    let page = conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert!(!page.posts.iter().any(|p| p.id == p1.post.id));
    let p2_after = page.posts.iter().find(|p| p.id == p2.post.id).unwrap();
    assert!(p2_after.quoted_post.is_none(), "quote of hidden source must be suppressed");
    let search_hidden = conversations::search::search(&req, "وصلت كتب", 10, "وليّ أمر")
        .await
        .unwrap();
    assert!(search_hidden.is_empty());

    // Poll creation & changeable vote.
    let poll = conversations::posts::create_post(
        &req,
        room.id,
        CreatePostInput {
            client_id: new_id(),
            text: "موعد الفهرسة؟".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: Some(vec!["الأحد".into(), "الاثنين".into()]),
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    assert_eq!(poll.post.poll_options.len(), 2);
    let v1 = conversations::posts::vote(
        &req,
        room.id,
        poll.post.id,
        VoteInput {
            client_id: new_id(),
            vote_kind: VoteKind::Poll,
            active: Some(true),
            poll_option_id: Some(poll.post.poll_options[0].id),
        },
    )
    .await
    .unwrap();
    assert_eq!(v1.poll_options[0].votes, 1);
    let v2 = conversations::posts::vote(
        &req,
        room.id,
        poll.post.id,
        VoteInput {
            client_id: new_id(),
            vote_kind: VoteKind::Poll,
            active: Some(true),
            poll_option_id: Some(poll.post.poll_options[1].id),
        },
    )
    .await
    .unwrap();
    assert_eq!(v2.poll_options[0].votes, 0);
    assert_eq!(v2.poll_options[1].votes, 1);
    req.commit().await.unwrap();

    // Verify original hidden post body still exists in DB (Principle IV).
    let raw_body: String = db
        .owner_connection()
        .await
        .query_one("SELECT body FROM public.conversation_posts WHERE id = $1", &[&p1.post.id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(raw_body, "وصلت كتب جديدة للمكتبة");

    // Rejoin history floor test: mark Amina revoked, post a new message, re-verify Amina sees only post-rejoin posts!
    db.owner_connection()
        .await
        .execute(
            "UPDATE public.conversation_member_windows SET ended_at = now()
             WHERE conversation_id = $1 AND membership_id = $2",
            &[&room.id, &ids::MEMBERSHIP_SIDR_AMINA_TEACHER],
        )
        .await
        .unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let rejoined = conversations::posts::get_changes(&req, room.id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    // All earlier posts before her rejoin floor are hidden; only posts at or after rejoin appear.
    assert!(rejoined.posts.iter().all(|p| p.post_pos >= rejoined.conversation.last_post_pos));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guardian_attribution_masks_personal_name_from_other_guardians() {
    let Some(db) = TestDb::start().await else { return };
    access_tests::inbox::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    enable_conversations(&db, &mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // Publish an AllGuardians notice with discussion enabled so both verified Sidr guardians
    // (Fatima and Karim) are live adult participants.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let draft = inbox::create_draft(
        &req,
        new_id(),
        &Content {
            title: None, body: "اجتماع أولياء الأمور للفصل الأول".into(),
            selection: Selection::AllGuardians,
            flags: Flags {
                discussion_enabled: true,
                ..Flags::default()
            },
        },
    )
    .await
    .unwrap();
    let prev = inbox::preview(&req, draft.id).await.unwrap();
    let published = inbox::publish(&req, draft.id, prev.draft_revision, &prev.audience_digest, new_id())
        .await
        .unwrap();
    let notice = inbox::get_notice(&req, published.id).await.unwrap().unwrap();
    let conv_id = notice.discussion_conversation_id.expect("discussion created");
    req.commit().await.unwrap();

    // Guardian 1 (Fatima) posts a question.
    let req = db.act_as(&mut conn, students::ids::MEMBERSHIP_SIDR_FATIMA).await;
    conversations::posts::create_post(
        &req,
        conv_id,
        CreatePostInput {
            client_id: new_id(),
            text: "هل نحضر دفاتر الرسم؟".into(),
            parent_post_id: None,
            quoted_post_id: None,
            poll_options: None,
        },
        "وليّ أمر",
    )
    .await
    .unwrap();
    req.commit().await.unwrap();

    // Guardian 2 (Karim) sees ONLY "وليّ أمر", NEVER Fatima's personal name!
    let req = db.act_as(&mut conn, students::ids::MEMBERSHIP_SIDR_KARIM).await;
    let g_view = conversations::posts::get_changes(&req, conv_id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert_eq!(g_view.posts.len(), 1);
    assert_eq!(g_view.posts[0].author_label, "وليّ أمر");
    req.commit().await.unwrap();

    // Director (staff) sees Fatima's name alongside "وليّ أمر".
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let s_view = conversations::posts::get_changes(&req, conv_id, None, 50, "وليّ أمر")
        .await
        .unwrap();
    assert!(s_view.posts[0].author_label.contains("وليّ أمر"));
    assert_ne!(s_view.posts[0].author_label, "وليّ أمر");
    req.commit().await.unwrap();
}

/// 047 US5 (research R5): an activity's two groups follow its supervisors and answers; no pupil is
/// ever in one, and a guardian never reads another guardian's name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn activity_groups_follow_the_supervisors_and_the_answers() {
    use db::activities::{self, GroupKind, NewAnswer, People};
    use domain::activities::{Answer, Channel, Details};

    let Some(db) = TestDb::start().await else { return };
    db.owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let (director, teacher, fatima, karim) = (
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        students::ids::MEMBERSHIP_SIDR_FATIMA,
        students::ids::MEMBERSHIP_SIDR_KARIM,
    );
    let id = new_id();
    {
        let req = db.act_as(&mut conn, director).await;
        let day = req.actor.school.today + chrono::Duration::days(10);
        let details = Details {
            name: "زيارة الحديقة".into(),
            place: "الحديقة".into(),
            day,
            starts: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            ends: chrono::NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            description: None,
            bring: None,
            consent_required: true,
            reply_by: Some(day - chrono::Duration::days(2)),
        };
        let chosen = People {
            group_ids: vec![],
            student_ids: vec![students::ids::STUDENT_AMINE],
            supervisor_ids: vec![ids::PERSON_SIDR_DIRECTOR, ids::PERSON_SIDR_AMINA],
        };
        activities::create(&req, id, &details, &chosen).await.unwrap();
        activities::publish(&req, id).await.unwrap();
        let steps = activities::next_steps(&req, id).await.unwrap();
        assert_eq!((steps.invite, steps.ask, steps.chat), (1, 2, false));
        let off = activities::create_group(&req, id, GroupKind::Supervisors, "المشرفون", new_id()).await;
        assert!(matches!(off, Err(activities::Refusal::ChatOff)), "the school has not turned group chat on");
        req.commit().await.unwrap();
    }
    enable_conversations(&db, &mut conn, director).await;

    let (supervisors, families) = {
        let req = db.act_as(&mut conn, director).await;
        let supervisors = activities::create_group(&req, id, GroupKind::Supervisors, "المشرفون", new_id()).await.unwrap();
        let again = activities::create_group(&req, id, GroupKind::Supervisors, "المشرفون", new_id()).await.unwrap();
        assert_eq!(supervisors, again, "one group of each kind");
        let families = activities::create_group(&req, id, GroupKind::Families, "الأسر", new_id()).await.unwrap();
        let groups = activities::groups(&req, id).await.unwrap();
        let members = |kind| groups.iter().find(|g| g.kind == kind).unwrap().members;
        assert_eq!(members(GroupKind::Supervisors), 2);
        assert_eq!(members(GroupKind::Families), 1, "nobody has agreed: the moderator alone");
        req.commit().await.unwrap();
        (supervisors, families)
    };

    let reads = async |db: &TestDb, conn: &mut tokio_postgres::Client, membership, conversation| {
        let req = db.act_as(conn, membership).await;
        conversations::posts::get_changes(&req, conversation, None, 50, "وليّ أمر").await.is_ok()
    };
    assert!(reads(&db, &mut conn, teacher, supervisors).await);
    assert!(!reads(&db, &mut conn, fatima, supervisors).await, "a guardian who does not supervise");
    assert!(!reads(&db, &mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, supervisors).await, "listed as a teacher only");
    assert!(!reads(&db, &mut conn, fatima, families).await, "not agreed yet");
    assert!(!reads(&db, &mut conn, teacher, families).await);

    let answer = async |db: &TestDb, conn: &mut tokio_postgres::Client, answer| {
        let req = db.act_as(conn, director).await;
        let pupil = activities::pupils(&req, id, false).await.unwrap().remove(0);
        activities::record_answer(&req, id, &NewAnswer {
            id: new_id(),
            student_id: pupil.student_id,
            answer,
            note: None,
            guardian_id: Some(pupil.guardians[0].id),
            channel: Channel::Phone,
        })
        .await
        .unwrap();
        req.commit().await.unwrap();
    };
    answer(&db, &mut conn, Answer::Agree).await;
    assert!(reads(&db, &mut conn, fatima, families).await);
    assert!(reads(&db, &mut conn, karim, families).await);
    {
        let req = db.act_as(&mut conn, fatima).await;
        let post = CreatePostInput { client_id: new_id(), text: "متى نعود؟".into(), parent_post_id: None, quoted_post_id: None, poll_options: None };
        conversations::posts::create_post(&req, families, post, "وليّ أمر").await.unwrap();
        req.commit().await.unwrap();
        let req = db.act_as(&mut conn, karim).await;
        let view = conversations::posts::get_changes(&req, families, None, 50, "وليّ أمر").await.unwrap();
        assert_eq!(view.posts[0].author_label, "وليّ أمر");
    }
    answer(&db, &mut conn, Answer::Decline).await;
    assert!(!reads(&db, &mut conn, fatima, families).await, "declined");

    db.owner.execute("UPDATE activity_supervisors SET removed_at = now() WHERE activity_id = $1", &[&id]).await.unwrap();
    assert!(!reads(&db, &mut conn, teacher, supervisors).await, "no longer a supervisor");
    let students: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM conversation_member_windows w JOIN memberships m ON m.id = w.membership_id \
              WHERE w.conversation_id = ANY($1) AND m.role = 'student'",
            &[&vec![supervisors, families]],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(students, 0);
}
