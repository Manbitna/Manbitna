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
    assert!(record.body.contains(&format!("action=\"{base}/print\"")) && record.body.contains("data-testid=\"staff-print-form\""), "{}", record.body);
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
    let landed = site.get(&format!("{base}/form?staff={staff_id}&form=1"), &director).await;
    assert_eq!(landed.header("location"), format!("{base}?slip=1&staff={staff_id}"), "{}", landed.body);
    let page = site.get(&format!("{base}?slip=1&staff={staff_id}"), &director).await;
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

/// 060 Phase 1: resolve returns layout/page/entry/replacement/form metadata, enforces access boundaries,
/// and records `from_photo` for office provenance only.
#[tokio::test]
async fn photo_reading_resolve_provenance_and_negative_access() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let director_cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let admin = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let teacher = site.token_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let guardian = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let finance_m = site.member("finance_officer", "finance-060@example.test").await;
    let finance = site.token_for(finance_m).await;
    let student_m = site.member("student", "student-060@example.test").await;
    let student = site.token_for(student_m).await;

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
    assert_eq!(site.send(json(Method::PUT, work, &director, serde_json::json!({ "on_paper": true }))).await.status, StatusCode::NO_CONTENT);
    let week = serde_json::json!({ "week": today.to_string(), "parts": ["attendance"] });
    assert_eq!(site.send(json(Method::POST, format!("{api}/paper/print"), &director, week)).await.status, StatusCode::OK);
    let listed = site.send(json(Method::GET, format!("{api}/paper/sheets"), &director, serde_json::Value::Null)).await;
    let sheet: Uuid = parsed(&listed)["items"][0]["id"].as_str().unwrap().parse().unwrap();

    // Resolve with include_entry returns page, layout, pages, page_size, and printed_students.
    let sheet_code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Sheet { id: sheet, layout: 1, page: 1 });
    let sheet_link = format!("http://localhost:8787/p/{sheet_code}");
    let resolved = site
        .send(json(Method::POST, format!("{api}/paper/sheets/resolve"), &director, serde_json::json!({ "code": sheet_link, "include_entry": true })))
        .await;
    assert_eq!(resolved.status, StatusCode::OK, "{}", resolved.body);
    let rb = parsed(&resolved);
    assert_eq!(rb["page"].as_i64(), Some(1));
    assert_eq!(rb["sheet"]["layout"].as_i64(), Some(1));
    assert_eq!(rb["sheet"]["pages"].as_i64(), Some(2));
    assert_eq!(rb["entry"]["page_size"].as_i64(), Some(20));
    let printed_students = rb["entry"]["printed_students"].as_array().unwrap();
    assert_eq!(printed_students.len(), 25);

    // Foreign-school code answers 404.
    let foreign_code = app::paper::code::payload("fictional-check-in-secret", ids::NOUR, app::paper::code::Target::Sheet { id: sheet, layout: 1, page: 1 });
    let foreign = site
        .send(json(Method::POST, format!("{api}/paper/sheets/resolve"), &director, serde_json::json!({ "code": format!("http://localhost:8787/p/{foreign_code}") })))
        .await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);

    // Teacher, guardian, finance, and student all get 404.
    for (m, tok) in [
        (sids::MEMBERSHIP_SIDR_TEACHER2, &teacher),
        (ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, &guardian),
        (finance_m, &finance),
        (student_m, &student),
    ] {
        let base = format!("/api/v1/m/{m}");
        assert_eq!(
            site.send(json(Method::POST, format!("{base}/paper/sheets/resolve"), tok, serde_json::json!({ "code": sheet_link }))).await.status,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            site.send(json(
                Method::POST,
                format!("{base}/paper/sheets/{sheet}/attendance"),
                tok,
                serde_json::json!({ "batch_id": new_id(), "session_id": session, "taken": true, "from_photo": true, "exceptions": [] }),
            ))
            .await
            .status,
            StatusCode::NOT_FOUND
        );
    }

    // Form codes: behaviour slip is director-only; request is open to admin too.
    let slip_code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Form { staff: staff::STAFF_SIDR_AMINA, form: 1 });
    let req_code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Form { staff: staff::STAFF_SIDR_AMINA, form: 2 });
    let admin_api = format!("/api/v1/m/{}", ids::MEMBERSHIP_SIDR_YUSUF);
    let dir_slip = site.send(json(Method::POST, format!("{api}/paper/sheets/resolve"), &director, serde_json::json!({ "code": format!("http://localhost:8787/p/{slip_code}") }))).await;
    assert_eq!(dir_slip.status, StatusCode::OK, "{}", dir_slip.body);
    assert_eq!(parsed(&dir_slip)["form"]["kind"].as_str(), Some("behaviour_slip"));
    assert_eq!(parsed(&dir_slip)["form"]["staff_id"].as_str(), Some(staff::STAFF_SIDR_AMINA.to_string().as_str()));

    let adm_slip = site.send(json(Method::POST, format!("{admin_api}/paper/sheets/resolve"), &admin, serde_json::json!({ "code": format!("http://localhost:8787/p/{slip_code}") }))).await;
    assert_eq!(adm_slip.status, StatusCode::NOT_FOUND, "admin must not resolve behaviour slip");

    let adm_req = site.send(json(Method::POST, format!("{admin_api}/paper/sheets/resolve"), &admin, serde_json::json!({ "code": format!("http://localhost:8787/p/{req_code}") }))).await;
    assert_eq!(adm_req.status, StatusCode::OK, "{}", adm_req.body);
    assert_eq!(parsed(&adm_req)["form"]["kind"].as_str(), Some("request"));

    // Submit the sheet with from_photo = true, check DB, audit, and office web source line.
    let entry_res = site.send(json(Method::GET, format!("{api}/paper/sheets/{sheet}"), &director, serde_json::Value::Null)).await;
    let pupil = parsed(&entry_res)["sessions"][0]["students"][0].as_str().unwrap().to_string();
    let send = site
        .send(json(
            Method::POST,
            format!("{api}/paper/sheets/{sheet}/attendance"),
            &director,
            serde_json::json!({ "batch_id": new_id(), "session_id": session, "taken": true, "from_photo": true, "exceptions": [{ "student_id": pupil, "mark": "absent" }] }),
        ))
        .await;
    assert_eq!(send.status, StatusCode::OK, "{}", send.body);
    let sb = parsed(&send);
    assert_eq!((sb["sent"].as_bool(), sb["from_photo"].as_bool()), (Some(true), Some(true)));
    assert!(!sb["source_label"].as_str().unwrap_or_default().is_empty());

    let reg_row = o.query_one("SELECT sheet_id, from_photo FROM registers WHERE session_id = $1", &[&session]).await.unwrap();
    assert_eq!((reg_row.get::<_, Option<Uuid>>(0), reg_row.get::<_, bool>(1)), (Some(sheet), true));
    let ev_photo: bool = o.query_one("SELECT from_photo FROM paper_sheet_events WHERE sheet_id = $1 AND kind = 'entered' LIMIT 1", &[&sheet]).await.unwrap().get(0);
    assert!(ev_photo);
    let audit_val: serde_json::Value = o.query_one("SELECT changes FROM audit_events WHERE action = 'paper_entered' AND entity_id = $1 ORDER BY occurred_at DESC LIMIT 1", &[&sheet]).await.unwrap().get(0);
    assert_eq!(audit_val["from_photo"][1], serde_json::json!(true));

    // Office web register page shows the photo source line.
    let reg_page = site.get(&format!("/s/sidr/director/sessions/{session}/register"), &director_cookie).await;
    assert_eq!(reg_page.status, StatusCode::OK, "{}", reg_page.body);
    assert!(reg_page.body.contains("data-testid=\"register-source\""), "{}", reg_page.body);
    assert!(reg_page.body.contains("قُرئت من صورة وأكّدها"), "{}", reg_page.body);
}

/// 060 Phase 1: PUT /paper/sheets/{id} with from_photo = true writes from_photo on progress tables and events.
#[tokio::test]
async fn memorisation_save_records_from_photo() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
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
    let json = |method: Method, uri: String, body: serde_json::Value| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {director}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let parsed = |reply: &Reply| serde_json::from_str::<serde_json::Value>(&reply.body).unwrap_or_default();

    site.send(json(Method::PUT, format!("{api}/staff/{}/work", staff::STAFF_SIDR_AMINA), serde_json::json!({ "on_paper": true }))).await;
    let director_cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (staff_id, week, group) = (staff::STAFF_SIDR_AMINA.to_string(), today.to_string(), gid::SIDR_FIRST_A.to_string());
    let printed = site
        .form("/s/sidr/director/office/sheets/print", &director_cookie, &[("week", &week), ("teacher", &staff_id), ("memorise", &group)])
        .await;
    assert_eq!(printed.status, StatusCode::OK, "{}", printed.body);

    let start_id: Uuid = o.query_one("SELECT id FROM paper_sheets WHERE kind = 'start' ORDER BY number DESC LIMIT 1", &[]).await.unwrap().get(0);
    let start_entry = parsed(&site.send(json(Method::GET, format!("{api}/paper/sheets/{start_id}"), serde_json::Value::Null)).await);
    let pupil = start_entry["printed_students"][0].as_str().unwrap().to_string();
    let saved = site
        .send(json(
            Method::PUT,
            format!("{api}/paper/sheets/{start_id}"),
            serde_json::json!({
                "batch_id": new_id(),
                "from_photo": true,
                "rows": [{ "student_id": pupil, "unit": { "unit": "page" }, "start": { "surah": 78, "verse": 1 } }],
            }),
        ))
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body);
    let pref_photo: bool = o.query_one("SELECT from_photo FROM progress_preferences WHERE sheet_id = $1 LIMIT 1", &[&start_id]).await.unwrap().get(0);
    assert!(pref_photo);
    let ev_photo: bool = o.query_one("SELECT from_photo FROM paper_sheet_events WHERE sheet_id = $1 AND kind = 'entered' LIMIT 1", &[&start_id]).await.unwrap().get(0);
    assert!(ev_photo);
}

/// 061 Phase 5: choices settings, exercises, end-of-term and availability sheets over API and web.
#[tokio::test]
async fn paper_phase5_choices_exercises_term_and_availability() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let api = format!("/api/v1/m/{}", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let req_json = |method: Method, uri: String, tok: &str, body: serde_json::Value| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {tok}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let parsed = |reply: &Reply| serde_json::from_str::<serde_json::Value>(&reply.body).unwrap_or_default();

    // Non-office teacher gets 404 on choices.
    assert_eq!(site.send(req_json(Method::GET, format!("{api}/paper/choices"), &teacher, serde_json::Value::Null)).await.status, StatusCode::NOT_FOUND);

    // Choices GET/PUT + validation.
    let initial = parsed(&site.send(req_json(Method::GET, format!("{api}/paper/choices"), &director, serde_json::Value::Null)).await);
    assert_eq!(initial["labels"].as_array().unwrap().len(), 9);
    let bad = site.send(req_json(Method::PUT, format!("{api}/paper/choices"), &director, serde_json::json!({ "labels": ["واحد"] }))).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let labels = ["المثابرة", "المشاركة", "التحسّن", "الانتباه", "المراجعة", "ترتيب الكراس", "مراجعة يومية", "قراءة", "تكرار الحفظ"];
    let put = site.send(req_json(Method::PUT, format!("{api}/paper/choices"), &director, serde_json::json!({ "labels": labels }))).await;
    assert_eq!(put.status, StatusCode::NO_CONTENT);
    let after = parsed(&site.send(req_json(Method::GET, format!("{api}/paper/choices"), &director, serde_json::Value::Null)).await);
    assert_eq!(after["labels"][0], "المثابرة");

    // Put Amina on paper, ensure a session exists today, and print exercises + term + availability.
    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '08:00', TIME '09:00', $5, 'scheduled', 'one_off')",
        &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &staff::STAFF_SIDR_AMINA],
    )
    .await
    .unwrap();
    site.send(req_json(Method::PUT, format!("{api}/staff/{}/work", staff::STAFF_SIDR_AMINA), &director, serde_json::json!({ "on_paper": true }))).await;
    let print_res = site
        .send(req_json(
            Method::POST,
            format!("{api}/paper/print"),
            &director,
            serde_json::json!({
                "week": today.to_string(),
                "staff_ids": [staff::STAFF_SIDR_AMINA],
                "parts": ["attendance", "exercises", "term", "availability"],
            }),
        ))
        .await;
    assert_eq!(print_res.status, StatusCode::OK, "{}", print_res.body);

    // Save exercises sheet with one new handwritten exercise.
    let ex_sheet: Uuid = o.query_one("SELECT id FROM paper_sheets WHERE kind = 'exercises' ORDER BY number DESC LIMIT 1", &[]).await.unwrap().get(0);
    let ex_entry = parsed(&site.send(req_json(Method::GET, format!("{api}/paper/sheets/{ex_sheet}"), &director, serde_json::Value::Null)).await);
    assert_eq!(ex_entry["sheet"]["kind"], "exercises");
    let ex_save = site
        .send(req_json(
            Method::PUT,
            format!("{api}/paper/sheets/{ex_sheet}"),
            &director,
            serde_json::json!({
                "batch_id": new_id(),
                "from_photo": true,
                "rows": [],
                "new_exercises": [{ "title": "حفظ السورة", "subject": "قرآن", "due": today.to_string() }],
            }),
        ))
        .await;
    assert_eq!(ex_save.status, StatusCode::OK, "{}", ex_save.body);
    let created_ex: i64 = o.query_one("SELECT count(*) FROM progress_exercises WHERE sheet_id = $1 AND from_photo", &[&ex_sheet]).await.unwrap().get(0);
    assert_eq!(created_ex, 1);

    // Save end-of-term sheet: overflow refused with 422, valid composed note saved.
    let tm_sheet: Uuid = o.query_one("SELECT id FROM paper_sheets WHERE kind = 'term' ORDER BY number DESC LIMIT 1", &[]).await.unwrap().get(0);
    let tm_entry = parsed(&site.send(req_json(Method::GET, format!("{api}/paper/sheets/{tm_sheet}"), &director, serde_json::Value::Null)).await);
    let pupil = tm_entry["printed_students"][0].as_str().unwrap().to_string();
    let too_long = site
        .send(req_json(
            Method::PUT,
            format!("{api}/paper/sheets/{tm_sheet}"),
            &director,
            serde_json::json!({
                "batch_id": new_id(),
                "rows": [{ "student_id": pupil, "choices": [0], "feedback": "م".repeat(280), "home_activity": "" }],
            }),
        ))
        .await;
    assert_eq!(too_long.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", too_long.body);
    let tm_save = site
        .send(req_json(
            Method::PUT,
            format!("{api}/paper/sheets/{tm_sheet}"),
            &director,
            serde_json::json!({
                "batch_id": new_id(),
                "rows": [{ "student_id": pupil, "choices": [0, 3, 7], "feedback": "مستوى جيد", "home_activity": "", "goal_new": 3, "goal_review": 6 }],
            }),
        ))
        .await;
    assert_eq!(tm_save.status, StatusCode::OK, "{}", tm_save.body);
    let note_row = o.query_one("SELECT feedback, home_activity FROM progress_notes WHERE sheet_id = $1 LIMIT 1", &[&tm_sheet]).await.unwrap();
    assert!(note_row.get::<_, String>(0).contains("المثابرة"));
    assert_eq!(note_row.get::<_, String>(1), "قراءة");

    // Save availability sheet.
    let av_sheet: Uuid = o.query_one("SELECT id FROM paper_sheets WHERE kind = 'availability' ORDER BY number DESC LIMIT 1", &[]).await.unwrap().get(0);
    let av_save = site
        .send(req_json(
            Method::PUT,
            format!("{api}/paper/sheets/{av_sheet}"),
            &director,
            serde_json::json!({
                "batch_id": new_id(),
                "windows": [{ "weekday": 7, "start": "08:00", "end": "10:00" }],
            }),
        ))
        .await;
    assert_eq!(av_save.status, StatusCode::OK, "{}", av_save.body);
    let wins: i64 = o.query_one("SELECT count(*) FROM staff_availability WHERE staff_id = $1 AND removed_at IS NULL", &[&staff::STAFF_SIDR_AMINA]).await.unwrap().get(0);
    assert_eq!(wins, 1);
}

/// 063: cookie-authenticated web JSON endpoints reuse 060 logic, enforce access boundaries
/// (including foreign-school `nour` codes), and persist `from_photo` through HTML form submission.
#[tokio::test]
async fn web_photo_reading_routes_provenance_and_school_isolation() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director_cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let admin_cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let teacher_cookie = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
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
    site.form(&format!("{base}/work"), &director_cookie, &[("person", &person.to_string()), ("paper", "1")]).await;
    let staff_id = staff::STAFF_SIDR_AMINA.to_string();
    let week = today.to_string();
    assert_eq!(site.form(&format!("{base}/print"), &director_cookie, &[("week", &week), ("teacher", &staff_id)]).await.status, StatusCode::OK);
    let sheet: Uuid = o.query_one("SELECT id FROM paper_sheets WHERE kind = 'attendance' ORDER BY number DESC LIMIT 1", &[]).await.unwrap().get(0);

    let post_json = |uri: String, cookie: &str, body: serde_json::Value| {
        Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("cookie", cookie)
            .header("sec-fetch-site", "same-origin")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let code = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Sheet { id: sheet, layout: 1, page: 1 });
    let link = format!("http://localhost:8787/p/{code}");

    // Office resolves sheet with include_entry + web entry_url.
    let res = site.send(post_json(format!("{base}/resolve"), &director_cookie, serde_json::json!({ "code": link, "include_entry": true }))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let rb: serde_json::Value = serde_json::from_str(&res.body).unwrap();
    assert_eq!(rb["entry_url"].as_str(), Some(format!("{base}/{sheet}").as_str()));
    assert_eq!(rb["entry"]["page_size"].as_i64(), Some(20));

    // Teacher and foreign-school (`nour`) codes answer 404.
    assert_eq!(site.send(post_json("/s/sidr/teacher/office/sheets/resolve".into(), &teacher_cookie, serde_json::json!({ "code": link }))).await.status, StatusCode::NOT_FOUND);
    let foreign = app::paper::code::payload("fictional-check-in-secret", ids::NOUR, app::paper::code::Target::Sheet { id: sheet, layout: 1, page: 1 });
    assert_eq!(site.send(post_json(format!("{base}/resolve"), &director_cookie, serde_json::json!({ "code": format!("http://localhost:8787/p/{foreign}") }))).await.status, StatusCode::NOT_FOUND);

    // Administrator cannot resolve behaviour slip, but can resolve request form.
    let slip = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Form { staff: staff::STAFF_SIDR_AMINA, form: 1 });
    assert_eq!(site.send(post_json("/s/sidr/administrator/office/sheets/resolve".into(), &admin_cookie, serde_json::json!({ "code": format!("http://localhost:8787/p/{slip}") }))).await.status, StatusCode::NOT_FOUND);
    let req_form = app::paper::code::payload("fictional-check-in-secret", ids::SIDR, app::paper::code::Target::Form { staff: staff::STAFF_SIDR_AMINA, form: 2 });
    assert_eq!(site.send(post_json("/s/sidr/administrator/office/sheets/resolve".into(), &admin_cookie, serde_json::json!({ "code": format!("http://localhost:8787/p/{req_form}") }))).await.status, StatusCode::OK);

    // Entry page and sheets page load only tiny sheet-entry.js lazily and carry form/pile markers.
    let page = site.get(&format!("{base}/{sheet}"), &director_cookie).await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(page.body.contains("/js/sheet-entry.js"));
    assert!(!page.body.contains("/js/sheet-reader.js"));
    assert!(page.body.contains("name=\"from_photo\""));

    assert_eq!(site.get(&format!("{base}/check-in"), &director_cookie).await.header("location"), base);
    let check_in_page = site.get(&format!("{base}"), &director_cookie).await;
    assert_eq!(check_in_page.status, StatusCode::OK);
    assert!(check_in_page.body.contains("data-pile-checkin"));

    // HTML form submit with from_photo=1 persists provenance on register and sheet event.
    let batch = field(&page.body, &format!("batch_{session}"));
    let pupil = field(&page.body, &format!("pupil_{session}"));
    let (day, batch_k, taken_k, pupil_k, mark_k) =
        (session.to_string(), format!("batch_{session}"), format!("taken_{session}"), format!("pupil_{session}"), format!("mark_{session}_{pupil}"));
    let enter = format!("{base}/{sheet}/enter");
    let review = site.form(&enter, &director_cookie, &[("day", &day), (&batch_k, &batch), (taken_k.as_str(), "1"), (&pupil_k, &pupil), (&mark_k, "absent"), ("from_photo", "1")]).await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.body);
    assert!(review.body.contains("name=\"from_photo\" value=\"1\""), "{}", review.body);
    let sent = site.form(&enter, &director_cookie, &[("day", &day), (&batch_k, &batch), (taken_k.as_str(), "1"), (&pupil_k, &pupil), (&mark_k, "absent"), ("from_photo", "1"), ("confirm", "1")]).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    let reg_photo: bool = o.query_one("SELECT from_photo FROM registers WHERE session_id = $1", &[&session]).await.unwrap().get(0);
    assert!(reg_photo, "web HTML confirm with from_photo=1 records provenance");
}

/// 068 US1 to US4: the list's views, search and filters; a print preview that steps weeks and records
/// nothing; the check-in count; and the teachers tab. Nobody but the office, and nothing of another school.
#[tokio::test]
async fn the_sheets_page_lists_previews_counts_and_says_who_works_on_paper() {
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let teacher = site.cookie_for(sids::MEMBERSHIP_SIDR_TEACHER2).await;
    let base = "/s/sidr/director/office/sheets";
    let preview = format!("{base}/print/preview");
    let today: chrono::NaiveDate = o.query_one("SELECT (now() AT TIME ZONE 'Africa/Algiers')::date", &[]).await.unwrap().get(0);
    let teachers_tab = format!("{base}?tab=teachers");

    // Nobody on paper and no sheet: the page says where to start.
    let empty = site.get(base, &director).await;
    assert!(empty.body.contains(&format!("href=\"{teachers_tab}\"")) && !empty.body.contains("data-testid=\"print-open\""), "{}", empty.body);

    let session = new_id();
    o.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, status, source) \
         VALUES ($1, $2, $3, $4, TIME '00:00', TIME '00:30', $5, 'scheduled', 'one_off')",
        &[&session, &ids::SIDR, &gid::SIDR_FIRST_A, &today, &staff::STAFF_SIDR_AMINA],
    )
    .await
    .unwrap();
    let person: Uuid = o.query_one("SELECT person_id FROM staff WHERE id = $1", &[&staff::STAFF_SIDR_AMINA]).await.unwrap().get(0);
    let on = site.form(&format!("{base}/work"), &director, &[("person", &person.to_string()), ("paper", "1")]).await;
    assert_eq!(on.header("location"), teachers_tab, "the change keeps the tab");
    let staff_id = staff::STAFF_SIDR_AMINA.to_string();
    let week = today.to_string();
    let tab = site.get(&teachers_tab, &director).await;
    assert!(tab.body.contains(&format!("id=\"print-{staff_id}\"")), "{}", tab.body);
    assert_eq!(tab.body.matches("data-testid=\"teacher-print\"").count(), 1, "only who works on paper prints");

    // A preview counts and records nothing; stepping moves the week and back.
    let ask = |step: &'static str, week: String| {
        let (site, director, preview, staff_id) = (&site, &director, &preview, &staff_id);
        async move { site.form(preview, director, &[("dialog", "print-dialog"), ("week", &week), ("teacher", staff_id), ("step", step)]).await }
    };
    let now = ask("0", week.clone()).await;
    assert_eq!(now.status, StatusCode::OK, "{}", now.body);
    assert!(now.body.contains("hx-swap-oob") && !now.body.contains("disabled"), "{}", now.body);
    let before = ask("-1", week.clone()).await;
    let earlier = (today - chrono::Days::new(7)).to_string();
    assert_eq!(field(&before.body, "week"), earlier, "{}", before.body);
    // No session that week: she is named as getting no numbered sheet.
    let amina: String = o.query_one("SELECT coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, '') FROM persons p WHERE p.id = $1", &[&person]).await.unwrap().get(0);
    assert!(before.body.contains(&amina), "{}", before.body);
    let finance = site.member("finance_officer", "finance.paper@sidr.example.test").await;
    let finance = site.cookie_for(finance).await;
    assert_eq!(site.form(&preview, &finance, &[("week", &week)]).await.status, StatusCode::FORBIDDEN);
    assert_eq!(field(&ask("1", earlier).await.body, "week"), week);
    // Exercises are made for the ticked classes only, and a class nobody ticked teaches is ignored.
    let class = gid::SIDR_FIRST_A.to_string();
    let chosen = site.form(&preview, &director, &[("week", &week), ("teacher", &staff_id), ("exercises", &class)]).await;
    let unknown = site.form(&preview, &director, &[("week", &week), ("teacher", &staff_id), ("exercises", &new_id().to_string())]).await;
    assert_ne!(chosen.body, now.body, "the class adds pages");
    assert_eq!(unknown.body.contains("disabled"), false, "{}", unknown.body);
    let none = site.form(&preview, &director, &[("dialog", "print-dialog"), ("week", &week)]).await;
    assert!(none.body.contains("disabled") && none.body.contains("role=\"alert\""), "{}", none.body);
    // Another school's teacher is nobody here.
    let foreign = site.form(&preview, &director, &[("week", &week), ("teacher", &new_id().to_string())]).await;
    assert!(foreign.body.contains("disabled"), "{}", foreign.body);
    assert_eq!(site.form(&preview, &teacher, &[("week", &week)]).await.status, StatusCode::FORBIDDEN);
    assert_eq!(o.query_one("SELECT count(*) FROM paper_sheets", &[]).await.unwrap().get::<_, i64>(0), 0, "a preview creates nothing");

    assert_eq!(site.form(&format!("{base}/print"), &director, &[("week", &week), ("teacher", &staff_id)]).await.status, StatusCode::OK);
    let number: i32 = o.query_one("SELECT number FROM paper_sheets", &[]).await.unwrap().get(0);
    let row = format!("data-testid=\"sheet-{number}\"");
    let listed = |query: String| {
        let (site, director) = (&site, &director);
        async move { site.get(&format!("/s/sidr/director/office/sheets{query}"), director).await.body }
    };
    assert!(listed(String::new()).await.contains(&row));
    assert!(!listed("?view=entered".into()).await.contains(&row));
    assert!(listed(format!("?q={number:04}")).await.contains(&row));
    assert!(!listed("?q=zzzz".into()).await.contains(&row));
    assert!(listed(format!("?teacher={staff_id}&kind=attendance")).await.contains(&row));
    assert!(!listed("?kind=term".into()).await.contains(&row));
    assert_eq!(site.get(base, &teacher).await.status, StatusCode::FORBIDDEN);

    // Receiving: the count follows, and undo brings it back; a ticked row does as a typed number.
    let pile = format!("{base}/check-in");
    let page = site.get(base, &director).await;
    assert!(page.body.contains("max=\"1\" value=\"0\""), "{}", page.body);
    let taken = site.form(&pile, &director, &[("sheet", &number.to_string())]).await;
    assert!(taken.body.contains("max=\"1\" value=\"1\"") && taken.body.contains("name=\"undo\""), "{}", taken.body);
    let undone = site.form(&pile, &director, &[("undo", &field(&taken.body, "undo"))]).await;
    assert!(undone.body.contains("max=\"1\" value=\"0\""), "{}", undone.body);
    let sheet: Uuid = o.query_one("SELECT id FROM paper_sheets", &[]).await.unwrap().get(0);
    let ticked = site.form(&pile, &director, &[("id", &sheet.to_string())]).await;
    assert!(ticked.body.contains("max=\"1\" value=\"1\""), "{}", ticked.body);
    assert_eq!(site.form(&pile, &director, &[("id", &new_id().to_string())]).await.status, StatusCode::NOT_FOUND);
}
