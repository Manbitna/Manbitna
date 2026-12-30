//! 037 T055 (Foundation 038–040, 2026-12-20): staff alerts, the staff pushes with no family notice.
use access_tests::{TestDb, new_id};
use db::context::begin_job;
use db::inbox::{self, NoticeView, dispatch, staff_dispatch};
use db::notifications;
use db::staff_alerts::{StaffAlertTarget, enqueue_staff_alert, linked_staff_alert};
use domain::notifications::{Category, Event};
use seed::{ids, students::ids as family};
use uuid::Uuid;

fn target() -> StaffAlertTarget<'static> {
    StaffAlertTarget {
        route: "behaviour_note",
        id: Uuid::from_u128(0xfeed),
    }
}

async fn count(db: &TestDb, sql: &str) -> i64 {
    db.owner.query_one(sql, &[]).await.unwrap().get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recipients_must_be_staff_of_the_school_and_the_actor_is_dropped() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = enqueue_staff_alert(
        &req,
        &[teacher, ids::MEMBERSHIP_SIDR_DIRECTOR, teacher],
        Event::NoteToDirection,
        target(),
    )
    .await
    .unwrap();
    assert_eq!(sent.len(), 1, "the actor is dropped and duplicates collapse");
    for refused in [
        vec![teacher, family::MEMBERSHIP_SIDR_FATIMA],
        vec![ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN],
        vec![ids::MEMBERSHIP_NOUR_DIRECTOR],
    ] {
        assert!(enqueue_staff_alert(&req, &refused, Event::NoteToDirection, target()).await.is_err());
    }
    assert!(enqueue_staff_alert(&req, &[teacher], Event::NoteToGuardians, target()).await.is_err());
    assert!(enqueue_staff_alert(&req, &[teacher], Event::NoteToDirection, StaffAlertTarget { route: "Bad", id: Uuid::nil() }).await.is_err());
    req.commit().await.unwrap();

    let row = db.owner.query_one(
        "SELECT membership_id, event, category, route, actor_id FROM staff_alerts WHERE id = $1", &[&sent[0]],
    ).await.unwrap();
    assert_eq!(row.get::<_, Uuid>(0), teacher);
    assert_eq!(row.get::<_, &str>(1), "note_to_direction");
    assert_eq!(row.get::<_, &str>(2), "teacher_notes");
    assert_eq!(row.get::<_, &str>(3), "behaviour_note");
    assert_eq!(row.get::<_, Uuid>(4), ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert_eq!(count(&db, "SELECT count(*) FROM staff_alerts").await, 1, "refused calls insert nothing");
    assert!(db.owner.execute("UPDATE staff_alerts SET route = 'x'", &[]).await.is_ok(), "the owner may; the app may not");

    // Another school sees no row; the link resolves only for its own recipient.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let visible: i64 = req.tx.query_one("SELECT count(*) FROM staff_alerts", &[]).await.unwrap().get(0);
    assert_eq!(visible, 0);
    assert!(linked_staff_alert(&req, sent[0]).await.unwrap().is_none());
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(linked_staff_alert(&req, sent[0]).await.unwrap().is_none());
    assert!(req.tx.execute("UPDATE staff_alerts SET route = 'y'", &[]).await.is_err(), "insert-only for the app");
    drop(req);
    let req = db.act_as(&mut conn, teacher).await;
    let (route, id) = linked_staff_alert(&req, sent[0]).await.unwrap().unwrap();
    assert_eq!(route, "x");
    assert_eq!(id, Uuid::from_u128(0xfeed));
    req.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn optional_alerts_honour_the_preference_mandatory_ones_do_not_and_none_reach_the_inbox() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let req = db.act_as(&mut conn, teacher).await;
    dispatch::register(&req, dispatch::Device::Fcm("fictional-staff-device"), new_id()).await.unwrap();
    dispatch::set_email(&req, true, new_id()).await.unwrap();
    for category in Category::ALL.into_iter().filter(|c| !c.mandatory()) {
        notifications::set_preference(&req, category, false).await.unwrap();
    }
    let inbox_before = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    req.commit().await.unwrap();
    let recipients_before = count(&db, "SELECT count(*) FROM inbox_recipients").await;

    for (event, delivered) in [
        (Event::NoteToDirection, false),
        (Event::ExtraSessionForTeacher, false),
        (Event::UrgentRequestEscalated, true),
    ] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let alert = enqueue_staff_alert(&req, &[teacher], event, target()).await.unwrap()[0];
        req.commit().await.unwrap();
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        let dispatches = staff_dispatch::expand(&job, alert).await.unwrap();
        assert_eq!(dispatches.len(), 1, "push only, one per device, never e-mail");
        assert!(staff_dispatch::expand(&job, alert).await.unwrap().is_empty(), "fanned out once");
        let target = staff_dispatch::claim(&job, dispatches[0], new_id()).await.unwrap().target;
        assert_eq!(target.is_some(), delivered, "{event:?}");
        if let Some(target) = target {
            assert_eq!(target.category, "urgent_presence_requests");
            assert_eq!(target.event.as_deref(), Some("urgent_request_escalated"));
            assert_eq!(target.recipient_id, alert, "the locator names the alert");
            assert_eq!(target.membership_id, teacher);
            staff_dispatch::finish(&job, &target, dispatch::Completion::Accepted).await.unwrap();
        }
        job.commit().await.unwrap();
    }

    // An alert to someone with no device is closed at fan-out and never swept again.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let quiet = enqueue_staff_alert(&req, &[family::MEMBERSHIP_SIDR_DESK], Event::ExtraSessionByTeacher, target())
        .await
        .unwrap()[0];
    req.commit().await.unwrap();
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    assert!(staff_dispatch::expand(&job, quiet).await.unwrap().is_empty());
    let (pending_alerts, pending_dispatches) = staff_dispatch::recover(&job).await.unwrap();
    assert!(pending_alerts.is_empty() && pending_dispatches.is_empty());
    job.commit().await.unwrap();

    // Nothing reaches الرسائل.
    assert_eq!(count(&db, "SELECT count(*) FROM inbox_recipients").await, recipients_before);
    let req = db.act_as(&mut conn, teacher).await;
    let inbox_after = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    assert_eq!(inbox_after.items.len(), inbox_before.items.len());
    assert_eq!(inbox_after.unread_count, inbox_before.unread_count);
    req.commit().await.unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM inbox_dispatches WHERE channel = 'email'").await, 0);
}

/// 038 escalation (system alerts, no acting membership): only inside a job's school context (001),
/// recipients of that school only, and nothing without a context.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_system_alert_stays_in_its_jobs_school_and_needs_a_context() {
    use db::staff_alerts::enqueue_system_staff_alert;
    let Some(db) = TestDb::start().await else { return };
    let mut conn = db.app().await;

    // Sidr's job: Nour's director is refused and nothing is written.
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let refused = enqueue_system_staff_alert(&job.tx, &[ids::MEMBERSHIP_NOUR_DIRECTOR], Event::UrgentRequestEscalated, target()).await;
    assert!(refused.is_err());
    drop(job);
    // A mixed list refuses the whole call.
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let mixed = enqueue_system_staff_alert(
        &job.tx,
        &[ids::MEMBERSHIP_SIDR_DIRECTOR, ids::MEMBERSHIP_NOUR_DIRECTOR],
        Event::UrgentRequestEscalated,
        target(),
    )
    .await;
    assert!(mixed.is_err());
    drop(job);
    assert_eq!(count(&db, "SELECT count(*) FROM staff_alerts").await, 0);

    // No context at all (a plain app transaction): refused, nothing written.
    let tx = conn.transaction().await.unwrap();
    assert!(enqueue_system_staff_alert(&tx, &[ids::MEMBERSHIP_SIDR_DIRECTOR], Event::UrgentRequestEscalated, target()).await.is_err());
    drop(tx);
    assert_eq!(count(&db, "SELECT count(*) FROM staff_alerts").await, 0);

    // Sidr's own director: written in Sidr, with no actor.
    let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
    let ok = enqueue_system_staff_alert(&job.tx, &[ids::MEMBERSHIP_SIDR_DIRECTOR], Event::UrgentRequestEscalated, target()).await.unwrap();
    job.commit().await.unwrap();
    assert_eq!(ok.len(), 1);
    let row = db.owner.query_one("SELECT school_id, membership_id, actor_id FROM staff_alerts WHERE id = $1", &[&ok[0]]).await.unwrap();
    assert_eq!(row.get::<_, Uuid>(0), ids::SIDR);
    assert_eq!(row.get::<_, Uuid>(1), ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert_eq!(row.get::<_, Option<Uuid>>(2), None);
    // Nour's job sees none of it.
    let job = begin_job(&mut conn, ids::NOUR, new_id()).await.unwrap();
    let seen: i64 = job.tx.query_one("SELECT count(*) FROM staff_alerts", &[]).await.unwrap().get(0);
    assert_eq!(seen, 0);
}

// Foundation 038–040 (2026-12-20): staff alerts are visible only to their recipient (and system jobs).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_colleague_cannot_see_another_persons_alerts_or_any_delivery_row() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let mut conn = db.app().await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = enqueue_staff_alert(&req, &[teacher], Event::NoteToDirection, target()).await.unwrap();
    assert_eq!(sent.len(), 1, "the id comes back without reading the row");
    let own: i64 = req.tx.query_one("SELECT count(*) FROM staff_alerts", &[]).await.unwrap().get(0);
    assert_eq!(own, 0, "the sender is not the recipient, so even the sender cannot list it");
    req.commit().await.unwrap();

    {
        let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
        staff_dispatch::expand(&job, sent[0]).await.unwrap();
        let all: i64 = job.tx.query_one("SELECT count(*) FROM staff_alerts", &[]).await.unwrap().get(0);
        assert_eq!(all, 1, "system jobs see the alerts they deliver");
        job.tx.commit().await.unwrap();
    }

    for (who, expected) in [(ids::MEMBERSHIP_SIDR_DIRECTOR, 0), (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, 0), (teacher, 1)] {
        let req = db.act_as(&mut conn, who).await;
        let seen: i64 = req.tx.query_one("SELECT count(*) FROM staff_alerts", &[]).await.unwrap().get(0);
        assert_eq!(seen, expected, "only the recipient lists their alert");
        let dispatches: i64 = req.tx.query_one("SELECT count(*) FROM staff_alert_dispatches", &[]).await.unwrap().get(0);
        assert_eq!(dispatches, 0, "delivery rows belong to system jobs");
        assert!(
            req.tx.execute("INSERT INTO staff_alert_dispatches (id, school_id, alert_id, state, finished_at) \
                            SELECT gen_random_uuid(), school_id, id, 'skipped', now() FROM staff_alerts", &[]).await.is_err()
                || expected == 0,
            "the recipient cannot write delivery rows"
        );
        drop(req);
    }
}
