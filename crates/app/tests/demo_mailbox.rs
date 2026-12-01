//! The demo mailbox, against the real router, templates and migrations (feature 010 T037; quickstart
//! V10; FR-012, SC-005): an invitation sent in a copy is stored in that copy's mailbox and goes
//! nowhere else, the mailbox lists only the copy's messages newest first, and a demo build wires no
//! outbound sender that is not the demo's.
//!
//! Built with `--features demo`; the database suites skip without `DATABASE_URL_OWNER` unless
//! `MANBITNA_REQUIRE_DB=1`.
#![cfg(feature = "demo")]

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::demo::ANCHOR;
use app::demo::Settings;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings as ServiceSettings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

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

fn clock() -> u64 {
    u64::try_from(ANCHOR.and_hms_opt(9, 0, 0).unwrap().and_utc().timestamp_millis()).unwrap() + 3 * 86_400_000
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

/// The site as the demo wires it: the services' senders are the demo mailbox's, chosen by
/// `app::demo::mailer::outbound` exactly as the devserver and the Worker do.
async fn site() -> Option<Site> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    let db = Arc::new(db);
    let (mailer, invitations) = app::demo::mailer::outbound(Db::new(TestSource(db.clone())), clock);
    let services = Services {
        settings: ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into() },
        mailer,
        invitations,
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let config = Config { now_ms: clock, ..Config::default() };
    let app = router(config)
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services))
        .layer(axum::Extension(Settings { max_copies: 150, copies_per_hour: 1000 }));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn location(&self) -> String {
        self.headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
    }

    fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| c.strip_prefix(&format!("{name}=")).map(|rest| rest.split(';').next().unwrap_or_default().to_string()))
            .filter(|v| !v.is_empty())
    }
}

#[derive(Default, Clone)]
struct Browser {
    session: Option<String>,
    visit: Option<String>,
}

impl Browser {
    fn cookies(&self) -> String {
        let mut parts = Vec::new();
        if let Some(s) = &self.session {
            parts.push(format!("__Host-mb_session={s}"));
        }
        if let Some(v) = &self.visit {
            parts.push(format!("mb_demo={v}"));
        }
        parts.join("; ")
    }

    fn learn(&mut self, reply: &Reply) {
        if let Some(s) = reply.cookie("__Host-mb_session") {
            self.session = Some(s);
        }
        if let Some(v) = reply.cookie("mb_demo") {
            self.visit = Some(v);
        }
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned() }
    }

    async fn get(&self, uri: &str, browser: &Browser, htmx: bool) -> Reply {
        let mut b = Request::builder().uri(uri).header("cookie", browser.cookies());
        if htmx {
            b = b.header("hx-request", "true");
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn post(&self, uri: &str, browser: &mut Browser, body: &str, address: &str) -> Reply {
        let req = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cf-connecting-ip", address.to_string())
            .header("cookie", browser.cookies())
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = self.send(req).await;
        browser.learn(&reply);
        reply
    }

    /// A first pick as a persona from a fresh browser: the browser and the slug of its copy.
    async fn enter(&self, persona: &str, address: &str) -> (Browser, String) {
        let mut browser = Browser::default();
        let reply = self.post("/demo/enter", &mut browser, &format!("persona={persona}&lang=en"), address).await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
        let slug = reply.location().split('/').nth(2).unwrap_or_default().to_string();
        (browser, slug)
    }

    /// The director invites a new person at `email` as a teacher.
    async fn invite(&self, browser: &mut Browser, slug: &str, name: &str, email: &str) {
        let base = format!("/s/{slug}/director/admin");
        let added = self.post(&format!("{base}/people"), browser, &format!("name_ar={name}&email={}", email.replace('@', "%40")), "198.51.100.9").await;
        assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
        let person: uuid::Uuid = self
            .db
            .owner
            .query_one("SELECT p.id FROM persons p JOIN schools s ON s.id = p.school_id WHERE p.email = $1 AND s.slug = $2", &[&email, &slug])
            .await
            .unwrap()
            .get(0);
        let invited = self.post(&format!("{base}/invitations"), browser, &format!("person_id={person}&role=teacher"), "198.51.100.9").await;
        assert_eq!(invited.status, StatusCode::SEE_OTHER, "{}", invited.body);
        assert!(invited.location().ends_with("notice=invite-sent"), "{}", invited.location());
    }
}

// ---------------------------------------------------------------------------------------------
// V10: an invitation is readable in the mailbox, and nothing leaves

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_in_a_copy_is_stored_in_its_mailbox_and_nowhere_else() {
    let Some(site) = site().await else { return };
    let (mut director, slug) = site.enter("director", "198.51.100.9").await;

    // A new copy's mailbox is empty, and says where messages appear.
    let empty = site.get("/demo/mailbox", &director, false).await;
    assert_eq!(empty.status, StatusCode::OK);
    assert!(empty.body.contains("data-testid=\"demo-mailbox-empty\"") && empty.body.contains("No messages yet."));
    assert!(empty.body.contains("data-testid=\"demo-bar\""), "the demo bar is on the mailbox page too");

    site.invite(&mut director, &slug, "Hana", "hana@example.test").await;
    site.invite(&mut director, &slug, "Idris", "idris@example.test").await;

    // Stored with recipient, kind, subject and body: the link is in the text.
    let rows = site
        .db
        .owner
        .query("SELECT recipient, kind, subject, body FROM demo_mailbox m JOIN schools s ON s.id = m.school_id WHERE s.slug = $1 ORDER BY m.created_at", &[&slug])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    let (recipient, kind, subject, body): (String, String, String, String) = (rows[0].get(0), rows[0].get(1), rows[0].get(2), rows[0].get(3));
    assert_eq!((recipient.as_str(), kind.as_str()), ("hana@example.test", "invitation"));
    assert!(!subject.is_empty() && body.contains("http://localhost:8857/i/"), "{body}");

    // Nothing reaches the email queue or its quota: no email was counted as sent.
    let sent: i64 = site.db.owner.query_one("SELECT count(*) FROM usage_daily WHERE metric = 'emails_sent'", &[]).await.unwrap().get(0);
    assert_eq!(sent, 0, "no email was sent");

    // The mailbox page lists them newest first; each row opens its message as a page.
    let page = site.get("/demo/mailbox", &director, false).await;
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.body.matches("data-testid=\"demo-mailbox-row\"").count(), 2);
    let (idris, hana) = (page.body.find("idris@example.test").unwrap(), page.body.find("hana@example.test").unwrap());
    assert!(idris < hana, "newest first");
    assert_eq!(page.headers.get("x-robots-tag").unwrap(), "noindex, nofollow");

    let id: uuid::Uuid = site
        .db
        .owner
        .query_one("SELECT m.id FROM demo_mailbox m JOIN schools s ON s.id = m.school_id WHERE s.slug = $1 AND m.recipient = 'hana@example.test'", &[&slug])
        .await
        .unwrap()
        .get(0);
    let whole = site.get(&format!("/demo/mailbox/{id}"), &director, false).await;
    assert_eq!(whole.status, StatusCode::OK);
    assert!(whole.body.contains("<html") && whole.body.contains("data-testid=\"demo-message-link\""), "a page, with the link as a link");
    assert!(whole.body.contains("hana@example.test") && whole.body.contains("/i/"));
    // With htmx only the sheet's content comes back.
    let fragment = site.get(&format!("/demo/mailbox/{id}"), &director, true).await;
    assert_eq!(fragment.status, StatusCode::OK);
    assert!(!fragment.body.contains("<html") && fragment.body.contains("data-testid=\"demo-message\""));

    // The API lists the same messages.
    let api = site
        .send(
            Request::builder()
                .uri("/api/v1/demo/mailbox")
                .header("authorization", format!("Bearer {}", director.session.clone().unwrap()))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(api.status, StatusCode::OK, "{}", api.body);
    let list: Value = serde_json::from_str(&api.body).unwrap();
    assert_eq!(list["messages"].as_array().unwrap().len(), 2);
    assert_eq!(list["messages"][0]["recipient"], "idris@example.test");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_mailbox_shows_only_the_copys_messages_and_every_persona_of_the_copy_reads_it() {
    let Some(site) = site().await else { return };
    let (mut one, slug_one) = site.enter("director", "198.51.100.10").await;
    let (two, _) = site.enter("director", "198.51.100.11").await;
    site.invite(&mut one, &slug_one, "Hana", "hana@example.test").await;

    // Another copy sees nothing of it, and cannot open its message by id.
    let other = site.get("/demo/mailbox", &two, false).await;
    assert!(other.body.contains("data-testid=\"demo-mailbox-empty\"") && !other.body.contains("hana@example.test"));
    let id: uuid::Uuid = site.db.owner.query_one("SELECT id FROM demo_mailbox", &[]).await.unwrap().get(0);
    assert_eq!(site.get(&format!("/demo/mailbox/{id}"), &two, false).await.status, StatusCode::NOT_FOUND);

    // Another persona of the same copy reads it (it is a demo tool, not a product record).
    let changed = site.post("/demo/role", &mut one, "persona=guardian&lang=en", "198.51.100.10").await;
    assert_eq!(changed.status, StatusCode::SEE_OTHER);
    let as_guardian = site.get("/demo/mailbox", &one, false).await;
    assert_eq!(as_guardian.status, StatusCode::OK);
    assert!(as_guardian.body.contains("hana@example.test"));

    // Without a session the mailbox is not open.
    let nobody = site.get("/demo/mailbox", &Browser::default(), false).await;
    assert_ne!(nobody.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------------------------
// R6: no outbound sender is wired in a demo build

struct RealQueue;

impl EmailQueue for RealQueue {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_demo_build_wires_no_outbound_sender_that_is_not_the_demo_mailbox() {
    let Some(site) = site().await else { return };
    // `Services::outbound` names every port that can send, and destructures the services, so a later
    // feature's new port does not compile until it is listed, and then fails here until it is demo.
    let (mailer, invitations) = app::demo::mailer::outbound(Db::new(TestSource(site.db.clone())), clock);
    let demo = Services {
        settings: ServiceSettings { app_origin: String::new(), otp_pepper: String::new() },
        mailer,
        invitations,
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let ports = demo.outbound();
    assert!(ports.len() >= 2, "{ports:?}");
    for (port, is_demo) in &ports {
        assert!(is_demo, "the demo build wires a real sender for `{port}`");
    }

    // The check does catch a real one.
    let real = Services {
        mailer: Arc::new(DevMailer::new(|_| {})),
        invitations: InvitationSender::new(Arc::new(RealQueue), Quota::default()),
        ..demo.clone()
    };
    assert!(real.outbound().iter().all(|(_, is_demo)| !is_demo), "{:?}", real.outbound());

    // The two places that build the services of a demo build both choose their senders there.
    for (file, source) in [
        ("crates/devserver/src/main.rs", include_str!("../../devserver/src/main.rs")),
        ("crates/worker/src/runtime.rs", include_str!("../../worker/src/runtime.rs")),
    ] {
        assert!(source.contains("app::demo::mailer::outbound"), "{file} does not wire the demo mailbox");
    }
    let worker = include_str!("../../worker/src/runtime.rs");
    let demo_services = worker.split("pub fn services").nth(1).unwrap_or_default();
    assert!(!demo_services.split("pub fn services").next().unwrap_or_default().contains("EMAIL_QUEUE"), "the demo services bind no email queue");
}
