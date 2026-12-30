//! User story 3 of feature 002 over HTTP, against the real router, templates and migrations (T069 to
//! T073; quickstart V10 to V12): the API operations of `student-imports`, the island's JSON endpoints, the
//! start page and the preview, a decision with htmx, the confirm and apply steps, cancellation, and who
//! may import. The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::seed::{self, ids};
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
use seed::students::ids as sids;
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
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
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

    async fn count(&self, table: &str) -> i64 {
        self.db.owner.query_one(&format!("SELECT count(*) FROM {table}"), &[]).await.unwrap().get(0)
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

// ---------------------------------------------------------------------------------------------
// Helpers of this story

const SIDR_DIRECTOR: &str = "/s/sidr/director/students/import";
const NOUR_ADMIN: &str = "/s/nour/administrator/students/import";
const SIDR_TEACHER: &str = "/s/sidr/teacher/students/import";
const API: &str = "/api/v1/m";

/// The canonical rows of the sample, as the clients send them.
fn sample_rows() -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/seed/fixtures/roster-sample.canonical.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    json["rows"].as_array().unwrap().clone()
}

impl Site {
    /// A JSON request with the same-origin header the browser sends (the island's calls).
    async fn island(&self, method: Method, uri: &str, cookie: &str, body: Option<Value>) -> Reply {
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("content-type", "application/json")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", cookie)
                .body(body)
                .unwrap(),
        )
        .await
    }

    async fn hx_form(&self, uri: &str, cookie: &str, fields: &[(&str, &str)]) -> Reply {
        let body: String = fields.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
        self.send(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("hx-request", "true")
                .header("cookie", cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }
}

/// Starts a batch of the sample through the API and analyses it. Returns the batch id.
async fn api_batch(site: &Site, token: &str) -> String {
    let rows = sample_rows();
    let url = format!("{API}/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let created = site.api(Method::POST, &url, token, Some(json!({"file_name": "roster-sample.csv", "source_format": "csv", "date_format": "auto", "rows_expected": rows.len()}))).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let id = created.json()["batch_id"].as_str().unwrap().to_string();
    for (i, chunk) in rows.chunks(5).enumerate() {
        let put = site.api(Method::PUT, &format!("{url}/{id}/chunks/{i}"), token, Some(json!({ "rows": chunk }))).await;
        assert_eq!(put.status, StatusCode::OK, "{}", put.body);
    }
    let analysed = site.api(Method::POST, &format!("{url}/{id}/analyse"), token, None).await;
    assert_eq!(analysed.status, StatusCode::OK, "{}", analysed.body);
    id
}

// ---------------------------------------------------------------------------------------------
// The API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_runs_a_batch_from_upload_to_completion_and_records_it() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let students = site.count("students").await;
    let id = api_batch(&site, &token).await;
    let base = format!("{API}/{}/student-imports/{id}", ids::MEMBERSHIP_SIDR_DIRECTOR);

    let batch = site.api(Method::GET, &base, &token, None).await.json();
    assert_eq!((batch["status"].as_str(), batch["rows_ready"].as_i64(), batch["rows_needs_review"].as_i64(), batch["rows_error"].as_i64()), (Some("analysed"), Some(8), Some(3), Some(1)));
    assert_eq!((batch["rows_expected"].as_i64(), batch["rows_received"].as_i64()), (Some(12), Some(12)));
    assert_eq!(site.count("students").await, students, "the preview creates nothing");

    // The preview rows, filtered, with sentences in the language of the actor (the director reads Arabic).
    let page = site.api(Method::GET, &format!("{base}/rows?filter=needs_review"), &token, None).await.json();
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    let dup = items.iter().find(|r| r["row_no"] == 4).unwrap();
    assert_eq!(dup["status"], "needs_review");
    assert_eq!(dup["issues"][0]["code"], "duplicate_in_file");
    assert!(dup["issues"][0]["message"].as_str().unwrap().contains("الصف"), "{}", dup["issues"][0]["message"]);
    assert_eq!(dup["student_name"], "كريم بوزيد");
    let errors = site.api(Method::GET, &format!("{base}/rows?filter=error&limit=1"), &token, None).await.json();
    assert_eq!(errors["items"][0]["issues"][0]["code"], "dob_invalid");
    assert_eq!(errors["next_cursor"], Value::Null);
    let bad = site.api(Method::GET, &format!("{base}/rows?filter=bogus"), &token, None).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    // A second open batch is refused, and confirming is refused while flagged rows have no decision.
    let second = site.api(Method::POST, &format!("{API}/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR), &token, Some(json!({"file_name": "b.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 1}))).await;
    assert_eq!((second.status, second.json()["code"].as_str().map(str::to_string)), (StatusCode::CONFLICT, Some("import_open_exists".to_string())));
    let early = site.api(Method::POST, &format!("{base}/confirm"), &token, Some(json!({"skip_errors": true}))).await;
    assert_eq!((early.status, early.json()["code"].as_str().map(str::to_string)), (StatusCode::CONFLICT, Some("import_unresolved".to_string())));
    let applying_too_early = site.api(Method::POST, &format!("{base}/apply"), &token, None).await;
    assert_eq!((applying_too_early.status, applying_too_early.json()["code"].as_str().map(str::to_string)), (StatusCode::CONFLICT, Some("import_invalid_state".to_string())));

    // Decisions: a row with an error takes none; an unknown value is a validation error.
    let wrong = site.api(Method::POST, &format!("{base}/decisions"), &token, Some(json!({"decisions": [{"row_no": 7, "decision": "create"}]}))).await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    let wrong = site.api(Method::POST, &format!("{base}/decisions"), &token, Some(json!({"decisions": [{"row_no": 4, "decision": "maybe"}]}))).await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    let ok = site.api(Method::POST, &format!("{base}/decisions"), &token, Some(json!({"decisions": [{"row_no": 4, "decision": "create"}, {"row_no": 6, "decision": "skip"}, {"row_no": 8, "decision": "skip"}]}))).await;
    assert_eq!(ok.status, StatusCode::OK, "{}", ok.body);
    let no_skip = site.api(Method::POST, &format!("{base}/confirm"), &token, Some(json!({}))).await;
    assert_eq!(no_skip.status, StatusCode::CONFLICT, "an error needs skip_errors");
    let confirmed = site.api(Method::POST, &format!("{base}/confirm"), &token, Some(json!({"skip_errors": true}))).await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.body);
    assert_eq!(confirmed.json()["status"], "applying");

    // Apply until completed.
    let mut last = Value::Null;
    for _ in 0..20 {
        let step = site.api(Method::POST, &format!("{base}/apply"), &token, None).await;
        assert_eq!(step.status, StatusCode::OK, "{}", step.body);
        last = step.json();
        if last["status"] == "completed" {
            break;
        }
    }
    assert_eq!(last["status"], "completed");
    assert_eq!((last["students_created"].as_i64(), last["guardians_created"].as_i64(), last["guardians_linked"].as_i64(), last["links_created"].as_i64(), last["rows_skipped"].as_i64()), (Some(9), Some(10), Some(1), Some(11), Some(3)));
    assert_eq!(last["payload_purged"], true);
    assert!(last["confirmed_at"].is_string() && last["completed_at"].is_string() && last["created_by_name"].is_string());
    assert_eq!(site.count("students").await - students, 9);

    // The history lists it; after the payload is erased only a created pupil still has a name: their own
    // record's (FR-031).
    let history = site.api(Method::GET, &format!("{API}/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR), &token, None).await.json();
    assert_eq!(history["items"][0]["batch_id"], id.as_str());
    let outcomes = site.api(Method::GET, &format!("{base}/rows"), &token, None).await.json();
    assert_eq!(outcomes["items"].as_array().unwrap().len(), 12);
    assert!(outcomes["items"].as_array().unwrap().iter().all(|r| r["student_name"].is_string() == (r["outcome"] == "created")), "no name of a skipped row after the payload is erased");
    assert_eq!(outcomes["items"][0]["outcome"], "created");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_validates_each_row_and_refuses_a_file_over_two_thousand_rows_and_a_cancelled_batch_is_erased() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = format!("{API}/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let big = site.api(Method::POST, &url, &token, Some(json!({"file_name": "big.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 2001}))).await;
    assert_eq!((big.status, big.json()["code"].as_str().map(str::to_string)), (StatusCode::UNPROCESSABLE_ENTITY, Some("import_too_large".to_string())));
    for body in [json!({"file_name": "", "source_format": "csv", "date_format": "auto", "rows_expected": 1}), json!({"file_name": "a", "source_format": "ods", "date_format": "auto", "rows_expected": 1}), json!({"file_name": "a", "source_format": "csv", "date_format": "xyz", "rows_expected": 1}), json!({"file_name": "a", "source_format": "csv", "date_format": "auto", "rows_expected": 0})] {
        assert_eq!(site.api(Method::POST, &url, &token, Some(body)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let created = site.api(Method::POST, &url, &token, Some(json!({"file_name": "small.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 2}))).await.json();
    let id = created["batch_id"].as_str().unwrap();
    let base = format!("{url}/{id}");
    // A chunk of more than 50 rows, a repeated row number and no rows are refused.
    let many: Vec<Value> = (1..=51).map(|n| json!({"row_no": n, "student": {"name_ar": "ط"}})).collect();
    assert_eq!(site.api(Method::PUT, &format!("{base}/chunks/0"), &token, Some(json!({ "rows": many }))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.api(Method::PUT, &format!("{base}/chunks/0"), &token, Some(json!({ "rows": [{"row_no": 2}, {"row_no": 2}] }))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.api(Method::PUT, &format!("{base}/chunks/0"), &token, Some(json!({ "rows": [] }))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Analysing before every row is in is refused; the rows sent so far are staged and normalised.
    let one = json!({"rows": [{"row_no": 2, "student": {"name_ar": "ياسين", "date_of_birth": "2014-05-12", "sex": "ذكر"}, "guardians": [{"name_ar": "سعاد", "relationship": "أم", "phone": "0555 80 00 01"}]}]});
    let put = site.api(Method::PUT, &format!("{base}/chunks/0"), &token, Some(one.clone())).await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.body);
    assert_eq!(put.json()["rows_received"], 1);
    assert_eq!(site.api(Method::POST, &format!("{base}/analyse"), &token, None).await.status, StatusCode::CONFLICT);
    // Re-sending the chunk is idempotent.
    assert_eq!(site.api(Method::PUT, &format!("{base}/chunks/0"), &token, Some(one)).await.json()["rows_received"], 1);
    // The Worker normalised the number into E.164 before staging.
    let staged: String = site.db.owner.query_one("SELECT input::text FROM import_rows WHERE batch_id = $1::text::uuid", &[&id]).await.unwrap().get(0);
    assert!(staged.contains("+213555800001") && staged.contains("\"mother\"") && staged.contains("\"male\""), "{staged}");

    // Cancelling erases the payload; a cancelled batch is not open any more.
    let cancelled = site.api(Method::POST, &format!("{base}/cancel"), &token, None).await;
    assert_eq!(cancelled.status, StatusCode::OK);
    assert_eq!((cancelled.json()["status"].as_str(), cancelled.json()["payload_purged"].as_bool()), (Some("cancelled"), Some(true)));
    let left: i64 = site.db.owner.query_one("SELECT count(*) FROM import_rows WHERE batch_id = $1::text::uuid AND input IS NOT NULL", &[&id]).await.unwrap().get(0);
    assert_eq!(left, 0);
    assert_eq!(site.api(Method::POST, &format!("{base}/cancel"), &token, None).await.status, StatusCode::CONFLICT);
    assert_eq!(site.api(Method::GET, &format!("{url}/{}", new_id()), &token, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_director_and_the_administrator_may_import() {
    let Some(site) = site().await else { return };
    let finance = site.member("finance_officer", "finance@example.test").await;
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let guardian = ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN;
    for (who, membership) in [("teacher", teacher), ("finance officer", finance), ("guardian", guardian)] {
        let token = site.token_for(membership).await;
        let base = format!("{API}/{membership}/student-imports");
        for (method, uri, body) in [
            (Method::GET, base.clone(), None),
            (Method::POST, base.clone(), Some(json!({"file_name": "a.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 1}))),
            (Method::GET, format!("{base}/{}", new_id()), None),
            (Method::POST, format!("{base}/{}/apply", new_id()), None),
        ] {
            let reply = site.api(method, &uri, &token, body).await;
            assert_eq!(reply.status, StatusCode::FORBIDDEN, "{who}: {uri}");
        }
    }
    let cookie = site.cookie_for(teacher).await;
    assert_eq!(site.get(SIDR_TEACHER, &cookie).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.island(Method::POST, &format!("{SIDR_TEACHER}/batches"), &cookie, Some(json!({}))).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.count("import_batches").await, 0);
}

// ---------------------------------------------------------------------------------------------
// The web pages and the island's endpoints

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_start_page_is_arabic_with_the_file_picker_the_mapping_fields_and_the_history() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get(SIDR_DIRECTOR, &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"dir="rtl""#) && page.body.contains("استيراد قائمة الطلاب"));
    assert!(page.header("cache-control").contains("no-store"));
    // A plain file input inside the 009 picker, and the island loaded on this page only.
    assert!(page.body.contains(r#"type="file""#) && page.body.contains(r#"accept=".csv,.xlsx""#) && page.body.contains("data-filepick"));
    assert!(page.body.contains(r#"src="/js/import.js""#));
    // The mapping step: one select per field, a date format, the director holds contact_visibility.
    for field in ["s.name_ar", "s.date_of_birth", "s.sex", "g1.name_ar", "g1.relationship", "g1.phone", "g3.phone"] {
        assert!(page.body.contains(&format!(r#"data-map="{field}""#)), "{field}");
    }
    assert!(page.body.contains(r#"name="date_format""#) && !page.body.contains("يُتجاهل عمود الهاتف"));
    assert!(page.body.contains("لا توجد عمليات استيراد بعد"));
    // Without contact_visibility the phone column is not offered and the page says so.
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    let page = site.get(NOUR_ADMIN, &nour).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains(".phone\""), "no phone field without the grant");
    assert!(page.body.contains("يُتجاهل عمود الهاتف ولا يُحفظ منه شيء"));
    assert!(page.body.contains(r#"data-map="g1.name_ar""#));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_island_endpoints_upload_a_chunk_and_the_preview_decisions_confirm_and_apply_work_in_the_browser_flow() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let students = site.count("students").await;
    let rows = sample_rows();

    // The island's calls: batch, chunks of 50, analyse. A cross-origin call is refused.
    let cross = site
        .send(Request::builder().method(Method::POST).uri(format!("{SIDR_DIRECTOR}/batches")).header("content-type", "application/json").header("sec-fetch-site", "cross-site").header("cookie", &cookie).body(Body::from("{}")).unwrap())
        .await;
    assert_eq!(cross.status, StatusCode::FORBIDDEN);
    let created = site.island(Method::POST, &format!("{SIDR_DIRECTOR}/batches"), &cookie, Some(json!({"file_name": "roster-sample.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 12}))).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let id = created.json()["batch_id"].as_str().unwrap().to_string();
    let base = format!("{SIDR_DIRECTOR}/{id}");
    let put = site.island(Method::PUT, &format!("{base}/chunks/0"), &cookie, Some(json!({ "rows": rows }))).await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.body);
    // Interrupted: the page of a batch still uploading offers the cancel dialog and nothing else.
    let page = site.get(&base, &cookie).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("لم يكتمل رفع الملف"));
    let analysed = site.island(Method::POST, &format!("{base}/analyse"), &cookie, None).await;
    assert_eq!(analysed.status, StatusCode::OK, "{}", analysed.body);

    // The preview: counts, filter, one decision form per flagged row, the confirm dialog disabled.
    let page = site.get(&base, &cookie).await;
    assert!(page.body.contains("جاهز") && page.body.contains("للمراجعة") && page.body.contains(r#"id="import-rows""#));
    assert!(page.body.contains(r#"id="decision-4""#) && page.body.contains(r#"id="decision-4-l""#), "the table and the list row each have the select: {:?}", page.body.match_indices("id=\"decision-").map(|(i, _)| &page.body[i..i + 24]).collect::<Vec<_>>());
    assert!(page.body.contains(r#"hx-post="#) && page.body.contains(r#"class="dv-views""#));
    assert!(page.body.contains("بقيت 3 صفوف تحتاج إلى قرار") || page.body.contains("بقيت ٣ صفوف تحتاج إلى قرار"));
    for needle in ["+2135558", "0555800", "fatima.benali"] {
        assert!(!page.body.contains(needle), "`{needle}` is in the preview");
    }
    // The filter, with htmx, answers the rows alone; without it, the page.
    let fragment = site.get_fragment(&format!("{base}/rows?filter=error"), &cookie).await;
    assert_eq!(fragment.status, StatusCode::OK);
    assert!(fragment.body.trim_start().starts_with(r#"<div id="import-rows""#) && fragment.body.contains("تاريخ الميلاد ليس تاريخًا صحيحًا"), "{}", fragment.body);
    assert_eq!(rows_in(&fragment.body), 1);
    let plain = site.get(&format!("{base}/rows?filter=error"), &cookie).await;
    assert_eq!(plain.status, StatusCode::SEE_OTHER);

    // Decisions through htmx redraw the rows and, out of band, the summary.
    for (row, decision) in [("4", "create"), ("6", "skip"), ("8", "skip")] {
        let fragment = site.hx_form(&format!("{base}/decisions"), &cookie, &[("row_no", row), ("decision", decision), ("filter", "all"), ("cursor", "0")]).await;
        assert_eq!(fragment.status, StatusCode::OK, "{}", fragment.body);
        assert!(fragment.body.trim_start().starts_with(r#"<div id="import-rows""#) && fragment.body.contains(r#"hx-swap-oob="true""#) && fragment.body.contains(r#"id="import-summary""#));
    }
    // A decision for a row that cannot be created is refused.
    let refused = site.hx_form(&format!("{base}/decisions"), &cookie, &[("row_no", "7"), ("decision", "create")]).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Confirm: the dialog's form posts here; errors are skipped because the dialog says so.
    let refused = site.form(&format!("{base}/confirm"), &cookie, &[]).await;
    assert_eq!(refused.status, StatusCode::CONFLICT, "the error row needs skip_errors");
    assert!(refused.body.contains("بعض الصفوف تحتاج إلى قرار") || refused.body.contains("import-rows"));
    let confirmed = site.form(&format!("{base}/confirm?skip_errors=1"), &cookie, &[]).await;
    assert_eq!(confirmed.status, StatusCode::SEE_OTHER, "{}", confirmed.body);

    // Applying: the page offers «متابعة» and the island calls apply until completed.
    let page = site.get(&base, &cookie).await;
    assert!(page.body.contains("data-import-apply") && page.body.contains("متابعة") && page.body.contains(r#"data-auto="1""#));
    assert_eq!(site.count("students").await, students);
    let mut status = String::new();
    for _ in 0..20 {
        let step = site.island(Method::POST, &format!("{base}/apply"), &cookie, None).await;
        assert_eq!(step.status, StatusCode::OK, "{}", step.body);
        status = step.json()["status"].as_str().unwrap().to_string();
        if status == "completed" {
            break;
        }
    }
    assert_eq!(status, "completed");
    assert_eq!(site.count("students").await - students, 9);
    let done = site.get(&base, &cookie).await;
    assert!(done.body.contains("اكتمل الاستيراد") && done.body.contains("مُحيت البيانات المرفوعة"));
    assert!(done.body.contains("أُنشئ") && done.body.contains("تُخطّي"), "the outcome of each row");
    // The history on the start page.
    let index = site.get(SIDR_DIRECTOR, &cookie).await;
    assert!(index.body.contains("roster-sample.csv") && index.body.contains("مكتمل"));
    // Resuming a finished batch is harmless.
    assert_eq!(site.island(Method::POST, &format!("{base}/apply"), &cookie, None).await.status, StatusCode::OK);
}

fn rows_in(body: &str) -> usize {
    body.matches(r#"<tr id="row-"#).count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelling_from_the_preview_leaves_nothing_and_the_page_says_so() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let students = site.count("students").await;
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let id = api_batch(&site, &token).await;
    let base = format!("{SIDR_DIRECTOR}/{id}");
    let cancelled = site.form(&format!("{base}/cancel"), &cookie, &[]).await;
    assert_eq!(cancelled.status, StatusCode::SEE_OTHER);
    let page = site.get(&base, &cookie).await;
    assert!(page.body.contains("أُلغي الاستيراد") && page.body.contains("ملغى"));
    assert_eq!(site.count("students").await, students);
    let left: i64 = site.db.owner.query_one("SELECT count(*) FROM import_rows WHERE batch_id = $1::text::uuid AND (input IS NOT NULL OR student_dob IS NOT NULL OR cardinality(guardian_phones) > 0)", &[&id]).await.unwrap().get(0);
    assert_eq!(left, 0);
    // Another school's batch is unknown to this one.
    let nour = site.cookie_for(sids::MEMBERSHIP_NOUR_ADMIN).await;
    assert_eq!(site.get(&format!("{NOUR_ADMIN}/{id}"), &nour).await.status, StatusCode::NOT_FOUND);
}

/// FR-024, FR-031: a file with a group column. The names link to the records afterwards, the rows left
/// out are downloaded before confirming, and the list opens on the pupils of the import.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_names_groups_its_left_out_rows_are_downloaded_and_its_pupils_are_listed() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = format!("{API}/{}/student-imports", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let row = |no: i64, name: &str, dob: &str, group: &str| {
        json!({ "row_no": no, "student": { "name_ar": name, "date_of_birth": dob, "sex": "ذكر", "group": group }, "guardians": [{ "name_ar": format!("وليّ {name}"), "relationship": "أب" }] })
    };
    // حلقة القرآن written without its hamza, an unknown group, an unreadable date and a row to skip.
    let rows = [row(2, "تلميذ أول", "2014-05-01", "حلقه القران"), row(3, "تلميذ ثان", "2014-05-02", "فوج غير موجود"), row(4, "=تلميذ ثالث", "31/02/2014", ""), row(5, "تلميذ رابع", "2014-05-04", "")];
    let created = site.api(Method::POST, &url, &token, Some(json!({"file_name": "groups.csv", "source_format": "csv", "date_format": "auto", "rows_expected": 4}))).await;
    let id = created.json()["batch_id"].as_str().unwrap().to_string();
    assert_eq!(site.api(Method::PUT, &format!("{url}/{id}/chunks/0"), &token, Some(json!({ "rows": rows }))).await.status, StatusCode::OK);
    site.api(Method::POST, &format!("{url}/{id}/analyse"), &token, None).await;
    let preview = site.api(Method::GET, &format!("{url}/{id}/rows"), &token, None).await.json();
    let codes = |i: usize| preview["items"][i]["issues"].as_array().unwrap().iter().map(|c| c["code"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(codes(0).is_empty(), "{preview}");
    assert_eq!((codes(1), preview["items"][1]["status"].as_str()), (vec!["group_unknown".to_string()], Some("ready")), "a warning, not a decision");
    site.api(Method::POST, &format!("{url}/{id}/decisions"), &token, Some(json!({ "decisions": [{ "row_no": 5, "decision": "skip" }] }))).await;

    // The download: the error and the skipped row with their reasons, and no formula.
    let page = site.get(&format!("{SIDR_DIRECTOR}/{id}"), &cookie).await;
    assert!(page.body.contains(&format!("{id}/left-out.csv")) && page.body.contains("تنزيل الصفوف التي لن تُنشأ"));
    let csv = site.get(&format!("{SIDR_DIRECTOR}/{id}/left-out.csv"), &cookie).await;
    assert_eq!((csv.status, csv.header("content-type").as_str()), (StatusCode::OK, "text/csv; charset=utf-8"));
    assert_eq!(csv.body.lines().count(), 3, "{}", csv.body);
    assert!(csv.body.contains("\"'=تلميذ ثالث\"") && csv.body.contains("تلميذ رابع") && !csv.body.contains("تلميذ أول"));
    let audited: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'import.left_out_exported'", &[]).await.unwrap().get(0);
    assert_eq!(audited, 1);

    site.api(Method::POST, &format!("{url}/{id}/confirm"), &token, Some(json!({ "skip_errors": true }))).await;
    let done = site.api(Method::POST, &format!("{url}/{id}/apply"), &token, None).await.json();
    assert_eq!((done["status"].as_str(), done["students_created"].as_i64()), (Some("completed"), Some(2)));
    let joined: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM group_enrolments e JOIN import_rows r ON r.student_id = e.student_id WHERE r.batch_id = $1::text::uuid AND r.row_no = 2 AND e.ends_on IS NULL", &[&id])
        .await
        .unwrap()
        .get(0);
    assert_eq!(joined, 1);
    let page = site.get(&format!("{SIDR_DIRECTOR}/{id}"), &cookie).await;
    assert!(page.body.contains(">تلميذ أول</a>"), "the name links to the record");
    assert!(page.body.contains(&format!("/s/sidr/director/students?import={id}")) && page.body.contains("قبل توثيقهم"));
    let list = site.get(&format!("/s/sidr/director/students?import={id}"), &cookie).await;
    assert!(list.body.contains("تلميذ أول") && list.body.contains("تلميذ ثان") && list.body.contains("groups.csv") && !list.body.contains("سلمى بوزيد"));
    let alone = site.get(&format!("/s/sidr/director/students?import={id}&group=none"), &cookie).await;
    assert!(!alone.body.contains("تلميذ أول") && alone.body.contains("تلميذ ثان"));
    let api = site.api(Method::GET, &format!("{API}/{}/students?import={id}&group=none", ids::MEMBERSHIP_SIDR_DIRECTOR), &token, None).await.json();
    assert_eq!(api["total"], 1);
    let gone = site.api(Method::GET, &format!("{url}/{id}/left-out"), &token, None).await;
    assert_eq!((gone.status, gone.json()["code"].as_str().unwrap().to_string()), (StatusCode::CONFLICT, "import_invalid_state".to_string()));
}
