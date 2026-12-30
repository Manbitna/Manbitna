//! 054 direct messages (T008 onwards): who may write, who may read, and the logged review.

use access_tests::attendance::seed_both_schools;
use access_tests::{TestDb, new_id};
use db::context::Request;
use db::conversations::Refusal;
use db::conversations::direct::{self, Audience, Opened};
use db::conversations::messages::{self, Item, Kind, Only};
use db::conversations::moderation::{self, CreateReportInput};
use db::conversations::posts::{self, CreatePostInput};
use db::conversations::rooms;
use seed::scheduling::staff::ids as staff;
use seed::{ids, students};
use uuid::Uuid;

const GUARDIAN_LABEL: &str = "وليّ أمر";
const AMINA: Uuid = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
const AMINA_GUARDIAN: Uuid = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;
const FATIMA: Uuid = students::ids::MEMBERSHIP_SIDR_FATIMA;
const KARIM: Uuid = students::ids::MEMBERSHIP_SIDR_KARIM;

/// Fixtures with every current guardian link verified. Chat stays off: direct messages ignore it (FR-012).
async fn start() -> Option<TestDb> {
    let db = TestDb::start().await?;
    db.owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    Some(db)
}

async fn open(db: &TestDb, actor: Uuid, person: Uuid, audience: Audience) -> Result<Opened, Refusal> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    let opened = direct::open(&req, person, audience).await?;
    req.commit().await.unwrap();
    Ok(opened)
}

async fn id_of(db: &TestDb, actor: Uuid, person: Uuid, audience: Audience) -> Uuid {
    match open(db, actor, person, audience).await.unwrap() {
        Opened::Conversation(id) => id,
        Opened::NotJoined => panic!("not joined"),
    }
}

async fn write(req: &Request<'_>, conversation: Uuid, text: &str) -> Result<Uuid, Refusal> {
    let input = CreatePostInput { client_id: new_id(), text: text.into(), parent_post_id: None, quoted_post_id: None, poll_options: None };
    Ok(posts::create_post(req, conversation, input, GUARDIAN_LABEL).await?.post.id)
}

async fn send(db: &TestDb, actor: Uuid, conversation: Uuid, text: &str) -> Result<Uuid, Refusal> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    let post = write(&req, conversation, text).await?;
    req.commit().await.unwrap();
    Ok(post)
}

async fn read(db: &TestDb, actor: Uuid, conversation: Uuid) -> Result<usize, Refusal> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    Ok(posts::get_changes(&req, conversation, None, 50, GUARDIAN_LABEL).await?.posts.len())
}

async fn listed(db: &TestDb, actor: Uuid) -> Vec<rooms::ConversationSummary> {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    rooms::list(&req, None, false).await.unwrap()
}

async fn person_of(db: &TestDb, membership: Uuid) -> Uuid {
    db.owner.query_one("SELECT person_id FROM memberships WHERE id = $1", &[&membership]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_is_read_by_its_two_members_only() {
    let Some(db) = start().await else { return };
    let amina = person_of(&db, AMINA).await;
    let id = id_of(&db, DIRECTOR, amina, Audience::Staff).await;

    // FR-007: empty, it is listed for nobody.
    assert!(listed(&db, AMINA).await.is_empty());
    assert!(listed(&db, DIRECTOR).await.is_empty());
    send(&db, DIRECTOR, id, "السلام عليكم").await.unwrap();
    send(&db, DIRECTOR, id, "هل يمكننا اللقاء غدًا؟").await.unwrap();

    let row = listed(&db, AMINA).await.pop().unwrap();
    assert_eq!((row.id, row.unread_count, row.member_count), (id, 2, 2));
    assert_eq!(row.peer.unwrap().membership_id, DIRECTOR);
    assert_eq!(read(&db, AMINA, id).await.unwrap(), 2);

    // A third member of the school, the same person in another role, and another school read nothing.
    let admin = ids::MEMBERSHIP_SIDR_YUSUF;
    for other in [admin, FATIMA, AMINA_GUARDIAN, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        assert!(matches!(read(&db, other, id).await, Err(Refusal::Missing | Refusal::Forbidden)), "{other}");
        assert!(send(&db, other, id, "دخيل").await.is_err(), "{other}");
        assert!(listed(&db, other).await.is_empty(), "{other}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_pair_has_one_conversation_even_opened_twice_at_once() {
    let Some(db) = start().await else { return };
    let amina = person_of(&db, AMINA).await;
    let director = person_of(&db, DIRECTOR).await;
    let (a, b) = tokio::join!(
        open(&db, DIRECTOR, amina, Audience::Staff),
        open(&db, AMINA, director, Audience::Staff)
    );
    assert_eq!(a.unwrap(), b.unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn who_may_start() {
    let Some(db) = start().await else { return };
    let director = person_of(&db, DIRECTOR).await;
    let fatima = person_of(&db, FATIMA).await;

    // A guardian never starts; a guardian replies.
    assert!(matches!(open(&db, FATIMA, director, Audience::Staff).await, Err(Refusal::Forbidden)));
    let id = id_of(&db, DIRECTOR, fatima, Audience::Guardian).await;
    send(&db, DIRECTOR, id, "مرحبًا").await.unwrap();
    send(&db, FATIMA, id, "أهلًا").await.unwrap();
    // Nobody writes to themself.
    assert!(matches!(open(&db, DIRECTOR, director, Audience::Staff).await, Err(Refusal::Forbidden)));
    // FR-011: an invited colleague has not joined yet.
    let salma = person_of(&db, ids::MEMBERSHIP_SIDR_SALMA_INVITED).await;
    assert_eq!(open(&db, DIRECTOR, salma, Audience::Staff).await.unwrap(), Opened::NotJoined);
    // Another school's person does not exist.
    let nour = person_of(&db, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(matches!(open(&db, DIRECTOR, nour, Audience::Staff).await, Err(Refusal::Missing)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_reaches_guardians_of_pupils_they_teach_and_loses_sending_with_the_assignment() {
    let Some(db) = start().await else { return };
    let fatima = person_of(&db, FATIMA).await;
    let karim = person_of(&db, KARIM).await;
    let id = id_of(&db, AMINA, fatima, Audience::Guardian).await;
    send(&db, AMINA, id, "واجب هذا الأسبوع").await.unwrap();

    // Fatima's other child keeps her in reach; Karim is linked only to the sibling who left the groups.
    db.owner
        .execute(
            "UPDATE group_enrolments SET starts_on = current_date - 10, ends_on = current_date, ended_reason = 'انتقال'
             WHERE school_id = $1 AND student_id = $2",
            &[&ids::SIDR, &students::ids::STUDENT_AMINE],
        )
        .await
        .unwrap();
    assert!(matches!(open(&db, AMINA, karim, Audience::Guardian).await, Err(Refusal::Missing)));
    send(&db, AMINA, id, "ما زلنا على تواصل").await.unwrap();

    db.owner
        .execute(
            "UPDATE teaching_assignments SET starts_on = current_date - 10, ends_on = current_date, ended_reason = 'انتهى التكليف'
             WHERE school_id = $1 AND staff_id IN (SELECT id FROM staff WHERE school_id = $1 AND person_id = $2)",
            &[&ids::SIDR, &person_of(&db, AMINA).await],
        )
        .await
        .unwrap();
    assert!(matches!(open(&db, AMINA, fatima, Audience::Guardian).await, Err(Refusal::Missing)));
    // FR-005: the history stays, neither side can send.
    assert_eq!(read(&db, AMINA, id).await.unwrap(), 2);
    assert!(matches!(send(&db, AMINA, id, "بعد الانتهاء").await, Err(Refusal::Forbidden)));
    assert!(matches!(send(&db, FATIMA, id, "ردّ").await, Err(Refusal::Forbidden)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ended_guardian_link_ends_access() {
    let Some(db) = start().await else { return };
    let karim = person_of(&db, KARIM).await;
    let id = id_of(&db, DIRECTOR, karim, Audience::Guardian).await;
    send(&db, DIRECTOR, id, "رسالة").await.unwrap();
    db.owner
        .execute(
            "UPDATE guardian_links SET ends_on = current_date, ended_reason = 'انتهت الوصاية', ended_by = $3
             WHERE school_id = $1 AND guardian_id = $2 AND ends_on IS NULL",
            &[&ids::SIDR, &students::ids::GUARDIAN_KARIM, &DIRECTOR],
        )
        .await
        .unwrap();
    assert!(read(&db, KARIM, id).await.is_err());
    assert!(listed(&db, KARIM).await.is_empty());
    assert!(matches!(send(&db, DIRECTOR, id, "لن تصل").await, Err(Refusal::Forbidden)));
    assert_eq!(read(&db, DIRECTOR, id).await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_substitute_writes_only_while_covering() {
    let Some(db) = start().await else { return };
    let (sidr, _) = seed_both_schools(&db.owner).await;
    // Khaled, the substitute of the fixtures, joins as a teacher.
    let (account, membership) = (new_id(), new_id());
    db.owner
        .execute("INSERT INTO accounts (id, email) VALUES ($1, 'khaled.dm@example.test')", &[&account])
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
             SELECT $1, school_id, person_id, $2, 'teacher', 'active', current_date - 30 FROM staff WHERE id = $3",
            &[&membership, &account, &staff::STAFF_SIDR_KHALED],
        )
        .await
        .unwrap();
    let guardian: Uuid = db
        .owner
        .query_one(
            "SELECT g.person_id FROM group_enrolments ge
             JOIN guardian_links gl ON gl.school_id = ge.school_id AND gl.student_id = ge.student_id AND gl.ends_on IS NULL
             JOIN guardians g ON g.school_id = gl.school_id AND g.id = gl.guardian_id
             JOIN memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
             WHERE ge.school_id = $1 AND ge.group_id = $2 AND gl.verified_at IS NOT NULL LIMIT 1",
            &[&ids::SIDR, &sidr.rows.group],
        )
        .await
        .unwrap()
        .get(0);
    let id = id_of(&db, membership, guardian, Audience::Guardian).await;
    send(&db, membership, id, "أنا المعلّم البديل اليوم").await.unwrap();

    db.owner
        .execute(
            "UPDATE cover_assignments SET ended_at = now(), ended_by = $2, ended_cause = 'replaced' WHERE id = $1",
            &[&sidr.assignment, &DIRECTOR],
        )
        .await
        .unwrap();
    assert!(matches!(send(&db, membership, id, "بعد الحصة").await, Err(Refusal::Forbidden)));
    assert_eq!(read(&db, membership, id).await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_student_has_no_direct_messages() {
    let Some(db) = start().await else { return };
    let (account, membership) = (new_id(), new_id());
    db.owner
        .execute("INSERT INTO accounts (id, email) VALUES ($1, 'salma.dm@example.test')", &[&account])
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
             VALUES ($1, $2, $3, $4, 'student', 'active', current_date)",
            &[&membership, &ids::SIDR, &students::ids::PERSON_SALMA, &account],
        )
        .await
        .unwrap();
    let director = person_of(&db, DIRECTOR).await;
    assert!(matches!(open(&db, membership, director, Audience::Staff).await, Err(Refusal::Forbidden)));
    assert!(matches!(open(&db, DIRECTOR, students::ids::PERSON_SALMA, Audience::Staff).await, Err(Refusal::Missing)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recipients_follow_the_rule() {
    let Some(db) = start().await else { return };
    let karim = person_of(&db, KARIM).await;
    let salma = person_of(&db, ids::MEMBERSHIP_SIDR_SALMA_INVITED).await;
    db.owner
        .execute(
            "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by)
             VALUES ($1, $2, $3, '+21600000054', current_date, $4)",
            &[&new_id(), &ids::SIDR, &salma, &DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;

    let req = db.act_as(&mut conn, DIRECTOR).await;
    let all = direct::recipients(&req, "", 500).await.unwrap();
    assert!(all.iter().any(|r| r.person_id == karim && r.joined));
    assert!(all.iter().any(|r| r.person_id == salma && !r.joined && r.phone.is_some()));
    assert!(all.iter().all(|r| !r.joined || r.phone.is_none()));
    assert!(all.iter().all(|r| r.person_id != req.actor.person_id));
    // Arabic-tolerant: without the hamza.
    assert!(direct::recipients(&req, "امينه", 500).await.unwrap().iter().any(|r| r.name.contains("أمينة")));
    drop(req);

    let req = db.act_as(&mut conn, FATIMA).await;
    assert!(direct::recipients(&req, "", 500).await.unwrap().is_empty());
}

async fn report(db: &TestDb, actor: Uuid, conversation: Uuid, post: Uuid) {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    let input = CreateReportInput { client_id: new_id(), post_id: post, reason: "كلام غير لائق".into() };
    moderation::create_report(&req, conversation, input).await.unwrap();
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_reads_only_a_reported_conversation_and_both_members_see_that() {
    let Some(db) = start().await else { return };
    let amina = person_of(&db, AMINA).await;
    let fatima = person_of(&db, FATIMA).await;
    let admin = ids::MEMBERSHIP_SIDR_YUSUF;
    let id = id_of(&db, AMINA, fatima, Audience::Guardian).await;
    let post = send(&db, AMINA, id, "رسالة أولى").await.unwrap();

    let review = |actor: Uuid, reason: &'static str, key: Uuid| {
        let db = &db;
        async move {
            let mut conn = db.app().await;
            let req = db.act_as(&mut conn, actor).await;
            let page = direct::review(&req, id, reason, key, GUARDIAN_LABEL).await?;
            req.commit().await.unwrap();
            Ok::<_, Refusal>(page.posts.len())
        }
    };

    // No report, no review.
    assert!(matches!(review(DIRECTOR, "شكوى", new_id()).await, Err(Refusal::Missing)));
    report(&db, FATIMA, id, post).await;
    // A reason is required; a teacher and a guardian have no review.
    assert!(matches!(review(DIRECTOR, "  ", new_id()).await, Err(Refusal::Invalid)));
    for other in [AMINA_GUARDIAN, FATIMA, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        assert!(review(other, "فضول", new_id()).await.is_err(), "{other}");
    }

    let key = new_id();
    assert_eq!(review(admin, "بلاغ من وليّ الأمر", key).await.unwrap(), 1);
    send(&db, AMINA, id, "بعد المراجعة").await.unwrap();
    // The same request again shows the same page, records nothing more.
    assert_eq!(review(admin, "بلاغ من وليّ الأمر", key).await.unwrap(), 1);
    for member in [AMINA, FATIMA] {
        let mut conn = db.app().await;
        let req = db.act_as(&mut conn, member).await;
        let row = posts::get_changes(&req, id, None, 50, GUARDIAN_LABEL).await.unwrap().conversation;
        assert_eq!(row.reviews.len(), 1);
        assert_eq!(row.reviews[0].reason, "بلاغ من وليّ الأمر");
    }
    let audits: i64 = db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'conversation.reviewed' AND entity_id = $1", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audits, 1);
    // No continuing access.
    assert!(read(&db, admin, id).await.is_err());

    // Closing the report ends the possibility of another review.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    let open = direct::reports(&req).await.unwrap();
    assert_eq!(open.len(), 1);
    direct::close_report(&req, open[0].id, "reviewed", Some("عولج")).await.unwrap();
    assert!(direct::reports(&req).await.unwrap().is_empty());
    req.commit().await.unwrap();
    assert!(review(DIRECTOR, "مرة أخرى", new_id()).await.is_err());
    assert_ne!(amina, fatima);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_reviews_their_own_conversation() {
    let Some(db) = start().await else { return };
    let fatima = person_of(&db, FATIMA).await;
    let id = id_of(&db, DIRECTOR, fatima, Audience::Guardian).await;
    let post = send(&db, DIRECTOR, id, "مرحبًا").await.unwrap();
    report(&db, FATIMA, id, post).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    assert!(direct::reports(&req).await.unwrap().is_empty());
    assert!(matches!(direct::review(&req, id, "سبب", new_id(), GUARDIAN_LABEL).await, Err(Refusal::Missing)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_alerts_the_other_member_only_as_a_private_message() {
    use db::context::begin_job;
    use db::inbox::dispatch;

    let Some(db) = start().await else { return };
    let amina = person_of(&db, AMINA).await;
    let id = id_of(&db, DIRECTOR, amina, Audience::Staff).await;
    let mut conn = db.app().await;
    for member in [AMINA, DIRECTOR, ids::MEMBERSHIP_SIDR_YUSUF] {
        let req = db.act_as(&mut conn, member).await;
        dispatch::register(&req, dispatch::Device::Fcm(&format!("fictional-{member}")), new_id()).await.unwrap();
        req.commit().await.unwrap();
    }

    // With the private-message push switched off, nothing is pushed; switched on again, it is.
    for (enabled, expected) in [(false, 0), (true, 1)] {
        db.owner
            .execute(
                "INSERT INTO notification_preferences (school_id, membership_id, category, enabled)
                 VALUES ($1, $2, 'private_messages', $3)
                 ON CONFLICT (school_id, membership_id, category) DO UPDATE SET enabled = excluded.enabled",
                &[&ids::SIDR, &AMINA, &enabled],
            )
            .await
            .unwrap();
        send(&db, DIRECTOR, id, "رسالة خاصة").await.unwrap();
        let intent: Uuid = db
            .owner
            .query_one("SELECT id FROM inbox_alert_intents WHERE feature_kind = 'conversation' ORDER BY created_at DESC, id DESC LIMIT 1", &[])
            .await
            .unwrap()
            .get(0);
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let work = dispatch::expand(&job, intent).await.unwrap();
        assert_eq!(work.dispatches.len(), expected, "enabled: {enabled}");
        if expected == 1 {
            let target = dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap().target.unwrap();
            assert_eq!(target.membership_id, AMINA);
            let found = db::inbox::facts::for_dispatch(&job, work.dispatches[0], AMINA, true).await.unwrap().unwrap();
            assert_eq!(found.kind, domain::message::Kind::ThreadReply);
        }
        job.commit().await.unwrap();
    }
}

async fn page(db: &TestDb, actor: Uuid, kind: Kind, only: Option<Only>, before: Option<chrono::DateTime<chrono::Utc>>) -> messages::Page {
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, actor).await;
    messages::list(&req, kind, only, before).await.unwrap()
}

fn ids_of(items: &[Item]) -> Vec<Uuid> {
    items
        .iter()
        .map(|item| match item {
            Item::Conversation(c) => c.id,
            Item::Thread(t) => t.id,
        })
        .collect()
}

/// FR-016 to FR-020: one list, newest first, narrowed by kind and filter, searched in three parts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_list_holds_what_the_person_may_read_and_nothing_else() {
    let Some(db) = start().await else { return };
    let amina = person_of(&db, AMINA).await;
    let fatima = person_of(&db, FATIMA).await;
    let first = id_of(&db, DIRECTOR, amina, Audience::Staff).await;
    send(&db, DIRECTOR, first, "جدول الأسبوع").await.unwrap();
    let second = id_of(&db, DIRECTOR, fatima, Audience::Guardian).await;
    send(&db, DIRECTOR, second, "موعد الاجتماع").await.unwrap();

    let all = page(&db, DIRECTOR, Kind::All, None, None).await;
    assert_eq!(ids_of(&all.items), [second, first]);
    assert!(all.next_before.is_none());
    assert_eq!(ids_of(&page(&db, DIRECTOR, Kind::Private, None, None).await.items), [second, first]);
    assert!(page(&db, DIRECTOR, Kind::Groups, None, None).await.items.is_empty());
    assert!(page(&db, DIRECTOR, Kind::Discussions, None, None).await.items.is_empty());
    let older = page(&db, DIRECTOR, Kind::All, None, Some(all.items[0].updated_at())).await;
    assert_eq!(ids_of(&older.items), [first]);
    // Unread: the recipient has one conversation to read, the sender none.
    assert_eq!(ids_of(&page(&db, AMINA, Kind::All, Some(Only::Unread), None).await.items), [first]);
    assert!(page(&db, DIRECTOR, Kind::All, Some(Only::Unread), None).await.items.is_empty());
    assert!(page(&db, ids::MEMBERSHIP_NOUR_DIRECTOR, Kind::All, None, None).await.items.is_empty());
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, AMINA).await;
    // FR-020: the count is of conversations, not of messages.
    assert_eq!(rooms::unread_total(&req).await.unwrap(), 1);
    // Amina finds her own message and never the director's one with Fatima.
    let found = messages::search(&req, "جدول", GUARDIAN_LABEL).await.unwrap();
    assert_eq!(found.posts.len(), 1);
    assert!(messages::search(&req, "موعد الاجتماع", GUARDIAN_LABEL).await.unwrap().posts.is_empty());
    drop(req);

    // A person already written to is found as a conversation, not offered again as a person.
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, DIRECTOR).await;
    let name: String = db.owner.query_one("SELECT coalesce(name_ar, name_latin) FROM persons WHERE id = $1", &[&amina]).await.unwrap().get(0);
    let found = messages::search(&req, &name, GUARDIAN_LABEL).await.unwrap();
    assert_eq!(ids_of(&found.conversations), [first]);
    assert!(found.people.iter().all(|p| p.person_id != amina));
}

/// 054 FR-022: a guardian is listed with their pupils and classes and found by a pupil's name; a teacher sees and
/// finds only the pupils they teach. 012 FR-019: the payload carries the form of address.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guardians_are_listed_and_found_by_the_pupils_the_viewer_may_see() {
    let Some(db) = start().await else { return };
    let fatima = person_of(&db, FATIMA).await;
    db.owner.execute("UPDATE persons SET form_of_address = 'f' WHERE id = $1", &[&fatima]).await.unwrap();
    // A pupil of أمينة's classes, and one she does not teach, both فاطمة's.
    let mine = students::ids::STUDENT_AMINE;
    let other: Uuid = db.owner.query_one(
        "SELECT s.id FROM students s WHERE s.school_id = $1 AND s.status = 'enrolled' AND NOT EXISTS (
             SELECT FROM group_enrolments e JOIN teaching_assignments a ON a.group_id = e.group_id JOIN staff st ON st.id = a.staff_id
             JOIN memberships m ON m.person_id = st.person_id AND m.id = $2 WHERE e.student_id = s.id)
           AND NOT EXISTS (SELECT FROM guardian_links l WHERE l.student_id = s.id AND l.guardian_id = $3) LIMIT 1",
        &[&ids::SIDR, &AMINA, &students::ids::GUARDIAN_FATIMA],
    ).await.unwrap().get(0);
    db.owner.execute(
        "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance,
             can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by)
         VALUES ($1, $2, $3, $4, 'mother', 8, true, false, false, current_date, 'test', now(), $5, 'id_card', $5)",
        &[&new_id(), &ids::SIDR, &students::ids::GUARDIAN_FATIMA, &other, &DIRECTOR],
    ).await.unwrap();
    db.owner.execute("UPDATE persons SET name_ar = 'زكرياء الفريد' WHERE id = (SELECT person_id FROM students WHERE id = $1)", &[&other]).await.unwrap();
    let mine: String = db.owner.query_one("SELECT p.name_ar FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", &[&mine]).await.unwrap().get(0);

    let mut conn = db.app().await;
    for (viewer, sees_other) in [(DIRECTOR, true), (AMINA, false)] {
        let req = db.act_as(&mut conn, viewer).await;
        let row = |found: Vec<direct::Recipient>| found.into_iter().find(|r| r.person_id == fatima && r.audience == Audience::Guardian);
        let listed = row(direct::recipients(&req, "", 500).await.unwrap()).expect("both may write to her");
        assert_eq!(listed.form_of_address.as_deref(), Some("f"));
        assert!(listed.pupils.iter().any(|p| p.name == mine && p.class.is_some()), "{:?}", listed.pupils);
        assert_eq!(listed.pupils.iter().any(|p| p.name.contains("زكرياء")), sees_other);
        assert!(row(direct::recipients(&req, &mine, 500).await.unwrap()).is_some(), "found by her child");
        assert_eq!(row(direct::recipients(&req, "زكرياء", 500).await.unwrap()).is_some(), sees_other, "a search never confirms a pupil out of reach");
        req.commit().await.unwrap();
    }
}
