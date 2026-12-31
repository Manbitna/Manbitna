//! The office home summary and global search JSON over HTTP (012 T087, T088; contracts/openapi.yaml):
//! the shape, the blocks a finance officer never gets, who is refused, and the search access.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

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
use serde_json::Value;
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

impl Site {
    async fn call(&self, method: Method, path: &str, token: &str, body: Option<Value>) -> Reply {
        self.api(method, &format!("/api/v1/m/{path}"), token, body).await
    }
}

// ---------------------------------------------------------------------------------------------
// Home summary and search

use access_tests::tuition::member;
use serde_json::json;

fn keys(v: &Value) -> std::collections::BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

#[tokio::test]
async fn the_director_home_summary_has_the_contract_shape() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let r = site.api(Method::GET, &format!("/api/v1/m/{m}/home/summary"), &t, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.header("cache-control"), "no-store");
    let home = r.json();
    for key in ["role", "date", "weekday", "now", "refreshSeconds", "quickActions", "decisions", "attendance", "timeline", "info"] {
        assert!(home.get(key).is_some(), "{key} in {home}");
    }
    assert_eq!(home["role"], "director");
    assert_eq!(home["refreshSeconds"], 300);
    assert!(home["now"].as_str().is_some_and(|t| t.len() == 5 && &t[2..3] == ":"), "{home}");
    // The decision block is final: ordered rows with a count, one filled action, and the calm flag.
    let items = home["decisions"]["items"].as_array().unwrap();
    assert_eq!(home["decisions"]["calm"], items.is_empty());
    assert!(items.iter().all(|d| d["count"].as_i64().unwrap() > 0 && d["action"]["screen"].is_string() && d["action"]["webPath"].as_str().is_some_and(|p| p.starts_with("/s/sidr/director"))));
    assert!(items.iter().filter(|d| d["primary"] == true).count() <= 1);
    let actions: Vec<_> = home["quickActions"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(actions, ["enrol_student", "new_notice"]);
    for key in ["present", "late", "absent", "excused", "marked", "expected"] {
        assert!(home["attendance"][key].is_i64(), "{key}");
    }
    // It reads the same data as the web home: the web page lists a row for each decision id.
    let web = site.get("/s/sidr/director/", &site.cookie_for(m).await).await;
    assert_eq!(web.status, StatusCode::OK);
    for d in items {
        let id = d["id"].as_str().unwrap();
        let word = match id {
            "uncovered" => "/director/cover",
            "registers" => "/director/registers/outstanding",
            _ => "/director/students",
        };
        assert!(web.body.contains(word), "the web home has the {id} row ({word})");
    }
}

#[tokio::test]
async fn a_finance_officer_gets_the_fees_and_nothing_about_pupils() {
    let Some(site) = site().await else { return };
    let m = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let t = site.token_for(m).await;
    let r = site.api(Method::GET, &format!("/api/v1/m/{m}/home/summary"), &t, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let home = r.json();
    let expected = ["role", "date", "weekday", "now", "refreshSeconds", "quickActions", "attention", "fees"].map(String::from).into_iter().collect();
    assert_eq!(keys(&home), expected, "{home}");
    assert_eq!(home["role"], "finance_officer");
    assert_eq!(home["quickActions"], json!([]));
    assert!(home["attention"].is_null(), "a finance officer has no needs-attention block: {home}");
    for key in ["outstanding", "overdue", "collectedThisMonth", "overdueCharges", "overduePayers"] {
        assert!(home["fees"][key].is_i64(), "{key}");
    }
    assert!(home["fees"]["recentPayments"].is_array());
    assert_eq!(home["fees"]["overdueTarget"]["query"]["status"], "overdue");
}

#[tokio::test]
async fn other_roles_keep_their_own_home() {
    let Some(site) = site().await else { return };
    for (role, m) in [("teacher", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), ("guardian", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN)] {
        let t = site.token_for(m).await;
        let r = site.api(Method::GET, &format!("/api/v1/m/{m}/home/summary"), &t, None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{role}");
    }
    let r = site.api(Method::GET, &format!("/api/v1/m/{}/home/summary", ids::MEMBERSHIP_SIDR_DIRECTOR), "nope", None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn search_follows_the_web_rail_search_and_its_access() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let search = |q: &str| format!("/api/v1/m/{m}/search?q={}", enc(q));
    // Too short: no group.
    let short = site.api(Method::GET, &search("ا"), &t, None).await.json();
    assert_eq!((short["minChars"].as_i64(), short["groups"].as_array().map(Vec::len)), (Some(2), Some(0)), "{short}");

    // A student's name finds that student, with a target and the school number.
    let name: String = site.db.owner.query_one(
        "SELECT p.name_ar FROM students s JOIN persons p ON p.id = s.person_id WHERE s.school_id = $1 AND p.name_ar IS NOT NULL ORDER BY s.created_at LIMIT 1", &[&ids::SIDR],
    ).await.unwrap().get(0);
    let q: String = name.chars().take(3).collect();
    let found = site.api(Method::GET, &search(&q), &t, None).await.json();
    let kinds: Vec<_> = found["groups"].as_array().unwrap().iter().map(|g| g["kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(kinds, ["students", "guardians", "teachers", "employees"], "{found}");
    let students = &found["groups"][0];
    assert!(students["items"].as_array().is_some_and(|i| !i.is_empty() && i.len() <= 5), "{found}");
    let first = &students["items"][0];
    assert_eq!(first["detailKind"], "school_number");
    assert_eq!(first["target"]["screen"], "student");
    assert!(first["target"]["id"].is_string() && students["allTarget"]["query"]["q"] == q.as_str());
    // The web rail search lists the same first student.
    let web = site.get(&format!("/s/sidr/director/search?q={}", enc(&q)), &site.cookie_for(m).await).await;
    assert!(web.body.contains(first["id"].as_str().unwrap()), "web and API find the same person");

    // A teacher is offered no student or guardian search; a finance officer no guardians.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let tm = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let r = site.api(Method::GET, &format!("/api/v1/m/{tm}/search?q={}", enc(&q)), &teacher, None).await;
    assert_eq!(r.status, StatusCode::OK);
    let kinds: Vec<_> = r.json()["groups"].as_array().unwrap().iter().map(|g| g["kind"].as_str().unwrap().to_string()).collect();
    assert!(!kinds.contains(&"students".into()) && !kinds.contains(&"guardians".into()), "{kinds:?}");
    let fm = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let ft = site.token_for(fm).await;
    let r = site.api(Method::GET, &format!("/api/v1/m/{fm}/search?q={}", enc(&q)), &ft, None).await.json();
    let kinds: Vec<_> = r["groups"].as_array().unwrap().iter().map(|g| g["kind"].as_str().unwrap().to_string()).collect();
    assert!(!kinds.contains(&"guardians".into()), "{kinds:?}");
    assert_eq!(site.api(Method::GET, &search(&q), "nope", None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn spotlight_answers_in_the_contract_shape() {
    // 044 T005, FR-021: specs/044-spotlight/contracts/openapi.yaml.
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let get = |query: String| format!("/api/v1/m/{m}/spotlight?{query}");

    let r = site.api(Method::GET, &get(String::new()), &t, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.header("cache-control"), "no-store");
    let idle = r.json();
    let envelope: std::collections::BTreeSet<String> = ["rows", "total", "minChars", "suggestion", "parts", "validUntil"].map(String::from).into_iter().collect();
    assert_eq!(keys(&idle), envelope, "{idle}");
    assert_eq!(idle["minChars"], 2);
    assert_eq!(idle["parts"], serde_json::json!([]), "no typed value, no part: {idle}");
    assert!(idle["validUntil"].is_null(), "{idle}");
    let shortcuts = idle["rows"].as_array().unwrap();
    assert!((5..=8).contains(&shortcuts.len()) && shortcuts.iter().all(|r| r["type"] != "record"), "no names before typing: {idle}");

    let found = site.api(Method::GET, &get(format!("all=true&q={}", enc("أمين"))), &t, None).await.json();
    let rows = found["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["type"] == "record") && rows.iter().any(|r| r["type"] == "task"), "{found}");
    assert_eq!(found["total"].as_u64(), Some(rows.len() as u64), "all=true collapses nothing");
    let row: std::collections::BTreeSet<String> =
        ["id", "type", "kind", "title", "subtitle", "icon", "best", "record", "needs", "task", "target", "subject", "membershipId", "roleLabel"].map(String::from).into_iter().collect();
    for r in rows {
        assert_eq!(keys(r), row, "{r}");
        assert!(["record", "task", "page"].contains(&r["type"].as_str().unwrap()), "{r}");
        // A row opens a target or asks for one.
        if r["target"].is_null() {
            assert!(r["needs"].is_string() && r["task"].is_string(), "{r}");
        } else {
            assert!(r["target"]["screen"].is_string() && r["target"]["webPath"].as_str().is_some_and(|p| p.starts_with("/s/sidr/director")), "{r}");
        }
    }

    // Name and class in one query; a misspelled name is proposed, never applied (FR-007, FR-008).
    let row = site.db.owner.query_one(
        "SELECT p.name_ar, g.label FROM students s JOIN persons p ON p.id = s.person_id \
           JOIN group_enrolments e ON e.student_id = s.id AND e.ends_on IS NULL JOIN groups g ON g.id = e.group_id AND g.archived_at IS NULL \
          WHERE s.school_id = $1 AND s.status = 'enrolled' AND length(split_part(p.name_ar, ' ', 1)) >= 4 ORDER BY s.created_at LIMIT 1",
        &[&ids::SIDR],
    ).await.unwrap();
    let (name, label): (String, String) = (row.get(0), row.get(1));
    let first = name.split(' ').next().unwrap();
    let class = label.split(' ').max_by_key(|w| w.chars().count()).unwrap();
    let both = site.api(Method::GET, &get(format!("all=true&q={}", enc(&format!("{first} {class}")))), &t, None).await.json();
    assert!(both["rows"].as_array().unwrap().iter().any(|r| r["type"] == "record" && r["title"].as_str().unwrap().contains(&name)), "{first} {class}: {both}");
    let mut letters: Vec<char> = first.chars().collect();
    letters.insert(2, letters[1]);
    let typo: String = letters.into_iter().collect();
    let proposed = site.api(Method::GET, &get(format!("q={}", enc(&typo))), &t, None).await.json();
    assert_eq!(proposed["rows"].as_array().map(Vec::len), Some(0), "{proposed}");
    assert!(proposed["suggestion"].is_string(), "{typo}: {proposed}");

    // A record's own tasks, and no anonymous answer.
    let record = rows.iter().find_map(|r| r["record"].as_str()).unwrap().to_string();
    let tasks = site.api(Method::GET, &get(format!("record={record}")), &t, None).await.json();
    assert!(tasks["rows"].as_array().is_some_and(|r| !r.is_empty()), "{tasks}");
    assert_eq!(site.api(Method::GET, &get(String::new()), "nope", None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn spotlight_reads_dates_amounts_and_recipients_into_parts() {
    // 044 T023, FR-009, FR-013, FR-015, FR-017: the values come back as parts in the contract shape,
    // a value that cannot be used withholds the rows, and every row carries what was typed.
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let ask = |token: String, member: Uuid, q: String| {
        let site = &site;
        async move {
            let r = site.api(Method::GET, &format!("/api/v1/m/{member}/spotlight?all=true&q={}", enc(&q)), &token, None).await;
            assert_eq!(r.status, StatusCode::OK, "{q}: {}", r.body);
            r.json()
        }
    };
    let part: std::collections::BTreeSet<String> = ["kind", "label", "problem", "without", "choices"].map(String::from).into_iter().collect();
    let row = site.db.owner.query_one(
        "SELECT p.name_ar, (now() AT TIME ZONE sc.timezone)::date + 1 FROM students s JOIN persons p ON p.id = s.person_id JOIN schools sc ON sc.id = s.school_id \
          WHERE s.school_id = $1 AND s.status = 'enrolled' AND length(split_part(p.name_ar, ' ', 1)) >= 3 ORDER BY s.created_at LIMIT 1",
        &[&ids::SIDR],
    ).await.unwrap();
    let (name, tomorrow): (String, chrono::NaiveDate) = (row.get(0), row.get(1));
    let first = name.split(' ').next().unwrap().to_string();

    // A date: every row carries it, and the answer expires at the school's midnight.
    let dated = ask(t.clone(), m, format!("جدول {first} غدا")).await;
    let parts = dated["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1, "{dated}");
    assert_eq!(keys(&parts[0]), part, "{dated}");
    assert_eq!((parts[0]["kind"].as_str(), parts[0]["problem"].is_null(), parts[0]["without"].as_str()), (Some("date"), true, Some(format!("جدول {first}").as_str())), "{dated}");
    assert!(dated["validUntil"].as_str().is_some_and(|v| chrono::DateTime::parse_from_rfc3339(v).is_ok()), "{dated}");
    let rows = dated["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["target"]["screen"] == "student_timetable"), "{dated}");
    for r in rows {
        assert_eq!(r["target"]["query"]["date"], tomorrow.to_string(), "{r}");
        // The office's week page names its day `week` (064 FR-043).
        let param = if r["target"]["screen"] == "office_week" { "week" } else { "date" };
        assert!(r["target"]["webPath"].as_str().unwrap().ends_with(&format!("{param}={tomorrow}")), "{r}");
    }

    // A date that does not exist, or that the task does not take: a problem and no rows.
    for q in [format!("جدول {first} 31/2"), format!("ملاحظة {first} أمس")] {
        let answer = ask(t.clone(), m, q.clone()).await;
        assert!(answer["parts"][0]["problem"].is_string(), "{q}: {answer}");
        assert_eq!((answer["rows"].as_array().map(Vec::len), answer["total"].as_u64()), (Some(0), Some(0)), "{q}: {answer}");
    }

    // A notice to a year: «to whom?» first, then the matching groups, all of them first.
    let label: String = site.db.owner.query_one("SELECT label FROM groups WHERE school_id = $1 AND archived_at IS NULL ORDER BY label LIMIT 1", &[&ids::SIDR]).await.unwrap().get(0);
    let year = label.split(' ').next().unwrap();
    let missing = ask(t.clone(), m, format!("رسالة {year}")).await;
    assert_eq!(missing["parts"][0]["kind"], "recipients", "{missing}");
    let choices = missing["parts"][0]["choices"].as_array().unwrap();
    assert_eq!((choices.len(), missing["rows"].as_array().map(Vec::len)), (3, Some(0)), "{missing}");
    let notice = ask(t.clone(), m, choices[0]["q"].as_str().unwrap().to_string()).await;
    let rows = notice["rows"].as_array().unwrap();
    assert!(!rows.is_empty() && notice["parts"][0]["problem"].is_null(), "{notice}");
    for r in rows {
        assert_eq!((r["task"].as_str(), r["target"]["screen"].as_str(), r["target"]["query"]["recipients"].as_str()), (Some("group-notice"), Some("compose"), Some("guardians")), "{r}");
        assert!(r["target"]["query"]["groups"].is_string(), "{r}");
    }

    // A message about a pupil: the announcement to their guardians.
    let about = ask(t.clone(), m, format!("رسالة بخصوص {name}")).await;
    let announcement = about["rows"].as_array().unwrap().iter().find(|r| r["task"] == "pupil-message").expect("pupil message");
    assert_eq!((announcement["target"]["screen"].as_str(), announcement["target"]["query"]["recipients"].as_str()), (Some("compose"), Some("guardians")), "{about}");

    // An amount, for finance: carried in major units, one row per payer; an unclear separator is asked.
    let fm = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let ft = site.token_for(fm).await;
    let paid = ask(ft.clone(), fm, format!("دفعة {name} 5000")).await;
    assert_eq!((paid["parts"][0]["kind"].as_str(), paid["parts"][0]["problem"].is_null()), (Some("amount"), true), "{paid}");
    let rows = paid["rows"].as_array().unwrap();
    assert!(!rows.is_empty() && rows.iter().all(|r| r["task"] == "pay"), "{paid}");
    for r in rows.iter().filter(|r| r["target"]["screen"] == "payment_new") {
        assert_eq!(r["target"]["query"]["amount"], "5000", "{r}");
        assert!(r["target"]["webPath"].as_str().unwrap().ends_with("/payments/new?amount=5000"), "{r}");
    }
    let unclear = ask(ft.clone(), fm, format!("دفعة {name} 1,500")).await;
    assert_eq!((unclear["parts"][0]["choices"].as_array().map(Vec::len), unclear["rows"].as_array().map(Vec::len)), (Some(2), Some(0)), "{unclear}");
    // Without a payment word a number is no amount; a teacher has none.
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let bare = ask(teacher, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, format!("دفعة {first} 5000")).await;
    assert!(bare["parts"].as_array().unwrap().iter().all(|p| p["kind"] != "amount"), "{bare}");
}

#[tokio::test]
async fn the_context_tells_the_apps_the_currency_minor_units() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let ctx = site.api(Method::GET, &format!("/api/v1/m/{m}/context"), &t, None).await.json();
    assert!(ctx["settings"]["currency_minor_units"].as_i64().is_some_and(|n| (0..=3).contains(&n)), "{ctx}");
}

// ---------------------------------------------------------------------------------------------
// Printable directories (018 FR-004 to FR-006)

#[tokio::test]
async fn the_office_prints_each_directory_with_a_bearer_and_it_is_audited() {
    let Some(site) = site().await else { return };
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let t = site.token_for(m).await;
    let printed = || async { site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'directory.printed'", &[]).await.unwrap().get::<_, i64>(0) };
    let before = printed().await;
    for path in ["students/print", "staff/print", "staff/print?directory=employees&q=a"] {
        let r = site.api(Method::GET, &format!("/api/v1/m/{m}/{path}"), &t, None).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.body);
        assert!(r.header("content-type").starts_with("application/pdf"), "{path}");
        assert!(r.body.contains("dir=\"rtl\""), "{path}");
        if path == "students/print" {
            assert!(r.body.contains("تاريخ الميلاد") && r.body.contains("كريم"), "birth date and guardian names");
            assert!(!r.body.contains("+213"), "names only, never a phone number");
        }
    }
    assert_eq!(printed().await, before + 3);
    let bad = site.api(Method::GET, &format!("/api/v1/m/{m}/staff/print?directory=nope"), &t, None).await;
    assert!(bad.status.is_client_error(), "{}", bad.status);
    assert_eq!(printed().await, before + 3);
}

#[tokio::test]
async fn print_stays_with_the_office() {
    let Some(site) = site().await else { return };
    let m = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let t = site.token_for(m).await;
    for path in ["students/print", "staff/print"] {
        let r = site.api(Method::GET, &format!("/api/v1/m/{m}/{path}"), &t, None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
    }
    let anon = site.api(Method::GET, &format!("/api/v1/m/{m}/students/print"), "", None).await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
}

/// 006 FR-010: a corrected payment does not fill the recent list with its own cancellation.
#[tokio::test]
async fn a_reversed_payment_is_not_a_recent_one() {
    let Some(site) = site().await else { return };
    let (sidr, _) = access_tests::tuition::seed_both_schools(&site.db.owner).await;
    let m = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &["tuition"]).await;
    let t = site.token_for(m).await;
    let home = format!("/api/v1/m/{m}/home/summary");
    let before = site.api(Method::GET, &home, &t, None).await.json();
    assert_eq!(before["fees"]["recentPayments"].as_array().unwrap().len(), 1);
    // 012 FR-025: today's receipts by method follow the daily reconciliation, and the web shows the same home.
    assert!(before["fees"]["recordTarget"]["webPath"].as_str().unwrap().ends_with("/finance/tuition/payers"), "{before}");
    let r = site.api(Method::POST, &format!("/api/v1/m/{m}/tuition/payments/{}/reversal", sidr.payment), &t, Some(json!({"reason": "خطأ في المبلغ"}))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let after = site.api(Method::GET, &home, &t, None).await.json();
    assert_eq!(after["fees"]["recentPayments"], json!([]), "neither the payment nor its reversal");
    let day = after["date"].as_str().unwrap();
    let cash_up = site.api(Method::GET, &format!("/api/v1/m/{m}/tuition/reconciliation?from={day}&to={day}"), &t, None).await.json();
    let today = after["fees"]["todayByMethod"].as_array().unwrap();
    assert!(!today.is_empty(), "the reversal is today's: {after}");
    for method in ["cash", "transfer"] {
        let amount = today.iter().find(|r| r["method"] == method).map_or(json!(0), |r| r["amount"].clone());
        assert_eq!(amount, cash_up[method]["total"], "{method}: {after} {cash_up}");
    }

    let page = site.get("/s/sidr/finance_officer/", &site.cookie_for(m).await).await.body;
    let at: Vec<usize> = ["/finance/tuition/payers\"", "data-block=\"tuition\"", "data-testid=\"home-today-receipts\"", "data-testid=\"home-recent\""]
        .iter()
        .map(|part| page.find(part).unwrap_or_else(|| panic!("{part}: {page}")))
        .collect();
    assert!(at.is_sorted(), "record, figures, today, the last payments: {at:?}");
    let without = member(&site.db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "finance_officer", &[]).await;
    let page = site.get("/s/sidr/finance_officer/", &site.cookie_for(without).await).await.body;
    assert!(!page.contains("data-block=\"tuition\"") && !page.contains("/finance/tuition/payers\""), "nothing without the tuition permission");
}
