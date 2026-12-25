//! 050 FR-019: a claimed dispatch says what its source is, from names, titles and states only.
use access_tests::{TestDb, inbox as fixtures, new_id};
use db::context::begin_job;
use db::inbox::{dispatch, facts};
use domain::inbox::{Flags, Selection};
use domain::message::{Kind, Sender, Variant};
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
