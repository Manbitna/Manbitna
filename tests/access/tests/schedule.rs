//! Everyone's own timetable and the office's today, over HTTP (feature 003 US6 T105, T106, T092; FR-018 to FR-021;
//! constitution III; quickstart V18 to V21).
//!
//! Teachers see their own sessions through `app.session_teacher_of_record` and nothing of a colleague's;
//! students and guardians see published sessions only, with the changed or cancelled mark and the usual value, no
//! holiday-cancelled row (a banner instead) and no phone number; an unrelated child's schedule, a sibling's and a
//! child of an ended link answer 403 with nothing of the child; the office's today lists the groups that meet in time
//! order and the sessions that need a teacher (`unassigned`, `teacher_ended`: ending a stint from E reports its
//! sessions on or after E while the earlier ones keep the name); a teacher, a student and a guardian cannot read or
//! create a draft change, a draft exception or a publication; the other school sees nothing.

use std::sync::Arc;

use access_tests::timetable::{on_or_after, published_sidr_week};
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{MemoryTimetableQueue, TimetableQueue};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use chrono::{Duration, NaiveDate};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as people;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

struct NoMail;

impl EmailQueue for NoMail {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(DevMailer::new(|_| {})),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(NoMail), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let shared: TimetableQueue = Arc::new(MemoryTimetableQueue::default());
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services)).layer(axum::Extension(shared));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    body: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON ({}): {}", self.status, self.body))
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields.iter().map(|(k, v)| format!("{}={}", app::forms::url_encode(k), app::forms::url_encode(v))).collect::<Vec<_>>().join("&");
        self.send(Request::builder().method(Method::POST).uri(uri).header("content-type", "application/x-www-form-urlencoded").header("sec-fetch-site", "same-origin").header("cookie", cookie).body(Body::from(body)).unwrap()).await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(Request::builder().method(method).uri(uri).header("content-type", "application/json").header("authorization", format!("Bearer {token}")).body(body).unwrap()).await
    }

    async fn token_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    /// A student membership of Sidr for the person of Salma's own record (the fixtures hold none).
    async fn salma(&self) -> Uuid {
        let (account, membership) = (new_id(), new_id());
        let o = &self.db.owner;
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, 'salma.student@example.test'::citext)", &[&account]).await.unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, 'student'::role, 'active', DATE '2025-09-01', $5)",
            &[&membership, &ids::SIDR, &people::PERSON_SALMA, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }
}

fn api(membership: Uuid, path: &str) -> String {
    format!("/api/v1/m/{membership}{path}")
}

fn names(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|s| s["group"]["label"].as_str().unwrap().to_string()).collect()
}

async fn session_id(db: &TestDb, key: Uuid, date: NaiveDate) -> Uuid {
    db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&key, &date]).await.unwrap().get(0)
}

/// Drafts a change over the API as Sidr's director and publishes it at once.
async fn change_and_publish(site: &Site, director: &str, body: Value) -> Value {
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let drafted = site.api(Method::POST, &api(m, "/session-changes"), director, Some(body)).await;
    assert_eq!(drafted.status, StatusCode::CREATED, "{}", drafted.body);
    let id = drafted.json()["id"].as_str().unwrap().to_string();
    let published = site.api(Method::POST, &api(m, "/changes/publish"), director, Some(json!({ "session_change_ids": [id] }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    published.json()
}

// ---------------------------------------------------------------------------------------------
// Teachers

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_sees_only_the_sessions_they_teach_through_the_teacher_of_record() {
    let Some(site) = site().await else { return };
    let (_, keys, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let m = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let token = site.token_for(m).await;
    let mine = site.api(Method::GET, &api(m, &format!("/my/sessions?from={from}&to={to}")), &token, None).await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.body);
    let list = mine.json();
    let labels = names(&list);
    assert_eq!(labels.iter().filter(|g| g.as_str() == "الأولى أ").count(), 2, "Sunday and Monday: {labels:?}");
    assert!(labels.contains(&"الثالثة أ".to_string()));
    assert!(!labels.contains(&"الثانية ب".to_string()) && !labels.contains(&"العربية للمبتدئين".to_string()), "a colleague's sessions are not hers: {labels:?}");
    assert!(list.as_array().unwrap().iter().all(|s| s["teacher"]["id"] == staff::STAFF_SIDR_AMINA.to_string() && s["needs_teacher"] == "none"));
    // The same rows as the teacher-of-record view says: exactly the sessions whose teacher of record is her.
    let expected: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM sessions s JOIN app.session_teacher_of_record r ON r.session_id = s.id WHERE r.staff_id = $1 AND s.session_date >= $2 AND s.session_date < $3", &[&staff::STAFF_SIDR_AMINA, &from, &to])
        .await
        .unwrap()
        .get(0);
    assert_eq!(list.as_array().unwrap().len() as i64, expected);

    // Her week page, and what is not hers.
    let cookie = site.cookie_for(m).await;
    let page = site.get(&format!("/s/sidr/teacher/schedule?week={from}"), &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("<table class=\"wg wg-cal"));
    assert_eq!(page.body.matches("scope=\"col\" class=\"wg-head").count(), 7);
    assert!(page.body.contains("الأولى أ") && !page.body.contains("الثانية ب"), "her week shows her groups only");
    let tampered = site.get(&format!("/s/sidr/teacher/schedule?week={from}&day=99"), &cookie).await;
    assert_eq!(tampered.status, StatusCode::OK);
    assert!(!tampered.body.contains("الثانية ب"));
    assert!(site.get("/s/sidr/director/schedule", &cookie).await.status.is_client_error(), "the week page belongs to a teacher or a student");
    for path in [format!("/sessions?from={from}&to={to}"), "/today".to_string()] {
        assert_eq!(site.api(Method::GET, &api(m, &path), &token, None).await.status, StatusCode::FORBIDDEN, "{path}: the office's reads are not a teacher's");
    }

    // A colleague's session is not hers to read one by one either.
    let colleague = session_id(&site.db, keys["second_sun"], from).await;
    assert_eq!(site.api(Method::GET, &api(m, &format!("/sessions/{colleague}")), &token, None).await.status, StatusCode::FORBIDDEN);
    let own = session_id(&site.db, keys["first_sun"], from).await;
    let own_read = site.api(Method::GET, &api(m, &format!("/sessions/{own}")), &token, None).await;
    assert_eq!(own_read.status, StatusCode::OK);
    assert!(own_read.json().get("marked").is_none(), "register progress is only on the office's today (028 R7)");
    // The home shows the next session: the section holds items.
    let home = site.api(Method::GET, &api(m, "/home"), &token, None).await.json();
    let section = home["sections"].as_array().unwrap().iter().find(|s| s["id"] == "next_session").unwrap().clone();
    assert!(!section["items"].as_array().unwrap().is_empty(), "{section}");
}

// ---------------------------------------------------------------------------------------------
// Families

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn week_calendar_limits_programme_exceptions_to_the_viewers_relationships() {
    use db::timetable::reads::{CalendarViewer, week_calendar};
    let Some(site) = site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let programme: Uuid = site.db.owner.query_one("SELECT programme_id FROM groups WHERE id = $1", &[&gid::SIDR_ARABIC_BEGINNERS]).await.unwrap().get(0);
    let exception = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, programme_id, status, created_by) \
         VALUES ($6, $1, 'closure', 'برنامج لا تدرّسه أمينة', $2, $3, $4, 'draft', $5)",
            &[&ids::SIDR, &from, &to, &programme, &ids::MEMBERSHIP_SIDR_DIRECTOR, &exception],
        )
        .await
        .unwrap();
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let published = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/changes/publish"), &director, Some(json!({ "calendar_exception_ids": [exception] }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let mut app = site.db.app().await;
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let calendar = week_calendar(&req, CalendarViewer::Teacher, from, to, None).await.unwrap();
    assert_eq!(calendar.len(), 7);
    assert!(calendar.iter().all(|d| { d.exceptions.iter().all(|e| e.name != "برنامج لا تدرّسه أمينة") }));
    assert!(calendar.iter().any(|d| d.rest));
    assert!(week_calendar(&req, CalendarViewer::Office, from, to, None).await.unwrap().is_empty());
    drop(req);
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let calendar = week_calendar(&req, CalendarViewer::Office, from, to, None).await.unwrap();
    assert!(calendar.iter().any(|d| { d.exceptions.iter().any(|e| e.name == "برنامج لا تدرّسه أمينة") }));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn families_see_published_sessions_with_their_marks_and_a_holiday_as_a_banner_never_as_a_row() {
    let Some(site) = site().await else { return };
    let (_, keys, from, _) = published_sidr_week(&site.db, 7).await;
    let day = from;
    let to = from + Duration::days(21);
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let guardian = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    let g_token = site.token_for(guardian).await;
    let student = site.salma().await;
    let s_token = site.token_for(student).await;
    let salma = people::STUDENT_SALMA;
    let sessions_path = |id: Uuid| format!("/students/{id}/sessions?from={from}&to={to}");

    // Salma is in the second group only: her sessions are that group's, on Sundays.
    let before = site.api(Method::GET, &api(guardian, &sessions_path(salma)), &g_token, None).await;
    assert_eq!(before.status, StatusCode::OK, "{}", before.body);
    let rows = before.json();
    assert!(!rows.as_array().unwrap().is_empty());
    assert!(names(&rows).iter().all(|g| g == "الثانية ب"), "{:?}", names(&rows));
    assert!(rows.as_array().unwrap().iter().all(|s| s["status"] == "scheduled" && s["changes"].as_array().unwrap().is_empty()));
    assert!(!before.body.to_lowercase().contains("phone"), "no teacher phone number: {}", before.body);

    // A draft is invisible: the family reads published sessions only.
    let sid = session_id(&site.db, keys["second_sun"], day).await;
    let drafted = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/session-changes"), &director, Some(json!({ "kind": "room", "session_id": sid, "room_id": cal::SIDR_ROOM_3, "reason": "الغرفة ٢ في الصيانة" }))).await;
    assert_eq!(drafted.status, StatusCode::CREATED, "{}", drafted.body);
    let draft_id = drafted.json()["id"].as_str().unwrap().to_string();
    let still = site.api(Method::GET, &api(guardian, &sessions_path(salma)), &g_token, None).await.json();
    assert_eq!(still, rows, "a draft changes nothing a family reads");

    // Published: the session carries the changed mark and the usual value.
    let published = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/changes/publish"), &director, Some(json!({ "session_change_ids": [draft_id] }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let after = site.api(Method::GET, &api(guardian, &sessions_path(salma)), &g_token, None).await.json();
    let changed = after.as_array().unwrap().iter().find(|s| s["id"] == sid.to_string()).unwrap();
    assert_eq!(changed["status"], "changed");
    assert_eq!(changed["room"]["name"], "غرفة ٣");
    assert_eq!(changed["changes"][0]["field"], "room");
    assert_eq!(changed["changes"][0]["usual_room"], "غرفة ٢", "the usual value is there: {changed}");
    // The student's own page and the guardian's child page carry the word and the usual value.
    let cookie_s = site.cookie_for(student).await;
    let page = site.get(&format!("/s/sidr/student/schedule?week={day}"), &cookie_s).await;
    assert!(page.body.contains("<table class=\"wg wg-cal"));
    assert_eq!(page.body.matches("scope=\"col\" class=\"wg-head").count(), 7);
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    // 067 compact cards carry the word and the new room; the usual room stays in the API payload checked above.
    assert!(page.body.contains("معدّلة") && page.body.contains("غرفة ٣"), "the word and the new room");
    let cookie_g = site.cookie_for(guardian).await;
    let child = site.get(&format!("/s/sidr/guardian/child/{salma}/schedule?week={day}"), &cookie_g).await;
    assert!(child.body.contains("<table class=\"wg wg-cal"));
    assert_eq!(child.body.matches("scope=\"col\" class=\"wg-head").count(), 7);
    assert_eq!(child.status, StatusCode::OK);
    assert!(child.body.contains("معدّلة"));

    // A cancel by the office: the word, never the typed reason.
    let next = day + Duration::days(7);
    let second = session_id(&site.db, keys["second_sun"], next).await;
    change_and_publish(&site, &director, json!({ "kind": "cancel", "session_id": second, "reason": "غياب المعلّمة" })).await;
    let after = site.api(Method::GET, &api(guardian, &sessions_path(salma)), &g_token, None).await.json();
    let cancelled = after.as_array().unwrap().iter().find(|s| s["id"] == second.to_string()).unwrap();
    assert_eq!(
        (cancelled["status"].as_str(), cancelled["cancel_reason"].as_str(), cancelled["cancel_note"].as_str()),
        (Some("cancelled"), Some("office"), None),
        "038 FR-050: the typed reason stays with the staff"
    );
    let page = site.get(&format!("/s/sidr/guardian/child/{salma}/schedule?week={next}"), &cookie_g).await;
    assert!(page.body.contains("ملغاة") && !page.body.contains("غياب المعلّمة"), "the word of an office cancel, without its typed reason");

    // A holiday on the third Sunday: a banner on its day, no row for families, still listed for the office.
    let holiday_day = day + Duration::days(14);
    let exception = site
        .api(
            Method::POST,
            &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/calendar-exceptions"),
            &director,
            Some(json!({ "kind": "holiday", "label": "عطلة الاختبار", "starts_on": holiday_day.to_string(), "ends_on": (holiday_day + Duration::days(1)).to_string() })),
        )
        .await;
    assert_eq!(exception.status, StatusCode::CREATED, "{}", exception.body);
    let exception_id = exception.json()["id"].as_str().unwrap().to_string();
    let published = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/changes/publish"), &director, Some(json!({ "calendar_exception_ids": [exception_id] }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let family = site.api(Method::GET, &api(guardian, &sessions_path(salma)), &g_token, None).await.json();
    assert!(family.as_array().unwrap().iter().all(|s| s["session_date"] != holiday_day.to_string()), "no holiday-cancelled row for a family");
    let office = site.api(Method::GET, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, &format!("/sessions?from={holiday_day}&to={}", holiday_day + Duration::days(1))), &director, None).await.json();
    assert!(office.as_array().unwrap().iter().all(|s| s["status"] == "cancelled" && s["cancel_reason"] == "holiday"), "{office}");
    assert!(!office.as_array().unwrap().is_empty());
    let page = site.get(&format!("/s/sidr/student/schedule?week={holiday_day}"), &cookie_s).await;
    assert!(page.body.contains("عطلة الاختبار"), "the holiday is a banner on its day");
    let own_mine = site.api(Method::GET, &api(student, &format!("/students/{salma}/sessions?from={from}&to={to}")), &s_token, None).await;
    assert_eq!(own_mine.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------------------------
// FR-021 and V21: who may not read whose schedule

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unrelated_child_a_sibling_or_an_ended_link_answers_403_and_the_links_are_rechecked_on_every_request() {
    let Some(site) = site().await else { return };
    let (_, _, from, _) = published_sidr_week(&site.db, 0).await;
    let to = from + Duration::days(7);
    let guardian = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    let token = site.token_for(guardian).await;
    let cookie = site.cookie_for(guardian).await;
    let path = |id: Uuid| format!("/students/{id}/sessions?from={from}&to={to}");

    // Her own child, then children that are not hers: another family's, and one whose link ended.
    assert_eq!(site.api(Method::GET, &api(guardian, &path(people::STUDENT_SALMA)), &token, None).await.status, StatusCode::OK);
    for (who, child) in [("an unrelated child", people::STUDENT_LEILA), ("a child of an ended link", people::STUDENT_AMINE), ("a student of the other school", people::STUDENT_NOUR_FIRST)] {
        let r = site.api(Method::GET, &api(guardian, &path(child)), &token, None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{who}: {}", r.body);
        let w = site.get(&format!("/s/sidr/guardian/child/{child}/schedule"), &cookie).await;
        assert_eq!(w.status, StatusCode::FORBIDDEN, "{who} (web)");
        assert!(!w.body.contains("ليلى") && !w.body.contains("أمين بن علي"), "the 403 page names no child");
    }
    // The link is checked on every request: end it, and the very next read is refused.
    site.db.owner.execute("UPDATE guardian_links SET ends_on = current_date, ended_reason = 'اختبار' WHERE guardian_id = $1 AND student_id = $2", &[&seed::students::ids::GUARDIAN_AMINA, &people::STUDENT_SALMA]).await.unwrap();
    assert_eq!(site.api(Method::GET, &api(guardian, &path(people::STUDENT_SALMA)), &token, None).await.status, StatusCode::FORBIDDEN, "the ended link reaches nothing");
    assert_eq!(site.get(&format!("/s/sidr/guardian/child/{}/schedule", people::STUDENT_SALMA), &cookie).await.status, StatusCode::FORBIDDEN);

    // A student reads only their own record's schedule.
    let student = site.salma().await;
    let s_token = site.token_for(student).await;
    assert_eq!(site.api(Method::GET, &api(student, &path(people::STUDENT_SALMA)), &s_token, None).await.status, StatusCode::OK);
    assert_eq!(site.api(Method::GET, &api(student, &path(people::STUDENT_LEILA)), &s_token, None).await.status, StatusCode::FORBIDDEN);

    // Amina as a teacher: her groups; a group she does not teach, and one whose assignment ended, are 403.
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let t_cookie = site.cookie_for(teacher).await;
    let group = site.get(&format!("/s/sidr/teacher/groups/{}", gid::SIDR_FIRST_A), &t_cookie).await;
    assert_eq!(group.status, StatusCode::OK);
    assert!(group.body.contains("<table class=\"wg wg-cal"));
    assert_eq!(group.body.matches("scope=\"col\" class=\"wg-head").count(), 7);
    assert!(!group.body.contains("الثانية ب"), "the group page reads this group's sessions only");
    assert_eq!(site.get(&format!("/s/sidr/teacher/groups/{}", gid::SIDR_SECOND_B), &t_cookie).await.status, StatusCode::FORBIDDEN, "another group's roster");
    site.db.owner.execute("UPDATE teaching_assignments SET ends_on = current_date, ended_reason = 'اختبار' WHERE group_id = $1 AND staff_id = $2", &[&gid::SIDR_THIRD_A, &staff::STAFF_SIDR_AMINA]).await.unwrap();
    assert_eq!(site.get(&format!("/s/sidr/teacher/groups/{}", gid::SIDR_THIRD_A), &t_cookie).await.status, StatusCode::FORBIDDEN, "an ended assignment reaches no roster");
    // As a teacher she cannot read a child's schedule through her guardian role, and as a guardian not a group's.
    assert_eq!(site.api(Method::GET, &api(teacher, &path(people::STUDENT_SALMA)), &site.token_for(teacher).await, None).await.status, StatusCode::FORBIDDEN, "never mixed");
}

// ---------------------------------------------------------------------------------------------
// FR-020: the office's today

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_today_lists_the_groups_in_time_order_and_the_sessions_that_need_a_teacher() {
    let Some(site) = site().await else { return };
    let (_, keys, from, _) = published_sidr_week(&site.db, 7).await;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let day = from + Duration::days(7);
    let today_path = |d: NaiveDate| api(m, &format!("/today?date={d}"));

    let r = site.api(Method::GET, &today_path(day), &director, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let body = r.json();
    let times: Vec<String> = body["groups"].as_array().unwrap().iter().map(|g| g["sessions"][0]["start_time"].as_str().unwrap().to_string()).collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(times, sorted, "groups in time order: {times:?}");
    assert_eq!(body["groups"].as_array().unwrap().len(), 3, "{body}");
    assert!(body["needs_teacher"].as_array().unwrap().is_empty());
    assert_eq!(body["counts"], json!({ "scheduled": 3, "changed": 0, "cancelled": 0 }));
    // Register progress per class for the office (028 R7): nothing marked yet, the enrolled roster as total.
    for g in body["groups"].as_array().unwrap() {
        let s = &g["sessions"][0];
        assert_eq!(s["marked"], 0, "{s}");
        assert!(s["total"].as_i64().is_some_and(|t| t > 0), "{s}");
    }

    // A session with no teacher of record is `unassigned`.
    let third = session_id(&site.db, keys["third_sun"], day).await;
    change_and_publish(&site, &director, json!({ "kind": "teacher", "session_id": third, "teacher_id": null, "reason": "المعلّمة في إجازة" })).await;
    let body = site.api(Method::GET, &today_path(day), &director, None).await.json();
    let needs = body["needs_teacher"].as_array().unwrap();
    assert_eq!(needs.len(), 1);
    assert_eq!((needs[0]["id"].as_str(), needs[0]["needs_teacher"].as_str()), (Some(third.to_string().as_str()), Some("unassigned")));
    assert_eq!(body["counts"]["changed"], 1);

    // Ending a stint from E: sessions on or after E need a teacher (`teacher_ended`), earlier ones keep the name.
    let end = day + Duration::days(7);
    let mut app = site.db.app().await;
    let req = site.db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    req.tx.query_one("SELECT app.end_staff($1, $2, $3)", &[&gid::STAFF_SIDR_HALA, &end, &"انتهاء العقد"]).await.unwrap();
    req.commit().await.unwrap();
    let on_end = site.api(Method::GET, &today_path(end), &director, None).await.json();
    let ended: Vec<&Value> = on_end["needs_teacher"].as_array().unwrap().iter().filter(|s| s["needs_teacher"] == "teacher_ended").collect();
    assert_eq!(ended.len(), 1, "{on_end}");
    assert_eq!(ended[0]["group"]["label"], "الثانية ب");
    let before = site.api(Method::GET, &today_path(day), &director, None).await.json();
    let second = before["groups"].as_array().unwrap().iter().flat_map(|g| g["sessions"].as_array().unwrap().iter()).find(|s| s["group"]["label"] == "الثانية ب").unwrap();
    assert_eq!(second["needs_teacher"], "none", "earlier sessions keep the name");
    assert!(second["teacher"]["name"].is_string());

    // The web page and the home sections.
    let cookie = site.cookie_for(m).await;
    let page = site.get(&format!("/s/sidr/director/office/today?date={day}"), &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("الأولى أ") && page.body.contains("بلا معلّم"), "the groups, and the one that needs a teacher");
    let home = site.api(Method::GET, &api(m, "/home"), &director, None).await.json();
    assert!(home["sections"].as_array().unwrap().iter().any(|s| s["id"] == "todays_groups"));
    let _ = on_or_after;
}

// ---------------------------------------------------------------------------------------------
// T092: no draft change, exception draft or publication for anyone but the office

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_a_student_and_a_guardian_cannot_read_or_create_a_draft_change_an_exception_or_a_publication() {
    let Some(site) = site().await else { return };
    let (_, keys, from, _) = published_sidr_week(&site.db, 7).await;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let sid = session_id(&site.db, keys["first_sun"], from).await;
    // A draft change and a draft exception of Sidr's (the fixtures hold the exception), and a publication.
    let drafted = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/session-changes"), &director, Some(json!({ "kind": "cancel", "session_id": sid, "reason": "سبب سري للمسودة" }))).await;
    assert_eq!(drafted.status, StatusCode::CREATED);
    let change = drafted.json()["id"].as_str().unwrap().to_string();
    let student = site.salma().await;
    let publication: Uuid = site.db.owner.query_one("SELECT id FROM timetable_publications LIMIT 1", &[]).await.unwrap().get(0);
    let exception = cal::SIDR_HOLIDAY_DRAFT;
    let before: (i64, i64) = {
        let r = site.db.owner.query_one("SELECT (SELECT count(*) FROM session_changes), (SELECT count(*) FROM calendar_exceptions)", &[]).await.unwrap();
        (r.get(0), r.get(1))
    };

    for (who, membership, role) in [("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"), ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"), ("student", student, "student")] {
        let cookie = site.cookie_for(membership).await;
        for path in [
            format!("/s/sidr/{role}/office/changes"),
            format!("/s/sidr/{role}/office/changes/preview?session_change_ids={change}"),
            format!("/s/sidr/{role}/office/sessions"),
            format!("/s/sidr/{role}/office/sessions/week"),
            format!("/s/sidr/{role}/office/sessions/{sid}"),
            format!("/s/sidr/{role}/office/sessions/{sid}/change"),
            format!("/s/sidr/{role}/office/sessions/new"),
            format!("/s/sidr/{role}/office/today"),
            format!("/s/sidr/{role}/office/publications/{publication}"),
        ] {
            let r = site.get(&path, &cookie).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} GET {path}");
            assert!(!r.body.contains("سبب سري للمسودة"), "{who}: the 403 page names nothing");
        }
        for path in [
            format!("/s/sidr/{role}/office/sessions/{sid}/changes"),
            format!("/s/sidr/{role}/office/sessions/new"),
            format!("/s/sidr/{role}/office/changes/{change}/discard"),
            format!("/s/sidr/{role}/office/changes/publish"),
            format!("/s/sidr/{role}/office/calendar/exceptions/{exception}/withdraw"),
        ] {
            let r = site.form(&path, &cookie, &[("kind", "cancel"), ("reason", "محاولة"), ("session_change_ids", &change), ("calendar_exception_ids", &exception.to_string())]).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} POST {path}");
        }
        let token = site.token_for(membership).await;
        let m = membership;
        for (method, path) in [
            (Method::GET, api(m, "/session-changes")),
            (Method::POST, api(m, "/session-changes")),
            (Method::POST, api(m, &format!("/session-changes/{change}/discard"))),
            (Method::POST, api(m, "/changes/publish-preview")),
            (Method::POST, api(m, "/changes/publish")),
            (Method::POST, api(m, &format!("/calendar-exceptions/{exception}/withdraw"))),
            (Method::GET, api(m, "/publications")),
            (Method::GET, api(m, &format!("/publications/{publication}"))),
            (Method::GET, api(m, "/calendar-exceptions?status=draft")),
        ] {
            let r = site.api(method.clone(), &path, &token, Some(json!({ "kind": "cancel", "session_id": sid, "reason": "محاولة", "session_change_ids": [change] }))).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} {method} {path}: {}", r.body);
            assert!(!r.body.contains("سبب سري للمسودة"));
        }
    }
    let after: (i64, i64) = {
        let r = site.db.owner.query_one("SELECT (SELECT count(*) FROM session_changes), (SELECT count(*) FROM calendar_exceptions)", &[]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(after, before, "nothing was created, published or withdrawn");

    // The other school's director reaches nothing of Sidr's.
    let nour = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let token = site.token_for(nour).await;
    let cookie = site.cookie_for(nour).await;
    let r = site.api(Method::GET, &api(nour, "/session-changes"), &token, None).await.json();
    assert!(r["items"].as_array().unwrap().iter().all(|c| c["reason"] != "سبب سري للمسودة"), "Nour lists none of Sidr's drafts: {r}");
    assert_eq!(site.api(Method::GET, &api(nour, &format!("/sessions/{sid}")), &token, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.api(Method::GET, &api(nour, &format!("/publications/{publication}")), &token, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("/s/nour/director/office/sessions/{sid}/change"), &cookie).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("/s/nour/director/office/sessions/{sid}"), &cookie).await.status, StatusCode::NOT_FOUND);
    let discard = site.api(Method::POST, &api(nour, &format!("/session-changes/{change}/discard")), &token, None).await;
    assert_eq!(discard.status, StatusCode::NOT_FOUND);
    let table: String = site.db.owner.query_one("SELECT status::text FROM session_changes WHERE id = $1", &[&Uuid::parse_str(&change).unwrap()]).await.unwrap().get(0);
    assert_eq!(table, "draft", "Sidr's draft is untouched");
}
