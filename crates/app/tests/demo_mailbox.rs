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
use access_tests::demo::{ANCHOR, day_in_week};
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

/// A lock-screen line of the demo school in a language (037 FR-017, FR-018: the line names the school).
fn push_line(lang: &str, key: &str) -> String {
    let school = if lang == "ar" { "مدرسة النور النموذجية" } else { "École Nour (démo)" };
    i18n::Translator::new(i18n::Lang::parse(lang).unwrap(), arabic::DigitSystem::Latn)
        .t_args(key, &i18n::Args::new().str("school", school))
}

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

/// Wednesday 09:00 UTC of the real week. The database dates rows with its own `now()` (an invitation's
/// `created_at`), so the app's clock must stay within days of it: a fixed day made the invitation's expiry,
/// seven days after the clock, fall before `created_at` once that week was over (`invitations_expiry`).
fn clock() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let today = chrono::DateTime::from_timestamp_millis(i64::try_from(now).unwrap()).unwrap().date_naive();
    let wednesday = day_in_week((today - ANCHOR).num_days().div_euclid(7));
    u64::try_from(wednesday.and_hms_opt(9, 0, 0).unwrap().and_utc().timestamp_millis()).unwrap()
}

#[derive(Default)]
struct InboxQueue(std::sync::Mutex<Vec<app::inbox::delivery::Work>>);

impl app::jobs::EventsJobs for InboxQueue {
    fn send<'a>(&'a self, _: &'a [app::jobs::EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }

    fn send_inbox<'a>(&'a self, work: &'a [app::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), QueueError>> {
        self.0.lock().unwrap().extend_from_slice(work);
        Box::pin(async { Ok(()) })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
    queue: Arc<InboxQueue>,
}

/// The site as the demo wires it: the services' senders are the demo mailbox's, chosen by
/// `app::demo::mailer::outbound` exactly as the devserver and the Worker do.
async fn site() -> Option<Site> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    let db = Arc::new(db);
    let (mailer, invitations, inbox) = app::demo::mailer::outbound(Db::new(TestSource(db.clone())), clock);
    let services = Services {
        settings: ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer,
        inbox: Some(inbox),
        invitations,
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let config = Config { now_ms: clock, ..Config::default() };
    let queue = Arc::new(InboxQueue::default());
    let events: app::jobs::EventsQueue = queue.clone();
    let app = router(config)
        .layer(axum::Extension(events))
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services))
        .layer(axum::Extension(Settings { max_copies: 150, copies_per_hour: 1000 }));
    Some(Site { app, db, queue })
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
        let invited = self.post(&format!("/s/{slug}/director/invite"), browser, &format!("person_id={person}&role=teacher"), "198.51.100.9").await;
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

/// 057 US3, FR-022: a bulk invitation in a copy files every email in its mailbox; the summary files none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bulk_invitation_in_a_copy_is_stored_in_its_mailbox() {
    let Some(site) = site().await else { return };
    let (mut browser, slug) = site.enter("director", "192.0.2.41").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    let people: Vec<uuid::Uuid> = site.db.owner.query(
        "SELECT p.id FROM guardians g JOIN persons p ON p.id = g.person_id \
          WHERE g.school_id = $1 AND p.email IS NOT NULL AND p.archived_at IS NULL AND g.merged_into IS NULL \
            AND NOT EXISTS (SELECT 1 FROM memberships m WHERE m.person_id = p.id AND m.status <> 'ended') ORDER BY p.id LIMIT 3",
        &[&school],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(people.len() >= 2, "the demo school has guardians to invite");
    let body = people.iter().map(|id| format!("person_id={id}")).collect::<Vec<_>>().join("&");
    let filed = || async { site.db.owner.query_one("SELECT count(*) FROM demo_mailbox WHERE school_id = $1 AND kind = 'invitation'", &[&school]).await.unwrap().get::<_, i64>(0) };
    let before = filed().await;
    let summary = site.post(&format!("/s/{slug}/director/invite/review"), &mut browser, &body, "192.0.2.41").await;
    assert_eq!((summary.status, filed().await), (StatusCode::OK, before), "{}", summary.body);
    let sent = site.post(&format!("/s/{slug}/director/invite/bulk"), &mut browser, &body, "192.0.2.41").await;
    assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
    assert_eq!(filed().await - before, people.len() as i64);
}

// ---------------------------------------------------------------------------------------------
// R6: no outbound sender is wired in a demo build

struct RealQueue;

impl EmailQueue for RealQueue {
    fn enqueue<'a>(&'a self, _m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

struct ProductPush;
struct ProductInboxEmail;

impl app::inbox::delivery::Push for ProductPush {
    fn send<'a>(&'a self, _: &'a app::inbox::delivery::PushAlert<'_>) -> BoxFuture<'a, Result<(), app::mail::MailError>> {
        Box::pin(async { Ok(()) })
    }
}

impl app::inbox::delivery::InboxEmail for ProductInboxEmail {
    fn send<'a>(&'a self, _: &'a app::inbox::delivery::ScopedEmail<'_>) -> BoxFuture<'a, Result<(), app::mail::MailError>> {
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_demo_build_wires_no_outbound_sender_that_is_not_the_demo_mailbox() {
    let Some(site) = site().await else { return };
    // `Services::outbound` names every port that can send, and destructures the services, so a later
    // feature's new port does not compile until it is listed, and then fails here until it is demo.
    let (mailer, invitations, inbox) = app::demo::mailer::outbound(Db::new(TestSource(site.db.clone())), clock);
    let demo = Services {
        settings: ServiceSettings { app_origin: String::new().into(), otp_pepper: String::new(), check_in_secret: "fictional-check-in-secret".into() },
        mailer,
        inbox: Some(inbox),
        invitations,
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let ports = demo.outbound();
    assert_eq!(ports.len(), 4, "{ports:?}");
    for (port, is_demo) in &ports {
        assert!(is_demo, "the demo build wires a real sender for `{port}`");
    }

    // The check does catch a real one.
    let real = Services {
        mailer: Arc::new(DevMailer::new(|_| {})),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(RealQueue), Quota::default()),
        ..demo.clone()
    };
    assert!(real.outbound().iter().all(|(_, is_demo)| !is_demo), "{:?}", real.outbound());

    let mut wrong_push = demo.clone();
    wrong_push.inbox.as_mut().unwrap().push = Arc::new(ProductPush);
    assert_eq!(wrong_push.outbound().iter().find(|(kind, _)| *kind == "inbox push"), Some(&("inbox push", false)));
    let mut wrong_email = demo.clone();
    wrong_email.inbox.as_mut().unwrap().email = Arc::new(ProductInboxEmail);
    assert_eq!(wrong_email.outbound().iter().find(|(kind, _)| *kind == "inbox email"), Some(&("inbox email", false)));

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_push_and_email_write_once_to_the_sending_copys_mailbox() {
    use app::inbox::delivery::{PushAlert, PushDestination, ScopedEmail};
    use app::mail::Email;
    use access_tests::new_id;

    let Some(site) = site().await else { return };
    let (a, slug_a) = site.enter("director", "192.0.2.31").await;
    let (b, slug_b) = site.enter("director", "192.0.2.32").await;
    assert_ne!(slug_a, slug_b);
    let school = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug_a]).await.unwrap().get(0);
    let (_, _, ports) = app::demo::mailer::outbound(Db::new(TestSource(site.db.clone())), clock);
    let push = PushAlert {
        school_id: school, dispatch_id: new_id(), ttl_seconds: 600, destination: PushDestination::Demo { label: "Fictional guardian" },
        title: "Demo school", prompt: "New school notice", path: "/inbox/open/fictional-push", category: "school_notices",
        event: None, role: "guardian", lag_ms: 0,
    };
    let email = Email { to: "guardian@example.test".into(), subject: "Demo school".into(), text: "New school notice: /inbox/open/fictional-email".into(), html: String::new(), idempotency_key: None };
    let mail = ScopedEmail { school_id: school, dispatch_id: new_id(), message: &email };
    for _ in 0..2 {
        ports.push.send(&push).await.unwrap();
        ports.email.send(&mail).await.unwrap();
    }

    let rows = site.db.owner.query("SELECT kind, recipient, body FROM demo_mailbox WHERE school_id = $1 ORDER BY kind", &[&school]).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, &str>("kind"), "inbox_email");
    assert_eq!(rows[0].get::<_, &str>("recipient"), "guardian@example.test");
    assert!(rows[0].get::<_, &str>("body").ends_with("/inbox/open/fictional-email"));
    assert_eq!(rows[1].get::<_, &str>("kind"), "inbox_push");
    assert!(rows[1].get::<_, &str>("body").ends_with("/inbox/open/fictional-push"));
    assert!(site.get("/demo/mailbox", &a, false).await.body.contains("guardian@example.test"));
    assert!(!site.get("/demo/mailbox", &b, false).await.body.contains("guardian@example.test"));

    // 053: an operator access notice is filed in the copy's mailbox too.
    let (mailer, _, _) = app::demo::mailer::outbound(Db::new(TestSource(site.db.clone())), clock);
    mailer.send_for_school(school, &email).await.unwrap();
    let filed = site.db.owner.query_one("SELECT count(*) FROM demo_mailbox WHERE school_id = $1 AND kind = 'operator_access'", &[&school]).await.unwrap();
    assert_eq!(filed.get::<_, i64>(0), 1);

    let unsafe_destination = PushAlert { destination: PushDestination::Fcm("fictional-device-credential"), ..push };
    assert!(ports.push.send(&unsafe_destination).await.is_err());
}

impl Site {
    async fn membership(&self, slug: &str, persona: &str) -> uuid::Uuid {
        self.db.owner.query_one(
            "SELECT p.membership_id FROM demo_personas p JOIN schools s ON s.id = p.school_id
             WHERE s.slug = $1 AND p.key = $2", &[&slug, &persona],
        ).await.unwrap().get(0)
    }

    async fn inbox_api(&self, method: Method, path: &str, browser: &Browser, payload: &Value, key: uuid::Uuid) -> Reply {
        self.send(Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {}", browser.session.as_deref().unwrap()))
            .header("content-type", "application/json")
            .header("idempotency-key", key.to_string())
            .body(Body::from(payload.to_string())).unwrap()).await
    }
}

impl Site {
    /// 050: everyone in the copy wants every category by email.
    async fn everyone_wants_email(&self, school: uuid::Uuid) {
        let categories: Vec<&str> = domain::notifications::Category::ALL.iter().map(|c| c.code()).collect();
        self.db.owner.execute(
            "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled)
             SELECT m.school_id, m.id, c, true FROM memberships m CROSS JOIN unnest($2::text[]) c WHERE m.school_id = $1
             ON CONFLICT (school_id, membership_id, category) DO UPDATE SET enabled = true",
            &[&school, &categories],
        ).await.unwrap();
    }

    /// 050 FR-001, FR-017: each push in the copy's mailbox has its email, for the same person with the same line.
    /// The locator starts with the membership; a feature alert's second half is its own dispatch.
    async fn every_push_was_mailed(&self, school: uuid::Uuid) {
        let rows = self.db.owner.query("SELECT kind, body FROM demo_mailbox WHERE school_id = $1", &[&school]).await.unwrap();
        let of = |kind: &str| -> Vec<String> {
            rows.iter().filter(|r| r.get::<_, &str>(0) == kind).map(|r| r.get(1)).collect()
        };
        let (pushes, emails) = (of("inbox_push"), of("inbox_email"));
        assert!(!pushes.is_empty());
        for push in &pushes {
            let line = push.lines().next().unwrap();
            let to = &push[push.rfind("/inbox/open/").unwrap()..][.."/inbox/open/".len() + 21];
            assert!(emails.iter().any(|e| e.contains(to) && e.contains(line)), "no email for {push}: {emails:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn publishing_a_notice_drives_both_demo_channels_through_the_queue() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.41";
    let (mut browser, slug) = site.enter("teacher", address).await;
    let (other, _) = site.enter("director", "192.0.2.42").await;
    let teacher = site.membership(&slug, "teacher").await;
    let director = site.membership(&slug, "director").await;
    let teacher_api = format!("/api/v1/m/{teacher}/inbox");
    let director_api = format!("/api/v1/m/{director}/inbox");
    let result = site.inbox_api(Method::POST, &format!("{teacher_api}/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let result = site.post("/demo/role", &mut browser, "persona=director&lang=en", address).await;
    assert_eq!(result.status, StatusCode::SEE_OTHER, "{}", result.body);

    let result = site.inbox_api(Method::PUT, &format!("{director_api}/preferences/email"), &browser, &json!({"enabled": true}), new_id()).await;
    assert_eq!(result.status, StatusCode::NO_CONTENT, "{}", result.body);
    let draft = site.inbox_api(Method::POST, &format!("{director_api}/drafts"), &browser, &json!({
        "body": "Fictional details visible only inside the inbox",
        "selection": {"mode": "selected_staff", "staffMembershipIds": [teacher, director]},
        "flags": {"important": true, "requestAcknowledgement": true},
    }), new_id()).await;
    assert_eq!(draft.status, StatusCode::CREATED, "{}", draft.body);
    let draft: Value = serde_json::from_str(&draft.body).unwrap();
    let draft_path = format!("{director_api}/drafts/{}", draft["id"].as_str().unwrap());
    let preview = site.inbox_api(Method::POST, &format!("{draft_path}/preview"), &browser, &json!(null), new_id()).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    let preview: Value = serde_json::from_str(&preview.body).unwrap();
    let publish_key = new_id();
    for _ in 0..2 {
        let reply = site.inbox_api(Method::POST, &format!("{draft_path}/publish"), &browser, &json!({
            "draftRevision": preview["draftRevision"], "audienceDigest": preview["audienceDigest"],
        }), publish_key).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    }
    let seed = std::mem::take(&mut *site.queue.0.lock().unwrap());
    assert_eq!(seed.len(), 2);
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = seed.into();
    while let Some(message) = work.pop_front() {
        let next = delivery::process(&db, &ports, &settings, message.clone(), clock()).await.unwrap();
        assert!(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap().is_empty());
        work.extend(next);
    }
    let rows = site.db.owner.query(
        "SELECT m.kind, m.body, m.dispatch_key FROM demo_mailbox m JOIN schools s ON s.id = m.school_id
         WHERE s.slug = $1 ORDER BY m.kind", &[&slug],
    ).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, &str>(0), "inbox_email");
    assert_eq!(rows[1].get::<_, &str>(0), "inbox_push");
    assert_ne!(rows[0].get::<_, uuid::Uuid>(2), rows[1].get::<_, uuid::Uuid>(2));
    for row in &rows {
        let body: &str = row.get(1);
        assert!(body.contains("/inbox/open/"), "{body}");
        assert!(!body.contains("Fictional details") && !body.contains('@'));
    }

    let email_body: &str = rows[0].get(1);
    let locator = email_body.rsplit("/inbox/open/").next().unwrap();
    let api_link = format!("/api/v1/inbox/links/{locator}");
    let opened = site.inbox_api(Method::GET, &api_link, &browser, &json!(null), new_id()).await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    assert_eq!(serde_json::from_str::<Value>(&opened.body).unwrap()["membershipId"], director.to_string());
    assert_eq!(site.inbox_api(Method::GET, &api_link, &other, &json!(null), new_id()).await.status, StatusCode::FORBIDDEN);
    let receipts: i64 = site.db.owner.query_one(
        "SELECT count(*) FROM inbox_recipient_receipts r JOIN inbox_recipients p ON p.id = r.recipient_id
         JOIN inbox_notice_revisions n ON n.school_id = p.school_id AND n.notice_id = p.notice_id
         WHERE n.body = 'Fictional details visible only inside the inbox'", &[],
    ).await.unwrap().get(0);
    assert_eq!(receipts, 0);

    let mailbox = site.get("/demo/mailbox", &browser, false).await;
    assert_eq!(mailbox.body.matches("data-testid=\"demo-mailbox-row\"").count(), 2);
    assert!(site.get("/demo/mailbox", &other, false).await.body.contains("demo-mailbox-empty"));
    let reset = site.post("/demo/start-over", &mut browser, "persona=director&lang=en", address).await;
    assert_eq!(reset.status, StatusCode::SEE_OTHER, "{}", reset.body);
    assert!(site.get("/demo/mailbox", &browser, false).await.body.contains("demo-mailbox-empty"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn demo_inbox_jobs_exclude_the_template_and_its_terminal_rows() {
    use access_tests::{demo::TEMPLATE, new_id};
    use app::inbox::delivery::{self, Work};

    let Some(site) = site().await else { return };
    let (_, slug) = site.enter("director", "192.0.2.43").await;
    let copy: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    let source = Db::new(TestSource(site.db.clone()));
    let conn = source.lease().await.unwrap();
    assert_eq!(db::demo::inbox_copies(&*conn, None).await.unwrap(), vec![copy]);
    assert!(db::demo::inbox_copies(&*conn, Some(TEMPLATE)).await.unwrap().is_empty());
    drop(conn);
    let (_, _, ports) = app::demo::mailer::outbound(source.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    assert!(delivery::process(&source, &ports, &settings, Work::InboxDispatch {
        school_id: TEMPLATE, dispatch_ids: vec![new_id()],
    }, clock()).await.unwrap().is_empty());
    assert_eq!(delivery::sweep(&source, site.queue.as_ref(), clock()).await.unwrap(), 0);
    let seeded: i64 = site.db.owner.query_one("SELECT count(*) FROM inbox_devices WHERE school_id = $1", &[&TEMPLATE]).await.unwrap().get(0);
    assert_eq!(seeded, 1, "the demo sweep must preserve the template's terminal fixture");
}

/// 037 FR-010, FR-021 (amended 2026-12-20): each new category's push lands in the visitor's demo
/// mailbox with its own wording and a locator that opens the child-specific item.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_new_categories_push_into_the_copys_mailbox_with_their_wording() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use domain::inbox::{ChildItem, Content, Flags, Selection};
    use domain::notifications::Event;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.51";
    let (guardian_browser, slug) = site.enter("guardian", address).await;
    let mut browser = guardian_browser;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let teacher = site.membership(&slug, "teacher").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let result = site.post("/demo/role", &mut browser, "persona=teacher&lang=en", address).await;
    assert_eq!(result.status, StatusCode::SEE_OTHER, "{}", result.body);
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{teacher}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let child: uuid::Uuid = site.db.owner.query_one(
        "SELECT l.student_id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
         WHERE m.id = $1 ORDER BY l.student_id LIMIT 1", &[&guardian],
    ).await.unwrap().get(0);

    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let mut intents = Vec::new();
    for event in [Event::UrgentRequestSent, Event::NoteToGuardians] {
        let item = ChildItem { item_type: "test_item".into(), urgent: event == Event::UrgentRequestSent, event,
            attendance_guardians_only: false, teachers_may_send: false, reply_to: None };
        let draft = db::inbox::create_draft(&req, new_id(), &Content {
            title: None,
            body: "تفاصيل لا تظهر في التنبيه".into(),
            selection: Selection::Pupils { ids: vec![child], item: Some(item) },
            flags: Flags::default(),
        }).await.unwrap();
        let preview = db::inbox::preview(&req, draft.id).await.unwrap();
        let notice = db::inbox::publish(&req, draft.id, draft.revision, &preview.audience_digest, new_id()).await.unwrap();
        intents.push(db::inbox::dispatch::intent_for_revision(&req, notice.id, 1).await.unwrap().unwrap());
    }
    // 039's staff row: an alert that names its inventory row takes that row's category and line.
    let draft = db::inbox::create_draft(&req, new_id(), &Content {
            title: None,
        body: "حصة إضافية".into(), selection: Selection::SelectedStaff(vec![teacher]), flags: Flags::default(),
    }).await.unwrap();
    let preview = db::inbox::preview(&req, draft.id).await.unwrap();
    let notice = db::inbox::publish(&req, draft.id, draft.revision, &preview.audience_digest, new_id()).await.unwrap();
    let staff_intent = db::inbox::dispatch::intent_for_revision(&req, notice.id, 1).await.unwrap().unwrap();
    intents.push(staff_intent);
    req.commit().await.unwrap();
    site.db.owner.execute(
        "UPDATE inbox_alert_intents SET event = 'extra_session_for_teacher', category = 'extra_sessions' WHERE id = $1",
        &[&staff_intent],
    ).await.unwrap();

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }

    let rows = site.db.owner.query(
        "SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school],
    ).await.unwrap();
    let bodies: Vec<String> = rows.iter().map(|r| r.get(0)).collect();
    assert_eq!(bodies.len(), 3, "{bodies:?}");
    let line = |key: &str| -> Vec<String> {
        ["ar", "fr", "en"].iter().map(|l| push_line(l, key)).collect()
    };
    for key in ["push-urgent-request", "push-neutral"] {
        assert!(bodies.iter().any(|b| line(key).iter().any(|l| b.starts_with(l.as_str()))), "{key}: {bodies:?}");
    }
    assert_eq!(bodies.iter().filter(|b| line("push-neutral").iter().any(|l| b.starts_with(l.as_str()))).count(), 2);
    for body in &bodies {
        assert!(!body.contains("تفاصيل") && !body.contains("حصة"), "{body}");
        assert!(body.contains("/inbox/open/"));
    }
    // The urgent push's locator opens the child-specific item for the guardian.
    let urgent = bodies.iter().find(|b| line("push-urgent-request").iter().any(|l| b.starts_with(l.as_str()))).unwrap();
    let locator = urgent.rsplit("/inbox/open/").next().unwrap();
    let result = site.post("/demo/role", &mut browser, "persona=guardian&lang=en", address).await;
    assert_eq!(result.status, StatusCode::SEE_OTHER, "{}", result.body);
    let opened = site.inbox_api(Method::GET, &format!("/api/v1/inbox/links/{locator}"), &browser, &json!(null), new_id()).await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    let target: Value = serde_json::from_str(&opened.body).unwrap();
    assert_eq!(target["childItem"]["studentId"], child.to_string());
    assert_eq!(target["childItem"]["itemType"], "test_item");
    site.every_push_was_mailed(school).await;
}

/// A staff alert stays in the copy's demo mailbox. The native locator belongs to the recipient,
/// and 041 FR-016 rejects a web click when the target has no live source record.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_staff_alert_writes_to_the_copys_mailbox_and_links_to_its_route() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use domain::notifications::Event;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.61";
    let (mut browser, slug) = site.enter("teacher", address).await;
    let teacher = site.membership(&slug, "teacher").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{teacher}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);

    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let target = uuid::Uuid::from_u128(0x5eed);
    let alerts = db::staff_alerts::enqueue_staff_alert(&req, &[teacher], Event::UrgentRequestEscalated,
        db::staff_alerts::StaffAlertTarget { route: "presence_request", id: target }).await.unwrap();
    req.commit().await.unwrap();

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = vec![delivery::Work::StaffAlerts { school_id: school, alert_ids: alerts }].into();
    while let Some(message) = work.pop_front() {
        let next = delivery::process(&db, &ports, &settings, message.clone(), clock()).await.unwrap();
        assert!(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap().is_empty(), "idempotent");
        work.extend(next);
    }
    let rows = site.db.owner.query("SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push'", &[&school]).await.unwrap();
    assert_eq!(rows.len(), 1);
    let body: String = rows[0].get(0);
    let lines: Vec<String> = ["ar", "fr", "en"].iter()
        .map(|l| i18n::Translator::new(i18n::Lang::parse(l).unwrap(), arabic::DigitSystem::Latn).t("push-urgent-escalation")).collect();
    assert!(lines.iter().any(|l| body.starts_with(l.as_str())), "{body}");
    let locator = body.rsplit("/inbox/open/").next().unwrap();
    let opened = site.inbox_api(Method::GET, &format!("/api/v1/inbox/links/{locator}"), &browser, &json!(null), new_id()).await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    let link: Value = serde_json::from_str(&opened.body).unwrap();
    assert_eq!(link["staffAlert"]["route"], "presence_request");
    assert_eq!(link["staffAlert"]["id"], target.to_string());
    assert!(link.get("noticeId").is_none());
    // This carrier fixture uses a placeholder target with no live request to open.
    let web = site.get(&format!("/inbox/open/{locator}"), &browser, false).await;
    assert_eq!(web.status, StatusCode::NOT_FOUND);
    // Another persona of the copy cannot open it.
    let switched = site.post("/demo/role", &mut browser, "persona=director&lang=en", address).await;
    assert_eq!(switched.status, StatusCode::SEE_OTHER);
    let other = site.inbox_api(Method::GET, &format!("/api/v1/inbox/links/{locator}"), &browser, &json!(null), new_id()).await;
    assert_ne!(other.status, StatusCode::OK);
    site.every_push_was_mailed(school).await;
}

/// 059 FR-011, FR-013, FR-015: a guardian's report reaches the director's demo mailbox as the general line, on a
/// device and by email, and opens the child's reports.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_announced_absence_reaches_the_direction_as_the_general_line() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.62";
    let (mut browser, slug) = site.enter("director", address).await;
    let director = site.membership(&slug, "director").await;
    let guardian = site.membership(&slug, "guardian").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{director}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let row = site.db.owner.query_one(
        "SELECT l.student_id, p.name_ar, (now() AT TIME ZONE s.timezone)::date + 25 FROM memberships m
           JOIN schools s ON s.id = m.school_id
           JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
           JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
           JOIN students st ON st.id = l.student_id JOIN persons p ON p.id = st.person_id
          WHERE m.id = $1 ORDER BY l.student_id LIMIT 1", &[&guardian]).await.unwrap();
    let (child, name, day): (uuid::Uuid, String, chrono::NaiveDate) = (row.get(0), row.get(1), row.get(2));
    let switched = site.post("/demo/role", &mut browser, "persona=guardian&lang=ar", address).await;
    assert_eq!(switched.status, StatusCode::SEE_OTHER);
    let body = json!({"clientId": new_id(), "firstDay": day.to_string(), "lastDay": day.to_string(), "category": "illness"});
    let made = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/children/{child}/absence-notices"), &browser, &body, new_id()).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);

    let alerts: Vec<uuid::Uuid> = site.db.owner.query("SELECT id FROM staff_alerts WHERE school_id = $1 AND route = 'pupil_absence'", &[&school])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(!alerts.is_empty());
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = vec![delivery::Work::StaffAlerts { school_id: school, alert_ids: alerts }].into();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let rows = site.db.owner.query("SELECT kind, coalesce(subject, '') || ' ' || body FROM demo_mailbox WHERE school_id = $1", &[&school]).await.unwrap();
    let push: Vec<String> = rows.iter().filter(|r| r.get::<_, String>(0) == "inbox_push").map(|r| r.get(1)).collect();
    assert_eq!(push.len(), 1, "the director's one device");
    assert!(["ar", "fr", "en"].iter().any(|l| push[0].contains(&push_line(l, "push-neutral"))), "{push:?}");
    let first = name.split_whitespace().next().unwrap();
    for row in &rows {
        let (kind, text): (String, String) = (row.get(0), row.get(1));
        for word in ["مرض", "illness", "غياب", first, &day.to_string()] {
            assert!(!text.contains(word), "{kind} says `{word}`: {text}");
        }
    }
    let locator = push[0].rsplit("/inbox/open/").next().unwrap().trim();
    assert_eq!(site.post("/demo/role", &mut browser, "persona=director&lang=ar", address).await.status, StatusCode::SEE_OTHER);
    let web = site.get(&format!("/inbox/open/{locator}"), &browser, false).await;
    assert_eq!(web.status, StatusCode::SEE_OTHER, "{}", web.body);
    assert!(web.headers.get("location").unwrap().to_str().unwrap().ends_with(&format!("/director/child/{child}/absences")));
    site.every_push_was_mailed(school).await;
}

// 039 exceptional session
/// 039 FR-028, FR-030, FR-033, FR-043: in a copy, an extra session's notice and its cancel follow-up reach
/// the guardian's demo mailbox through the queue (the notice in the inbox, the push in the mailbox), with
/// neither the reason nor the note in the push.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_extra_session_notifies_the_copys_guardians_through_the_demo_mailbox() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use app::jobs::EventsMessage;
    use domain::extra_sessions::Channel;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.71";
    let (browser, slug) = site.enter("guardian", address).await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    // A group of the guardian's child, and its teacher.
    let row = site.db.owner.query_one(
        "SELECT e.group_id, a.staff_id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN group_enrolments e ON e.school_id = l.school_id AND e.student_id = l.student_id AND e.ends_on IS NULL
         JOIN teaching_assignments a ON a.school_id = e.school_id AND a.group_id = e.group_id AND a.ends_on IS NULL
         WHERE m.id = $1 ORDER BY e.group_id LIMIT 1", &[&guardian],
    ).await.unwrap();
    let (group, teacher): (uuid::Uuid, uuid::Uuid) = (row.get(0), row.get(1));

    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let today = db::timetable::today(&req).await.unwrap();
    let type_id = db::extra_sessions::types::list(&req.tx, false).await.unwrap()[0].id;
    let mut added = None;
    for days in 2..40u64 {
        let new = db::extra_sessions::add::NewExtra {
            group_id: group,
            date: today + chrono::Days::new(days),
            start: chrono::NaiveTime::from_hms_opt(18, 0, 0).unwrap(),
            end: chrono::NaiveTime::from_hms_opt(19, 0, 0).unwrap(),
            teacher_id: Some(teacher),
            room_id: None,
            type_id,
            note: Some("ملاحظة سرّية للطلاب".into()),
            reason: Some("سبب داخلي".into()),
            draft: false,
        };
        req.tx.batch_execute("SAVEPOINT try_day").await.unwrap();
        match db::extra_sessions::add::add(&req, Channel::Web, &new).await {
            Ok(db::extra_sessions::add::Added::Live { session_id, .. }) => {
                added = Some(session_id);
                break;
            }
            _ => req.tx.batch_execute("ROLLBACK TO SAVEPOINT try_day").await.unwrap(),
        }
    }
    let session = added.expect("a free evening in the next weeks");
    req.commit().await.unwrap();
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    // Each announcement is consumed when it comes: the notice, then (after the cancel) the follow-up.
    for step in 0..2 {
        if step == 1 {
            let mut conn = site.db.app().await;
            let req = site.db.act_as(&mut conn, director).await;
            db::extra_sessions::edit::cancel(&req, Channel::Web, session, Some("سبب الإلغاء")).await.unwrap();
            req.commit().await.unwrap();
        }
        let ids: Vec<uuid::Uuid> = site.db.owner
            .query("SELECT id FROM attendance_outbox WHERE kind = 'extra_session.notify' AND processed_at IS NULL AND (payload->>'session_id')::uuid = $1", &[&session])
            .await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(ids.len(), 1);
        let message = EventsMessage { school_id: school, outbox_ids: ids };
        let mut work: std::collections::VecDeque<delivery::Work> = app::inbox::attendance::project(&db, &message, clock()).await.unwrap().into();
        while let Some(message) = work.pop_front() {
            work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
        }
    }
    let pushes: Vec<String> = site.db.owner
        .query("SELECT m.body FROM demo_mailbox m WHERE m.school_id = $1 AND m.kind = 'inbox_push' ORDER BY m.created_at, m.id", &[&school])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(pushes.len(), 2, "the notice and the cancel follow-up: {pushes:?}");
    for body in &pushes {
        assert!(!body.contains("سرّية") && !body.contains("سبب"), "{body}");
        assert!(body.contains("/inbox/open/"));
    }
    let kinds: Vec<String> = site.db.owner
        .query("SELECT kind::text FROM extra_session_notices WHERE session_id = $1 ORDER BY created_at, kind", &[&session])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(kinds, vec!["first".to_string(), "cancel".to_string()]);
    let bodies: Vec<String> = site.db.owner
        .query("SELECT v.body FROM extra_session_notices n JOIN inbox_notice_revisions v ON v.notice_id = n.notice_id WHERE n.session_id = $1", &[&session])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(bodies.iter().all(|b| !b.contains("سبب")), "the reason never reaches families: {bodies:?}");
    site.every_push_was_mailed(school).await;
}

/// 003 FR-025: in a copy, a published change reaches its teacher and, only when ticked, the guardians: the pushes land in
/// the demo mailbox, without the reason.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_published_change_reaches_the_teacher_and_the_guardians_through_the_demo_mailbox() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use db::changes::{Kind, drafts, notices, publish};
    use serde_json::json;

    let Some(site) = site().await else { return };
    let (browser, slug) = site.enter("guardian", "192.0.2.72").await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    let device = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(device.status, StatusCode::CREATED, "{}", device.body);
    // A coming lesson of the guardian's child, with a teacher who has an account.
    let session: uuid::Uuid = site.db.owner.query_one(
        "SELECT s.id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN group_enrolments e ON e.school_id = l.school_id AND e.student_id = l.student_id AND e.ends_on IS NULL
         JOIN sessions s ON s.school_id = e.school_id AND s.group_id = e.group_id AND s.status = 'scheduled' AND s.session_date > current_date + 1
         JOIN staff st ON st.school_id = s.school_id AND st.id = s.teacher_id
         JOIN memberships t ON t.school_id = st.school_id AND t.person_id = st.person_id AND t.role = 'teacher' AND t.status = 'active'
         WHERE m.id = $1 AND NOT EXISTS (SELECT FROM extra_sessions x WHERE x.session_id = s.id) ORDER BY s.session_date, s.start_time LIMIT 1", &[&guardian],
    ).await.unwrap().get(0);
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    for (step, notify) in [(0, true), (1, false)] {
        let mut conn = site.db.app().await;
        let req = site.db.act_as(&mut conn, director).await;
        let marks = db::registers::RegisterMarks::new(&req.tx);
        let now = db::sessions::state(&req.tx, session, false).await.unwrap().unwrap();
        let later = now.end_time + chrono::Duration::minutes(5);
        let new = drafts::NewChange { id: new_id(), kind: Kind::Time, session_id: Some(session), reason: "سبب داخلي".into(), room_id: None, times: Some((now.start_time, later)), teacher_id: None, group_id: None, session_date: None };
        drafts::create(&req, &marks, &new).await.unwrap();
        let publication = new_id();
        let today = db::timetable::today(&req).await.unwrap();
        publish::publish(&req, &marks, publication, today, &publish::ChangeSet { session_changes: vec![new.id], exceptions: vec![] }).await.unwrap();
        let told = notices::announce(&req, publication, notify).await.unwrap();
        req.commit().await.unwrap();
        assert_eq!(told.alerts.len(), 1, "the teacher, always");
        assert_eq!(told.outbox.len(), usize::from(notify), "the families, when ticked");
        let mut work: std::collections::VecDeque<delivery::Work> = vec![delivery::Work::StaffAlerts { school_id: school, alert_ids: told.alerts }].into();
        if notify {
            let message = app::jobs::EventsMessage { school_id: school, outbox_ids: told.outbox };
            work.extend(app::inbox::attendance::project(&db, &message, clock()).await.unwrap());
        }
        while let Some(message) = work.pop_front() {
            work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
        }
        let pushes: Vec<String> = site.db.owner
            .query("SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school])
            .await.unwrap().iter().map(|r| r.get(0)).collect();
        assert_eq!(pushes.len(), 1, "step {step}: the guardian is pushed for the ticked one only: {pushes:?}");
        assert!(!pushes[0].contains("سبب"), "{}", pushes[0]);
    }
}

/// 038 FR-041, SC-005 (038 guardian presence request): an urgent request's push lands in the copy's demo
/// mailbox with 037's urgent line, never the pupil's name, the reason or the note, and its locator opens
/// the presence request for the guardian.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_urgent_presence_request_pushes_into_the_copys_mailbox_without_details() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use domain::presence::Reason;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.71";
    let (mut browser, slug) = site.enter("guardian", address).await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let (child, link_guardian): (uuid::Uuid, uuid::Uuid) = {
        let row = site.db.owner.query_one(
            "SELECT l.student_id, g.id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
             JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
             JOIN students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
             WHERE m.id = $1 ORDER BY l.student_id LIMIT 1", &[&guardian],
        ).await.unwrap();
        (row.get(0), row.get(1))
    };
    let pupil: String = site.db.owner.query_one(
        "SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", &[&child],
    ).await.unwrap().get(0);
    // The template's own requests may already hold this pupil's open urgent one: close them first.
    site.db.owner.execute(
        "UPDATE presence_requests SET state = 'cancelled' WHERE school_id = $1 AND student_id = $2 AND state = 'open' AND urgent",
        &[&school, &child],
    ).await.ok();

    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let input = db::presence::SendInput {
        urgent: true, reason: Some(Reason::MedicalEmergency), note: Some("ملاحظة-سرية".into()), waiting_place: None,
        subject: None, message: None, slot_policy: None, slots: vec![], reply_by: None,
        guardians: vec![link_guardian], confirm_no_recipient: true,
    };
    let sent = match db::presence::send(&req, child, input, "طلب حضور عاجل", new_id()).await {
        Ok(sent) => sent,
        // A copy whose pupil keeps the template's open request: nothing more to check here.
        Err(db::presence::Refusal::UrgentOpen(_)) => return,
        Err(e) => panic!("{e:?}"),
    };
    req.commit().await.unwrap();

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = sent.intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let bodies: Vec<String> = site.db.owner.query(
        "SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    let first = domain::message::first_name(&pupil);
    let urgent = bodies.iter().find(|b| b.contains(&first)).expect("the urgent push");
    let reason: Vec<String> = ["ar", "fr", "en"].iter()
        .map(|l| i18n::Translator::new(i18n::Lang::parse(l).unwrap(), arabic::DigitSystem::Latn).t("presence-reason-medical-emergency")).collect();
    assert!(!urgent.contains(&pupil) && !urgent.contains("ملاحظة-سرية"), "{urgent}");
    assert!(reason.iter().all(|r| !urgent.contains(r.as_str())), "{urgent}");
    let locator = urgent.rsplit("/inbox/open/").next().unwrap();
    let opened = site.inbox_api(Method::GET, &format!("/api/v1/inbox/links/{locator}"), &browser, &json!(null), new_id()).await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    let target: Value = serde_json::from_str(&opened.body).unwrap();
    assert_eq!(target["childItem"]["itemType"], "presence_request");
    assert_eq!(target["noticeId"], sent.request_id.to_string());
    let _ = &mut browser;
    site.every_push_was_mailed(school).await;
}

// 040 behaviour notes
/// 040 FR-040, SC-004: a behaviour note to the family in a demo copy reaches the guardian only as a
/// demo-mailbox push with the neutral line, never the pupil's name, kind or text; nothing leaves.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_behaviour_note_push_lands_in_the_copys_mailbox_with_the_neutral_line() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.71";
    let (browser, slug) = site.enter("guardian", address).await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let child: uuid::Uuid = site.db.owner.query_one(
        "SELECT l.student_id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
         WHERE m.id = $1 ORDER BY l.student_id LIMIT 1", &[&guardian],
    ).await.unwrap().get(0);
    let text = "نص خاص لا يظهر في التنبيه";
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let notes = db::behaviour::send::NewNotes {
        pupils: vec![db::behaviour::send::NewPupil { client_note_id: new_id(), student_id: child }],
        kind: db::behaviour::Kind::Concern,
        motives: vec!["concern.talking".into()],
        body: Some(text.into()),
        audience: db::behaviour::Audience::Guardians,
        group_id: None,
        session_ref: None,
        written_by: None,
    };
    let keys = db::behaviour::send::Keys { draft: new_id(), publish: new_id(), batch: new_id() };
    let sent = db::behaviour::send::send(&req, &notes, keys, &app::behaviour::item_body(&req.actor)).await.unwrap();
    req.commit().await.unwrap();
    assert!(!sent.alert_intents.is_empty());

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = sent.alert_intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let bodies: Vec<String> = site.db.owner.query(
        "SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let neutral: Vec<String> = ["ar", "fr", "en"].iter()
        .map(|l| push_line(l, "push-neutral")).collect();
    assert!(neutral.iter().any(|l| bodies[0].starts_with(l.as_str())), "{bodies:?}");
    let child_name: String = site.db.owner.query_one(
        "SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", &[&child],
    ).await.unwrap().get(0);
    for word in [text, child_name.as_str(), "الكلام"] {
        assert!(!bodies[0].contains(word), "{word} in {}", bodies[0]);
    }
    site.every_push_was_mailed(school).await;
}

/// 047: an invitation and a reminder reach the copy's mailbox, and the lock screen names no pupil,
/// place or activity (FR-030).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_activity_invitation_and_reminder_push_the_neutral_line_into_the_copys_mailbox() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let (browser, slug) = site.enter("guardian", "192.0.2.72").await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let child: uuid::Uuid = site.db.owner.query_one(
        "SELECT l.student_id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
         WHERE m.id = $1 ORDER BY l.student_id LIMIT 1", &[&guardian],
    ).await.unwrap().get(0);
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let id = new_id();
    let details = domain::activities::Details {
        name: "زيارة سرية".into(),
        place: "متحف خاص".into(),
        day: req.actor.school.today + chrono::Duration::days(5),
        starts: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        ends: chrono::NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
        description: None,
        bring: None,
        consent_required: true,
        reply_by: Some(req.actor.school.today + chrono::Duration::days(3)),
    };
    let people = db::activities::People { student_ids: vec![child], ..Default::default() };
    db::activities::create(&req, id, &details, &people).await.unwrap();
    db::activities::publish(&req, id).await.unwrap();
    let mut intents = db::activities::invite(&req, id, "دعوة: زيارة سرية", new_id()).await.unwrap().intents;
    intents.extend(db::activities::remind(&req, id, None).await.unwrap().intents);
    req.commit().await.unwrap();
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    // Delivered before the activity changes: a change unlinks the notices it supersedes.
    let mut work: std::collections::VecDeque<_> = intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let req = site.db.act_as(&mut conn, director).await;
    intents.clear();
    let later = domain::activities::Details { starts: chrono::NaiveTime::from_hms_opt(10, 0, 0).unwrap(), ..details.clone() };
    intents.extend(db::activities::update(&req, id, &later, &people, new_id(), |_| "دعوة: زيارة سرية".into()).await.unwrap().intents);
    intents.extend(db::activities::cancel(&req, id, "سبب سري").await.unwrap().intents);
    req.commit().await.unwrap();
    let mut work: std::collections::VecDeque<_> = intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let bodies: Vec<String> = site.db.owner.query(
        "SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    // Invitation, reminder, the new time and the cancellation.
    assert_eq!(bodies.len(), 4, "{bodies:?}");
    let child_name: String = site.db.owner.query_one(
        "SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.id = s.person_id WHERE s.id = $1", &[&child],
    ).await.unwrap().get(0);
    for body in &bodies {
        assert!(body.contains("زيارة سرية"), "{body}");
        for word in ["متحف خاص", "سبب سري", child_name.as_str()] {
            assert!(!body.contains(word), "{word} in {body}");
        }
    }
    site.every_push_was_mailed(school).await;
}

/// 047 US4: a supervisor request reaches the copy's mailbox with the same neutral line.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_supervisor_request_pushes_the_neutral_line_into_the_copys_mailbox() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let (browser, slug) = site.enter("guardian", "192.0.2.73").await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let person: uuid::Uuid = site.db.owner.query_one("SELECT person_id FROM memberships WHERE id = $1", &[&guardian]).await.unwrap().get(0);
    let child: uuid::Uuid = site.db.owner.query_one("SELECT id FROM students WHERE school_id = $1 AND status = 'enrolled' ORDER BY id LIMIT 1", &[&school]).await.unwrap().get(0);
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let id = new_id();
    let details = domain::activities::Details {
        name: "زيارة سرية".into(),
        place: "متحف خاص".into(),
        day: req.actor.school.today + chrono::Duration::days(5),
        starts: chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        ends: chrono::NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
        description: None,
        bring: None,
        consent_required: false,
        reply_by: None,
    };
    let people = db::activities::People { student_ids: vec![child], supervisor_ids: vec![person], ..Default::default() };
    db::activities::create(&req, id, &details, &people).await.unwrap();
    db::activities::publish(&req, id).await.unwrap();
    let mut intents = db::activities::ask(&req, id).await.unwrap().intents;
    intents.extend(db::activities::cancel(&req, id, "سبب سري").await.unwrap().intents);
    req.commit().await.unwrap();
    assert_eq!(intents.len(), 2, "the request and the cancellation");

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = intents.iter()
        .map(|intent_id| delivery::Work::InboxFanout { school_id: school, intent_id: *intent_id }).collect();
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let bodies: Vec<String> = site.db.owner.query(
        "SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push' ORDER BY created_at, id", &[&school],
    ).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(bodies.len(), 2, "{bodies:?}");
    for body in &bodies {
        assert!(body.contains("زيارة سرية"), "{body}");
        for word in ["متحف خاص", "سبب سري"] {
            assert!(!body.contains(word), "{word} in {body}");
        }
    }
    site.every_push_was_mailed(school).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn suggestion_push_uses_the_demo_mailbox_and_resolves_only_in_its_copy() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.54";
    let (mut browser, slug) = site.enter("director", address).await;
    let (other, _) = site.enter("director", "192.0.2.55").await;
    let director = site.membership(&slug, "director").await;
    let teacher = site.membership(&slug, "teacher").await;
    let registration = site.inbox_api(Method::POST, &format!("/api/v1/m/{director}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(registration.status, StatusCode::CREATED);
    assert_eq!(site.post("/demo/role", &mut browser, "persona=teacher&lang=en", address).await.status, StatusCode::SEE_OTHER);
    let id = new_id();
    for _ in 0..2 {
        let reply = site.inbox_api(Method::POST, &format!("/api/v1/m/{teacher}/suggestions"), &browser,
            &json!({"id": id, "text": "Private fictional suggestion text"}), new_id()).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    }
    let row = site.db.owner.query_one(
        "UPDATE inbox_alert_intents i SET feature_ready_at = now() - interval '1 second'
         FROM schools s WHERE s.slug = $1 AND s.id = i.school_id AND NOT i.complete
           AND i.feature_kind = 'suggestion_submission' RETURNING i.school_id, i.id",
        &[&slug],
    ).await.unwrap();
    let school: uuid::Uuid = row.get(0);
    site.everyone_wants_email(school).await;
    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work = std::collections::VecDeque::from([delivery::Work::InboxFanout {
        school_id: school, intent_id: row.get(1),
    }]);
    while let Some(message) = work.pop_front() {
        let next = delivery::process(&db, &ports, &settings, message.clone(), clock()).await.unwrap();
        assert!(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap().is_empty());
        work.extend(next);
    }
    let rows = site.db.owner.query("SELECT kind, body FROM demo_mailbox WHERE kind = 'inbox_push'", &[]).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<_, &str>(0), "inbox_push");
    let body: &str = rows[0].get(1);
    assert!(!body.contains("Private fictional") && !body.contains(&id.to_string()));
    site.every_push_was_mailed(school).await;
    let locator = body.rsplit_once("/inbox/open/").unwrap().1;
    let url = format!("/api/v1/inbox/links/{locator}");
    assert_eq!(site.inbox_api(Method::GET, &url, &other, &json!(null), new_id()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.post("/demo/role", &mut browser, "persona=director&lang=en", address).await.status, StatusCode::SEE_OTHER);
    let link = site.inbox_api(Method::GET, &url, &browser, &json!(null), new_id()).await;
    assert_eq!(link.status, StatusCode::OK, "{}", link.body);
    let resolved: Value = serde_json::from_str(&link.body).unwrap();
    assert_eq!(resolved, json!({"membershipId": director, "destination": "suggestions"}));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_simulation_uses_the_web_roster_and_copy_mailbox() {
    use uuid::Uuid;

    let Some(site) = site().await else { return };
    let address = "198.51.100.52";
    let (mut director, slug) = site.enter("director", address).await;
    let policy = format!("/s/{slug}/director/voice-lessons/settings");
    assert_eq!(site.post(&policy, &mut director, "enabled=1", address).await.status, StatusCode::SEE_OTHER);
    let teacher_session = site.db.owner.query_one(
        "SELECT dp.school_id, m.account_id
         FROM demo_personas dp JOIN memberships m ON (m.school_id, m.id) = (dp.school_id, dp.membership_id)
         JOIN schools s ON s.id = dp.school_id WHERE s.slug = $1 AND dp.key = 'teacher'",
        &[&slug],
    ).await.unwrap();
    let school: Uuid = teacher_session.get(0);
    let teacher_account: Uuid = teacher_session.get(1);
    let fixture = site.db.owner.query_one(
        "SELECT a.group_id, e.student_id, gm.id, gm.account_id
         FROM memberships m
         JOIN staff st ON (st.school_id, st.person_id) = (m.school_id, m.person_id)
         JOIN teaching_assignments a ON (a.school_id, a.staff_id) = (st.school_id, st.id)
         JOIN group_enrolments e ON (e.school_id, e.group_id) = (a.school_id, a.group_id)
         JOIN students s ON (s.school_id,s.id) = (e.school_id,e.student_id)
         JOIN guardian_links l ON (l.school_id, l.student_id) = (e.school_id, e.student_id)
         JOIN guardians g ON (g.school_id, g.id) = (l.school_id, l.guardian_id)
         JOIN memberships gm ON (gm.school_id, gm.person_id) = (g.school_id, g.person_id)
         WHERE m.school_id = $1 AND m.account_id = $2 AND m.role = 'teacher'
           AND gm.role = 'guardian' AND gm.status = 'active' AND gm.account_id IS NOT NULL
           AND s.status = 'enrolled' AND g.identity_verified_at IS NOT NULL AND l.verified_at IS NOT NULL
           AND a.starts_on <= current_date AND (a.ends_on IS NULL OR current_date < a.ends_on)
           AND e.starts_on <= current_date AND (e.ends_on IS NULL OR current_date < e.ends_on)
           AND l.starts_on <= current_date AND (l.ends_on IS NULL OR current_date < l.ends_on)
           AND gm.starts_on <= current_date AND (gm.ends_on IS NULL OR current_date < gm.ends_on)
         ORDER BY a.group_id, e.student_id, gm.id LIMIT 1",
        &[&school, &teacher_account],
    ).await.unwrap();
    let group: Uuid = fixture.get(0);
    let pupil: Uuid = fixture.get(1);
    let guardian_membership: Uuid = fixture.get(2);
    let guardian_account: Uuid = fixture.get(3);

    async fn concurrent_session(site: &Site, account: Uuid, visit: Option<String>) -> Browser {
        let token = app::auth::Token::generate();
        site.db.owner.execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at, idle_timeout)
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '1 day', interval '1 day')",
            &[&account, &token.hash().as_slice()],
        ).await.unwrap();
        Browser { session: Some(token.encode()), visit }
    }
    let mut teacher = concurrent_session(&site, teacher_account, director.visit.clone()).await;
    let mut guardian = concurrent_session(&site, guardian_account, director.visit.clone()).await;
    site.db.owner.execute(
        "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled)
         VALUES ($1,$2,'voice_lessons',true) ON CONFLICT (school_id, membership_id, category)
         DO UPDATE SET enabled = true",
        &[&school, &guardian_membership],
    ).await.unwrap();

    // A lesson of that group is running now, taught by the signed-in teacher.
    site.db.owner.execute(
        "UPDATE sessions s SET status = 'cancelled', cancel_reason = 'office' FROM schools sc
          WHERE sc.id = s.school_id AND s.school_id = $1 AND s.status IN ('scheduled', 'changed')
            AND s.session_date = (now() AT TIME ZONE sc.timezone)::date",
        &[&school],
    ).await.unwrap();
    let session = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0052_0001);
    site.db.owner.execute(
        "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source)
         SELECT $1, sc.id, $3, local.at::date,
                CASE WHEN (local.at - interval '10 minutes')::date = local.at::date
                     THEN (local.at - interval '10 minutes')::time ELSE time '00:00' END,
                CASE WHEN (local.at + interval '50 minutes')::date = local.at::date
                     THEN (local.at + interval '50 minutes')::time ELSE time '23:59:59' END,
                st.id, 'one_off'
           FROM schools sc
           JOIN memberships m ON m.school_id = sc.id AND m.account_id = $4 AND m.role = 'teacher'
           JOIN staff st ON (st.school_id, st.person_id) = (m.school_id, m.person_id),
                LATERAL (SELECT now() AT TIME ZONE sc.timezone AS at) local
          WHERE sc.id = $2",
        &[&session, &school, &group, &teacher_account],
    ).await.unwrap();

    let setup_path = format!("/s/{slug}/teacher/sessions/{session}/voice-lesson");
    let setup = site.get(&setup_path, &teacher, false).await;
    assert_eq!(setup.status, StatusCode::OK, "{}", setup.body);
    let hidden = |name| setup.body.split(&format!("name=\"{name}\" value=\"")).nth(1).unwrap().split('"').next().unwrap();
    let lesson = hidden("client_id");
    let start = format!("client_id={lesson}&revision={}&audience=selected&pupil={pupil}", hidden("revision"));
    let response = site.post(&setup_path, &mut teacher, &start, address).await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    assert_eq!(site.post(&setup_path, &mut teacher, &start, address).await.location(), response.location());
    let host = response.location();
    let guest = format!("/s/{slug}/guardian/voice-lessons/{lesson}?child={pupil}");
    let emails = site.db.owner.query(
        "SELECT id FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_email' AND body LIKE $2",
        &[&school, &format!("%{guest}%")],
    ).await.unwrap();
    assert_eq!(emails.len(), 1);
    let message: Uuid = emails[0].get(0);
    assert!(site.get(&format!("/demo/mailbox/{message}"), &guardian, false).await.body.contains(&format!("href=\"{guest}\"")));
    assert_eq!(site.get(&guest.replace(&pupil.to_string(), &group.to_string()), &guardian, false).await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.post(&guest, &mut guardian, &format!("command=join&child={pupil}"), address).await.status, StatusCode::SEE_OTHER);
    // FR-008: the invited child's Home and schedule mark the running lesson.
    for page in [format!("/s/{slug}/guardian/?child={pupil}"), format!("/s/{slug}/guardian/child/{pupil}/schedule")] {
        let body = site.get(&page, &guardian, false).await.body;
        assert!(body.contains("data-testid=\"voice-live\"") && body.contains(&format!("href=\"{guest}\"")), "{page}");
    }
    let mut second_device = concurrent_session(&site, guardian_account, guardian.visit.clone()).await;
    let attempted = site.post(&guest, &mut second_device, &format!("command=join&child={pupil}"), address).await;
    assert_eq!(attempted.status, StatusCode::CONFLICT);
    assert!(attempted.body.contains("value=\"takeover\""));
    assert_eq!(site.post(&guest, &mut second_device, &format!("command=takeover&child={pupil}&generation=1"), address).await.status, StatusCode::SEE_OTHER);
    assert_eq!(site.post(&guest, &mut guardian, &format!("command=raise&child={pupil}&generation=1"), address).await.status, StatusCode::CONFLICT);
    let mut guardian = second_device;
    let speaking = format!("child={pupil}&generation=2");
    assert_eq!(site.post(&guest, &mut guardian, &format!("command=raise&{speaking}"), address).await.status, StatusCode::SEE_OTHER);
    let hand = site.get(&host, &teacher, false).await;
    assert!(hand.body.contains("value=\"offer\""), "teacher sees raised hand");
    assert_eq!(site.post(&host, &mut teacher, &format!("command=offer&generation=1&pupil={pupil}"), address).await.status, StatusCode::SEE_OTHER);
    assert_eq!(site.post(&guest, &mut guardian, &format!("command=accept&{speaking}"), address).await.status, StatusCode::SEE_OTHER);
    assert!(site.get(&guest, &guardian, false).await.body.contains("data-seat-speaking=\"true\""));
    assert_eq!(site.post(&host, &mut teacher, "command=end&generation=1&confirmed=1", address).await.status, StatusCode::SEE_OTHER);
    assert!(site.get(&guest, &guardian, false).await.body.contains("data-ended=\"true\""));
    assert_eq!(site.post(&guest, &mut guardian, &format!("command=join&child={pupil}"), address).await.status, StatusCode::CONFLICT);
}

/// 064 FR-053: a changed lesson's alert lands in the copy's mailbox, with its line, and nowhere else.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_moved_lesson_reaches_the_copys_mailbox_with_its_new_time() {
    use access_tests::new_id;
    use app::inbox::delivery;
    use db::timetable_changes::apply::{self, Confirm};
    use db::timetable_changes::preview::{self, ChangeRequest};
    use db::timetable_changes::{Action, Scope};
    use serde_json::json;

    let Some(site) = site().await else { return };
    let address = "192.0.2.52";
    let (browser, slug) = site.enter("guardian", address).await;
    let guardian = site.membership(&slug, "guardian").await;
    let director = site.membership(&slug, "director").await;
    let school: uuid::Uuid = site.db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
    site.everyone_wants_email(school).await;
    let result = site.inbox_api(Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), &browser, &json!({"kind": "demo"}), new_id()).await;
    assert_eq!(result.status, StatusCode::CREATED, "{}", result.body);
    let lesson = site.db.owner.query_one(
        "SELECT s.id, s.session_date FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
         JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
         JOIN group_enrolments e ON e.school_id = l.school_id AND e.student_id = l.student_id
         JOIN sessions s ON s.school_id = e.school_id AND s.group_id = e.group_id AND daterange(e.starts_on, e.ends_on) @> s.session_date
         WHERE m.id = $1 AND s.status = 'scheduled' AND s.locked_at IS NULL AND s.session_date > current_date + 1
         ORDER BY s.session_date, s.start_time, s.id LIMIT 1", &[&guardian],
    ).await.unwrap();
    let (session, date): (uuid::Uuid, chrono::NaiveDate) = (lesson.get(0), lesson.get(1));
    let at = |h| chrono::NaiveTime::from_hms_opt(h, 0, 0).unwrap();

    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, director).await;
    let change = ChangeRequest { date: Some(date), start: Some(at(21)), end: Some(at(22)), ..ChangeRequest::new(Action::Move, session) };
    let shown = preview::preview(&req, &change).await.unwrap();
    assert!(shown.once.allowed, "{:?}", shown.once.findings);
    let confirm = Confirm { client_id: new_id(), scope: Scope::Once, notify_families: true, replace: false, fingerprints: shown.fingerprints, channel: "web",
        change_id: new_id(), publication_id: new_id(), assignment_id: new_id() };
    let done = apply::apply(&req, &change, &confirm).await.unwrap();
    req.commit().await.unwrap();

    let db = Db::new(TestSource(site.db.clone()));
    let (_, _, ports) = app::demo::mailer::outbound(db.clone(), clock);
    let settings = ServiceSettings { app_origin: "http://localhost:8857".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() };
    let mut work: std::collections::VecDeque<_> = std::collections::VecDeque::new();
    for intent_id in done.intents.into_iter().flatten() {
        site.db.owner.execute("UPDATE inbox_alert_intents SET feature_ready_at = now() WHERE id = $1", &[&intent_id]).await.unwrap();
        work.push_back(delivery::Work::InboxFanout { school_id: school, intent_id });
    }
    while let Some(message) = work.pop_front() {
        work.extend(delivery::process(&db, &ports, &settings, message, clock()).await.unwrap());
    }
    let bodies: Vec<String> = site.db.owner
        .query("SELECT body FROM demo_mailbox WHERE school_id = $1 AND kind = 'inbox_push'", &[&school])
        .await.unwrap().iter().map(|r| r.get(0)).collect();
    assert!(bodies.iter().any(|b| b.contains("21:00") || b.contains("٢١:٠٠")), "{bodies:?}");
}
