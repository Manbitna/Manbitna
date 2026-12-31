//! The timetable over HTTP: the negative-access suite and the office's JSON API (feature 003 US4 T069, T086;
//! constitution III; quickstart V11, V21 draft part, V12, V26).
//!
//! A teacher, a student and a guardian get 403 on every draft URL and API path (web and JSON), the same with the
//! other school's director, who gets 404 for a draft that is not in his school; the office's API drafts a slot
//! (clash with `clashes`, stale revision, warnings), checks, previews, publishes with the generation progress, and
//! reads the publications and the free teachers. The pages that teachers and families read the published timetable
//! through belong to the schedule story (US6) and are not here.

use std::sync::Arc;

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
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use seed::scheduling::staff::ids as staff;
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
    queue: MemoryTimetableQueue,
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
    let queue = MemoryTimetableQueue::default();
    let shared: TimetableQueue = Arc::new(queue.clone());
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services)).layer(axum::Extension(shared));
    Some(Site { app, db, queue })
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

    /// A student membership of Sidr (the fixtures hold none).
    async fn student(&self) -> Uuid {
        let (account, person, membership) = (new_id(), new_id(), new_id());
        let o = &self.db.owner;
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, 'student.timetable@example.test'::citext)", &[&account]).await.unwrap();
        db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("طالب"), name_latin: None, email: None }).await.unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, 'student'::role, 'active', DATE '2025-09-01', $5)",
            &[&membership, &ids::SIDR, &person, &account, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }
}

fn api(membership: Uuid, path: &str) -> String {
    format!("/api/v1/m/{membership}{path}")
}

/// A draft special timetable in Sidr with one slot, as the owner writes it (the draft the others must not reach).
async fn draft_in_sidr(site: &Site) -> (Uuid, Uuid) {
    let (tt, slot) = (new_id(), new_id());
    let o = &site.db.owner;
    o.execute(
        "INSERT INTO timetables (id, school_id, kind, label, effective_from, effective_to, created_by) VALUES ($1, $2, 'special', 'مسودة سرية', current_date + 8, current_date + 20, $3)",
        &[&tt, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    o.execute(
        "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by) \
         VALUES ($1, $2, $3, app.uuid_v7(), $4, 7, '08:00', '09:00', $5, $5)",
        &[&slot, &ids::SIDR, &tt, &gid::SIDR_FIRST_A, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    (tt, slot)
}

// ---------------------------------------------------------------------------------------------
// Negative access (constitution III)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overview_separates_current_preparing_and_published_future_and_preserves_the_copy_choice() {
    let Some(site) = site().await else { return };
    let current = new_id();
    let publication = new_id();
    site.db
        .owner
        .execute(
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, created_by) \
         VALUES ($1, $2, 'regular', 'الجدول الحالي 013', current_date - 30, $3)",
            &[&current, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    site.db
        .owner
        .execute(
            "INSERT INTO timetable_publications (id, school_id, kind, timetable_id, published_by, affected_from, affected_to) \
         VALUES ($1, $2, 'timetable', $3, $4, current_date - 30, current_date + 100)",
            &[&publication, &ids::SIDR, &current, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    site.db.owner.execute("UPDATE timetables SET status = 'published', published_by = $2, published_at = now(), publication_id = $3 WHERE id = $1", &[&current, &ids::MEMBERSHIP_SIDR_DIRECTOR, &publication]).await.unwrap();
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // 051: the versions have their own page; the form still posts to the timetables.
    let root = "/s/sidr/director/office/timetables";
    let listed = "/s/sidr/director/office/timetables/versions";
    let page = site.get(listed, &cookie).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("الجدول الحالي 013"));
    assert!(page.body.contains("نسخة من الجدول المعمول به"));
    assert!(page.body.contains(&format!("value=\"{current}\" selected")));
    let refused = site.form(root, &cookie, &[("create_kind", "special"), ("create_label", "اسم محفوظ"), ("create_clone_from_id", "")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains("id=\"prepare-sheet\" aria-labelledby=\"prepare-sheet-title\" open"));
    assert!(refused.body.contains("اسم محفوظ"));
    assert!(refused.body.contains("value=\"\" selected"));
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today: chrono::NaiveDate = site.db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let from = today + chrono::Duration::days(14);
    let to = from + chrono::Duration::days(14);
    let made = site
        .api(
            Method::POST,
            &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/timetables"),
            &token,
            Some(json!({ "kind": "special", "label": "فترة قادمة 013", "effective_from": from.to_string(), "effective_to": to.to_string(), "clone_from_id": current })),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let id = made.json()["id"].as_str().unwrap().to_string();
    let prepared = site.get(listed, &cookie).await;
    assert!(prepared.body.contains("نسخة من: الجدول الحالي 013"));
    let published = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, &format!("/timetables/{id}/publish")), &token, Some(json!({ "replaces_id": null }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let page = site.get(listed, &cookie).await;
    let row = |label: &str| page.body.split("data-testid=\"tt-row\"").skip(1).find(|r| r.contains(label)).unwrap_or_else(|| panic!("{label} is listed: {}", page.body)).to_string();
    assert!(!row("الجدول الحالي 013").contains("مجدول"));
    assert!(row("فترة قادمة 013").contains("مجدول"));
    let regular = site.api(Method::POST, &api(ids::MEMBERSHIP_SIDR_DIRECTOR, "/timetables"), &token,
        Some(json!({ "kind": "regular", "label": "مسودة عادية 013", "effective_from": (today + chrono::Duration::days(21)).to_string(), "clone_from_id": current }))).await;
    assert_eq!(regular.status, StatusCode::CREATED, "{}", regular.body);
    let regular_id = regular.json()["id"].as_str().unwrap().to_string();
    let page = site.get(listed, &cookie).await;
    assert!(page.body.contains("توجد مسودة عادية"));
    assert!(page.body.contains(&format!("href=\"{root}/{regular_id}\"")));
    assert!(page.body.contains("متابعة المسودة"));
    assert!(page.body.contains("value=\"special\" selected"), "a special period remains offered while the regular draft is open");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_teacher_a_student_and_a_guardian_get_403_on_every_draft_url_and_api_path_and_the_other_school_gets_nothing() {
    let Some(site) = site().await else { return };
    let (tt, slot) = draft_in_sidr(&site).await;
    let student = site.student().await;

    let web_gets = |role: &str| {
        vec![
            format!("/s/sidr/{role}/office/timetables"),
            format!("/s/sidr/{role}/office/timetables/{tt}"),
            format!("/s/sidr/{role}/office/timetables/{tt}/slots/{slot}/blocks"),
            format!("/s/sidr/{role}/office/timetables/{tt}/publish"),
            format!("/s/sidr/{role}/office/publications"),
        ]
    };
    let web_posts = |role: &str| {
        vec![
            format!("/s/sidr/{role}/office/timetables"),
            format!("/s/sidr/{role}/office/timetables/{tt}"),
            format!("/s/sidr/{role}/office/timetables/{tt}/slots"),
            format!("/s/sidr/{role}/office/timetable-slots/{slot}"),
            format!("/s/sidr/{role}/office/timetable-slots/{slot}/remove"),
            format!("/s/sidr/{role}/office/timetables/{tt}/discard"),
            format!("/s/sidr/{role}/office/timetables/{tt}/publish"),
            format!("/s/sidr/{role}/office/timetables/{tt}/withdraw"),
            format!("/s/sidr/{role}/office/timetables/{tt}/move"),
            format!("/s/sidr/{role}/office/timetables/{tt}/hours"),
            format!("/s/sidr/{role}/office/timetables/{tt}/slots/{slot}/reset"),
        ]
    };
    let before: i64 = site.db.owner.query_one("SELECT count(*) FROM timetables", &[]).await.unwrap().get(0);
    for (who, membership, role) in [("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"), ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"), ("student", student, "student")] {
        let cookie = site.cookie_for(membership).await;
        for path in web_gets(role) {
            let r = site.get(&path, &cookie).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} GET {path}");
            assert!(!r.body.contains("مسودة سرية"), "{who} {path}: the 403 page names nothing");
        }
        for path in web_posts(role) {
            let r = site.form(&path, &cookie, &[("create_label", "x"), ("slot_group_id", &gid::SIDR_FIRST_A.to_string())]).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} POST {path}");
        }
        let token = site.token_for(membership).await;
        let m = membership;
        for (method, path) in [
            (Method::GET, api(m, "/timetables")),
            (Method::POST, api(m, "/timetables")),
            (Method::GET, api(m, &format!("/timetables/{tt}"))),
            (Method::PATCH, api(m, &format!("/timetables/{tt}"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/discard"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/withdraw"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/slots"))),
            (Method::PATCH, api(m, &format!("/timetable-slots/{slot}"))),
            (Method::POST, api(m, &format!("/timetable-slots/{slot}/remove"))),
            (Method::GET, api(m, &format!("/timetables/{tt}/check"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/hours"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/publish-preview"))),
            (Method::POST, api(m, &format!("/timetables/{tt}/publish"))),
            (Method::GET, api(m, "/staff/free?date=2030-01-06&start_time=08:00&end_time=09:00")),
            (Method::GET, api(m, "/publications")),
        ] {
            let r = site.api(method.clone(), &path, &token, Some(json!({}))).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{who} {method} {path}: {}", r.body);
            assert!(!r.body.contains("مسودة سرية"));
        }
    }
    assert_eq!(site.db.owner.query_one("SELECT count(*) FROM timetables", &[]).await.unwrap().get::<_, i64>(0), before, "nothing was created");

    // The other school's director reaches nothing of Sidr: the draft is not found, and a write finds no slot.
    let nour = ids::MEMBERSHIP_NOUR_DIRECTOR;
    let cookie = site.cookie_for(nour).await;
    for path in [format!("/s/nour/director/office/timetables/{tt}"), format!("/s/nour/director/office/timetables/{tt}/publish")] {
        assert_eq!(site.get(&path, &cookie).await.status, StatusCode::NOT_FOUND, "{path}");
    }
    let r = site.form(&format!("/s/nour/director/office/timetable-slots/{slot}/remove"), &cookie, &[("revision", "1")]).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let token = site.token_for(nour).await;
    for (method, path) in [(Method::GET, api(nour, &format!("/timetables/{tt}"))), (Method::GET, api(nour, &format!("/timetables/{tt}/check")))] {
        assert_eq!(site.api(method, &path, &token, None).await.status, StatusCode::NOT_FOUND);
    }
    let list = site.api(Method::GET, &api(nour, "/timetables"), &token, None).await.json();
    assert!(list.as_array().unwrap().iter().all(|t| t["label"] != "مسودة سرية"), "Nour's list holds none of Sidr's drafts: {list}");
    // The slot is untouched.
    assert!(site.db.owner.query_one("SELECT removed_at IS NULL FROM timetable_slots WHERE id = $1", &[&slot]).await.unwrap().get::<_, bool>(0));
}

// ---------------------------------------------------------------------------------------------
// The office's API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_office_drafts_checks_previews_and_publishes_over_the_json_api() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(m).await;
    let today: chrono::NaiveDate = site.db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let from = today + chrono::Duration::days(9);

    // A blank draft; a second regular one is refused (draft_exists), a special needs its last day.
    let created = site.api(Method::POST, &api(m, "/timetables"), &token, Some(json!({ "kind": "regular", "label": "الأسبوع", "effective_from": from.to_string() }))).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let tt = created.json()["id"].as_str().unwrap().to_string();
    let again = site.api(Method::POST, &api(m, "/timetables"), &token, Some(json!({ "kind": "regular", "label": "ثان", "effective_from": from.to_string() }))).await;
    assert_eq!((again.status, again.json()["code"].clone()), (StatusCode::CONFLICT, json!("draft_exists")));
    let open = site.api(Method::POST, &api(m, "/timetables"), &token, Some(json!({ "kind": "special", "label": "خ", "effective_from": from.to_string() }))).await;
    assert_eq!((open.status, open.json()["code"].clone()), (StatusCode::UNPROCESSABLE_ENTITY, json!("validation_failed")));

    // Slots: saved with warnings; the same teacher twice is a 409 slot_clash with the rows; 09:00 after 09:00 is fine.
    let slot_body = |group: Uuid, start: &str, end: &str| json!({ "group_id": group, "weekday": 7, "start_time": start, "end_time": end, "teacher_id": staff::STAFF_SIDR_AMINA, "room_id": null });
    let first = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(slot_body(gid::SIDR_FIRST_A, "08:00", "09:00"))).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.body);
    let slot = first.json()["slot"].clone();
    assert_eq!((slot["revision"].clone(), slot["start_time"].clone(), slot["teacher_name"].clone().is_string()), (json!(1), json!("08:00"), true));
    let codes: Vec<String> = first.json()["warnings"].as_array().unwrap().iter().map(|w| w["code"].as_str().unwrap().to_string()).collect();
    assert!(codes.contains(&"no_room".to_string()), "{codes:?}");
    let clash = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(slot_body(gid::SIDR_THIRD_A, "08:30", "09:30"))).await;
    assert_eq!(clash.status, StatusCode::CONFLICT);
    let body = clash.json();
    assert_eq!(body["code"], "slot_clash");
    assert_eq!((body["clashes"][0]["resource"].clone(), body["clashes"][0]["start_time"].clone(), body["clashes"][0]["group_label"].clone()), (json!("teacher"), json!("08:00"), json!("الأولى أ")));
    let next = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(slot_body(gid::SIDR_THIRD_A, "09:00", "10:00"))).await;
    assert_eq!(next.status, StatusCode::CREATED);
    // A teacher with no assignment, a Friday, a time off the 5-minute step.
    let hind =
        site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(json!({ "group_id": gid::SIDR_FIRST_A, "weekday": 1, "start_time": "08:00", "end_time": "09:00", "teacher_id": staff::STAFF_SIDR_HIND }))).await;
    assert_eq!(hind.json()["code"], "teacher_not_assigned");
    let friday = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(json!({ "group_id": gid::SIDR_FIRST_A, "weekday": 5, "start_time": "08:00", "end_time": "09:00" }))).await;
    assert_eq!(friday.json()["code"], "outside_teaching_days");
    let step = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(json!({ "group_id": gid::SIDR_FIRST_A, "weekday": 1, "start_time": "08:03", "end_time": "09:00" }))).await;
    assert_eq!(step.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(step.json()["errors"]["start_time"].is_string());

    // PATCH with the revision it read; a second PATCH with the same revision is stale.
    let id = slot["id"].as_str().unwrap();
    let moved = site.api(Method::PATCH, &api(m, &format!("/timetable-slots/{id}")), &token, Some(json!({ "revision": 1, "room_id": cal::SIDR_ROOM_1 }))).await;
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(moved.json()["slot"]["revision"], 2);
    let stale = site.api(Method::PATCH, &api(m, &format!("/timetable-slots/{id}")), &token, Some(json!({ "revision": 1, "room_id": cal::SIDR_ROOM_2 }))).await;
    assert_eq!((stale.status, stale.json()["code"].clone()), (StatusCode::CONFLICT, json!("stale_revision")));

    // The detail, the check and the preview.
    let detail = site.api(Method::GET, &api(m, &format!("/timetables/{tt}")), &token, None).await.json();
    assert_eq!(detail["slots"].as_array().unwrap().len(), 2);
    assert_eq!(detail["week_order"][0], 7, "the week starts on Sunday in Sidr");
    let check = site.api(Method::GET, &api(m, &format!("/timetables/{tt}/check")), &token, None).await.json();
    assert_eq!(check["blocking"].as_array().unwrap().len(), 0);
    assert!(check["warnings"].as_array().unwrap().iter().all(|w| w["message"].is_string()));
    let preview = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/publish-preview")), &token, Some(json!({}))).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let pv = preview.json();
    assert_eq!(pv["slot_changes"].as_array().unwrap().len(), 2);
    assert!(pv["student_count"].as_i64().unwrap() >= 25);
    assert!(pv["sessions"]["to_create"].as_i64().unwrap() > 0);
    assert_eq!(site.db.owner.query_one("SELECT status::text FROM timetables WHERE id = $1::text::uuid", &[&tt]).await.unwrap().get::<_, String>(0), "draft", "a preview writes nothing");
    // A stale preview is refused.
    let stale = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/publish")), &token, Some(json!({ "replaces_id": new_id() }))).await;
    assert_eq!((stale.status, stale.json()["code"].clone()), (StatusCode::CONFLICT, json!("timetable_stale")));

    // Publish: the first window exists, the others are queued in one batch, and the publication shows its progress.
    let published = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/publish")), &token, Some(json!({ "replaces_id": null }))).await;
    assert_eq!(published.status, StatusCode::OK, "{}", published.body);
    let publication = published.json();
    assert_eq!(publication["materialisation"]["state"], "pending");
    let batches = site.queue.batches();
    assert_eq!(batches.len(), 1, "one batch send");
    assert!(batches[0].len() <= 8 && batches[0].iter().all(|msg| msg.publication_id.is_some()));
    let id = publication["id"].as_str().unwrap();
    let one = site.api(Method::GET, &api(m, &format!("/publications/{id}")), &token, None).await.json();
    assert_eq!(one["summary"]["guardians"], publication["summary"]["guardians"]);
    let history = site.api(Method::GET, &api(m, "/publications"), &token, None).await.json();
    assert_eq!(history["items"].as_array().unwrap().len(), 1);
    // The published version is frozen.
    let late = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/slots")), &token, Some(slot_body(gid::SIDR_SECOND_B, "12:00", "13:00"))).await;
    assert_eq!(late.json()["code"], "not_a_draft");
    // Withdrawing it before it starts needs a reason, then gives the dates back.
    let no_reason = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/withdraw")), &token, Some(json!({ "reason": "x" }))).await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    let withdrawn = site.api(Method::POST, &api(m, &format!("/timetables/{tt}/withdraw")), &token, Some(json!({ "reason": "نشر بالخطأ" }))).await;
    assert_eq!((withdrawn.status, withdrawn.json()["status"].clone()), (StatusCode::OK, json!("withdrawn")));

    // Free teachers: no phone number, no pay field.
    let free = site.api(Method::GET, &api(m, &format!("/staff/free?date={}&start_time=13:00&end_time=14:00", from)), &token, None).await;
    assert_eq!(free.status, StatusCode::OK, "{}", free.body);
    let names = free.json();
    assert!(!names.as_array().unwrap().is_empty());
    assert!(!free.body.contains("phone") && !free.body.contains("salary"));
    let bad = site.api(Method::GET, &api(m, "/staff/free?date=nope&start_time=13:00&end_time=14:00"), &token, None).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// 027 FR-007: a published slot links to this week's session, falls back to the details without one, and a
/// draft slot never leads to a register.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_published_slot_links_to_this_weeks_session_and_a_draft_slot_never_does() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let o = &site.db.owner;
    let (tt, slot, group, weekday, teacher) = (new_id(), new_id(), gid::SIDR_FIRST_A, 7i16, None::<Uuid>);
    o.execute(
        "INSERT INTO timetables (id, school_id, kind, label, effective_from, created_by) \
         VALUES ($1, $2, 'regular', 'الجدول المنشور', current_date - 30, $3)",
        &[&tt, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    o.execute(
        "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by) \
         VALUES ($1, $2, $3, app.uuid_v7(), $4, 7, '08:00', '09:00', $5, $5)",
        &[&slot, &ids::SIDR, &tt, &group, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    )
    .await
    .unwrap();
    o.execute("UPDATE timetables SET status = 'published', published_at = now(), published_by = $2 WHERE id = $1", &[&tt, &ids::MEMBERSHIP_SIDR_DIRECTOR]).await.unwrap();
    // مدرسة السدر's week starts on Sunday; the slot's day of the running week.
    let date: chrono::NaiveDate = o
        .query_one("SELECT d - extract(dow FROM d)::int + ($1::int % 7) FROM (SELECT (now() AT TIME ZONE 'Africa/Algiers')::date AS d) x", &[&i32::from(weekday)])
        .await
        .unwrap()
        .get(0);
    let page = format!("/s/sidr/director/office/timetables/{tt}?day={weekday}");
    let details = format!("slot={slot}#slot-sheet");

    assert!(site.get(&page, &cookie).await.body.contains(&details), "no session this week keeps the details");

    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, timetable_slot_id, slot_key, status, source) \
         VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, $6, (SELECT slot_key FROM timetable_slots WHERE id = $6), 'scheduled', 'timetable')",
        &[&session, &ids::SIDR, &group, &date, &teacher, &slot],
    )
    .await
    .unwrap();
    let body = site.get(&page, &cookie).await.body;
    assert!(body.contains(&format!("/s/sidr/director/sessions/{session}/register?ret=")) && !body.contains(&details));
    assert!(body.contains(&format!("office%2Ftimetables%2F{tt}%3Fday%3D{weekday}")), "the way back is this timetable and day");

    let (draft, draft_slot) = draft_in_sidr(&site).await;
    let body = site.get(&format!("/s/sidr/director/office/timetables/{draft}?day=7"), &cookie).await.body;
    assert!(body.contains(&format!("slot={draft_slot}#slot-sheet")) && !body.contains("/register?ret="));
}

/// 003 FR-024 and FR-028: a slot keeps the archived room and the departed teacher nobody touched, and each warning names
/// its lessons and links to them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_untouched_slot_keeps_its_archived_room_and_departed_teacher() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (draft, slot) = draft_in_sidr(&site).await;
    let o = &site.db.owner;
    let teacher = seed::scheduling::staff::ids::STAFF_SIDR_AMINA;
    let room = new_id();
    o.execute("INSERT INTO rooms (id, school_id, name) VALUES ($1, $2, 'قاعة قديمة')", &[&room, &ids::SIDR]).await.unwrap();
    o.execute("UPDATE timetable_slots SET room_id = $2, teacher_id = $3 WHERE id = $1", &[&slot, &room, &teacher]).await.unwrap();
    o.execute("UPDATE rooms SET archived_at = now() WHERE id = $1", &[&room]).await.unwrap();
    o.execute("UPDATE staff SET ends_on = current_date + 1, ended_reason = 'left' WHERE id = $1", &[&teacher]).await.unwrap();

    let page = format!("/s/sidr/director/office/timetables/{draft}?day=7&slot={slot}");
    let body = site.get(&page, &cookie).await.body;
    assert!(body.contains(&format!(r#"<option value="{room}" selected>قاعة قديمة (مؤرشفة)</option>"#)), "{body}");
    assert!(body.contains(&format!(r#"<option value="{teacher}" selected>"#)) && body.contains("(غادر)"), "{body}");
    let revision: i32 = o.query_one("SELECT revision FROM timetable_slots WHERE id = $1", &[&slot]).await.unwrap().get(0);
    let (group, room_id, teacher_id, revision) = (gid::SIDR_FIRST_A.to_string(), room.to_string(), teacher.to_string(), revision.to_string());
    let fields = [
        ("slot_group_id", group.as_str()), ("slot_weekday", "7"), ("slot_start_time", "08:00"), ("slot_end_time", "09:00"),
        ("slot_teacher_id", teacher_id.as_str()), ("slot_room_id", room_id.as_str()), ("slot_revision", revision.as_str()),
    ];
    let saved = site.form(&format!("/s/sidr/director/office/timetable-slots/{slot}"), &cookie, &fields).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    let row = o.query_one("SELECT room_id, teacher_id FROM timetable_slots WHERE id = $1", &[&slot]).await.unwrap();
    assert_eq!((row.get::<_, Option<Uuid>>(0), row.get::<_, Option<Uuid>>(1)), (Some(room), Some(teacher)));

    // Without a teacher the draft warns, and the warning leads to the lesson.
    o.execute("UPDATE timetable_slots SET teacher_id = NULL WHERE id = $1", &[&slot]).await.unwrap();
    let body = site.get(&format!("/s/sidr/director/office/timetables/{draft}?day=7"), &cookie).await.body;
    let warnings = body.split(r#"data-testid="tt-warnings""#).nth(1).expect("a warning").split("</section>").next().unwrap();
    assert!(warnings.contains(&format!("slot={slot}#slot-sheet")) && warnings.contains("الأولى أ"), "{warnings}");
}

/// 066 FR-037 to FR-040: a copy with its lesson hours changed once, one line put back, and nobody else told.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hours_of_a_draft_change_at_once_and_one_line_goes_back() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let (draft, slot) = draft_in_sidr(&site).await;
    // A neighbour that touches the first hour, and a lesson that matches no hour.
    for (start, end) in [("09:00", "10:00"), ("13:10", "13:55")] {
        o.execute(
            &format!(
                "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by) \
                 VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 7, '{start}', '{end}', $4, $4)"
            ),
            &[&ids::SIDR, &draft, &gid::SIDR_FIRST_A, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    }
    let times = async || -> String {
        o.query_one(
            "SELECT string_agg(to_char(start_time, 'HH24:MI') || '-' || to_char(end_time, 'HH24:MI'), ',' ORDER BY start_time) FROM timetable_slots WHERE timetable_id = $1 AND removed_at IS NULL",
            &[&draft],
        )
        .await
        .unwrap()
        .get(0)
    };
    let sent = async || -> i64 { o.query_one("SELECT count(*) FROM inbox_alert_intents", &[]).await.unwrap().get(0) };
    let before = sent().await;
    let at = |h, m| chrono::NaiveTime::from_hms_opt(h, m, 0).unwrap();
    // The two hours move later together: the second takes a place the first still holds until the statement ends.
    let hours = [
        db::timetable::slots::HourChange { was: (at(8, 0), at(9, 0)), now: (at(9, 0), at(9, 45)) },
        db::timetable::slots::HourChange { was: (at(9, 0), at(10, 0)), now: (at(9, 45), at(10, 30)) },
    ];
    let mut app = site.db.app().await;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let req = site.db.act_as(&mut app, director).await;
    assert_eq!(db::timetable::slots::change_hours(&req, draft, &hours).await.unwrap(), 2);
    let row = db::timetable::versions::get(&req.tx, draft).await.unwrap().unwrap();
    req.commit().await.unwrap();
    assert_eq!(times().await, "09:00-09:45,09:45-10:30,13:10-13:55");

    let req = site.db.act_as(&mut app, director).await;
    let key: Uuid = req.tx.query_one("SELECT slot_key FROM timetable_slots WHERE id = $1", &[&slot]).await.unwrap().get(0);
    db::timetable::slots::reset(&req, row.id, key, None, new_id()).await.unwrap();
    req.commit().await.unwrap();
    assert_eq!(times().await, "09:45-10:30,13:10-13:55", "a line the draft added is removed");
    assert_eq!(sent().await, before);
}
