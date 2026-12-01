//! Ending a role and ending sessions (feature 001 T069; US5, FR-010, FR-018, FR-019, FR-020;
//! quickstart V10, V11 and V13; data-model.md `Membership.status`, `Membership.ends_on`,
//! `Membership.ended_reason`, `Session.revoked_at`, `Audit event.action`, `Audit event.reason`).
//!
//! - an ended membership is refused on the next request, with no cache to wait for;
//! - the person's other memberships keep working;
//! - the last manager cannot be removed, and nothing changes when it is refused;
//! - each end writes one `membership.ended` audit event with actor, time and reason;
//! - ending all sessions of a person ends them on every device and is audited.

use access_tests::{TestDb, new_id, sqlstate};
use chrono::NaiveDate;
use db::audit_trail::{AuditQuery, list};
use db::context::{begin_request, my_memberships};
use db::memberships::{EndError, EndSessionsError, end, end_sessions, is_last_manager};
use seed::ids;
use serde_json::json;
use uuid::Uuid;

const REASON: &str = "انتهاء العقد";

/// Today in the Sidr school's time zone.
async fn today(db: &TestDb) -> NaiveDate {
    db.owner
        .query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[])
        .await
        .unwrap()
        .get(0)
}

async fn status_of(db: &TestDb, membership: Uuid) -> (String, Option<NaiveDate>, Option<String>) {
    let row = db
        .owner
        .query_one("SELECT status::text, ends_on, ended_reason FROM memberships WHERE id = $1", &[&membership])
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

async fn count_events(db: &TestDb, action: &str, entity: Uuid) -> i64 {
    db.owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = $1 AND entity_id = $2", &[&action, &entity])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ended_membership_is_refused_on_the_next_request_and_the_others_keep_working() {
    let Some(db) = TestDb::start().await else { return };
    let amina_teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let amina_guardian = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    let token = db.session_for(amina_teacher).await;
    let mut hers = db.app().await;

    // Signed in as a teacher, a request works.
    assert!(begin_request(&mut hers, &token, amina_teacher, new_id()).await.unwrap().is_some());

    // The director ends the teacher role.
    let day = today(&db).await;
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let ended = end(&director, amina_teacher, Some(day), REASON).await.expect("ends");
    assert_eq!(ended.person_id, ids::PERSON_SIDR_AMINA);
    assert_eq!(ended.role, "teacher");
    director.commit().await.unwrap();

    // The very next request on the same session is refused for the teacher role...
    assert!(
        begin_request(&mut hers, &token, amina_teacher, new_id()).await.unwrap().is_none(),
        "the ended role must be refused at once"
    );
    // ...while the guardian role of the same person and session still works,
    let guardian = begin_request(&mut hers, &token, amina_guardian, new_id()).await.unwrap();
    assert!(guardian.is_some(), "other memberships keep working");
    drop(guardian);
    // and the chooser offers only what remains.
    let listed = my_memberships(&hers, &token).await.unwrap();
    let roles: Vec<&str> = listed.iter().filter_map(|m| m.role.as_deref()).collect();
    assert_eq!(roles, ["guardian"]);

    let (status, ends_on, reason) = status_of(&db, amina_teacher).await;
    assert_eq!((status.as_str(), ends_on, reason.as_deref()), ("ended", Some(day), Some(REASON)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_end_writes_one_audit_event_with_actor_time_and_reason() {
    let Some(db) = TestDb::start().await else { return };
    let day = today(&db).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let request_id = request.request_id;
    end(&request, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, None, &format!("  {REASON}  ")).await.unwrap();
    request.commit().await.unwrap();

    assert_eq!(count_events(&db, "membership.ended", ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await, 1);
    let row = db
        .owner
        .query_one(
            "SELECT actor_kind::text, actor_account_id, actor_membership_id, reason, changes, request_id, \
                    occurred_at > now() - interval '1 minute', school_id \
               FROM audit_events WHERE action = 'membership.ended'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "user");
    assert_eq!(row.get::<_, Option<Uuid>>(1), Some(ids::ACCOUNT_SIDR_DIRECTOR), "the actor");
    assert_eq!(row.get::<_, Option<Uuid>>(2), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(row.get::<_, Option<String>>(3).as_deref(), Some(REASON), "the trimmed reason");
    let changes: serde_json::Value = row.get(4);
    assert_eq!(changes["status"], json!(["active", "ended"]));
    assert_eq!(changes["ends_on"], json!([null, day.to_string()]));
    assert_eq!(row.get::<_, Uuid>(5), request_id);
    assert!(row.get::<_, bool>(6), "the time is now");
    assert_eq!(row.get::<_, Uuid>(7), ids::SIDR);

    // The trail reads it back with names, filters and the other school hidden.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let rows = list(
        &request.tx,
        "Africa/Algiers",
        &AuditQuery { action: Some("membership.ended".into()), limit: 10, ..AuditQuery::default() },
    )
    .await
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].actor_name_ar.as_deref(), Some("ليلى بن علي"));
    assert_eq!(rows[0].subject_name_ar.as_deref(), Some("أمينة بوزيد"), "the person the event is about");
    assert_eq!(rows[0].reason.as_deref(), Some(REASON));
    let by_person = list(
        &request.tx,
        "Africa/Algiers",
        &AuditQuery { person_id: Some(ids::PERSON_SIDR_AMINA), limit: 10, ..AuditQuery::default() },
    )
    .await
    .unwrap();
    assert!(by_person.iter().any(|r| r.action == "membership.ended"), "found by the person it is about");
    let other_person = list(
        &request.tx,
        "Africa/Algiers",
        &AuditQuery { person_id: Some(ids::PERSON_SIDR_YUSUF), limit: 10, ..AuditQuery::default() },
    )
    .await
    .unwrap();
    assert!(other_person.iter().all(|r| r.action != "membership.ended"));
    let tomorrow = day + chrono::Days::new(1);
    let later = list(
        &request.tx,
        "Africa/Algiers",
        &AuditQuery { from: Some(tomorrow), limit: 10, ..AuditQuery::default() },
    )
    .await
    .unwrap();
    assert!(later.is_empty(), "nothing happened after today");
    let until_today = list(&request.tx, "Africa/Algiers", &AuditQuery { to: Some(day), limit: 100, ..AuditQuery::default() })
        .await
        .unwrap();
    assert!(until_today.iter().any(|r| r.action == "membership.ended"));
    let nour_events: Vec<_> = until_today.iter().filter(|r| r.entity_id == ids::NOUR).collect();
    assert!(nour_events.is_empty(), "the other school's trail is invisible");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_manager_cannot_be_removed_and_nothing_changes() {
    let Some(db) = TestDb::start().await else { return };
    let day = today(&db).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let refused = end(&request, ids::MEMBERSHIP_SIDR_DIRECTOR, Some(day), REASON).await;
    assert!(matches!(refused, Err(EndError::LastManager)), "{refused:?}");
    // The transaction is still usable (no aborted state), so the page can say why.
    let (status,): (String,) = {
        let row = request
            .tx
            .query_one("SELECT status::text FROM memberships WHERE id = $1", &[&ids::MEMBERSHIP_SIDR_DIRECTOR])
            .await
            .unwrap();
        (row.get(0),)
    };
    assert_eq!(status, "active");
    request.commit().await.unwrap();

    let (status, ends_on, reason) = status_of(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!((status.as_str(), ends_on, reason), ("active", None, None));
    assert_eq!(count_events(&db, "membership.ended", ids::MEMBERSHIP_SIDR_DIRECTOR).await, 0);

    // Once another active membership holds manage_roles, the director may be removed; the new
    // manager is then the last one.
    db.owner
        .execute(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES ($1, $2, $3, 'manage_roles', $4, 'تفويض')",
            &[&new_id(), &ids::SIDR, &ids::MEMBERSHIP_SIDR_YUSUF, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_YUSUF).await;
    end(&request, ids::MEMBERSHIP_SIDR_DIRECTOR, Some(day), REASON).await.expect("another manager remains");
    let again = end(&request, ids::MEMBERSHIP_SIDR_YUSUF, Some(day), REASON).await;
    assert!(matches!(again, Err(EndError::LastManager)), "{again:?}");
    request.commit().await.unwrap();
    assert_eq!(status_of(&db, ids::MEMBERSHIP_SIDR_YUSUF).await.0, "active");
    assert_eq!(status_of(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await.0, "ended");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_database_guard_still_refuses_a_race_past_the_precheck() {
    let Some(db) = TestDb::start().await else { return };
    // Skip the function: the deferred constraint trigger refuses the commit.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    request
        .tx
        .execute(
            "UPDATE memberships SET status = 'ended', ends_on = DATE '2026-01-01', ended_reason = 'x' WHERE id = $1",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let error = request.commit().await.expect_err("the guard refuses the commit");
    assert!(is_last_manager(&error), "{error}");
    assert_eq!(status_of(&db, ids::MEMBERSHIP_SIDR_DIRECTOR).await.0, "active");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_end_needs_a_reason_a_sane_date_an_active_role_and_a_membership_of_this_school() {
    let Some(db) = TestDb::start().await else { return };
    let day = today(&db).await;
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;

    for reason in ["", "   ", "ab", " ا "] {
        let r = end(&request, teacher, Some(day), reason).await;
        assert!(matches!(r, Err(EndError::ReasonRequired)), "reason {reason:?}: {r:?}");
    }
    let tomorrow = day + chrono::Days::new(1);
    let r = end(&request, teacher, Some(tomorrow), REASON).await;
    assert!(matches!(r, Err(EndError::DateInvalid)), "a future date: {r:?}");
    let before_start = NaiveDate::from_ymd_opt(2025, 8, 31).unwrap();
    let r = end(&request, teacher, Some(before_start), REASON).await;
    assert!(matches!(r, Err(EndError::DateInvalid)), "before the role began: {r:?}");
    // An invitation not yet accepted is withdrawn by revoking it, not ended.
    let r = end(&request, ids::MEMBERSHIP_SIDR_SALMA_INVITED, Some(day), REASON).await;
    assert!(matches!(r, Err(EndError::NotActive)), "{r:?}");
    // Another school's membership does not exist for this school's director.
    let r = end(&request, ids::MEMBERSHIP_NOUR_YUSUF, Some(day), REASON).await;
    assert!(matches!(r, Err(EndError::NotFound)), "{r:?}");
    let r = end(&request, new_id(), Some(day), REASON).await;
    assert!(matches!(r, Err(EndError::NotFound)), "{r:?}");

    // A past date is allowed (the role really ended last week), and a second end is refused.
    let last_week = day - chrono::Days::new(7);
    end(&request, teacher, Some(last_week), REASON).await.expect("a past end date");
    let r = end(&request, teacher, Some(day), REASON).await;
    assert!(matches!(r, Err(EndError::NotActive)), "already ended: {r:?}");
    request.commit().await.unwrap();
    assert_eq!(count_events(&db, "membership.ended", teacher).await, 1, "one event per end");
    assert_eq!(count_events(&db, "membership.ended", ids::MEMBERSHIP_NOUR_YUSUF).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_sessions_ends_them_everywhere_is_audited_and_is_for_administrators() {
    let Some(db) = TestDb::start().await else { return };
    let phone = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let laptop = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let yusuf = db.session_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let mut hers = db.app().await;
    assert!(begin_request(&mut hers, &phone, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, new_id()).await.unwrap().is_some());

    // A teacher cannot end somebody else's sessions, even a colleague's: the database refuses.
    let mut conn = db.app().await;
    let teacher = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let refused = db::auth::revoke_sessions(&teacher.tx, ids::ACCOUNT_YUSUF, REASON).await.expect_err("not allowed");
    match &refused {
        db::Error::Postgres(e) => assert_eq!(sqlstate(e).as_deref(), Some("42501")),
        other => panic!("{other}"),
    }
    drop(teacher);

    // The director ends Amina's sessions: every device, whichever membership it used.
    let mut conn = db.app().await;
    let director = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let none = end_sessions(&director, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "  ").await;
    assert!(matches!(none, Err(EndSessionsError::ReasonRequired)));
    let invited = end_sessions(&director, ids::MEMBERSHIP_SIDR_SALMA_INVITED, REASON).await;
    assert!(matches!(invited, Err(EndSessionsError::NotFound)), "no account, nothing to end: {invited:?}");
    let foreign = end_sessions(&director, ids::MEMBERSHIP_NOUR_YUSUF, REASON).await;
    assert!(matches!(foreign, Err(EndSessionsError::NotFound)), "another school's membership: {foreign:?}");
    let ended = end_sessions(&director, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, REASON).await.expect("ends");
    assert_eq!(ended, 3, "her three sessions: the phone, the laptop and the one the teacher context above opened");
    director.commit().await.unwrap();

    for (token, membership) in [
        (&phone, ids::MEMBERSHIP_SIDR_AMINA_TEACHER),
        (&laptop, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN),
    ] {
        assert!(
            begin_request(&mut hers, token, membership, new_id()).await.unwrap().is_none(),
            "the session is refused on the next request"
        );
    }
    assert!(begin_request(&mut hers, &yusuf, ids::MEMBERSHIP_SIDR_YUSUF, new_id()).await.unwrap().is_some(), "other people are untouched");
    let revoked: Vec<Option<String>> = db
        .owner
        .query("SELECT revoked_reason FROM auth_sessions WHERE account_id = $1", &[&ids::ACCOUNT_AMINA])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert!(revoked.iter().all(|r| r.as_deref() == Some(REASON)), "{revoked:?}");

    assert_eq!(count_events(&db, "sessions.revoked", ids::ACCOUNT_AMINA).await, 1);
    let row = db
        .owner
        .query_one(
            "SELECT actor_membership_id, reason FROM audit_events WHERE action = 'sessions.revoked'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, Option<Uuid>>(0), Some(ids::MEMBERSHIP_SIDR_DIRECTOR));
    assert_eq!(row.get::<_, Option<String>>(1).as_deref(), Some(REASON));
}
