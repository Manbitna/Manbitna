//! 038 guardian presence request (SC-005 to SC-008, FR-001 to FR-046): who may send, see and answer a
//! request, its history, escalation, group requests and the second school.
use access_tests::attendance::{self, Who};
use access_tests::{TestDb, inbox as fixtures, new_id};
use chrono::{Duration, NaiveDate, Utc};
use db::context::{Request, begin_job};
use db::inbox::{self, NoticeView};
use db::presence::{self, AnswerInput, HandoverInput, Refusal, RowState, SendInput, SlotInput};
use domain::presence::{AnswerKind, CollectorKind, Reason, SlotPolicy, Source, State};
use seed::{ids, students::ids as family};
use uuid::Uuid;

fn urgent(guardians: Vec<Uuid>) -> SendInput {
    SendInput {
        urgent: true,
        reason: Some(Reason::MedicalEmergency),
        note: Some("ينتظر في مكتب الإدارة".into()),
        waiting_place: None,
        subject: None,
        message: None,
        slot_policy: None,
        slots: vec![],
        reply_by: None,
        guardians,
        confirm_no_recipient: false,
    }
}

fn meeting(guardians: Vec<Uuid>, today: NaiveDate) -> SendInput {
    SendInput {
        urgent: false,
        reason: None,
        note: None,
        waiting_place: None,
        subject: Some("متابعة الحفظ".into()),
        message: Some("نودّ لقاءكم".into()),
        slot_policy: Some(SlotPolicy::SlotsOrPropose),
        slots: (1..=3).map(|d| SlotInput { starts_at: Utc::now() + Duration::days(d), duration_min: 20 }).collect(),
        reply_by: Some(today + Duration::days(2)),
        guardians,
        confirm_no_recipient: false,
    }
}

fn answer(kind: AnswerKind, eta: Option<i16>) -> AnswerInput {
    AnswerInput { kind, eta_min: eta, other_name: None, other_relationship: None, slot_id: None, proposed_at: None, source: Source::App }
}

async fn send(req: &Request<'_>, student: Uuid, input: SendInput) -> Result<presence::Sent, Refusal> {
    presence::send(req, student, input, "طلب حضور عاجل", new_id()).await
}

/// The fixtures every test here starts from: Fatima (mother, attendance) and Karim (father, no
/// attendance) verified for أمين; Fatima for ليلى.
async fn ready() -> Option<TestDb> {
    let db = TestDb::start().await?;
    fixtures::verify_sidr_guardians(&db).await;
    Some(db)
}

async fn events(db: &TestDb, request: Uuid) -> Vec<(String, Option<Uuid>)> {
    db.owner
        .query("SELECT kind, actor_id FROM presence_request_events WHERE request_id = $1 ORDER BY at, id", &[&request])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// US1, FR-006, FR-013 to FR-016, FR-025, FR-032, SC-007: send, answer, co-guardian, hand-over, history.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn urgent_request_from_send_to_hand_over() {
    let Some(db) = ready().await else { return };
    let mut conn = db.app().await;

    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let preview = presence::recipients(&req, family::STUDENT_AMINE).await.unwrap();
    assert_eq!(preview.guardians.len(), 2);
    let first = preview.guardians.iter().map(|g| g.priority).min().unwrap();
    let fatima = preview.guardians.iter().find(|g| g.guardian_id == family::GUARDIAN_FATIMA).unwrap();
    let karim = preview.guardians.iter().find(|g| g.guardian_id == family::GUARDIAN_KARIM).unwrap();
    assert!(fatima.default_selected(true, first) && !karim.default_selected(true, first), "FR-006 urgent default");
    assert!(fatima.default_selected(false, first) && !karim.default_selected(false, first), "FR-006 first priority");
    assert_eq!(preview.escalation_minutes, 10);
    let sent = send(&req, family::STUDENT_AMINE, urgent(vec![family::GUARDIAN_FATIMA, family::GUARDIAN_KARIM])).await.unwrap();
    assert_eq!(sent.intents.len(), 1, "one publication alert");
    assert!(sent.next_escalation_at.is_some());
    // FR-008: one open urgent request per pupil.
    assert!(matches!(send(&req, family::STUDENT_AMINE, urgent(vec![family::GUARDIAN_FATIMA])).await, Err(Refusal::UrgentOpen(_))));
    req.commit().await.unwrap();
    let id = sent.request_id;
    // The push is the mandatory urgent category, named by its inventory row (FR-028, FR-029).
    let row = db.owner.query_one(
        "SELECT ci.item_type, ci.category, ci.event FROM inbox_child_items ci WHERE ci.notice_id = $1", &[&id],
    ).await.unwrap();
    assert_eq!((row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, String>(2)),
        ("presence_request".into(), "urgent_presence_requests".into(), "urgent_request_sent".into()));

    // Fatima: the detail with the reason, nothing in الرسائل (FR-020).
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let d = presence::guardian_detail(&req, id).await.unwrap();
    assert_eq!(d.request.reason, Some(Reason::MedicalEmergency));
    assert_eq!(d.others.len(), 1, "Karim is a co-guardian");
    let list = inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap();
    assert!(list.items.iter().all(|n| n.reference.id != id));
    let items = inbox::child_items(&req, Some(family::STUDENT_AMINE), true).await.unwrap();
    assert!(items.iter().any(|i| i.notice_id == id && i.item_type == "presence_request" && i.urgent));
    // A time is required in the app (FR-013); 30 minutes is recorded.
    assert!(matches!(presence::answer(&req, id, answer(AnswerKind::Coming, None)).await, Err(Refusal::Invalid(_))));
    presence::answer(&req, id, answer(AnswerKind::Coming, Some(30))).await.unwrap();
    req.commit().await.unwrap();

    // Karim sees Fatima's answer, never a number (FR-016); then changes his own twice (FR-015).
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    let d = presence::guardian_detail(&req, id).await.unwrap();
    let other = &d.others[0];
    assert_eq!(other.answer.as_ref().map(|a| (a.kind, a.eta_min)), Some((AnswerKind::Coming, Some(30))));
    let mut someone = answer(AnswerKind::SomeoneElse, Some(15));
    someone.other_name = Some("يوسف بلقاسم".into());
    someone.other_relationship = Some("العم".into());
    presence::answer(&req, id, someone).await.unwrap();
    presence::answer(&req, id, answer(AnswerKind::Coming, Some(60))).await.unwrap();
    req.commit().await.unwrap();
    let answers: i64 = db.owner.query_one("SELECT count(*) FROM presence_answers WHERE request_id = $1", &[&id]).await.unwrap().get(0);
    assert_eq!(answers, 3, "earlier answers stay");

    // The office: latest answer per guardian; nobody answered "call me", so no escalation is due.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let d = presence::office_detail(&req, id).await.unwrap();
    let k = d.guardians.iter().find(|g| g.guardian_id == family::GUARDIAN_KARIM).unwrap();
    assert_eq!(k.answer.as_ref().map(|a| a.eta_min), Some(Some(60)));
    assert_eq!(presence::pupil_state(d.request.state, &d.guardians), RowState::Coming);
    presence::hand_over(&req, id, HandoverInput { kind: CollectorKind::Guardian, guardian_id: Some(family::GUARDIAN_FATIMA), name: None, relationship: None })
        .await
        .unwrap();
    assert!(matches!(presence::cancel(&req, id, "خطأ").await, Err(Refusal::Closed)));
    req.commit().await.unwrap();

    // After the hand-over: no answer is accepted, the Home card is gone, the child page keeps it (FR-018, FR-019).
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(matches!(presence::answer(&req, id, answer(AnswerKind::Coming, Some(15))).await, Err(Refusal::Closed)));
    assert!(inbox::child_items(&req, None, true).await.unwrap().iter().all(|i| i.notice_id != id));
    assert!(inbox::child_items(&req, Some(family::STUDENT_AMINE), false).await.unwrap().iter().any(|i| i.notice_id == id && !i.open));
    let d = presence::guardian_detail(&req, id).await.unwrap();
    assert_eq!(d.request.state, State::HandedOver);
    assert!(d.request.handover.is_some());
    drop(req);

    // SC-007: every step with its actor; history is append-only.
    let kinds: Vec<String> = events(&db, id).await.into_iter().map(|(k, a)| {
        assert!(a.is_some(), "{k} has an actor");
        k
    }).collect();
    assert_eq!(kinds, ["sent", "answered", "answered", "answered", "handed_over"]);
    let refused = db.app().await.execute("DELETE FROM presence_answers WHERE request_id = $1", &[&id]).await;
    assert!(refused.is_err(), "no delete grant");
}

/// FR-005, FR-033, FR-034, SC-006: a teacher, another family, an ended link and the other school.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_handlers_and_linked_recipients_reach_a_request() {
    let Some(db) = ready().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = send(&req, family::STUDENT_AMINE, urgent(vec![family::GUARDIAN_FATIMA, family::GUARDIAN_KARIM])).await.unwrap().request_id;
    req.commit().await.unwrap();

    // A teacher cannot send and sees nothing, not even that it exists.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    assert!(matches!(send(&req, family::STUDENT_LEILA, urgent(vec![])).await, Err(Refusal::NotHandler)));
    assert!(matches!(presence::office_detail(&req, id).await, Err(Refusal::NotHandler)));
    assert!(matches!(presence::list(&req, true).await, Err(Refusal::NotHandler)));
    assert!(matches!(presence::guardian_detail(&req, id).await, Err(Refusal::Missing)));
    drop(req);
    // Her guardian membership (سلمى's mother) is another family.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert!(matches!(presence::guardian_detail(&req, id).await, Err(Refusal::Missing)));
    assert!(matches!(presence::answer(&req, id, answer(AnswerKind::CallMe, None)).await, Err(Refusal::Missing)));
    drop(req);
    // The other school.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(matches!(presence::office_detail(&req, id).await, Err(Refusal::Missing)));
    assert!(presence::list(&req, true).await.unwrap().is_empty());
    drop(req);

    // An ended link loses access at once (constitution III).
    db.owner.execute(
        "UPDATE guardian_links SET ends_on = current_date, ended_reason = 'نهاية الولاية' WHERE guardian_id = $1 AND student_id = $2",
        &[&family::GUARDIAN_KARIM, &family::STUDENT_AMINE],
    ).await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_KARIM).await;
    assert!(matches!(presence::guardian_detail(&req, id).await, Err(Refusal::Missing)));
    assert!(matches!(presence::answer(&req, id, answer(AnswerKind::Coming, Some(15))).await, Err(Refusal::Missing)));
    drop(req);
    // Fatima no longer sees Karim among the co-guardians.
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    assert!(presence::guardian_detail(&req, id).await.unwrap().others.is_empty());
}

async fn as_job(db: &TestDb, conn: &mut tokio_postgres::Client, at: chrono::DateTime<Utc>, request: Uuid, level: i16) -> Option<Uuid> {
    let job = begin_job(conn, ids::SIDR, new_id()).await.unwrap();
    let intent = presence::escalate_check(&job, request, level, at).await.unwrap();
    job.commit().await.unwrap();
    let _ = db;
    intent
}

/// A staff alert of the foundation carrier: (event, category, [recipient membership]).
async fn staff_alerted(db: &TestDb, alert: Uuid) -> (String, String, Vec<Uuid>) {
    let row = db.owner.query_one(
        "SELECT event, category, ARRAY[membership_id], route, target_id FROM staff_alerts WHERE id = $1", &[&alert],
    ).await.unwrap();
    assert_eq!(row.get::<_, String>(3), "presence_request");
    (row.get(0), row.get(1), row.get(2))
}

async fn alerted(db: &TestDb, intent: Uuid) -> (String, String, Vec<Uuid>) {
    let row = db.owner.query_one(
        "SELECT i.event, i.category, ARRAY(SELECT m.id FROM inbox_reminder_targets t JOIN inbox_recipients r ON r.id = t.recipient_id
                JOIN memberships m ON m.school_id = r.school_id AND m.person_id = r.person_id AND m.role = r.addressed_role
                WHERE t.reminder_id = i.reminder_id)
         FROM inbox_alert_intents i WHERE i.id = $1", &[&intent],
    ).await.unwrap();
    (row.get(0), row.get(1), row.get(2))
}

/// US3, FR-027, SC-003: owner after the delay, backup after another, idempotent, a call stops it, «اتصلوا بي» at once,
/// a teacher owner replaced by an administrator.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn escalation_reaches_the_owner_then_the_backup() {
    let Some(db) = ready().await else { return };
    db.owner.execute(
        "INSERT INTO inbox_settings (id, school_id, urgent_primary_id, urgent_backup_id) VALUES ($1, $2, $3, $4)
         ON CONFLICT (school_id) DO UPDATE SET urgent_primary_id = excluded.urgent_primary_id, urgent_backup_id = excluded.urgent_backup_id",
        &[&new_id(), &ids::SIDR, &access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sent = send(&req, family::STUDENT_AMINE, urgent(vec![family::GUARDIAN_FATIMA])).await.unwrap();
    req.commit().await.unwrap();
    let id = sent.request_id;
    let due = sent.next_escalation_at.unwrap();
    let now = Utc::now();
    assert!((due - now).num_minutes() >= 9 && (due - now).num_minutes() <= 10, "10 minutes by default");

    // Before the delay: nothing. At the delay: the owner (the desk administrator), once.
    let mut job_conn = db.app().await;
    assert_eq!(as_job(&db, &mut job_conn, now, id, 1).await, None);
    let intent = as_job(&db, &mut job_conn, due, id, 1).await.expect("level 1");
    let owner_alert = intent;
    let (event, category, targets) = staff_alerted(&db, intent).await;
    assert_eq!((event.as_str(), category.as_str()), ("urgent_request_escalated", "urgent_presence_requests"));
    assert_eq!(targets, vec![access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK]);
    assert_eq!(as_job(&db, &mut job_conn, due, id, 1).await, None, "a replay adds nothing");
    // The staff recipient never sees it in الرسائل (005 FR-033).
    let req = db.act_as(&mut conn, access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK).await;
    assert_eq!(db::staff_alerts::linked_staff_web_alert(&req, owner_alert).await.unwrap(),
        Some(("presence_request".into(), id)));
    assert!(inbox::list_notices(&req, NoticeView::Received, None, None, 50).await.unwrap().items.iter().all(|n| n.reference.id != id));
    drop(req);
    // The backup after another delay.
    let next: chrono::DateTime<Utc> = db.owner.query_one("SELECT next_escalation_at FROM presence_requests WHERE id = $1", &[&id]).await.unwrap().get(0);
    let intent = as_job(&db, &mut job_conn, next, id, 2).await.expect("level 2");
    assert_eq!(staff_alerted(&db, intent).await.2, vec![ids::MEMBERSHIP_SIDR_DIRECTOR]);
    let req = db.act_as(&mut conn, access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK).await;
    assert_eq!(db::staff_alerts::linked_staff_web_alert(&req, owner_alert).await.unwrap(), None);
    drop(req);
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(db::staff_alerts::linked_staff_web_alert(&req, intent).await.unwrap(),
        Some(("presence_request".into(), id)));
    drop(req);
    let levels: Vec<i16> = db.owner.query("SELECT level FROM presence_request_events WHERE request_id = $1 AND kind = 'escalated' ORDER BY level", &[&id])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(levels, [1, 2]);

    // «اتصلوا بي» on another pupil escalates in the answer itself; a logged call stops the timed one.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let leila = send(&req, family::STUDENT_LEILA, urgent(vec![family::GUARDIAN_FATIMA])).await.unwrap();
    req.commit().await.unwrap();
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let done = presence::answer(&req, leila.request_id, answer(AnswerKind::CallMe, None)).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(done.staff_alerts.len(), 1, "immediate escalation");
    // The guardian who asked to be called is the alert's actor (audit); the timed ones have none.
    let actor: Option<Uuid> = db.owner.query_one("SELECT actor_id FROM staff_alerts WHERE id = $1", &[&done.staff_alerts[0]])
        .await.unwrap().get(0);
    assert_eq!(actor, Some(family::MEMBERSHIP_SIDR_FATIMA));
    let timed: Option<Uuid> = db.owner.query_one(
        "SELECT actor_id FROM staff_alerts WHERE target_id = $1 ORDER BY created_at LIMIT 1", &[&id],
    ).await.unwrap().get(0);
    assert_eq!(timed, None);
    let req = db.act_as(&mut conn, access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK).await;
    db::contact::start_attempt(&req, &db::contact::StartAttemptInput {
        client_id: new_id(), student_id: family::STUDENT_LEILA, guardian_id: family::GUARDIAN_FATIMA, attendance_mark_id: None,
        purpose: "presence_request", presence_request_id: Some(leila.request_id), outcome: Some("reached"), note: None,
        on: req.actor.school.today, now: Utc::now(),
    }).await.unwrap();
    req.commit().await.unwrap();
    let next: chrono::DateTime<Utc> = db.owner.query_one("SELECT next_escalation_at FROM presence_requests WHERE id = $1", &[&leila.request_id]).await.unwrap().get(0);
    assert_eq!(as_job(&db, &mut job_conn, next, leila.request_id, 2).await, None, "a logged call stops the backup alert");
    assert!(events(&db, leila.request_id).await.iter().any(|(k, _)| k == "called"));

    // A teacher owner is not a request handler: an administrator is alerted instead (FR-005).
    db.owner.execute("UPDATE inbox_settings SET urgent_primary_id = $2, urgent_backup_id = NULL WHERE school_id = $1",
        &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_AMINA_TEACHER]).await.unwrap();
    db.owner.execute("UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' WHERE student_id = $2",
        &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &family::STUDENT_SALMA]).await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let salma = send(&req, family::STUDENT_SALMA, urgent(vec![family::GUARDIAN_AMINA])).await.unwrap();
    req.commit().await.unwrap();
    let intent = as_job(&db, &mut job_conn, salma.next_escalation_at.unwrap(), salma.request_id, 1).await.expect("escalated");
    let targets = staff_alerted(&db, intent).await.2;
    assert_ne!(targets, vec![ids::MEMBERSHIP_SIDR_AMINA_TEACHER]);
    let role: String = db.owner.query_one("SELECT role::text FROM memberships WHERE id = $1", &[&targets[0]]).await.unwrap().get(0);
    assert_eq!(role, "administrator");

    // The backstop picks up a request whose delayed message was lost, once.
    let job = begin_job(&mut job_conn, ids::SIDR, new_id()).await.unwrap();
    let swept = presence::escalate_overdue(&job, Utc::now() + Duration::hours(1)).await.unwrap();
    job.commit().await.unwrap();
    assert!(swept.iter().all(|(r, _)| *r == salma.request_id), "only the request still due");
    let job = begin_job(&mut job_conn, ids::SIDR, new_id()).await.unwrap();
    let again = presence::escalate_overdue(&job, Utc::now() + Duration::hours(1)).await.unwrap();
    job.commit().await.unwrap();
    assert!(again.is_empty(), "idempotent");
}

/// US4, US5, FR-004, FR-014, FR-046: a meeting with slots, never escalated, picked by the guardian; the
/// follow-up once reply-by has passed; close.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_urgent_meeting_with_slots() {
    let Some(db) = ready().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today = req.actor.school.today;
    let mut six = meeting(vec![family::GUARDIAN_FATIMA], today);
    six.slots = (1..=6).map(|d| SlotInput { starts_at: Utc::now() + Duration::days(d), duration_min: 20 }).collect();
    assert!(matches!(send(&req, family::STUDENT_LEILA, six).await, Err(Refusal::Invalid("presence_slots_invalid"))));
    let sent = send(&req, family::STUDENT_LEILA, meeting(vec![family::GUARDIAN_FATIMA], today)).await.unwrap();
    assert!(sent.next_escalation_at.is_none(), "never escalates");
    req.commit().await.unwrap();
    let id = sent.request_id;
    let category: String = db.owner.query_one("SELECT category FROM inbox_child_items WHERE notice_id = $1", &[&id]).await.unwrap().get(0);
    assert_eq!(category, "school_notices", "optional category (FR-029)");

    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let d = presence::guardian_detail(&req, id).await.unwrap();
    assert_eq!(d.request.slots.len(), 3);
    assert!(matches!(presence::answer(&req, id, answer(AnswerKind::CallMe, None)).await, Err(Refusal::Invalid(_))));
    let mut slot = answer(AnswerKind::Slot, None);
    slot.slot_id = Some(d.request.slots[1].id);
    presence::answer(&req, id, slot).await.unwrap();
    // Another request's slot is refused.
    let mut wrong = answer(AnswerKind::Slot, None);
    wrong.slot_id = Some(new_id());
    assert!(presence::answer(&req, id, wrong).await.is_err());
    drop(req);
    let req = db.act_as(&mut conn, family::MEMBERSHIP_SIDR_FATIMA).await;
    let mut slot = answer(AnswerKind::Slot, None);
    slot.slot_id = Some(presence::guardian_detail(&req, id).await.unwrap().request.slots[1].id);
    presence::answer(&req, id, slot).await.unwrap();
    req.commit().await.unwrap();

    // A second meeting, unanswered past its reply-by, is a follow-up card.
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let other = send(&req, family::STUDENT_AMINE, meeting(vec![family::GUARDIAN_FATIMA], today)).await.unwrap().request_id;
    assert!(presence::follow_ups(&req).await.unwrap().is_empty());
    req.commit().await.unwrap();
    db.owner.batch_execute("ALTER TABLE presence_requests DISABLE TRIGGER presence_requests_guard").await.unwrap();
    db.owner.execute("UPDATE presence_requests SET reply_by = current_date - 1 WHERE id = ANY ($1)", &[&vec![id, other]]).await.unwrap();
    db.owner.batch_execute("ALTER TABLE presence_requests ENABLE TRIGGER presence_requests_guard").await.unwrap();
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let follow: Vec<Uuid> = presence::follow_ups(&req).await.unwrap().iter().map(|s| s.request.id).collect();
    assert_eq!(follow, vec![other], "the answered one needs no follow-up");
    presence::close(&req, id).await.unwrap();
    assert!(matches!(presence::hand_over(&req, other, HandoverInput { kind: CollectorKind::Other, guardian_id: None, name: Some("x".into()), relationship: None }).await, Err(Refusal::Invalid(_))));
    presence::cancel(&req, other, "تم اللقاء هاتفيًا").await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(events(&db, other).await.last().map(|e| e.0.clone()), Some("cancelled".into()));
}

/// FR-026, 037 FR-017: cancelling an urgent request pushes the guardians; a guard refuses rewriting a request.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancel_pushes_and_history_cannot_be_rewritten() {
    let Some(db) = ready().await else { return };
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = send(&req, family::STUDENT_AMINE, urgent(vec![family::GUARDIAN_FATIMA])).await.unwrap().request_id;
    // Fatima has no device and no email alerts: nothing is recorded (FR-065).
    let (none, told) = presence::remind(&req, id).await.unwrap();
    assert_eq!((none, told), (None, presence::Reminded { reminded: 0, unreachable: 1 }));
    db.owner
        .execute(
            "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled) VALUES ($1, $2, 'urgent_presence_requests', true)",
            &[&ids::SIDR, &family::MEMBERSHIP_SIDR_FATIMA],
        )
        .await
        .unwrap();
    let (reminder, told) = presence::remind(&req, id).await.unwrap();
    assert_eq!(told, presence::Reminded { reminded: 1, unreachable: 0 }, "email reaches her (050 FR-005)");
    let detail = presence::office_detail(&req, id).await.unwrap();
    assert_eq!(presence::pupil_state(detail.request.state, &detail.guardians), RowState::NoAnswer, "her row agrees with the count");
    let intent = presence::cancel(&req, id, "الطلب أُرسل خطأ").await.unwrap().expect("a push");
    req.commit().await.unwrap();
    assert_eq!(alerted(&db, reminder.unwrap()).await.0.as_str(), "urgent_request_reminded");
    let (event, _, targets) = alerted(&db, intent).await;
    assert_eq!(event, "urgent_request_cancelled");
    assert_eq!(targets, vec![family::MEMBERSHIP_SIDR_FATIMA]);
    let app = db.app().await;
    let refused = app.execute("UPDATE presence_requests SET note = 'x' WHERE id = $1", &[&id]).await;
    assert!(refused.is_err());
}

/// US2, FR-009 to FR-012, FR-045: the group request of a cancelled session, exclusions by cause, the
/// default waiting place, handlers only, and a 40-pupil group in a fixed number of statements.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn group_request_of_a_cancelled_session() {
    let Some(db) = attendance::start().await else {
        return;
    };
    let (sidr, _) = attendance::seed_both_schools(&db.owner).await;
    let r = sidr.rows;
    let pupils = attendance::enrol_pupils(&db.owner, r.school, r.group, r.created_by, 40).await;
    db.owner.execute("UPDATE students SET adult_learner = true WHERE id = $1", &[&pupils[0]]).await.unwrap();
    db.owner.execute("UPDATE students SET date_of_birth = current_date - interval '19 years' WHERE id = $1", &[&pupils[1]]).await.unwrap();
    let mut conn = db.app().await;

    // A coordinator who is not office sees no option (FR-005).
    let req = attendance::act_as(&db, &mut conn, Who::Coordinator).await;
    assert!(matches!(presence::group_preview(&req, r.session).await, Err(Refusal::NotHandler)));
    drop(req);

    let req = attendance::act_as(&db, &mut conn, Who::Director).await;
    let preview = presence::group_preview(&req, r.session).await.unwrap();
    let causes: Vec<_> = preview.iter().filter_map(|p| p.excluded.map(|e| (p.student_id, e))).collect();
    assert!(causes.contains(&(pupils[0], domain::presence::Exclusion::AdultLearner)));
    assert!(causes.contains(&(pupils[1], domain::presence::Exclusion::Age18)));
    let included = preview.iter().filter(|p| p.excluded.is_none()).count();
    assert!(included >= 38);
    let started = std::time::Instant::now();
    let sent = presence::group_send(&req, r.session, domain::presence::Reason::TeacherAbsent, None, "طلب حضور عاجل", new_id()).await.unwrap().expect("a group");
    let elapsed = started.elapsed();
    req.commit().await.unwrap();
    assert_eq!(sent.requests.len(), included, "one request per included pupil");
    assert!(elapsed.as_secs() < 5, "set-based (FR-045): {elapsed:?}");
    let (place, n): (Option<String>, i64) = {
        let row = db.owner.query_one(
            "SELECT g.waiting_place, (SELECT count(*) FROM presence_requests r WHERE r.group_id = g.id AND r.reason = 'teacher_absent')
             FROM presence_request_groups g WHERE g.id = $1", &[&sent.group_id]).await.unwrap();
        (row.get(0), row.get(1))
    };
    assert_eq!(place, None, "empty: «مكتب الإدارة» is rendered (FR-010)");
    assert_eq!(n as usize, included);

    // Group tracking: no pupil has a verified guardian (FR-065), print recorded and the reason stays out of it.
    let req = attendance::act_as(&db, &mut conn, Who::Director).await;
    let g = presence::group(&req, sent.group_id).await.unwrap();
    assert_eq!(g.rows.len(), included);
    assert!(g.rows.iter().all(|s| s.state == RowState::NoGuardian));
    assert_eq!(preview.iter().filter(|p| p.excluded.is_none() && p.recipients == 0).count(), included);
    presence::printed(&req, sent.group_id).await.unwrap();
    let on_day = presence::groups_on(&req, g.session_date).await.unwrap();
    assert_eq!(on_day, vec![(r.session, sent.group_id, 0, included as i64)]);
    req.commit().await.unwrap();
    let printed: i64 = db.owner.query_one("SELECT count(*) FROM presence_request_events WHERE kind = 'printed'", &[]).await.unwrap().get(0);
    assert_eq!(printed as usize, included);
    // A teacher sees no Today link.
    let req = attendance::act_as(&db, &mut conn, Who::Amina).await;
    assert!(presence::groups_on(&req, g.session_date).await.unwrap().is_empty());
}

/// SC-008: the second school with a 5-minute delay keeps its own requests.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn second_school_with_its_own_delay() {
    let Some(db) = ready().await else { return };
    db.owner.execute(
        "INSERT INTO inbox_settings (id, school_id, presence_escalation_minutes) VALUES ($1, $2, 5)
         ON CONFLICT (school_id) DO UPDATE SET presence_escalation_minutes = 5",
        &[&new_id(), &ids::NOUR],
    ).await.unwrap();
    assert!(db.owner.execute("UPDATE inbox_settings SET presence_escalation_minutes = 40 WHERE school_id = $1", &[&ids::NOUR]).await.is_err());
    let student: Uuid = db.owner.query_one(
        "SELECT s.id FROM students s WHERE s.school_id = $1 AND s.status = 'enrolled' ORDER BY s.id LIMIT 1", &[&ids::NOUR],
    ).await.unwrap().get(0);
    let mut conn = db.app().await;
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let mut input = urgent(vec![]);
    input.confirm_no_recipient = true;
    let sent = send(&req, student, input).await.unwrap();
    req.commit().await.unwrap();
    let minutes = (sent.next_escalation_at.unwrap() - Utc::now()).num_minutes();
    assert!((4..=5).contains(&minutes), "five minutes: {minutes}");
    let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert!(matches!(presence::office_detail(&req, sent.request_id).await, Err(Refusal::Missing)));
    assert!(presence::list(&req, true).await.unwrap().is_empty());
}
