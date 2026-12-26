//! Feature 030 over HTTP: sending, the director's queue and decisions, who may take part and the
//! school boundary, through the real router, templates and migrations.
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

// ---------------------------------------------------------------------------------------------
// The suggestion box

const DIRECTOR: &str = "/s/sidr/director/suggestions";
const TEACHER: &str = "/s/sidr/teacher/suggestions";
const GUARDIAN: &str = "/s/sidr/guardian/suggestions";

impl Site {
    async fn send_idea(&self, base: &str, cookie: &str, id: Uuid, text: &str) -> Reply {
        self.form(base, cookie, &[("id", &id.to_string()), ("body", text)]).await
    }

    async fn switches(&self, staff: bool, guardians: bool) {
        let director = self.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let mut fields = vec![("reason", "تجربة")];
        if staff {
            fields.push(("staff", "1"));
        }
        if guardians {
            fields.push(("guardians", "1"));
        }
        let saved = self.form(&format!("{DIRECTOR}/participation"), &director, &fields).await;
        assert_eq!(saved.status, StatusCode::SEE_OTHER, "{}", saved.body);
    }

    async fn int(&self, sql: &str, id: Uuid) -> i32 {
        self.db.owner.query_one(sql, &[&id]).await.unwrap().get(0)
    }
}

#[tokio::test]
async fn a_teacher_sends_once_and_nobody_else_reads_it() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let id = new_id();

    let open = site.get(TEACHER, &teacher).await;
    assert_eq!(open.status, StatusCode::OK, "{}", open.body);
    assert!(open.body.contains("dir=\"rtl\"") && open.body.contains("data-testid=\"privacy\""));

    let before = site.count("suggestions").await;
    let empty = site.send_idea(TEACHER, &teacher, id, "   ").await;
    assert_eq!(empty.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(empty.body.contains(&id.to_string()), "the retry keeps the id");
    let long = "ع".repeat(1001);
    let refused = site.send_idea(TEACHER, &teacher, id, &long).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(refused.body.contains(&long), "the text is not lost");

    // A repeat tap or a retry records one entry.
    for _ in 0..2 {
        let sent = site.send_idea(TEACHER, &teacher, id, "خمس دقائق بين الحصص").await;
        assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    }
    assert_eq!(site.count("suggestions").await, before + 1);
    assert!(site.get(TEACHER, &teacher).await.body.contains("خمس دقائق بين الحصص"));

    // The same person as a guardian has another list, closed while guardians are off.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    assert_eq!(site.get(GUARDIAN, &guardian).await.status, StatusCode::NOT_FOUND);
    // A teacher with no assignment gets nothing, the address included.
    let other = site.cookie_for(site.member("teacher", "other@sidr.example.test").await).await;
    assert_eq!(site.get(TEACHER, &other).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("{TEACHER}/{id}"), &other).await.status, StatusCode::NOT_FOUND);
    // Another school reads nothing.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(site.get(&format!("/s/nour/director/suggestions/{id}"), &nour).await.status, StatusCode::NOT_FOUND);
    assert!(!site.get("/s/nour/director/suggestions", &nour).await.body.contains("خمس دقائق"));
}

#[tokio::test]
async fn a_director_decides_with_a_reason_and_the_author_sees_it_once() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (first, second) = (new_id(), new_id());
    site.send_idea(TEACHER, &teacher, first, "الفكرة الأولى").await;
    site.send_idea(TEACHER, &teacher, second, "الفكرة الثانية").await;

    let queue = site.get(DIRECTOR, &director).await.body;
    assert!(queue.find("الفكرة الأولى").unwrap() < queue.find("الفكرة الثانية").unwrap(), "oldest first");
    let version = "SELECT version FROM suggestions WHERE id = $1";
    let seen = "SELECT seen_version FROM suggestions WHERE id = $1";
    site.get(&format!("{DIRECTOR}/{first}"), &director).await;
    assert_eq!((site.int(version, first).await, site.int(seen, first).await), (1, 1), "reading changes nothing");

    let decide = format!("{DIRECTOR}/{first}/decide");
    let review = site.form(&format!("{DIRECTOR}/{first}/review"), &director, &[("version", "1")]).await;
    assert_eq!(review.status, StatusCode::SEE_OTHER, "{}", review.body);
    // The version another director saw is stale.
    let stale = site.form(&decide, &director, &[("version", "1"), ("state", "adopted"), ("explanation", "نعم")]).await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
    let bare = site.form(&decide, &director, &[("version", "2"), ("state", "deferred"), ("explanation", " ")]).await;
    assert_eq!(bare.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.int(version, first).await, 2);
    let done = site.form(&decide, &director, &[("version", "2"), ("state", "deferred"), ("explanation", "القاعات مشغولة")]).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    assert!(site.get(&format!("{DIRECTOR}?state=answered"), &director).await.body.contains("الفكرة الأولى"));
    assert!(!site.get(DIRECTOR, &director).await.body.contains("الفكرة الأولى"));

    // A correction needs a reason and keeps both versions.
    let no_reason = site.form(&decide, &director, &[("version", "3"), ("state", "adopted"), ("explanation", "وجدنا قاعة")]).await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    let corrected = site.form(&decide, &director, &[("version", "3"), ("state", "adopted"), ("explanation", "وجدنا قاعة"), ("reason", "تغير الجدول")]).await;
    assert_eq!(corrected.status, StatusCode::SEE_OTHER, "{}", corrected.body);

    assert!(site.get(TEACHER, &teacher).await.body.contains("ردّ جديد"));
    let detail = site.get(&format!("{TEACHER}/{first}"), &teacher).await.body;
    assert!(detail.contains("القاعات مشغولة") && detail.contains("وجدنا قاعة") && detail.contains("تغير الجدول"), "{detail}");
    assert!(!site.get(TEACHER, &teacher).await.body.contains("ردّ جديد"));
    // Authors never act, and suggestion text stays out of the audit trail.
    let forbidden = site.form(&format!("{TEACHER}/{second}/review"), &teacher, &[("version", "1")]).await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    assert_eq!(site.count("audit_events WHERE changes::text LIKE '%الفكرة%' OR reason LIKE '%القاعات%'").await, 0);
}

#[tokio::test]
async fn optional_audiences_follow_the_switch_and_the_relationship() {
    let Some(site) = site().await else { return };
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let office = site.cookie_for(site.member("administrator", "office@sidr.example.test").await).await;
    const OFFICE: &str = "/s/sidr/administrator/suggestions";

    site.switches(false, true).await;
    // An unverified link opens nothing.
    assert_eq!(site.get(GUARDIAN, &guardian).await.status, StatusCode::NOT_FOUND);
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $2, verification_document = 'id_card' \
              WHERE guardian_id IN (SELECT id FROM guardians WHERE person_id = $1)",
            &[&ids::PERSON_SIDR_AMINA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(site.count("audit_events WHERE action = 'suggestion.participation_changed' AND reason = 'تجربة'").await, 1);
    assert_eq!(site.get(OFFICE, &office).await.status, StatusCode::NOT_FOUND);
    let id = new_id();
    let sent = site.send_idea(GUARDIAN, &guardian, id, "مظلة عند المدخل").await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);

    // Disabled: history stays readable, with nothing to write in.
    site.switches(true, false).await;
    let history = site.get(GUARDIAN, &guardian).await;
    assert_eq!(history.status, StatusCode::OK);
    assert!(history.body.contains("مظلة عند المدخل") && !history.body.contains("name=\"body\""));
    let late = site.send_idea(GUARDIAN, &guardian, new_id(), "متأخرة").await;
    assert_eq!(late.status, StatusCode::FORBIDDEN);
    assert!(site.get(OFFICE, &office).await.body.contains("name=\"body\""));

    // The last link ends: even a saved address reveals nothing.
    site.db
        .owner
        .execute(
            "UPDATE guardian_links SET ends_on = current_date - 1, starts_on = current_date - 40, ended_reason = 'انتهت', ended_by = $2 \
              WHERE guardian_id IN (SELECT id FROM guardians WHERE person_id = $1)",
            &[&ids::PERSON_SIDR_AMINA, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    assert_eq!(site.get(GUARDIAN, &guardian).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get(&format!("{GUARDIAN}/{id}"), &guardian).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_json_api_sends_reviews_and_keeps_to_each_role() {
    let Some(site) = site().await else { return };
    let teacher = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let office = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let mine = format!("/api/v1/m/{}/suggestions", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    let theirs = format!("/api/v1/m/{}/suggestions", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let desk = format!("/api/v1/m/{}/suggestions", ids::MEMBERSHIP_SIDR_YUSUF);

    // Closed to office staff: the access answer says so and the box itself is not there.
    let access = site.api(Method::GET, &format!("{desk}/access"), &office, None).await;
    assert_eq!(access.status, StatusCode::OK, "{}", access.body);
    assert_eq!(access.json()["visible"], false);
    assert_eq!(site.api(Method::GET, &desk, &office, None).await.status, StatusCode::NOT_FOUND);

    let id = new_id();
    let blank = site.api(Method::POST, &mine, &teacher, Some(serde_json::json!({ "id": id, "text": " " }))).await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", blank.body);
    let long = "ا".repeat(121);
    let refused = site.api(Method::POST, &mine, &teacher, Some(serde_json::json!({ "id": id, "title": long, "text": "سبورة" }))).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    let sent = site.api(Method::POST, &mine, &teacher, Some(serde_json::json!({ "id": id, "title": " تجهيز القاعة 2 ", "text": "سبورة إضافية" }))).await;
    assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.body);
    assert_eq!(sent.json()["title"], "تجهيز القاعة 2", "050 FR-019: stored trimmed");
    assert!(sent.json()["authorName"].is_null());

    let act = |version: i32| serde_json::json!({ "version": version, "state": "adopted", "explanation": "نعم" });
    let forbidden = site.api(Method::POST, &format!("{mine}/{id}/events"), &teacher, Some(act(1))).await;
    assert_eq!(forbidden.status, StatusCode::FORBIDDEN);
    let done = site.api(Method::POST, &format!("{theirs}/{id}/events"), &director, Some(act(1))).await;
    assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    let stale = site.api(Method::POST, &format!("{theirs}/{id}/events"), &director, Some(act(1))).await;
    assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);

    let seen = site.api(Method::GET, &format!("{mine}/{id}"), &teacher, None).await;
    assert_eq!(seen.json()["events"][0]["explanation"], "نعم", "{}", seen.body);
    assert_eq!(site.api(Method::GET, &mine, &teacher, None).await.json()["items"][0]["unseen"], false);
}
