//! 050 FR-019: a claimed dispatch says what its source is, from names, titles and states only.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::context::begin_job;
use db::inbox::{dispatch, facts};
use db::notifications;
use domain::inbox::{Flags, Selection};
use domain::message::{Kind, Sender, Variant};
use domain::notifications::Category;
use seed::{ids, students::ids as family};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_notice_dispatch_reads_its_title_and_sender_and_only_in_its_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-device-050"), new_id()).await.unwrap();
    req.commit().await.unwrap();

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let flags = Flags { important: true, request_acknowledgement: true, ..Flags::default() };
    let notice = fixtures::publish(&req, Selection::AllGuardians, flags).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
    req.commit().await.unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    let target = dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap().target.unwrap();
    let found = facts::for_dispatch(&job, work.dispatches[0], target.membership_id, false).await.unwrap().unwrap();
    assert_eq!(found.kind, Kind::UrgentNotice);
    assert_eq!(found.facts.variant, Variant::Published);
    assert_eq!(found.facts.sender, Some(Sender::Office));
    assert!(found.facts.child.is_none());
    job.commit().await.unwrap();

    // The same dispatch id means nothing to a job of another school.
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(facts::for_dispatch(&job, work.dispatches[0], target.membership_id, false).await.unwrap().is_none());
    job.commit().await.unwrap();
}

/// 050 T019: a reader of two pupils gets neither name, an ended link gets no push at all, and only the
/// sender may ask which pupil a behaviour note is about.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_children_ended_links_and_note_pupils_stay_private() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-device-050b"), new_id()).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
    req.commit().await.unwrap();

    // The notice stands for a cancelled session of the reader's pupil.
    let (session, cancellation) = (new_id(), new_id());
    db.owner
        .batch_execute(&format!(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, status, source) \
             SELECT '{session}', school_id, id, current_date + 400, '08:00', '09:00', 'scheduled', 'one_off' FROM groups \
              WHERE school_id = '{school}' LIMIT 1; \
             INSERT INTO session_cancellations (id, school_id, session_id, kind, actor, channel, notify_families, reason_code, reason_text) \
             VALUES ('{cancellation}', '{school}', '{session}', 'cancelled', '{director}', 'web', true, 'other', 'سبب خاص'); \
             INSERT INTO session_cancellation_notices (school_id, cancellation_id, notice_id) \
             VALUES ('{school}', '{cancellation}', '{notice}');",
            school = ids::SIDR,
            director = ids::MEMBERSHIP_SIDR_DIRECTOR,
            notice = notice.id,
        ))
        .await
        .unwrap();

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, intent).await.unwrap();
    job.commit().await.unwrap();
    let dispatch_id = work.dispatches[0];
    // The reader has two pupils on this copy; keep one first.
    db.owner
        .execute(
            "DELETE FROM inbox_recipient_paths p USING inbox_dispatches d WHERE d.id = $1 AND p.recipient_id = d.recipient_id \
               AND p.student_id <> (SELECT min(q.student_id::text)::uuid FROM inbox_recipient_paths q WHERE q.recipient_id = d.recipient_id)",
            &[&dispatch_id],
        )
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let found = facts::for_dispatch(&job, dispatch_id, family::MEMBERSHIP_SIDR_FATIMA, false).await.unwrap().unwrap();
    assert_eq!(found.kind, Kind::SessionFamily);
    assert!(found.facts.child.is_some(), "one pupil is named");
    job.commit().await.unwrap();

    // A second pupil on the same copy.
    db.owner
        .execute(
            "INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id, guardian_link_id, group_id, class_label) \
             SELECT app.uuid_v7(), p.school_id, p.recipient_id, NULL, l.student_id, l.id, p.group_id, p.class_label \
               FROM inbox_dispatches d JOIN inbox_recipient_paths p ON p.recipient_id = d.recipient_id \
               JOIN guardian_links l ON l.school_id = p.school_id AND l.student_id <> p.student_id \
              WHERE d.id = $1 LIMIT 1",
            &[&dispatch_id],
        )
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let found = facts::for_dispatch(&job, dispatch_id, family::MEMBERSHIP_SIDR_FATIMA, false).await.unwrap().unwrap();
    assert!(found.facts.child.is_none(), "two pupils, no name");
    job.commit().await.unwrap();

    // Every link ends before the send: nothing is claimed, so nothing is read or said.
    db.owner
        .execute("UPDATE guardian_links SET ends_on = current_date - 1, ended_reason = 'test' WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(dispatch::claim(&job, dispatch_id, new_id()).await.unwrap().target.is_none());
    job.commit().await.unwrap();

    // The note's pupil: the sender only.
    let note = new_id();
    db.owner
        .execute(
            "INSERT INTO behaviour_notes (id, school_id, client_note_id, student_id, author_membership_id, author_role, audience) \
             SELECT $1, school_id, $1, id, $2, 'director', 'direction' FROM students WHERE school_id = $3 LIMIT 1",
            &[&note, &ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    // A staff push about it names the pupil, through that function.
    let (alert, sent) = (new_id(), new_id());
    db.owner
        .batch_execute(&format!(
            "INSERT INTO staff_alerts (id, school_id, membership_id, event, category, route, target_id) \
             VALUES ('{alert}', '{school}', '{director}', 'note_to_direction', 'teacher_notes', 'behaviour_note', '{note}'); \
             INSERT INTO staff_alert_dispatches (id, school_id, alert_id, state, finished_at, outcome) \
             VALUES ('{sent}', '{school}', '{alert}', 'skipped', now(), 'no_destination');",
            school = ids::SIDR,
            director = ids::MEMBERSHIP_SIDR_DIRECTOR,
        ))
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let found = facts::for_staff_alert(&job, sent, ids::MEMBERSHIP_SIDR_DIRECTOR).await.unwrap().unwrap();
    assert_eq!(found.kind, Kind::NoteDirection);
    assert!(found.facts.child.is_some());
    job.commit().await.unwrap();

    let asked = "SELECT app.behaviour_note_alert_pupil($1)";
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(job.tx.query_one(asked, &[&note]).await.unwrap().get::<_, Option<uuid::Uuid>>(0).is_some());
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(job.tx.query_one(asked, &[&note]).await.unwrap().get::<_, Option<uuid::Uuid>>(0).is_none());
    job.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(req.tx.query_one(asked, &[&note]).await.unwrap().get::<_, Option<uuid::Uuid>>(0).is_none());
    req.commit().await.unwrap();
}

async fn email_on(db: &TestDb, conn: &mut db::tokio_postgres::Client, membership: uuid::Uuid, category: Category) {
    let req = db.act_as(conn, membership).await;
    notifications::set_email_preference(&req, category, true).await.unwrap();
    req.commit().await.unwrap();
}

/// 050 FR-004: an email switch is its owner's alone, in its school alone; the delivery job only reads it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn email_preferences_are_private_to_their_membership_and_school() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let fatima = family::MEMBERSHIP_SIDR_FATIMA;
    let req = db.act_as(&mut conn, fatima).await;
    assert!(notifications::email_preferences(&req).await.unwrap().is_empty(), "off by default");
    // The mandatory categories can be switched by email.
    notifications::set_email_preference(&req, Category::EssentialNotices, true).await.unwrap();
    req.commit().await.unwrap();

    let insert = "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled) \
                  VALUES ($1, $2, 'attendance', true)";
    for other in [family::MEMBERSHIP_SIDR_KARIM, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_NOUR_DIRECTOR] {
        let req = db.act_as(&mut conn, other).await;
        assert!(notifications::email_preferences(&req).await.unwrap().is_empty());
        let visible: i64 = req.tx.query_one("SELECT count(*) FROM notification_email_preferences", &[]).await.unwrap().get(0);
        assert_eq!(visible, 0);
        let changed = req.tx.execute("UPDATE notification_email_preferences SET enabled = false", &[]).await.unwrap();
        assert_eq!(changed, 0);
        assert!(req.tx.execute(insert, &[&ids::SIDR, &fatima]).await.is_err(), "not for someone else");
    }

    for (school, seen) in [(ids::SIDR, 1), (ids::NOUR, 0)] {
        let job = begin_job(&mut conn, school, new_id()).await.unwrap();
        let visible: i64 = job.tx.query_one("SELECT count(*) FROM notification_email_preferences", &[]).await.unwrap().get(0);
        assert_eq!(visible, seen);
        let changed = job.tx.execute("UPDATE notification_email_preferences SET enabled = false", &[]).await.unwrap();
        assert_eq!(changed, 0, "the job never writes a switch");
    }
}

async fn notice_intent(db: &TestDb, conn: &mut db::tokio_postgres::Client) -> uuid::Uuid {
    let req = db.act_as(conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    let intent = dispatch::intent_for_revision(&req, notice.id, notice.sequence).await.unwrap().unwrap();
    req.commit().await.unwrap();
    intent
}

/// 050 FR-005, FR-014: one email row for the person who switched it on, device or not; nothing after
/// the guardian link ends, at claim or at fan-out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notice_email_follows_its_switch_its_school_and_the_guardian_link() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    fixtures::verify_sidr_guardians(&db).await;
    let mut conn = db.app().await;
    email_on(&db, &mut conn, family::MEMBERSHIP_SIDR_FATIMA, Category::SchoolNotices).await;
    email_on(&db, &mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR, Category::SchoolNotices).await;

    let first = notice_intent(&db, &mut conn).await;
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(dispatch::expand(&job, first).await.unwrap().dispatches.is_empty(), "another school");
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let work = dispatch::expand(&job, first).await.unwrap();
    assert_eq!(work.dispatches.len(), 1, "Karim left it off, so only Fatima");
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap().target.is_none());
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let target = dispatch::claim(&job, work.dispatches[0], new_id()).await.unwrap().target.unwrap();
    assert_eq!(target.membership_id, family::MEMBERSHIP_SIDR_FATIMA);
    assert!(target.kind.is_none() && !target.email.is_empty());
    job.commit().await.unwrap();

    let second = notice_intent(&db, &mut conn).await;
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let pending = dispatch::expand(&job, second).await.unwrap().dispatches;
    job.commit().await.unwrap();
    let third = notice_intent(&db, &mut conn).await;
    db.owner
        .execute("UPDATE guardian_links SET ends_on = current_date - 1, ended_reason = 'test' WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(dispatch::claim(&job, pending[0], new_id()).await.unwrap().target.is_none());
    assert!(dispatch::expand(&job, third).await.unwrap().dispatches.is_empty());
    job.commit().await.unwrap();
}

/// 050 FR-001: a staff alert is emailed to its recipient who switched the category on, with no device.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_staff_alert_has_an_email_row_until_the_switch_goes_off() {
    use db::inbox::staff_dispatch;
    use db::staff_alerts::{StaffAlertTarget, enqueue_staff_alert};
    use domain::notifications::Event;
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    email_on(&db, &mut conn, teacher, Category::TeacherNotes).await;
    let target = || StaffAlertTarget { route: "behaviour_note", id: uuid::Uuid::from_u128(0xfeed) };

    let mut rows = Vec::new();
    for _ in 0..2 {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let alert = enqueue_staff_alert(&req, &[teacher], Event::NoteToDirection, target()).await.unwrap()[0];
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
        assert!(staff_dispatch::expand(&job, alert).await.unwrap().is_empty());
        job.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let sent = staff_dispatch::expand(&job, alert).await.unwrap();
        assert_eq!(sent.len(), 1, "the email row, with no device");
        assert!(staff_dispatch::expand(&job, alert).await.unwrap().is_empty(), "fanned out once");
        job.commit().await.unwrap();
        rows.push((alert, sent[0]));
    }

    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    assert!(staff_dispatch::claim(&job, rows[0].1, new_id()).await.unwrap().target.is_none());
    job.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let claimed = staff_dispatch::claim(&job, rows[0].1, new_id()).await.unwrap().target.unwrap();
    assert_eq!((claimed.membership_id, claimed.recipient_id), (teacher, rows[0].0));
    assert!(claimed.kind.is_none() && !claimed.email.is_empty());
    job.commit().await.unwrap();

    let req = db.act_as(&mut conn, teacher).await;
    notifications::set_email_preference(&req, Category::TeacherNotes, false).await.unwrap();
    req.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(staff_dispatch::claim(&job, rows[1].1, new_id()).await.unwrap().target.is_none());
    job.commit().await.unwrap();
}

/// 050 FR-001, FR-005: a feature alert has its email row; two readers of one pupil share the fan-out's
/// recipient id, and both get theirs when a page ends between them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_readers_of_one_pupil_are_both_emailed_across_a_page_boundary() {
    use db::progress;
    use domain::progress::{Kind as LessonKind, Lesson, page};
    let Some(db) = TestDb::start().await else {
        return;
    };
    let pupil = family::STUDENT_SALMA;
    let (amina, fatima) = (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, family::MEMBERSHIP_SIDR_FATIMA);
    db.owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $3, verification_document = 'id_card' \
             WHERE school_id = $1 AND student_id = $2",
            &[&ids::SIDR, &pupil, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    // Fatima becomes the pupil's second guardian.
    db.owner
        .execute(
            "INSERT INTO guardian_links SELECT (jsonb_populate_record(l, jsonb_build_object( \
                 'id', app.uuid_v7(), 'guardian_id', $2::uuid, 'priority', 9, 'is_payer', false))).* \
             FROM guardian_links l WHERE l.student_id = $1 LIMIT 1",
            &[&pupil, &family::GUARDIAN_FATIMA],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    for reader in [amina, fatima] {
        email_on(&db, &mut conn, reader, Category::StudentProgress).await;
    }
    let req = db.act_as(&mut conn, fatima).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-device-050p"), new_id()).await.unwrap();
    req.commit().await.unwrap();
    // Fan-out orders by (pupil, device or membership) in pages of 25: 24 devices sorting first put the
    // page boundary between the two email rows.
    db.owner
        .execute(
            "INSERT INTO inbox_devices SELECT (jsonb_populate_record(d, jsonb_build_object( \
                 'id', lpad(to_hex(n), 32, '0')::uuid, 'destination_key', sha256(convert_to('page-' || n, 'UTF8')), \
                 'destination', 'fictional-page-' || n))).* \
             FROM inbox_devices d CROSS JOIN generate_series(1, 24) n WHERE d.membership_id = $1",
            &[&fatima],
        )
        .await
        .unwrap();

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_TEACHER2).await;
    let lesson = Lesson {
        passage: page(1).unwrap(),
        taught_on: req.actor.school.today,
        kind: LessonKind::New,
        mark: Some(19),
        errors: 0,
        prompts: 0,
        target: 10,
    };
    progress::record(&req, new_id(), pupil, &lesson).await.unwrap();
    req.commit().await.unwrap();
    let intent: uuid::Uuid = db
        .owner
        .query_one("UPDATE inbox_alert_intents SET feature_ready_at = now() - interval '1 second' WHERE feature_kind = 'progress' RETURNING id", &[])
        .await
        .unwrap()
        .get(0);

    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let first = dispatch::expand(&job, intent).await.unwrap();
    assert!(first.more);
    let second = dispatch::expand(&job, intent).await.unwrap();
    assert!(!second.more);
    job.commit().await.unwrap();
    let mailed: Vec<uuid::Uuid> = db
        .owner
        .query("SELECT feature_membership_id FROM inbox_dispatches WHERE intent_id = $1 AND channel = 'email' ORDER BY 1", &[&intent])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    let mut both = vec![amina, fatima];
    both.sort();
    assert_eq!(mailed, both, "one each");
    assert_eq!(first.dispatches.len() + second.dispatches.len(), 27, "24 pages, the registered device and two emails");
}
