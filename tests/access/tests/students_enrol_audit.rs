//! The audit trail of an enrolment (feature 002 T029; quickstart V19; constitution IV).
//!
//! Enrolment writes `student.created`, `guardian.created`, `guardian_link.created`,
//! `contact_number.added`, `guardian.verified` (the kind of document in `changes`) and
//! `duplicate.resolved`, each with actor and time, in the same transaction as the change, and none
//! holds a number or an email in clear text.

use access_tests::{TestDb, new_id};
use chrono::NaiveDate;
use db::audit::actions;
use db::guardians::{DeskVerification, GuardianSource, LinkSettings};
use db::students::{Confirmations, NewGuardian, NewStudent};
use domain::students::{ContactLanguage, Relationship, Sex, StudentStatus, VerificationDocument};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const NUMBER: &str = "+213555800123";
const EMAIL: &str = "audit.guardian@example.test";

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// An enrolment that writes every kind of event: a new guardian with a number, an email and a desk
/// verification, and a confirmed duplicate pair. Returns the request id.
async fn enrol_everything(db: &TestDb, commit: bool) -> (Uuid, Uuid) {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let dob = day(2014, 9, 9);
    let student = NewStudent {
        name_ar: Some("نور الدين"),
        name_latin: None,
        school_number: None,
        sex: Sex::Male,
        date_of_birth: dob,
        adult_learner: false,
        status: StudentStatus::Enrolled,
        enrolled_on: day(2026, 11, 30),
    };
    let guardian = NewGuardian {
        source: GuardianSource::New {
            name_ar: Some("وليّ المراجعة"),
            name_latin: None,
            email: Some(EMAIL),
            contact_language: ContactLanguage::Fr,
            phone_e164: Some(NUMBER),
        },
        link: LinkSettings { relationship: Relationship::Father, priority: None, receives_attendance: true, can_see_charges: false, is_payer: true },
        starts_on: day(2026, 11, 30),
        verification: Some(DeskVerification { document: VerificationDocument::IdCard }),
    };
    let confirmations = Confirmations { distinct_from: vec![sids::STUDENT_NOUR_DIN_1, sids::STUDENT_NOUR_DIN_2], ..Confirmations::default() };
    let mut next = new_id;
    let done = db::students::enrol(&request.tx, &request.actor, request.request_id, &student, &[guardian], &confirmations, &mut next)
        .await
        .unwrap();
    let request_id = request.request_id;
    if commit {
        request.commit().await.unwrap();
    }
    (done.student_id, request_id)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn enrolment_writes_one_event_per_action_with_actor_and_time() {
    let Some(db) = TestDb::start().await else { return };
    let (student, request_id) = enrol_everything(&db, true).await;

    let rows = db
        .owner
        .query(
            "SELECT action, entity_type, entity_id, actor_kind::text, actor_membership_id, actor_account_id, occurred_at IS NOT NULL, reason, changes \
               FROM audit_events WHERE request_id = $1 ORDER BY action, entity_id",
            &[&request_id],
        )
        .await
        .unwrap();
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for r in &rows {
        *seen.entry(r.get::<_, String>(0)).or_default() += 1;
        assert_eq!(r.get::<_, String>(3), "user");
        assert_eq!(r.get::<_, Uuid>(4), ids::MEMBERSHIP_SIDR_DIRECTOR, "the actor is named");
        assert_eq!(r.get::<_, Uuid>(5), ids::ACCOUNT_SIDR_DIRECTOR);
        assert!(r.get::<_, bool>(6), "and the time");
    }
    for (action, n) in [
        (actions::STUDENT_CREATED, 1),
        (actions::GUARDIAN_CREATED, 1),
        (actions::GUARDIAN_LINK_CREATED, 1),
        (actions::CONTACT_NUMBER_ADDED, 1),
        (actions::GUARDIAN_VERIFIED, 1),
        (actions::DUPLICATE_RESOLVED, 2),
    ] {
        assert_eq!(seen.get(action).copied(), Some(n), "{action}: {seen:?}");
    }
    assert_eq!(rows.len(), 7, "nothing else: {seen:?}");

    // The kind of document is in `changes`; the duplicate pairs carry their fixed reason.
    let verified = rows.iter().find(|r| r.get::<_, String>(0) == actions::GUARDIAN_VERIFIED).unwrap();
    assert_eq!(verified.get::<_, serde_json::Value>(8)["document"], serde_json::json!([null, "id_card"]));
    for r in rows.iter().filter(|r| r.get::<_, String>(0) == actions::DUPLICATE_RESOLVED) {
        assert_eq!(r.get::<_, Option<String>>(7).as_deref(), Some("confirmed_distinct_at_enrolment"));
    }
    // The student event names the student.
    let created = rows.iter().find(|r| r.get::<_, String>(0) == actions::STUDENT_CREATED).unwrap();
    assert_eq!(created.get::<_, Uuid>(2), student);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_audit_event_holds_a_number_or_an_email_in_clear_text() {
    let Some(db) = TestDb::start().await else { return };
    let (_, request_id) = enrol_everything(&db, true).await;
    let all: Vec<String> = db
        .owner
        .query("SELECT changes::text || coalesce(reason, '') FROM audit_events WHERE request_id = $1", &[&request_id])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for text in &all {
        assert!(!text.contains(NUMBER), "{text}");
        assert!(!text.contains("555800123"), "no run of the digits: {text}");
        assert!(!text.contains(EMAIL) && !text.contains("audit.guardian"), "{text}");
    }
    // The number appears as its last four digits only.
    let number_event: String = db
        .owner
        .query_one("SELECT changes::text FROM audit_events WHERE request_id = $1 AND action = $2", &[&request_id, &actions::CONTACT_NUMBER_ADDED])
        .await
        .unwrap()
        .get(0);
    assert!(number_event.contains("…0123"), "{number_event}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_events_commit_or_roll_back_with_the_enrolment() {
    let Some(db) = TestDb::start().await else { return };
    let before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    let students: i64 = db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get(0);
    // Not committed: the request is dropped, so the change and its events go together.
    let (student, request_id) = enrol_everything(&db, false).await;
    let n: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert_eq!(n, before, "no event outlives a rolled-back enrolment");
    assert_eq!(db.owner.query_one("SELECT count(*) FROM students", &[]).await.unwrap().get::<_, i64>(0), students);
    let gone: i64 = db.owner.query_one("SELECT count(*) FROM students WHERE id = $1", &[&student]).await.unwrap().get(0);
    assert_eq!(gone, 0);
    let events: i64 = db.owner.query_one("SELECT count(*) FROM audit_events WHERE request_id = $1", &[&request_id]).await.unwrap().get(0);
    assert_eq!(events, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_enrolment_writes_no_event() {
    let Some(db) = TestDb::start().await else { return };
    let before: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let student = NewStudent {
        name_ar: Some("نور الدين"),
        name_latin: None,
        school_number: None,
        sex: Sex::Male,
        date_of_birth: day(2014, 9, 9),
        adult_learner: false,
        status: StudentStatus::Enrolled,
        enrolled_on: day(2026, 11, 30),
    };
    let guardian = NewGuardian {
        source: GuardianSource::New { name_ar: Some("وليّ"), name_latin: None, email: None, contact_language: ContactLanguage::Ar, phone_e164: None },
        link: LinkSettings { relationship: Relationship::Father, priority: None, receives_attendance: true, can_see_charges: false, is_payer: true },
        starts_on: day(2026, 11, 30),
        verification: None,
    };
    let mut next = new_id;
    let refused = db::students::enrol(&request.tx, &request.actor, request.request_id, &student, &[guardian], &Confirmations::default(), &mut next).await;
    assert!(matches!(refused, Err(db::students::EnrolError::Conflict(_))));
    request.commit().await.unwrap();
    let after: i64 = db.owner.query_one("SELECT count(*) FROM audit_events", &[]).await.unwrap().get(0);
    assert_eq!(before, after, "the conflict wrote nothing, audit included");
}
