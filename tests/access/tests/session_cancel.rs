//! 038 cancelling a session from anywhere (FR-047 to FR-063, SC-011): who may cancel, what is refused, that
//! two confirms write once, that a guardian is told once, and that no family ever reads the staff's reason.

use access_tests::attendance::Who;
use access_tests::{TestDb, new_id};
use app::jobs::EventsMessage;
use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, NaiveTime};
use seed::ids;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::{AttendanceSite, HttpReply};

const SECRET: &str = "سبب داخلي لا يراه أحد";

/// A site whose school clock reads between 12:00 and 13:00, whatever the hour of the run, with every link of
/// «الأولى أ» verified and none of today's fixture lessons in the way. Returns the school's date and time.
async fn at_noon() -> Option<(AttendanceSite, NaiveDate, NaiveTime)> {
    let site = AttendanceSite::start().await?;
    let owner = &site.db.owner;
    let hour: i32 = owner.query_one("SELECT extract(hour FROM now() AT TIME ZONE 'UTC')::int4", &[]).await.unwrap().get(0);
    // At 23:00 UTC noon is taken from the day ahead: the fixtures are dated by Algiers, already on tomorrow.
    let zone = match if hour == 23 { 13 } else { 12 - hour } {
        0 => "Etc/GMT".to_string(),
        ahead if ahead > 0 => format!("Etc/GMT-{ahead}"),
        behind => format!("Etc/GMT+{}", -behind),
    };
    owner.execute("UPDATE schools SET timezone = $1", &[&zone]).await.unwrap();
    owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE verified_at IS NULL AND student_id IN (SELECT student_id FROM group_enrolments WHERE group_id = $2)",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &gid::SIDR_FIRST_A],
        )
        .await
        .unwrap();
    let r = owner.query_one("SELECT (now() AT TIME ZONE $1)::date, (now() AT TIME ZONE $1)::time", &[&zone]).await.unwrap();
    let (day, time) = (r.get(0), r.get(1));
    Some((site, day, time))
}

async fn session(db: &TestDb, group: Uuid, teacher: Uuid, day: NaiveDate, start: NaiveTime, end: NaiveTime) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, 'scheduled', 'one_off')",
            &[&id, &ids::SIDR, &group, &day, &start, &end, &teacher],
        )
        .await
        .unwrap();
    id
}

/// A lesson of Amina's «الأولى أ» starting `minutes` from now, one hour long.
async fn lesson(db: &TestDb, day: NaiveDate, now: NaiveTime, minutes: i64) -> Uuid {
    let start = now + Duration::minutes(minutes);
    session(db, gid::SIDR_FIRST_A, staff::STAFF_SIDR_AMINA, day, start, start + Duration::hours(1)).await
}

async fn preview(site: &AttendanceSite, who: Who, id: Uuid) -> HttpReply {
    site.api(who, Method::GET, &format!("/sessions/{id}/cancellation"), None).await
}

fn input(preview: &Value, notify: bool, call: bool) -> Value {
    json!({
        "cancellationId": new_id(), "revision": preview["revision"], "reason": "schoolCircumstance",
        "notifyFamilies": notify, "callGuardians": call,
    })
}

async fn cancel(site: &AttendanceSite, who: Who, id: Uuid, body: Value) -> HttpReply {
    site.api(who, Method::POST, &format!("/sessions/{id}/cancellation"), Some(body)).await
}

async fn count(db: &TestDb, sql: &str, id: Uuid) -> i64 {
    db.owner.query_one(sql, &[&id]).await.unwrap().get(0)
}

async fn status(db: &TestDb, id: Uuid) -> String {
    db.owner.query_one("SELECT status::text FROM sessions WHERE id = $1", &[&id]).await.unwrap().get(0)
}

/// Delivers every waiting notice of the session through the queue consumer, twice, as a queue may.
async fn deliver(site: &AttendanceSite, session: Uuid) -> usize {
    let outbox_ids: Vec<Uuid> = site
        .db
        .owner
        .query(
            "SELECT o.id FROM attendance_outbox o JOIN session_cancellations c ON c.id = (o.payload->>'cancellation_id')::uuid \
              WHERE o.kind = 'session_cancel.notify' AND c.session_id = $1 ORDER BY o.created_at, o.id",
            &[&session],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    if outbox_ids.is_empty() {
        return 0;
    }
    // 066: the five minutes in which the office can undo are over.
    site.db.owner.execute("UPDATE attendance_outbox SET not_before = NULL WHERE id = ANY ($1)", &[&outbox_ids]).await.unwrap();
    let message = EventsMessage { school_id: ids::SIDR, outbox_ids };
    let now = chrono::Utc::now().timestamp_millis() as u64;
    let sent = app::inbox::attendance::project(&site.jobs_db(), &message, now).await.expect("projection").len();
    assert_eq!(app::inbox::attendance::project(&site.jobs_db(), &message, now).await.expect("replay").len(), 0, "a replay sends nothing");
    sent
}

/// Who was told, by cancellation (`cancelled` or `restored`), with the text.
async fn told(db: &TestDb, session: Uuid, kind: &str) -> (Vec<Uuid>, String) {
    let rows = db
        .owner
        .query(
            "SELECT r.person_id, v.body FROM session_cancellations c \
               JOIN session_cancellation_notices n ON n.cancellation_id = c.id \
               JOIN inbox_notice_revisions v ON v.notice_id = n.notice_id \
               JOIN inbox_recipients r ON r.notice_id = n.notice_id \
              WHERE c.session_id = $1 AND c.kind = $2 ORDER BY r.person_id",
            &[&session, &kind],
        )
        .await
        .unwrap();
    (rows.iter().map(|r| r.get(0)).collect(), rows.first().map(|r| r.get(1)).unwrap_or_default())
}

/// FR-047, FR-050, FR-055, FR-061: the direction cancels a coming lesson once, whoever confirms twice.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_direction_cancels_once_and_families_never_read_the_reason() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let id = lesson(&site.db, day + Duration::days(1), now, 0).await;
    let p = preview(&site, Who::Director, id).await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.body);
    let p = p.json();
    assert_eq!((&p["canCancel"], &p["noticeTicked"], &p["callOffered"]), (&json!(true), &json!(true), &json!(false)), "{p}");
    let guardians = p["guardianCount"].as_i64().unwrap();
    assert!(guardians > 0);
    assert_eq!(status(&site.db, id).await, "scheduled", "the preview writes nothing");

    // A reason is asked for, and a session changed meanwhile is refused.
    let mut without = input(&p, true, false);
    without["reason"] = Value::Null;
    assert_eq!(cancel(&site, Who::Director, id, without).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut stale = input(&p, true, false);
    stale["revision"] = json!("older");
    let refused = cancel(&site, Who::Director, id, stale).await;
    assert_eq!((refused.status, refused.json()["code"].as_str()), (StatusCode::CONFLICT, Some("session_changed")));
    assert_eq!(status(&site.db, id).await, "scheduled");

    let mut body = input(&p, true, false);
    body["reason"] = json!("other");
    body["reasonText"] = json!(SECRET);
    for _ in 0..2 {
        let done = cancel(&site, Who::Director, id, body.clone()).await;
        assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
    }
    assert_eq!(status(&site.db, id).await, "cancelled");
    assert_eq!(count(&site.db, "SELECT count(*) FROM session_cancellations WHERE session_id = $1", id).await, 1, "two confirms, one cancellation");
    let again = cancel(&site, Who::Director, id, input(&p, true, false)).await;
    assert_eq!((again.status, again.json()["code"].as_str()), (StatusCode::CONFLICT, Some("session_already_cancelled")));

    assert_eq!(deliver(&site, id).await, 1);
    let (people, text) = told(&site.db, id, "cancelled").await;
    assert_eq!(people.len() as i64, guardians, "every guardian counted on the confirmation is told once");
    assert!(text.contains("الأولى أ") && !text.contains(SECRET), "{text}");

    // The teacher of the lesson is alerted, and only they and the direction read the reason.
    assert_eq!(count(&site.db, "SELECT count(*) FROM staff_alerts WHERE target_id = $1 AND event = 'session_changed_by_office'", id).await, 1);
    let pupil: Uuid = site
        .db
        .owner
        .query_one(
            "SELECT e.student_id FROM group_enrolments e JOIN guardian_links l ON l.student_id = e.student_id JOIN guardians g ON g.id = l.guardian_id \
              JOIN memberships m ON m.person_id = g.person_id AND m.id = $2 WHERE e.group_id = $1 LIMIT 1",
            &[&gid::SIDR_FIRST_A, &Who::Fatima.membership()],
        )
        .await
        .unwrap()
        .get(0);
    let (from, to) = (day, day + Duration::days(3));
    let family = site.api(Who::Fatima, Method::GET, &format!("/students/{pupil}/sessions?from={from}&to={to}"), None).await;
    assert_eq!(family.status, StatusCode::OK, "{}", family.body);
    assert!(family.body.contains(&id.to_string()) && !family.body.contains(SECRET), "{}", family.body);
    let colleague = site.api(Who::Busy, Method::GET, &format!("/groups/{}/sessions?from={from}&to={to}", gid::SIDR_FIRST_A), None).await;
    assert!(!colleague.body.contains(SECRET), "{}", colleague.body);
    let own = site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{id}/register"), None).await;
    assert!(own.status == StatusCode::OK && own.body.contains(SECRET), "{}: {}", own.status, own.body);
}

/// FR-049, FR-058, FR-063: a teacher cancels their own coming lessons only, never calls guardians, and the
/// direction gets an alert and a card that leaves once opened.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_cancels_their_own_lesson_and_the_direction_is_told() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let soon = lesson(&site.db, day, now, 30).await;
    let p = preview(&site, Who::Amina, soon).await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.body);
    let p = p.json();
    assert_eq!((&p["canCancel"], &p["callOffered"], &p["officeWillBeAlerted"]), (&json!(true), &json!(false), &json!(true)), "{p}");

    // Nobody else: a colleague, a guardian, another school.
    for who in [Who::Busy, Who::Fatima] {
        assert_eq!(preview(&site, who, soon).await.status, StatusCode::FORBIDDEN, "{who:?}");
        assert_eq!(cancel(&site, who, soon, input(&p, true, false)).await.status, StatusCode::FORBIDDEN, "{who:?}");
        let role = if who == Who::Busy { "teacher" } else { "guardian" };
        assert_ne!(site.web(who, Method::GET, &format!("/s/sidr/{role}/sessions/{soon}/cancel"), None).await.status, StatusCode::OK, "{who:?}");
    }
    assert_eq!(preview(&site, Who::NourDirector, soon).await.status, StatusCode::NOT_FOUND);
    assert_eq!(cancel(&site, Who::NourDirector, soon, input(&p, true, false)).await.status, StatusCode::NOT_FOUND);

    let call = cancel(&site, Who::Amina, soon, input(&p, true, true)).await;
    assert_eq!((call.status, call.json()["code"].as_str()), (StatusCode::FORBIDDEN, Some("session_cancel_call_forbidden")));
    assert_eq!(status(&site.db, soon).await, "scheduled");

    let done = cancel(&site, Who::Amina, soon, input(&p, true, false)).await;
    assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
    assert!(count(&site.db, "SELECT count(*) FROM staff_alerts WHERE target_id = $1 AND event = 'session_cancelled_by_teacher'", soon).await > 0);
    let restore = site.api(Who::Amina, Method::POST, &format!("/sessions/{soon}/restoration"), None).await;
    assert_eq!(restore.status, StatusCode::FORBIDDEN, "restoring is the direction's");

    // The card is urgent while pupils may be at school, and leaves when the direction opens the lesson.
    let mut app = site.db.app().await;
    let req = site.db.act_as(&mut app, Who::Director.membership()).await;
    let unseen = db::session_cancel::unseen(&req).await.unwrap();
    assert!(unseen.iter().any(|u| u.session_id == soon && u.today && u.minutes_to_start <= 30));
    drop(req);
    let home = site.web(Who::Director, Method::GET, "/s/sidr/director/", None).await;
    assert!(home.body.contains(&format!("/sessions/{soon}/register")), "the home shows the card");
    let page = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/sessions/{soon}/register"), None).await;
    assert!(page.body.contains("call-guardians"), "the lesson's page offers calling the guardians: {}", page.body);
    let req = site.db.act_as(&mut app, Who::Director.membership()).await;
    assert!(db::session_cancel::unseen(&req).await.unwrap().iter().all(|u| u.session_id != soon));
    drop(req);

    // Once started, the lesson is the direction's to cancel.
    let started = session(&site.db, gid::SIDR_THIRD_A, staff::STAFF_SIDR_AMINA, day, now - Duration::minutes(5), now + Duration::minutes(20)).await;
    let late = preview(&site, Who::Amina, started).await.json();
    assert_eq!(late["canCancel"], json!(false), "{late}");
    let refused = cancel(&site, Who::Amina, started, input(&late, true, false)).await;
    assert_eq!((refused.status, refused.json()["code"].as_str()), (StatusCode::CONFLICT, Some("session_started")));
    let office = preview(&site, Who::Director, started).await.json();
    assert_eq!((&office["canCancel"], &office["callTicked"]), (&json!(true), &json!(true)), "{office}");
}

/// FR-053 to FR-057, SC-011: with the call, a guardian gets the request or the notice, never both; and the
/// call is still possible after a cancellation, once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn calling_the_guardians_replaces_their_notice() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let id = lesson(&site.db, day, now, 20).await;
    let p = preview(&site, Who::Director, id).await.json();
    assert_eq!((&p["callOffered"], &p["callTicked"]), (&json!(true), &json!(true)), "{p}");
    let done = cancel(&site, Who::Director, id, input(&p, true, true)).await;
    assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
    let group: Uuid = done.json()["presenceGroupId"].as_str().expect("a group request").parse().unwrap();
    deliver(&site, id).await;
    let twice = count(
        &site.db,
        "SELECT count(*) FROM session_cancellations c \
           JOIN session_cancellation_notices n ON n.cancellation_id = c.id \
           JOIN inbox_recipients r ON r.notice_id = n.notice_id \
           JOIN inbox_recipient_paths p ON p.recipient_id = r.id \
           JOIN presence_request_groups q ON q.session_id = c.session_id \
           JOIN presence_requests pr ON pr.group_id = q.id AND pr.student_id = p.student_id \
           JOIN inbox_recipients r2 ON r2.notice_id = pr.id AND r2.person_id = r.person_id \
          WHERE c.session_id = $1",
        id,
    )
    .await;
    assert_eq!(twice, 0, "nobody is told twice about the same child");
    // FR-054: guardians are not told of an absence that is not the reason.
    let reasons: Vec<String> =
        site.db.owner.query("SELECT DISTINCT reason FROM presence_requests WHERE group_id = $1", &[&group]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(reasons, ["session_cancelled"]);
    let again = site.api(Who::Director, Method::POST, &format!("/sessions/{id}/presence-group"), Some(json!({}))).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "called once: {}", again.body);

    // Another lesson, cancelled without calling; the direction calls afterwards.
    let later = lesson(&site.db, day, now, 90).await;
    let p = preview(&site, Who::Director, later).await.json();
    assert_eq!(p["callTicked"], json!(false), "more than an hour away: {p}");
    assert_eq!(cancel(&site, Who::Director, later, input(&p, false, false)).await.status, StatusCode::CREATED);
    assert_eq!(deliver(&site, later).await, 0, "the notice was not ticked");
    let after = preview(&site, Who::Director, later).await.json();
    assert_eq!(after["canCallGuardians"], json!(true), "{after}");
    let teacher = site.api(Who::Amina, Method::POST, &format!("/sessions/{later}/presence-group"), Some(json!({}))).await;
    assert_eq!(teacher.status, StatusCode::FORBIDDEN);
}

/// FR-059: only the direction restores, before the start; exactly the guardians told of the cancellation are
/// told again, and a session restored before its notice left tells nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restoring_tells_only_those_who_were_told() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let id = lesson(&site.db, day + Duration::days(1), now, 0).await;
    let path = format!("/sessions/{id}/restoration");
    let p = preview(&site, Who::Director, id).await.json();
    assert_eq!(cancel(&site, Who::Director, id, input(&p, true, false)).await.status, StatusCode::CREATED);
    deliver(&site, id).await;
    let back = site.api(Who::Director, Method::POST, &path, None).await;
    assert_eq!(back.status, StatusCode::CREATED, "{}", back.body);
    assert_eq!(status(&site.db, id).await, "scheduled");
    deliver(&site, id).await;
    let (cancelled, _) = told(&site.db, id, "cancelled").await;
    let (restored, _) = told(&site.db, id, "restored").await;
    assert!(!cancelled.is_empty());
    assert_eq!(cancelled, restored);
    assert_eq!(site.api(Who::Director, Method::POST, &path, None).await.status, StatusCode::CONFLICT, "nothing left to restore");

    // Cancelled then restored before the queue ran.
    let quick = lesson(&site.db, day + Duration::days(2), now, 0).await;
    let p = preview(&site, Who::Director, quick).await.json();
    assert_eq!(cancel(&site, Who::Director, quick, input(&p, true, false)).await.status, StatusCode::CREATED);
    assert_eq!(site.api(Who::Director, Method::POST, &format!("/sessions/{quick}/restoration"), None).await.status, StatusCode::CREATED);
    assert_eq!(deliver(&site, quick).await, 0);
    assert!(told(&site.db, quick, "cancelled").await.0.is_empty());

    // Too late once it has started.
    let started = lesson(&site.db, day, now, -10).await;
    let p = preview(&site, Who::Director, started).await.json();
    assert_eq!(cancel(&site, Who::Director, started, input(&p, false, false)).await.status, StatusCode::CREATED);
    let late = site.api(Who::Director, Method::POST, &format!("/sessions/{started}/restoration"), None).await;
    assert_eq!((late.status, late.json()["code"].as_str()), (StatusCode::CONFLICT, Some("session_started")));
}

/// FR-060: cancelling a lesson of a confirmed absence is the cover desk's decision too, in one step.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_of_an_absence_is_decided_on_the_cover_desk_too() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let id = lesson(&site.db, day, now, 90).await;
    let absence = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, entered_after_start) \
             VALUES ($1, $2, $3, now() - interval '1 hour', now() + interval '10 hours', 'سبب الاختبار', 'reported', $4, now(), true)",
            &[&absence, &ids::SIDR, &staff::STAFF_SIDR_AMINA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "UPDATE teacher_absences SET status = 'confirmed', confirmed_by = $2, confirmed_at = now() WHERE id = $1",
            &[&absence, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let p = preview(&site, Who::Director, id).await.json();
    assert_eq!(p["suggestedReason"], json!("teacherAbsence"), "{p}");
    let mut body = input(&p, false, false);
    body["reason"] = json!("teacherAbsence");
    let done = cancel(&site, Who::Director, id, body).await;
    assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
    assert_eq!(count(&site.db, "SELECT count(*) FROM cover_decisions WHERE session_id = $1 AND kind = 'cancelled' AND superseded_at IS NULL", id).await, 1);
    assert_eq!(count(&site.db, "SELECT count(*) FROM session_cancellations WHERE session_id = $1 AND cover_decision_id IS NOT NULL", id).await, 1);
}

/// FR-052: the entry points are there for who may cancel, and lead to the confirmation, which cancels.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_page_that_shows_a_lesson_leads_to_the_confirmation() {
    let Some((site, day, now)) = at_noon().await else {
        return;
    };
    let id = lesson(&site.db, day, now, 90).await;
    let link = |role: &str| format!("/s/sidr/{role}/sessions/{id}/cancel");
    for path in [
        "/s/sidr/director/office/today".to_string(),
        format!("/s/sidr/director/office/sessions?from={day}&to={day}"),
        format!("/s/sidr/director/sessions/{id}/register"),
    ] {
        let page = site.web(Who::Director, Method::GET, &path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(page.body.contains(&link("director")), "no way to cancel on {path}");
    }
    // 067: the group and teacher weeks open the lesson window, whose choices lead to the confirmation.
    let window = site.web(Who::Director, Method::GET, &format!("/s/sidr/director/office/timetable-lessons/{id}?week={day}"), None).await;
    assert_eq!(window.status, StatusCode::OK, "{}", window.body);
    assert!(window.body.contains(&link("director")) || window.body.contains("choose-cancel"), "no way to cancel in the lesson window");
    for path in [
        format!("/s/sidr/director/office/groups/{}/timetable?week={day}", gid::SIDR_FIRST_A),
        format!("/s/sidr/director/office/staff/{}/timetable?week={day}", staff::STAFF_SIDR_AMINA),
    ] {
        let page = site.web(Who::Director, Method::GET, &path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(page.body.contains(&format!("timetable-lessons/{id}")), "the lesson does not open its window on {path}");
    }
    let own = site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{id}/register"), None).await;
    assert!(own.body.contains(&link("teacher")), "the teacher's own lesson");
    let hala = session(&site.db, gid::SIDR_SECOND_B, gid::STAFF_SIDR_HALA, day, now + Duration::minutes(90), now + Duration::minutes(120)).await;
    let other = site.web(Who::Amina, Method::GET, &format!("/s/sidr/teacher/sessions/{hala}/register"), None).await;
    assert!(!other.body.contains("/cancel"), "a colleague's lesson offers nothing");

    // The form itself, posted as a browser does, then the filters it came from are kept.
    let back = "%2Fs%2Fsidr%2Fdirector%2Foffice%2Fsessions%3Fstatus%3Dscheduled";
    let page = site.web(Who::Director, Method::GET, &format!("{}?ret={back}", link("director")), None).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let hidden = |name: &str| page.body.split(&format!(r#"name="{name}" value=""#)).nth(1).unwrap().split('"').next().unwrap().to_string();
    let form = format!("cancellation_id={}&revision={}&reason=too_few_pupils&notify=1", hidden("cancellation_id"), hidden("revision"));
    let same_origin = [("sec-fetch-site", "same-origin")];
    let bare = site.web_with(Who::Director, Method::POST, &link("director"), &same_origin, Some(&form.replace("&reason=too_few_pupils", ""))).await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY, "a reason is asked for");
    let done = site.web_with(Who::Director, Method::POST, &format!("{}?ret={back}", link("director")), &same_origin, Some(&form)).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    let to = done.headers["location"].to_str().unwrap();
    assert!(to.contains("notice=session-cancel-done") && to.contains("status%3Dscheduled"), "{to}");
    assert_eq!(status(&site.db, id).await, "cancelled");
}
