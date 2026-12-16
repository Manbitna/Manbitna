//! The demo school over HTTP, against the real router, templates and migrations (feature 010 T013;
//! quickstart V1 to V4, V6 to V8, V10 and V13): the entrance, the role pick, the demo bar, the role
//! change, start over, the closed sign-in, the refusals, and the API for Android.
//!
//! Built with `--features demo`; the database suites skip without `DATABASE_URL_OWNER` unless
//! `MANBITNA_REQUIRE_DB=1`.
#![cfg(feature = "demo")]

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::demo::ANCHOR;
use app::auth::Token;
use app::demo::{PERSONAS, Settings};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, QueueError, QueuedInvitation, Quota};
use app::services::{Inline, MemoryLogoStore, Services, Settings as ServiceSettings, Unlimited};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use serde_json::{Value, json};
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

/// A queue that sends nothing: the demo has no email queue (research R6).
struct NoQueue;

impl EmailQueue for NoQueue {
    fn enqueue<'a>(
        &'a self,
        _m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async { Ok(()) })
    }
}

/// The clock of the site, a day of the anchor week unless a test moves it.
fn clock() -> u64 {
    u64::try_from(
        ANCHOR
            .and_hms_opt(9, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis(),
    )
    .unwrap()
        + 3 * 86_400_000
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    site_with(Settings::default()).await
}

async fn site_with(settings: Settings) -> Option<Site> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    let db = Arc::new(db);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: ServiceSettings {
            app_origin: "http://localhost:8857".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(NoQueue), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let config = Config {
        now_ms: clock,
        ..Config::default()
    };
    let app = router(config)
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services))
        .layer(axum::Extension(settings));
    Some(Site { app, db })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> String {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }

    /// The value of a cookie set by this reply, `None` when it is not set (or is cleared).
    fn cookie(&self, name: &str) -> Option<String> {
        self.headers
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| {
                c.strip_prefix(&format!("{name}="))
                    .map(|rest| rest.split(';').next().unwrap_or_default().to_string())
            })
            .filter(|v| !v.is_empty())
    }

    fn location(&self) -> String {
        self.header("location")
    }
}

/// A browser: the cookies it keeps.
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
        // A cleared visit cookie: the browser forgets it.
        if reply
            .headers
            .get_all("set-cookie")
            .iter()
            .any(|c| c.to_str().unwrap_or_default().starts_with("mb_demo=;"))
        {
            self.visit = None;
        }
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn get(&self, uri: &str, browser: &Browser) -> Reply {
        let mut b = Request::builder().uri(uri);
        if !browser.cookies().is_empty() {
            b = b.header("cookie", browser.cookies());
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn post(&self, uri: &str, browser: &mut Browser, body: &str) -> Reply {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin");
        if !browser.cookies().is_empty() {
            b = b.header("cookie", browser.cookies());
        }
        let reply = self
            .send(b.body(Body::from(body.to_string())).unwrap())
            .await;
        browser.learn(&reply);
        reply
    }

    /// A first pick as a persona from a fresh browser at an address.
    async fn pick(&self, persona: &str, address: &str) -> (Browser, Reply) {
        let mut browser = Browser::default();
        let req = Request::builder()
            .method(Method::POST)
            .uri("/demo/enter")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cf-connecting-ip", address.to_string())
            .body(Body::from(format!("persona={persona}&lang=ar")))
            .unwrap();
        let reply = self.send(req).await;
        browser.learn(&reply);
        (browser, reply)
    }

    async fn api(
        &self,
        method: Method,
        uri: &str,
        bearer: Option<&str>,
        visit: Option<&str>,
        body: Option<Value>,
        address: &str,
    ) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("cf-connecting-ip", address.to_string());
        if let Some(t) = bearer {
            b = b.header("authorization", format!("Bearer {t}"));
        }
        if let Some(v) = visit {
            b = b.header("x-demo-visit", v.to_string());
        }
        self.send(
            b.body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
                .unwrap(),
        )
        .await
    }
}

fn slug_of(location: &str) -> String {
    location.split('/').nth(2).unwrap_or_default().to_string()
}

async fn copies(site: &Site) -> i64 {
    site.db
        .owner
        .query_one("SELECT count(*) FROM demo_copies", &[])
        .await
        .unwrap()
        .get(0)
}

// ---------------------------------------------------------------------------------------------
// V1: the entrance

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_entrance_lists_the_seven_personas_with_the_warning_in_three_languages() {
    let Some(site) = site().await else { return };
    let browser = Browser::default();
    for (lang, warning, dir) in [
        ("ar", "لا تُدخل بيانات شخصية حقيقية", "rtl"),
        ("fr", "Ne saisissez aucune donnée personnelle réelle", "ltr"),
        ("en", "Do not type real personal data", "ltr"),
    ] {
        let page = site.get(&format!("/?lang={lang}"), &browser).await;
        assert_eq!(page.status, StatusCode::OK, "{lang}");
        assert!(
            page.body
                .contains(&format!("<html lang=\"{lang}\" dir=\"{dir}\"")),
            "{lang}"
        );
        assert!(
            page.body.contains(warning),
            "{lang}: the warning is missing"
        );
        for key in PERSONAS {
            assert!(
                page.body
                    .contains(&format!("data-testid=\"persona-{key}\"")),
                "{lang}: {key}"
            );
        }
        // A fictional person's name and the one line of what the role sees are on every row.
        assert!(page.body.contains("نبيلة حداد") || page.body.contains("Nabila Haddad"));
        assert_eq!(page.body.matches("name=\"persona\"").count(), 7);
        assert!(
            page.body.contains("lang=en") && page.body.contains("lang=fr"),
            "the language switch"
        );
        // FR-015: never indexed.
        assert_eq!(page.header("x-robots-tag"), "noindex, nofollow");
        assert!(
            page.body
                .contains("<meta name=\"robots\" content=\"noindex\">")
        );
        assert_eq!(page.header("cache-control"), "no-store");
    }
    // Without a language the request's own is used, Arabic by default.
    let page = site.get("/", &browser).await;
    assert!(page.body.contains("<html lang=\"ar\""));
}

// ---------------------------------------------------------------------------------------------
// V2: first pick, every persona, with the bar

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn entering_as_each_persona_lands_on_that_personas_home_with_the_demo_bar() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 1000,
    })
    .await
    else {
        return;
    };
    let expected_role = [
        ("director", "director"),
        ("administrator", "administrator"),
        ("finance_officer", "finance_officer"),
        ("teacher", "teacher"),
        ("guardian", "guardian"),
        ("student", "student"),
        ("adult_learner", "student"),
    ];
    for (persona, role) in expected_role {
        let (browser, reply) = site.pick(persona, "198.51.100.1").await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{persona}");
        let home = reply.location();
        assert!(
            home.starts_with("/s/demo-") && home.ends_with(&format!("/{role}/")),
            "{persona}: {home}"
        );
        // The cookies of the research: the visit and the ordinary session, both HttpOnly and Secure.
        for cookie in reply.headers.get_all("set-cookie") {
            let c = cookie.to_str().unwrap();
            assert!(
                c.contains("HttpOnly") && c.contains("Secure") && c.contains("SameSite=Lax"),
                "{c}"
            );
        }
        assert!(browser.session.is_some() && browser.visit.is_some());
        let page = site.get(&home, &browser).await;
        assert_eq!(page.status, StatusCode::OK, "{persona}: {home}");
        assert!(
            page.body.contains("data-testid=\"demo-bar\""),
            "{persona}: no demo bar"
        );
        assert!(page.body.contains("مدرسة تجريبية"));
        assert!(
            page.body
                .contains(&format!("<option value=\"{persona}\" selected>")),
            "{persona} is not the selected role"
        );
        assert!(
            page.body.contains("action=\"/demo/role\"")
                && page.body.contains("action=\"/demo/start-over\"")
        );
        assert_eq!(page.header("x-robots-tag"), "noindex, nofollow");
        assert!(page.body.contains("name=\"robots\""));
    }
    assert_eq!(copies(&site).await, 7);
}

// ---------------------------------------------------------------------------------------------
// V3, V4: role change, no extra rights

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_role_change_keeps_the_copy_and_revokes_the_previous_session() {
    let Some(site) = site().await else { return };
    let (mut browser, reply) = site.pick("director", "198.51.100.2").await;
    let director_home = reply.location();
    let slug = slug_of(&director_home);
    let old_session = browser.session.clone().unwrap();
    let visit = browser.visit.clone().unwrap();

    let changed = site
        .post("/demo/role", &mut browser, "persona=teacher&lang=ar")
        .await;
    assert_eq!(changed.status, StatusCode::SEE_OTHER);
    let teacher_home = changed.location();
    assert_eq!(slug_of(&teacher_home), slug, "the same copy");
    assert!(teacher_home.ends_with("/teacher/"));
    assert_eq!(browser.visit.as_deref(), Some(visit.as_str()));
    assert_ne!(browser.session.as_deref(), Some(old_session.as_str()));
    assert_eq!(
        site.get(&teacher_home, &browser).await.status,
        StatusCode::OK
    );
    assert_eq!(copies(&site).await, 1, "no second copy");

    // The previous session no longer works: it is revoked, with the reason of the research.
    let stale = Browser {
        session: Some(old_session.clone()),
        visit: Some(visit),
    };
    let reply = site.get(&director_home, &stale).await;
    assert_eq!(
        reply.status,
        StatusCode::SEE_OTHER,
        "a revoked session is sent away"
    );
    let reason: Option<String> = site
        .db
        .owner
        .query_one(
            "SELECT revoked_reason FROM auth_sessions WHERE token_hash = $1",
            &[&Token::parse(&old_session).unwrap().hash().to_vec()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(reason.as_deref(), Some("demo role change"));

    // The teacher sees only her groups: three of the copy's eight (V3).
    let groups = site
        .get(&format!("/s/{slug}/teacher/groups"), &browser)
        .await;
    assert_eq!(groups.status, StatusCode::OK);
    assert!(groups.body.contains("الأولى أ") && groups.body.contains("العربية للمبتدئين"));
    assert!(
        !groups.body.contains("الثالثة أ"),
        "a group of another teacher is listed"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardian_gets_403_on_a_directors_page_as_in_the_product() {
    let Some(site) = site().await else { return };
    let (browser, reply) = site.pick("guardian", "198.51.100.3").await;
    let slug = slug_of(&reply.location());
    for path in [
        "director/",
        "director/admin/people",
        "administrator/students",
        "director/finance/tuition",
    ] {
        let page = site.get(&format!("/s/{slug}/{path}"), &browser).await;
        assert_eq!(page.status, StatusCode::FORBIDDEN, "{path}");
    }
    // Nothing of another copy either: a slug that is not hers is refused alike.
    let (_other, other_reply) = site.pick("director", "198.51.100.3").await;
    let other_slug = slug_of(&other_reply.location());
    assert_ne!(slug, other_slug);
    assert_eq!(
        site.get(&format!("/s/{other_slug}/guardian/"), &browser)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------------------------
// Sign-in and invitations are closed

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sign_in_leads_back_to_the_entrance_and_an_invitation_cannot_be_accepted() {
    let Some(site) = site().await else { return };
    let mut browser = Browser::default();
    for path in ["/sign-in", "/sign-in/code?email=a@example.test"] {
        let reply = site.get(path, &browser).await;
        assert_eq!(
            (reply.status, reply.location().as_str()),
            (StatusCode::SEE_OTHER, "/"),
            "{path}"
        );
    }
    let reply = site
        .post("/sign-in", &mut browser, "email=a%40example.test")
        .await;
    assert_eq!(
        (reply.status, reply.location().as_str()),
        (StatusCode::SEE_OTHER, "/"),
        "no code is ever requested"
    );
    assert_eq!(
        site.db
            .owner
            .query_one("SELECT count(*) FROM sign_in_codes", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );

    // An invitation of a copy: readable, not acceptable. No account is created from its address.
    let (_b, reply) = site.pick("director", "198.51.100.4").await;
    let slug = slug_of(&reply.location());
    let token = Token::generate();
    site.db
        .owner
        .execute(
            "INSERT INTO invitations (id, school_id, membership_id, email, token_hash, expires_at, created_by) \
             SELECT $1, m.school_id, m.id, 'someone@example.test', $2, now() + interval '3 days', m.created_by \
               FROM memberships m JOIN schools s ON s.id = m.school_id WHERE s.slug = $3 AND m.status = 'invited'",
            &[&access_tests::new_id(), &token.hash().to_vec(), &slug],
        )
        .await
        .unwrap();
    let page = site.get(&format!("/i/{}", token.encode()), &browser).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(
        page.body
            .contains("قبول الدعوات غير متاح في المدرسة التجريبية"),
        "the notice"
    );
    assert!(
        !page.body.contains("action=\"/i/"),
        "an accept form is offered"
    );
    let reply = site
        .post(&format!("/i/{}", token.encode()), &mut browser, "")
        .await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    assert_eq!(reply.location(), format!("/i/{}", token.encode()));
    assert!(
        reply.cookie("__Host-mb_session").is_none(),
        "no session from an invitation"
    );
    let status: String = site
        .db
        .owner
        .query_one(
            "SELECT status::text FROM invitations WHERE token_hash = $1",
            &[&token.hash().to_vec()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(status, "pending");
    // The API's ways to a session that the entrance does not give do not exist.
    for (method, path) in [
        (Method::POST, "/api/v1/auth/code/request"),
        (Method::POST, "/api/v1/auth/code/verify"),
        (Method::POST, "/api/v1/auth/invitations/accept"),
    ] {
        let reply = site
            .api(method, path, None, None, Some(json!({})), "198.51.100.4")
            .await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{path}");
    }
}

// ---------------------------------------------------------------------------------------------
// V7, V8: coming back, start over, a copy that ended

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn coming_back_continues_and_start_over_gives_a_fresh_copy_as_the_same_persona() {
    let Some(site) = site().await else { return };
    let (mut browser, reply) = site.pick("director", "198.51.100.5").await;
    let first_slug = slug_of(&reply.location());

    // The entrance says "continue where you left off" for a live copy.
    let entrance = site.get("/?lang=en", &browser).await;
    assert!(entrance.body.contains("You have a copy of the school"));
    assert!(entrance.cookie("mb_demo").is_none());

    // A change in the copy, then start over.
    let before: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM campuses", &[])
        .await
        .unwrap()
        .get(0);
    site.db
        .owner
        .execute(
            "UPDATE groups SET label = 'تغيير' WHERE id = (SELECT g.id FROM groups g JOIN schools s ON s.id = g.school_id WHERE s.slug = $1 ORDER BY g.id LIMIT 1)",
            &[&first_slug],
        )
        .await
        .unwrap();
    let started = site
        .post("/demo/start-over", &mut browser, "persona=director&lang=ar")
        .await;
    assert_eq!(started.status, StatusCode::SEE_OTHER);
    let new_slug = slug_of(&started.location());
    assert_ne!(new_slug, first_slug);
    assert!(
        started.location().ends_with("/director/"),
        "the same persona"
    );
    assert_eq!(copies(&site).await, 1, "the old copy no longer exists");
    let gone: i64 = site
        .db
        .owner
        .query_one(
            "SELECT count(*) FROM schools WHERE slug = $1",
            &[&first_slug],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(gone, 0);
    let changed: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM groups g JOIN schools s ON s.id = g.school_id WHERE s.slug = $1 AND g.label = 'تغيير'", &[&new_slug])
        .await
        .unwrap()
        .get(0);
    assert_eq!(changed, 0, "the earlier changes are gone");
    assert_eq!(
        site.get(&started.location(), &browser).await.status,
        StatusCode::OK
    );
    let after: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM campuses", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        before, after,
        "the school count is steady: one copy left, one arrived"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_that_has_ended_is_a_notice_on_the_entrance_and_the_cookie_is_cleared() {
    let Some(site) = site().await else { return };
    let (mut browser, reply) = site.pick("teacher", "198.51.100.6").await;
    let slug = slug_of(&reply.location());
    site.db
        .owner
        .execute(
            "SELECT app.demo_erase_copy(id) FROM schools WHERE slug = $1",
            &[&slug],
        )
        .await
        .unwrap();

    let entrance = site.get("/?lang=en", &browser).await;
    assert_eq!(entrance.status, StatusCode::OK);
    assert!(entrance.body.contains("has ended"), "the notice");
    assert!(
        entrance.header("set-cookie").starts_with("mb_demo=;"),
        "the visit is forgotten"
    );
    // A role change with the old visit shows the same notice and starts nothing.
    let reply = site
        .post("/demo/role", &mut browser, "persona=director&lang=en")
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(reply.body.contains("has ended"));
    assert_eq!(copies(&site).await, 0);
    // The next pick starts a new copy.
    let (_b, picked) = site.pick("teacher", "198.51.100.6").await;
    assert_eq!(picked.status, StatusCode::SEE_OTHER);
    assert_eq!(copies(&site).await, 1);
}

// ---------------------------------------------------------------------------------------------
// V13: limits and capacity, as the visitor meets them

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_limit_and_a_full_demo_are_banners_on_the_entrance_with_status_429() {
    let Some(site) = site_with(Settings {
        max_copies: 2,
        copies_per_hour: 2,
    })
    .await
    else {
        return;
    };
    for _ in 0..2 {
        let (_b, reply) = site.pick("student", "203.0.113.9").await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER);
    }
    let (browser, reply) = site.pick("student", "203.0.113.9").await;
    assert_eq!(reply.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        reply.body.contains("بدأت نسخًا كثيرة في ساعة واحدة"),
        "the limit message"
    );
    assert!(
        browser.session.is_none() && browser.visit.is_none(),
        "nothing is set for a refused pick"
    );
    // Another address meets the capacity: both copies are fresh, so the demo is busy.
    let (_b, reply) = site.pick("student", "203.0.113.10").await;
    assert_eq!(reply.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        reply.body.contains("المدرسة التجريبية مزدحمة الآن"),
        "the busy message"
    );
    assert_eq!(copies(&site).await, 2);
    // An unknown role is not a pick.
    let (_b, reply) = site.pick("operator", "203.0.113.11").await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(copies(&site).await, 2);
}

// ---------------------------------------------------------------------------------------------
// The API for Android (T021, T031)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_stores_the_client_kind_of_every_demo_session() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 100,
    })
    .await
    else {
        return;
    };
    let address = "192.0.2.70";
    let client_of = |session: &Value| {
        let hash = Token::parse(session["session_token"].as_str().unwrap())
            .unwrap()
            .hash()
            .to_vec();
        let site = &site;
        async move {
            site.db
                .owner
                .query_one(
                    "SELECT client::text FROM auth_sessions WHERE token_hash = $1",
                    &[&hash],
                )
                .await
                .unwrap()
                .get::<_, String>(0)
        }
    };
    let entered = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "teacher", "client": "ios"})),
            address,
        )
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    let (session, visit) = (
        entered.json(),
        entered.json()["visit_token"].as_str().unwrap().to_string(),
    );
    assert_eq!(client_of(&session).await, "ios");
    // An app session carries no browser label (001 FR-010a): the User-Agent of an app is not a browser.
    let hash = Token::parse(session["session_token"].as_str().unwrap())
        .unwrap()
        .hash()
        .to_vec();
    let label: Option<String> = site
        .db
        .owner
        .query_one(
            "SELECT device_label FROM auth_sessions WHERE token_hash = $1",
            &[&hash],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(label, None);
    let changed = site
        .api(
            Method::POST,
            "/api/v1/demo/role",
            None,
            Some(&visit),
            Some(json!({"persona": "director"})),
            address,
        )
        .await;
    assert_eq!(
        client_of(&changed.json()).await,
        "android",
        "omitted stays android"
    );
    let changed = site
        .api(
            Method::POST,
            "/api/v1/demo/role",
            None,
            Some(&visit),
            Some(json!({"persona": "teacher", "client": "ios"})),
            address,
        )
        .await;
    assert_eq!(client_of(&changed.json()).await, "ios");
    let started = site
        .api(
            Method::POST,
            "/api/v1/demo/start-over",
            None,
            Some(&visit),
            Some(json!({"persona": "teacher", "client": "ios"})),
            address,
        )
        .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.body);
    assert_eq!(client_of(&started.json()).await, "ios");
    let bad = site
        .api(
            Method::POST,
            "/api/v1/demo/role",
            None,
            Some(&visit),
            Some(json!({"persona": "teacher", "client": "web"})),
            address,
        )
        .await;
    assert!(bad.status.is_client_error(), "{}", bad.status);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_lists_personas_enters_changes_role_and_starts_over() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 100,
    })
    .await
    else {
        return;
    };
    let address = "192.0.2.50";
    let list = site
        .api(
            Method::GET,
            "/api/v1/demo/personas",
            None,
            None,
            None,
            address,
        )
        .await;
    assert_eq!(list.status, StatusCode::OK);
    let body = list.json();
    assert_eq!(body["has_copy"], false);
    assert_eq!(body["personas"].as_array().unwrap().len(), 7);
    assert_eq!(body["personas"][0]["key"], "director");
    assert!(body["personas"][0]["description"].as_str().unwrap().len() > 10);

    // Enter: a session token to use as Bearer, exactly like the code sign-in's.
    let entered = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "teacher"})),
            address,
        )
        .await;
    assert_eq!(entered.status, StatusCode::OK, "{}", entered.body);
    let session = entered.json();
    assert_eq!(session["persona"], "teacher");
    let (token, visit, membership) = (
        session["session_token"].as_str().unwrap().to_string(),
        session["visit_token"].as_str().unwrap().to_string(),
        session["membership_id"].as_str().unwrap().to_string(),
    );
    let home = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{membership}/home"),
            Some(&token),
            None,
            None,
            address,
        )
        .await;
    assert_eq!(home.status, StatusCode::OK, "{}", home.body);
    let with_visit = site
        .api(
            Method::GET,
            "/api/v1/demo/personas",
            None,
            Some(&visit),
            None,
            address,
        )
        .await;
    assert_eq!(with_visit.json()["has_copy"], true);

    // Another role of the same copy; the earlier token is revoked.
    let changed = site
        .api(
            Method::POST,
            "/api/v1/demo/role",
            Some(&token),
            Some(&visit),
            Some(json!({"persona": "director"})),
            address,
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    let second = changed.json();
    assert_eq!(second["visit_token"], visit.as_str(), "the same visit");
    let old = site
        .api(
            Method::GET,
            &format!("/api/v1/m/{membership}/home"),
            Some(&token),
            None,
            None,
            address,
        )
        .await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
    assert_eq!(copies(&site).await, 1);

    // Start over as the same persona, found from the session when the body does not say.
    let started = site
        .api(
            Method::POST,
            "/api/v1/demo/start-over",
            Some(second["session_token"].as_str().unwrap()),
            Some(&visit),
            None,
            address,
        )
        .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.body);
    assert_eq!(started.json()["persona"], "director");
    assert_ne!(
        started.json()["membership_id"],
        second["membership_id"],
        "a fresh copy has fresh memberships"
    );
    assert_eq!(copies(&site).await, 1);

    // The refusals are problem details with the stable codes.
    let ended = site
        .api(
            Method::POST,
            "/api/v1/demo/role",
            None,
            Some(&Token::generate().encode()),
            Some(json!({"persona": "teacher"})),
            address,
        )
        .await;
    assert_eq!(ended.status, StatusCode::CONFLICT);
    assert_eq!(ended.json()["code"], "demo_copy_ended");
    assert_eq!(ended.header("content-type"), "application/problem+json");
    let unknown = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            Some(&visit),
            Some(json!({"persona": "operator"})),
            address,
        )
        .await;
    assert_eq!(unknown.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unknown.json()["code"], "demo_unknown_persona");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_refusals_are_busy_and_rate_limited() {
    let Some(site) = site_with(Settings {
        max_copies: 2,
        copies_per_hour: 1,
    })
    .await
    else {
        return;
    };
    let first = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "student"})),
            "192.0.2.60",
        )
        .await;
    assert_eq!(first.status, StatusCode::OK);
    // The same address again within the hour: the limit, before the capacity.
    let limited = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "student"})),
            "192.0.2.60",
        )
        .await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.json()["code"], "demo_rate_limited");
    let second = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "student"})),
            "192.0.2.61",
        )
        .await;
    assert_eq!(second.status, StatusCode::OK);
    // Two fresh copies fill the demo of two: another address finds it busy.
    let busy = site
        .api(
            Method::POST,
            "/api/v1/demo/enter",
            None,
            None,
            Some(json!({"persona": "student"})),
            "192.0.2.62",
        )
        .await;
    assert_eq!(busy.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(busy.json()["code"], "demo_busy");
    assert_eq!(copies(&site).await, 2);
}

// ---------------------------------------------------------------------------------------------
// The startup guard (T018; research R1)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_demo_build_refuses_a_database_that_holds_a_school_that_is_not_the_demo() {
    let Some(site) = site().await else { return };
    let handle = Db::new(TestSource(site.db.clone()));
    // The test database also holds the two fixture schools: a demo build must refuse to run on it.
    let refused = app::demo::check_database(&handle)
        .await
        .expect_err("fixture schools are not demo schools");
    assert!(
        refused.contains("neither the demo template nor a demo copy"),
        "{refused}"
    );
    // With only the template and copies, it starts.
    site.db
        .owner
        .execute(
            "SELECT app.demo_erase_school(id) FROM schools WHERE slug IN ('sidr', 'nour')",
            &[],
        )
        .await
        .unwrap();
    app::demo::check_database(&handle)
        .await
        .expect("only the template: the guard passes");
    let (_b, reply) = site.pick("teacher", "198.51.100.40").await;
    assert_eq!(reply.status, StatusCode::SEE_OTHER);
    app::demo::check_database(&handle)
        .await
        .expect("the template and a copy: the guard passes");
    // A school of any other kind, even a closed one, is a refusal.
    site.db
        .owner
        .execute(
            "INSERT INTO schools (id, slug, name_ar, timezone, currency, palette_id, typeface) \
             VALUES ($1, 'real-school', 'مدرسة', 'Africa/Algiers', 'DZD', 'sidr', 'readex_pro')",
            &[&access_tests::new_id()],
        )
        .await
        .unwrap();
    assert!(app::demo::check_database(&handle).await.is_err());
}

// ---------------------------------------------------------------------------------------------
// V16: imports take only the sample rosters (T044; FR-013)

impl Site {
    /// A JSON request of the island, as the browser sends it.
    async fn island(
        &self,
        method: Method,
        uri: &str,
        browser: &Browser,
        body: Option<Value>,
    ) -> Reply {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("sec-fetch-site", "same-origin")
            .header("cookie", browser.cookies())
            .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
            .unwrap();
        self.send(req).await
    }
}

/// The first row of the sample roster, as the island uploads it.
fn sample_row() -> Value {
    json!({
        "row_no": 2,
        "student": { "name_ar": "ياسين العلوي", "name_latin": "Yassine Alaoui", "date_of_birth": "2014-05-12", "sex": "ذكر" },
        "guardians": [{ "name_ar": "سعاد العلوي", "relationship": "أم", "phone": "+213555800001" }]
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_import_offers_the_sample_rosters_and_refuses_any_other_file() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 1000,
    })
    .await
    else {
        return;
    };
    let (browser, reply) = site.pick("administrator", "198.51.100.50").await;
    let slug = slug_of(&reply.location());
    let base = format!("/s/{slug}/administrator/students/import");

    // The start page offers the samples as one-click choices and tells the island which files it takes.
    let page = site.get(&base, &browser).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("data-testid=\"import-samples\""));
    for file in ["roster-sample.csv", "roster-sample.xlsx"] {
        assert!(
            page.body
                .contains(&format!("data-testid=\"import-sample-{file}\"")),
            "{file}"
        );
    }
    assert!(page.body.contains("data-only-files=\"roster-sample.csv|roster-sample.xlsx|roster-sample-semicolon.csv|roster-sample-windows-1256.csv\""));

    // Any other file is refused by the server, the island's own check apart.
    let batch = |name: &str| json!({ "file_name": name, "source_format": "csv", "date_format": "auto", "rows_expected": 1 });
    let own = site
        .island(
            Method::POST,
            &format!("{base}/batches"),
            &browser,
            Some(batch("my-students.csv")),
        )
        .await;
    assert!(
        own.status.is_client_error(),
        "a file of one's own: {} {}",
        own.status,
        own.body
    );

    // Renaming is no way round: a batch called like a sample takes only that sample's rows.
    let started = site
        .island(
            Method::POST,
            &format!("{base}/batches"),
            &browser,
            Some(batch("roster-sample.csv")),
        )
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.body);
    let id = started.json()["batch_id"].as_str().unwrap().to_string();
    let mut other = sample_row();
    other["student"]["name_ar"] = json!("اسم حقيقي");
    let refused = site
        .island(
            Method::PUT,
            &format!("{base}/{id}/chunks/0"),
            &browser,
            Some(json!({ "rows": [other] })),
        )
        .await;
    assert!(
        refused.status.is_client_error(),
        "{} {}",
        refused.status,
        refused.body
    );
    let accepted = site
        .island(
            Method::PUT,
            &format!("{base}/{id}/chunks/0"),
            &browser,
            Some(json!({ "rows": [sample_row()] })),
        )
        .await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.body);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sample_roster_imports_into_the_copy_with_one_click() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 1000,
    })
    .await
    else {
        return;
    };
    let (mut browser, reply) = site.pick("administrator", "198.51.100.51").await;
    let slug = slug_of(&reply.location());
    let base = format!("/s/{slug}/administrator/students/import");
    let students = || async {
        site.db.owner.query_one("SELECT count(*) FROM students s JOIN schools c ON c.id = s.school_id WHERE c.slug = $1", &[&slug]).await.unwrap().get::<_, i64>(0)
    };
    let before = students().await;

    let started = site
        .post(
            &format!("{base}/sample"),
            &mut browser,
            "sample=roster-sample.csv",
        )
        .await;
    assert_eq!(started.status, StatusCode::SEE_OTHER, "{}", started.body);
    let batch = started.location();
    assert!(batch.starts_with(&format!("{base}/")), "{batch}");
    let preview = site.get(&batch, &browser).await;
    assert_eq!(preview.status, StatusCode::OK);
    assert!(
        preview.body.contains("roster-sample.csv") && preview.body.contains("ياسين العلوي"),
        "the preview lists the sample's rows"
    );

    // Rows the import flags (a family the copy already knows) need a decision before it applies.
    let flagged = site
        .db
        .owner
        .query("SELECT r.row_no, r.status::text FROM import_rows r JOIN schools s ON s.id = r.school_id WHERE s.slug = $1 AND r.status = 'needs_review'", &[&slug])
        .await
        .unwrap();
    for row in flagged {
        let no: i32 = row.get(0);
        let decision = "skip"; // the point is that the rest of the roster imports
        let decided = site
            .post(
                &format!("{batch}/decisions"),
                &mut browser,
                &format!("row_no={no}&decision={decision}"),
            )
            .await;
        assert_eq!(
            decided.status,
            StatusCode::SEE_OTHER,
            "row {no}: {}",
            decided.status
        );
    }

    // Confirm and apply, as the page does.
    let confirmed = site
        .post(&format!("{batch}/confirm?skip_errors=1"), &mut browser, "")
        .await;
    assert_eq!(
        confirmed.status,
        StatusCode::SEE_OTHER,
        "{}",
        confirmed.body
    );
    for _ in 0..10 {
        let step = site
            .island(Method::POST, &format!("{batch}/apply"), &browser, None)
            .await;
        assert_eq!(step.status, StatusCode::OK, "{}", step.body);
        if step.json()["status"] != "applying" {
            break;
        }
    }
    assert!(
        students().await > before,
        "the sample students are in the copy"
    );

    // A name that is not a sample, posted to the one-click, is refused.
    let unknown = site
        .post(
            &format!("{base}/sample"),
            &mut browser,
            "sample=my-students.csv",
        )
        .await;
    assert!(unknown.status.is_client_error(), "{}", unknown.status);
}

// ---------------------------------------------------------------------------------------------
// V17: things to try (T047; US6)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_suggestion_answers_200_for_its_persona_in_a_fresh_copy() {
    use app::demo::try_list;
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 1000,
    })
    .await
    else {
        return;
    };
    for persona in PERSONAS {
        let (browser, reply) = site.pick(persona, "198.51.100.60").await;
        let home = reply.location();
        let slug = slug_of(&home);
        let role = try_list::role_of(persona).expect("a persona has a role");
        let suggestions = try_list::for_persona(persona);
        assert!(!suggestions.is_empty(), "{persona}");
        let home_page = site.get(&home, &browser).await;
        assert_eq!(home_page.status, StatusCode::OK, "{persona}");
        for suggestion in suggestions {
            let href = try_list::href(&slug, role, suggestion);
            let page = site.get(&href, &browser).await;
            assert_eq!(
                page.status,
                StatusCode::OK,
                "{persona}: {} -> {href}",
                suggestion.id
            );
            // The demo bar's menu links to the same page.
            assert!(
                home_page.body.contains(&format!("href=\"{href}\"")),
                "{persona}: the bar does not link {href}"
            );
        }
    }

    // The entrance lists the titles for every persona, and the API lists them with their paths.
    let entrance = site.get("/?lang=en", &Browser::default()).await;
    assert!(
        entrance.body.contains("data-testid=\"demo-try\"")
            && entrance.body.contains("Enrol a student with two guardians")
    );
    for persona in PERSONAS {
        assert!(
            entrance
                .body
                .contains(&format!("data-testid=\"demo-try-{persona}\"")),
            "{persona}"
        );
    }
    let api = site
        .api(
            Method::GET,
            "/api/v1/demo/personas",
            None,
            None,
            None,
            "198.51.100.61",
        )
        .await;
    let personas = api.json();
    let director = personas["personas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["key"] == "director")
        .unwrap();
    assert!(
        director["try"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["path"] == "/s/{slug}/director/students/new"
                && !t["title"].as_str().unwrap().is_empty())
    );
}

// ---------------------------------------------------------------------------------------------
// FR-016: the operator console shows anonymous counts only (T050)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_operator_console_of_a_demo_shows_the_anonymous_counts() {
    let Some(site) = site_with(Settings {
        max_copies: 150,
        copies_per_hour: 2,
    })
    .await
    else {
        return;
    };
    // Two copies from one address, then a third that the address limit refuses.
    site.pick("director", "198.51.100.70").await;
    site.pick("teacher", "198.51.100.70").await;
    let (_refused, reply) = site.pick("guardian", "198.51.100.70").await;
    assert_eq!(reply.status, StatusCode::TOO_MANY_REQUESTS);
    // The counters follow the database's clock and the console reads the app's fixed clock: put
    // today's row on the app's day, or the test fails on every date but anchor + 3.
    let app_day = chrono::DateTime::from_timestamp_millis(i64::try_from(clock()).unwrap())
        .unwrap()
        .date_naive();
    site.db
        .owner
        .execute(
            "UPDATE demo_daily SET day = $1 WHERE day = current_date",
            &[&app_day],
        )
        .await
        .unwrap();

    let token = Token::generate();
    site.db
        .owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '30 days')",
            &[&access_tests::seed::ids::ACCOUNT_OPERATOR, &token.hash().to_vec()],
        )
        .await
        .unwrap();
    let operator = Browser {
        session: Some(token.encode()),
        visit: None,
    };
    let usage = site.get("/ops/usage", &operator).await;
    assert_eq!(usage.status, StatusCode::OK);
    assert!(
        usage.body.contains("data-testid=\"demo-usage\""),
        "the demo's counts are on the usage page"
    );
    assert!(usage.body.contains("النسخ الحية: 2"), "two live copies");
    // The day's row: 2 created, 0 erased, 0 busy, 1 refused by the address limit.
    let today = site
        .db
        .owner
        .query_one("SELECT day::text FROM demo_daily", &[])
        .await
        .unwrap()
        .get::<_, String>(0);
    let after_day = usage
        .body
        .split(&format!("<bdi class=\"ltr\">{today}</bdi>"))
        .nth(1)
        .expect("today's row");
    let numbers: Vec<&str> = after_day
        .split("<bdi class=\"ltr\">")
        .skip(1)
        .take(4)
        .filter_map(|c| c.split("</bdi>").next())
        .collect();
    assert_eq!(numbers, ["2", "0", "0", "1"], "{numbers:?}");
    // Nothing about a visitor: no address, hashed or not.
    assert!(!usage.body.contains("198.51.100.70"));
}
