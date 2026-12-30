//! Feature 061 over HTTP: the office puts a teacher on paper, prints the week's attendance sheet,
//! types it in the teacher's name after a review, and opens it from its code. Nobody else does.
//!
//! The database suite skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::seed::scheduling::staff::ids as staff;
use access_tests::seed::scheduling::groups::ids as gid;
use access_tests::seed::students::ids as sids;
use access_tests::{TestDb, new_id};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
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

struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string())).map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let app = router(Config::default()).layer(axum::Extension(Db::new(TestSource(db.clone())))).layer(axum::Extension(services));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).body(Body::empty()).unwrap()).await
    }

    async fn get_fragment(&self, uri: &str, cookie: &str) -> Reply {
        self.send(Request::builder().uri(uri).header("cookie", cookie).header("hx-request", "true").body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
        self.send(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }

    async fn token_for(&self, membership: Uuid) -> String {
        let token = Token::generate();
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
                   FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
                &[&membership, &token.hash().to_vec()],
            )
            .await
            .unwrap();
        token.encode()
    }

    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
    }

    /// A membership of `role` in Sidr for the matrix (the fixtures hold no finance officer or student).
    async fn member(&self, role: &str, email: &str) -> Uuid {
        let (account, person, membership) = (new_id(), new_id(), new_id());
        let o = &self.db.owner;
        o.execute("INSERT INTO accounts (id, email) VALUES ($1, $2::text::citext)", &[&account, &email]).await.unwrap();
        db::persons::insert_person(o, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some("عضو"), name_latin: None, email: None }).await.unwrap();
        o.execute(
            "INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::role, 'active', DATE '2025-09-01', $6)",
            &[&membership, &ids::SIDR, &person, &account, &role, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
        membership
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}


/// The value of the first `name="{name}" value="…"` of a page.
fn field(body: &str, name: &str) -> String {
    let at = body.find(&format!("name=\"{name}\" value=\"")).unwrap_or_else(|| panic!("no {name} in {body}"));
    body[at..].split('"').nth(3).unwrap().to_string()
}

#[tokio::test]
async fn a_printed_sheet_is_typed_in_the_teachers_name_and_alerts_only_on_the_day() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let base = "/s/sidr/director/office/sheets";
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '00:00', TIME '00:30', $5, 'scheduled', 'one_off')",
        &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &staff::STAFF_SIDR_AMINA],
    )
    .await
    .unwrap();
    let person: Uuid = o.query_one("SELECT person_id FROM staff WHERE id = $1", &[&staff::STAFF_SIDR_AMINA]).await.unwrap().get(0);

    assert_eq!(site.get(base, &teacher).await.status, StatusCode::FORBIDDEN);
    let on = site.form(&format!("{base}/work"), &director, &[("person", &person.to_string()), ("paper", "1")]).await;
    assert_eq!(on.status, StatusCode::SEE_OTHER, "{}", on.body);

    // 061 FR-004: a school with a teacher on paper has the menu entry; FR-001, FR-009: the teacher's page has
    // the way of working and their sheets, and comes back to itself.
    let home = site.get("/s/sidr/director/", &director).await;
    assert!(home.body.contains(&format!("href=\"{base}\"")), "{}", home.body);
    let teacher_page = format!("/s/sidr/director/office/staff/{}", staff::STAFF_SIDR_AMINA);
    let record = site.get(&teacher_page, &director).await;
    assert!(record.body.contains(&format!("{base}?teacher={}#print", staff::STAFF_SIDR_AMINA)), "{}", record.body);
    let fields = [("person", person.to_string()), ("paper", "1".into()), ("back", "staff".into()), ("staff", staff::STAFF_SIDR_AMINA.to_string())];
    let fields: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
    assert_eq!(site.form(&format!("{base}/work"), &director, &fields).await.header("location"), teacher_page);

    let staff_id = staff::STAFF_SIDR_AMINA.to_string();
    let week = today.to_string();
    let fields = [("week", week.as_str()), ("teacher", staff_id.as_str())];
    let printed = site.form(&format!("{base}/print"), &director, &fields).await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    assert!(printed.body.starts_with("%PDF-fake") && printed.body.contains("data:image/svg+xml"));
    // Printing again shows the same sheet, under the same number.
    assert_eq!(site.form(&format!("{base}/print"), &director, &fields).await.status, StatusCode::OK);
    let row = o.query_one("SELECT id, number, (SELECT count(*) FROM paper_sheets) FROM paper_sheets", &[]).await.unwrap();
    let (sheet, number, count): (Uuid, i32, i64) = (row.get(0), row.get(1), row.get(2));
    assert_eq!((number, count), (1, 1));

    let page = site.get(&format!("{base}/{sheet}"), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    let batch = field(&page.body, &format!("batch_{session}"));
    let pupil = field(&page.body, &format!("pupil_{session}"));
    let (day, batch_key, taken, pupils, mark) =
        (session.to_string(), format!("batch_{session}"), format!("taken_{session}"), format!("pupil_{session}"), format!("mark_{session}_{pupil}"));
    let mut typed = vec![("day", day.as_str()), (batch_key.as_str(), batch.as_str()), (pupils.as_str(), pupil.as_str()), (mark.as_str(), "absent")];
    let enter = format!("{base}/{sheet}/enter");
    // The last row not crossed: nothing is assumed about who was present.
    let refused = site.form(&enter, &director, &typed).await;
    assert!(refused.body.contains("سجّلتُ حضور هذه الحصة"), "{}", refused.body);
    typed.push((taken.as_str(), "1"));
    let review = site.form(&enter, &director, &typed).await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.body);
    assert!(review.body.contains("name=\"confirm\""), "{}", review.body);
    let count_registers = "SELECT count(*) FROM registers WHERE session_id = $1";
    assert_eq!(o.query_one(count_registers, &[&session]).await.unwrap().get::<_, i64>(0), 0, "the review writes nothing");

    typed.push(("confirm", "1"));
    let sent = site.form(&enter, &director, &typed).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    let register = o.query_one("SELECT sheet_id, quiet FROM registers WHERE session_id = $1", &[&session]).await.unwrap();
    assert_eq!((register.get::<_, Option<Uuid>>(0), register.get::<_, bool>(1)), (Some(sheet), false));
    let again = site.form(&enter, &director, &typed).await;
    assert_eq!(again.status, StatusCode::OK, "a sent day is refused: {}", again.body);

    // Checking in: a typed number, then undo (research R18).
    let number = number.to_string();
    let pile = format!("{base}/check-in");
    let taken_in = site.form(&pile, &director, &[("sheet", number.as_str())]).await;
    assert_eq!(taken_in.status, StatusCode::OK, "{}", taken_in.body);
    let events = "SELECT count(*) FROM paper_sheet_events WHERE kind = $1";
    let count = |kind: &'static str| async move { o.query_one(events, &[&kind]).await.unwrap().get::<_, i64>(0) };
    // Entered in full: nothing to check in.
    assert_eq!(count("returned").await, 0);

    // The code opens the sheet for the office, and nothing else.
    let code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Sheet { id: sheet, layout: 1, page: 1 });
    let opened = site.get(&format!("/p/{code}"), &director).await;
    assert_eq!(opened.status, StatusCode::SEE_OTHER);
    assert_eq!(opened.header("location"), format!("{base}/{sheet}"));
    assert_eq!(site.get(&format!("/p/{code}"), &teacher).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("/p/{code}"), "").await.header("location"), "/sign-in");
}

#[tokio::test]
async fn the_apps_check_a_sheet_in_and_send_a_day_and_only_the_office_may() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.token_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let api = format!("/api/v1/m/{}", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '00:00', TIME '00:30', $5, 'scheduled', 'one_off')",
        &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &staff::STAFF_SIDR_AMINA],
    )
    .await
    .unwrap();
    let json = |method: Method, uri: String, token: &str, body: serde_json::Value| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let parsed = |reply: &Reply| serde_json::from_str::<serde_json::Value>(&reply.body).unwrap_or_default();

    let work = format!("{api}/staff/{}/work", staff::STAFF_SIDR_AMINA);
    let on = site.send(json(Method::PUT, work, &director, serde_json::json!({ "on_paper": true }))).await;
    assert_eq!(on.status, StatusCode::NO_CONTENT, "{}", on.body);
    let week = serde_json::json!({ "week": today.to_string(), "parts": ["attendance"] });
    let counted = site.send(json(Method::POST, format!("{api}/paper/print/preview"), &director, week.clone())).await;
    assert_eq!(parsed(&counted)["pages"], 2, "25 pupils: {}", counted.body);
    let printed = site.send(json(Method::POST, format!("{api}/paper/print"), &director, week)).await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    let listed = site.send(json(Method::GET, format!("{api}/paper/sheets"), &director, serde_json::Value::Null)).await;
    let sheet = parsed(&listed)["items"][0]["id"].as_str().unwrap().to_string();

    // A teacher learns nothing, whatever they call.
    let theirs = format!("/api/v1/m/{}", sids::MEMBERSHIP_SIDR_TEACHER2);
    for request in [
        json(Method::GET, format!("{theirs}/paper/sheets/{sheet}"), &teacher, serde_json::Value::Null),
        json(Method::POST, format!("{theirs}/paper/check-in"), &teacher, serde_json::json!({ "number": 1 })),
    ] {
        assert_eq!(site.send(request).await.status, StatusCode::NOT_FOUND);
    }

    // The link a phone reads opens today's column.
    let code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Sheet { id: sheet.parse().unwrap(), layout: 1, page: 1 });
    let link = format!("http://localhost:8787/p/{code}");
    let resolved = site.send(json(Method::POST, format!("{api}/paper/sheets/resolve"), &director, serde_json::json!({ "code": link }))).await;
    assert_eq!(parsed(&resolved)["session_id"], session.to_string(), "{}", resolved.body);
    let unknown = site.send(json(Method::POST, format!("{api}/paper/sheets/resolve"), &director, serde_json::json!({ "number": 99 }))).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);

    let take_in = |body: serde_json::Value| json(Method::POST, format!("{api}/paper/check-in"), &director, body);
    for _ in 0..2 {
        let one_page = site.send(take_in(serde_json::json!({ "code": link }))).await;
        let body = parsed(&one_page);
        assert_eq!((body["returned"].as_i64(), &body["missing_pages"]), (Some(0), &serde_json::json!([2])), "{}", one_page.body);
    }
    // A number stands for every page.
    let whole = site.send(take_in(serde_json::json!({ "number": 1 }))).await;
    let body = parsed(&whole);
    assert_eq!((body["returned"].as_i64(), body["expected"].as_i64(), body["sheet"]["state"].as_str()), (Some(1), Some(1), Some("returned")), "{}", whole.body);
    let returned: i64 = o.query_one("SELECT count(*) FROM paper_sheet_events WHERE kind = 'returned'", &[]).await.unwrap().get(0);
    assert_eq!(returned, 2, "one event a page, however often it is scanned");
    let undone = site.send(json(Method::POST, format!("{api}/paper/sheets/{sheet}/undo-return"), &director, serde_json::Value::Null)).await;
    assert_ne!(parsed(&undone)["state"], "returned", "{}", undone.body);

    let entry = site.send(json(Method::GET, format!("{api}/paper/sheets/{sheet}"), &director, serde_json::Value::Null)).await;
    let entry = parsed(&entry);
    let pupil = entry["sessions"][0]["students"][0].as_str().unwrap().to_string();
    let send = |taken: bool, preview: bool, batch: Uuid| {
        json(
            Method::POST,
            format!("{api}/paper/sheets/{sheet}/attendance"),
            &director,
            serde_json::json!({ "batch_id": batch, "session_id": session, "taken": taken, "preview": preview, "exceptions": [{ "student_id": pupil, "mark": "late" }] }),
        )
    };
    let batch = new_id();
    assert_eq!(site.send(send(false, false, batch)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let preview = site.send(send(true, true, batch)).await;
    assert_eq!(parsed(&preview)["sent"], false, "{}", preview.body);
    let registers: i64 = o.query_one("SELECT count(*) FROM registers", &[]).await.unwrap().get(0);
    assert_eq!(registers, 0, "a preview writes nothing");
    let sent = site.send(send(true, false, batch)).await;
    assert_eq!(parsed(&sent)["sent"], true, "{}", sent.body);
}

/// US3 and US4: the start sheet sets the units, the recitation sheet then proposes passages, and what is
/// typed from it is the teacher's, once however often it is posted.
#[tokio::test]
async fn memorisation_sheets_set_units_and_record_recitations() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let base = "/s/sidr/director/office/sheets";
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '00:00', TIME '00:30', $5, 'scheduled', 'one_off')",
        &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &staff::STAFF_SIDR_AMINA],
    )
    .await
    .unwrap();
    let person: Uuid = o.query_one("SELECT person_id FROM staff WHERE id = $1", &[&staff::STAFF_SIDR_AMINA]).await.unwrap().get(0);
    site.form(&format!("{base}/work"), &director, &[("person", &person.to_string()), ("paper", "1")]).await;
    let (staff_id, week, group) = (staff::STAFF_SIDR_AMINA.to_string(), today.to_string(), gid::SIDR_FIRST_A.to_string());
    let print = [("week", week.as_str()), ("teacher", staff_id.as_str()), ("memorise", group.as_str())];
    assert_eq!(site.form(&format!("{base}/print"), &director, &print).await.status, StatusCode::OK);
    let newest = async |kind: &str| -> Uuid {
        o.query_one("SELECT id FROM paper_sheets WHERE kind = $1 ORDER BY number DESC LIMIT 1", &[&kind]).await.unwrap().get(0)
    };
    let count = async |sql: &str| -> i64 { o.query_one(sql, &[]).await.unwrap().get(0) };

    // Nobody has a unit: a start sheet, and a recitation sheet that proposes nothing.
    let (start, recitation) = (newest("start").await, newest("recitation").await);
    let page = site.get(&format!("{base}/{recitation}"), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains("name=\"new_"), "no passage without a unit");

    let page = site.get(&format!("{base}/{start}"), &director).await;
    let pupil = page.body.split("name=\"unit_").nth(1).unwrap().split('"').next().unwrap().to_string();
    let batch = field(&page.body, "batch");
    let (surah, verse) = (format!("surah_{pupil}"), format!("verse_{pupil}"));
    let page_unit = domain::progress::Unit::Page.number().to_string();
    let typed = [("batch", batch.as_str()), ("all_unit", page_unit.as_str()), (surah.as_str(), "78"), (verse.as_str(), "1")];
    let saved = site.form(&format!("{base}/{start}/enter"), &director, &typed).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    assert_eq!(count("SELECT count(*) FROM progress_preferences WHERE sheet_id IS NOT NULL").await, 25);

    // Printed again: a new copy that proposes where the pupil starts. The first copy is not retired (FR-052).
    let first_copy = recitation;
    assert_eq!(site.form(&format!("{base}/print"), &director, &print).await.status, StatusCode::OK);
    let recitation = newest("recitation").await;
    let page = site.get(&format!("{base}/{recitation}"), &director).await;
    assert!(page.body.contains(&format!("name=\"new_{pupil}\"")), "{}", page.body);
    let batch = field(&page.body, "batch");
    let (new, mark, repeat) = (format!("new_{pupil}"), format!("newmark_{pupil}"), format!("repeat_{pupil}"));
    let enter = format!("{base}/{recitation}/enter");

    let refused = site.form(&enter, &director, &[("batch", &batch), (&new, "mastered"), (&mark, "25")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    assert!(refused.body.contains("value=\"25\""), "what was typed stays");
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 0);

    // The apps read the same rows and are refused the same way.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let api = format!("/api/v1/m/{}/paper/sheets/{recitation}", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let call = |method: Method, body: serde_json::Value| {
        Request::builder()
            .method(method)
            .uri(&api)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let entry = site.send(call(Method::GET, serde_json::Value::Null)).await;
    assert!(entry.body.contains("\"suggested\"") && entry.body.contains("\"mastered\""), "{}", entry.body);
    let wrong = serde_json::json!({ "batch_id": new_id(), "rows": [{ "student_id": pupil, "new": { "mark": 25 } }] });
    let refused = site.send(call(Method::PUT, wrong)).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 0);

    let typed = [("batch", batch.as_str()), (new.as_str(), "mastered"), (repeat.as_str(), "10"), ("keep", "1")];
    for _ in 0..2 {
        let saved = site.form(&enter, &director, &typed).await;
        assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    }
    let row = o.query_one("SELECT count(*), min(mark)::int, min(target)::int, min(grade_word), bool_and(sheet_id = $1) FROM progress_lessons", &[&recitation]).await.unwrap();
    assert_eq!(
        (row.get::<_, i64>(0), row.get::<_, i32>(1), row.get::<_, i32>(2), row.get::<_, &str>(3), row.get::<_, bool>(4)),
        (1, 20, 10, "mastered", true)
    );

    // What was entered from one copy counts for the other: the lesson is not recorded twice.
    assert_ne!(first_copy, recitation);
    let other = site.get(&format!("{base}/{first_copy}"), &director).await;
    assert_eq!(other.status, StatusCode::OK, "{}", other.body);
    let batch = new_id().to_string();
    let again = site.form(&format!("{base}/{first_copy}/enter"), &director, &[("batch", batch.as_str()), (new.as_str(), "mastered")]).await;
    assert_ne!(again.status, StatusCode::SEE_OTHER, "{}", again.body);
    assert_eq!(count("SELECT count(*) FROM progress_lessons").await, 1);
}

/// US6: a slip typed by the director is the teacher's note; nobody else may name a writer.
#[tokio::test]
async fn a_slip_is_the_teachers_note() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let base = "/s/sidr/director/office/sheets";
    let row = o.query_one("SELECT person_id FROM staff WHERE id = $1", &[&staff::STAFF_SIDR_AMINA]).await.unwrap();
    let person: Uuid = row.get(0);
    site.form(&format!("{base}/work"), &director, &[("person", &person.to_string()), ("paper", "1")]).await;
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let staff_id = staff::STAFF_SIDR_AMINA.to_string();
    let week = today.to_string();
    let printed = site.form(&format!("{base}/print"), &director, &[("week", &week), ("teacher", &staff_id), ("slips", "1"), ("requests", "1")]).await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);
    assert!(printed.body.contains("ملاحظة سلوك") && printed.body.contains("طلب إلى الإدارة"), "{}", printed.body);

    // The code on a slip opens the form with the teacher chosen.
    let code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Form { staff: staff::STAFF_SIDR_AMINA, form: 1 });
    let opened = site.get(&format!("/p/{code}"), &director).await;
    assert_eq!(opened.header("location"), format!("{base}/form?staff={staff_id}&form=1"), "{}", opened.body);
    let page = site.get(&format!("{base}/form?staff={staff_id}&form=1"), &director).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("name=\"written_by\""), "{}", page.body);

    let pupil: Uuid = o
        .query_one("SELECT student_id FROM group_enrolments WHERE group_id = $1 AND ends_on IS NULL LIMIT 1", &[&gid::SIDR_FIRST_A])
        .await
        .unwrap()
        .get(0);
    let sent = format!("{pupil}:{}", new_id());
    let writer = person.to_string();
    let fields = [("pupil", sent.as_str()), ("kind", "praise"), ("motive", "praise.tidy"), ("audience", "direction"), ("written_by", writer.as_str())];
    let refused = site.form("/s/sidr/teacher/behaviour-notes", &teacher, &fields).await;
    assert_ne!(refused.status, StatusCode::SEE_OTHER, "{}", refused.body);
    let saved = site.form("/s/sidr/director/behaviour-notes", &director, &fields).await;
    assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    let note = o.query_one("SELECT written_by, author_role::text FROM behaviour_notes", &[]).await.unwrap();
    assert_eq!((note.get::<_, Option<Uuid>>(0), note.get::<_, &str>(1)), (Some(person), "director"));
}
