//! User story 1 over HTTP, against the real router, templates and migrations (feature 001 T041 to
//! T047): sign-in by email code, the invitation landing, the role homes, the refusal outside the
//! role, and people and invitation administration on web and API.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::seed::{self, ids};
use access_tests::TestDb;
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, MemoryLogoStore, MemoryRateLimiter, RateLimiter, Services, Settings, Unlimited};
use app::{Config, router_for_origin, school_host::WebOrigin};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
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

/// Sends an invitation at once through the dev mailer (no queue, no quota), like the devserver.
struct InlineQueue(DevMailer);

impl EmailQueue for InlineQueue {
    fn enqueue<'a>(&'a self, m: &'a QueuedInvitation, _delay: u32) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0.send(&email).await.map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    mailer: DevMailer,
    #[cfg_attr(feature = "demo", allow(dead_code))]
    logos: Arc<MemoryLogoStore>,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    site_with(Arc::new(Unlimited)).await
}

async fn site_with(code_limiter: Arc<dyn RateLimiter>) -> Option<Site> {
    site_at(code_limiter, "http://localhost:8787".into()).await
}

async fn site_at(code_limiter: Arc<dyn RateLimiter>, origin: WebOrigin) -> Option<Site> {
    site_full(code_limiter, origin, Quota::default()).await
}

async fn site_full(code_limiter: Arc<dyn RateLimiter>, origin: WebOrigin, quota: Quota) -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let logos = Arc::new(MemoryLogoStore::default());
    let app = router_for_origin(Config::default(), &origin);
    let services = Services {
        settings: Settings { app_origin: origin, otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), quota),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: logos.clone(),
        code_limiter,
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let app = app
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services));
    Some(Site { app, mailer, logos, db })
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
    /// The `name=value` pair of a `Set-Cookie` header.
    fn cookie(&self) -> String {
        self.header("set-cookie").split(';').next().unwrap_or_default().to_string()
    }
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned(),
        }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let mut b = Request::builder().uri(uri);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, body: &str) -> Reply {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin");
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::from(body.to_string())).unwrap()).await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let mut b = Request::builder().method(method).uri(uri).header("content-type", "application/json");
        if !token.is_empty() {
            b = b.header("authorization", format!("Bearer {token}"));
        }
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(b.body(body).unwrap()).await
    }

    /// A live web session of the membership's account (as sign-in leaves it); returns the cookie.
    async fn cookie_for(&self, membership: Uuid) -> String {
        format!("__Host-mb_session={}", self.token_for(membership).await)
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

    /// The six-digit code in the last email to `to`.
    fn last_code(&self, to: &str) -> String {
        let mail = self.mailer.outbox().into_iter().rev().find(|e| e.to == to).expect("a code email");
        let text = mail.text;
        let digits: Vec<char> = text.chars().collect();
        (0..digits.len().saturating_sub(5))
            .map(|i| digits[i..i + 6].iter().collect::<String>())
            .find(|w| w.chars().all(|c| c.is_ascii_digit()))
            .expect("six digits in the email")
    }

    /// The invitation token in the last invitation email to `to`.
    fn last_link_token(&self, to: &str) -> String {
        let mail = self.mailer.outbox().into_iter().rev().find(|e| e.to == to).expect("an invitation email");
        let at = mail.text.find("/i/").expect("a link") + 3;
        mail.text[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
    }
}

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_install_requires_a_valid_host_and_never_uses_a_supplied_school() {
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    for path in ["/school.webmanifest", "/school-touch.png"] {
        for host in ["manbitna.com", "unknown.manbitna.com", "a.b.manbitna.com"] {
            assert_eq!(site.get(&format!("https://{host}{path}"), "").await.status, StatusCode::NOT_FOUND);
        }
        let url = format!("https://sidr.manbitna.com{path}");
        let forged = Request::get(&url).header("host", "nour.manbitna.com").body(Body::empty()).unwrap();
        assert_eq!(site.send(forged).await.status, StatusCode::NOT_FOUND);
        assert!(site.form(&url, "", "").await.status.is_client_error());
        let read = site.get(&format!("{url}?slug=nour&key=private&return=/i/secret"), "").await;
        assert!(read.cookie().is_empty() && read.header("access-control-allow-origin").is_empty());
        assert_eq!(read.header("cache-control"), "no-store");
        let head = site.send(Request::head(&url).body(Body::empty()).unwrap()).await;
        assert!(head.body.is_empty());
        assert_eq!(head.status, read.status);
        assert_eq!(head.header("content-type"), read.header("content-type"));
        assert_eq!(head.header("location"), read.header("location"));
        if path.ends_with("png") {
            assert_eq!(read.status, StatusCode::FOUND);
            assert_eq!(read.header("location"), "/brand/install/sidr-512.png");
        } else {
            assert_eq!(read.status, StatusCode::OK);
            assert_eq!(read.header("content-type"), "application/manifest+json");
            let m = read.json();
            assert_eq!(m.as_object().unwrap().len(), 11);
            assert_eq!(m["name"], "مدرسة السدر");
            assert_eq!(m["short_name"], m["name"]);
            for key in ["id", "scope", "start_url"] {
                assert_eq!(m[key], "/");
            }
            assert_eq!(m["display"], "standalone");
            assert_eq!(m["dir"], "rtl");
            assert_eq!(m["lang"], "ar");
            assert_eq!(m["icons"][0]["src"], "/brand/install/sidr-192.png");
            assert_eq!(m["icons"][1]["src"], "/brand/install/sidr-512.png");
            for private in ["nour", "private", "secret", "@", "role", "account", "token"] {
                assert!(!read.body.contains(private));
            }
        }
    }
    site.db.owner.execute("UPDATE schools SET status='closed' WHERE id=$1", &[&ids::SIDR]).await.unwrap();
    for path in ["/school.webmanifest", "/school-touch.png"] {
        assert_eq!(site.get(&format!("https://sidr.manbitna.com{path}"), "").await.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(site.get("https://nour.manbitna.com/school.webmanifest", "").await.json()["name"], "مدرسة النور");
}

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_install_tracks_current_public_artwork_without_changing_the_launch() {
    use app::services::LogoStore as _;
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    let sidr = "https://sidr.manbitna.com/school.webmanifest";
    let nour = "https://nour.manbitna.com/school.webmanifest";
    let original = site.get(nour, "").await.json();
    let key = format!("{}-0000000000000001.png", ids::SIDR);
    site.db.owner.execute("UPDATE schools SET logo_object_key=$2 WHERE id=$1", &[&ids::SIDR, &key]).await.unwrap();
    assert_eq!(site.get(sidr, "").await.json()["icons"].as_array().unwrap().len(), 2);
    let icon = "https://sidr.manbitna.com/school-icon.svg";
    assert_eq!(site.get(icon, "").await.status, StatusCode::NOT_FOUND);
    site.logos.put(&key, include_bytes!("../../../static/icon-512.png").to_vec(), "image/png").await.unwrap();
    let member = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let branded = site.get(sidr, &member).await.json();
    assert_eq!(branded, site.get(sidr, "").await.json());
    assert_eq!(branded["icons"].as_array().unwrap().len(), 1);
    assert_eq!(branded["icons"][0]["src"], format!("/school-icon.svg?v={key}"));
    let served = site.get(&format!("{icon}?v={key}"), "").await;
    assert_eq!(served.header("content-type"), "image/svg+xml");
    assert!(served.header("content-security-policy").contains("sandbox"));
    assert!(served.body.contains("data:image/png;base64,"));
    assert_eq!(site.get("https://nour.manbitna.com/school-icon.svg", "").await.status, StatusCode::NOT_FOUND);
    assert_eq!(site.get("https://sidr.manbitna.com/school-touch.png", "").await.header("location"), format!("/logos/{key}"));
    assert_eq!(original, site.get(nour, "").await.json());
    // Logos that are not launcher PNGs are still the desktop icon; the touch icon keeps the tile.
    for (ext, kind, bytes) in [
        ("svg", "image/svg+xml", br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 1"/>"#.to_vec()),
        ("png", "image/png", include_bytes!("../../../static/icon-192.png").to_vec()),
    ] {
        let key = format!("{}-0000000000000002.{ext}", ids::SIDR);
        site.db.owner.execute("UPDATE schools SET logo_object_key=$2 WHERE id=$1", &[&ids::SIDR, &key]).await.unwrap();
        site.logos.put(&key, bytes, kind).await.unwrap();
        let icons = site.get(sidr, "").await.json()["icons"].clone();
        assert_eq!(icons.as_array().unwrap().len(), 1);
        assert_eq!(icons[0]["src"], format!("/school-icon.svg?v={key}"));
        assert!(site.get(icon, "").await.body.contains(&format!("data:{kind};base64,")));
        assert_eq!(site.get("https://sidr.manbitna.com/school-touch.png", "").await.header("location"), "/brand/install/sidr-512.png");
    }
    site.db.owner.execute("UPDATE schools SET palette_id='nour', logo_object_key=NULL WHERE id=$1", &[&ids::SIDR]).await.unwrap();
    let updated = site.get(sidr, "").await.json();
    assert_eq!(updated["icons"], original["icons"]);
    assert_eq!(updated["id"], branded["id"]);
    assert_eq!(updated["start_url"], branded["start_url"]);
    assert_eq!(updated["name"], branded["name"]);
    assert_ne!(updated["theme_color"], branded["theme_color"]);
}

#[cfg(not(feature = "demo"))]
#[tokio::test]
async fn school_hosts_keep_sign_in_roles_and_bookmarks_on_the_requested_school() {
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    let sidr = "https://sidr.manbitna.com";
    let nour = "https://nour.manbitna.com";
    assert_eq!(site.get(sidr, "").await.header("location"), "/sign-in");
    assert_eq!(site.get("https://unassigned.manbitna.com/", "").await.status, StatusCode::NOT_FOUND);
    for path in ["/ops/", "/api/v1/me", "/s/nour/teacher/"] {
        assert_eq!(site.get(&format!("{sidr}{path}"), "").await.status, StatusCode::NOT_FOUND);
    }

    let email = enc(seed::YUSUF_EMAIL); // Administrator in Sidr, teacher in Nour.
    site.form("https://manbitna.com/sign-in", "", &format!("email={email}")).await;
    let generic = site.mailer.outbox().pop().unwrap();
    assert!(generic.html.contains("https://manbitna.com/brand/mark-ink.png"));
    assert!(!generic.html.contains("مدرسة السدر") && !generic.html.contains("مدرسة النور"));
    let mut cookies = Vec::new();
    for (host, home) in [(sidr, "/administrator/"), (nour, "/teacher/")] {
        assert_eq!(site.get(&format!("{host}{home}"), "").await.header("location"), "/sign-in");
        site.form(&format!("{host}/sign-in"), "", &format!("email={email}")).await;
        let mail = site.mailer.outbox().pop().unwrap();
        let (palette, name, other) = if host == sidr {
            ("sidr", "مدرسة السدر", "مدرسة النور")
        } else { ("nour", "مدرسة النور", "مدرسة السدر") };
        assert!(mail.html.contains(name) && mail.text.contains(name));
        assert!(!mail.html.contains(other) && !mail.text.contains(other));
        assert!(mail.html.contains(&format!("https://manbitna.com/brand/mark-{palette}.png")));
        let code = site.last_code(seed::YUSUF_EMAIL);
        let signed = site.form(&format!("{host}/sign-in/code"), "", &format!("email={email}&code={code}")).await;
        assert_eq!(signed.header("location"), home);
        assert!(!signed.header("set-cookie").to_ascii_lowercase().contains("domain="));
        let cookie = signed.cookie();
        let landing = site.get(host, &cookie).await.header("location");
        let landing = if landing == "/choose" { site.get(&format!("{host}/choose"), &cookie).await.header("location") } else { landing };
        assert_eq!(landing, home);
        let page = site.get(&format!("{host}{home}"), &cookie).await;
        assert_eq!(page.status, StatusCode::OK);
        let rail = page.body.split_once("class=\"app-rail\"").unwrap().1.split_once("</aside>").unwrap().0;
        assert_eq!(rail.matches(r#"href="/account#school-install""#).count(), 1);
        assert!(rail.find("data-install-rail").unwrap() < rail.find("class=\"rail-person\"").unwrap());
        for html in [&page.body, &site.get(&format!("{host}/account"), &cookie).await.body] {
            assert_eq!(html.matches("rel=\"manifest\"").count(), 1);
            assert!(html.contains("href=\"/school.webmanifest\"") && html.contains("href=\"/school-touch.png\""));
            assert!(html.contains("data-school-install") && html.contains("/js/install.js"));
            assert_eq!(html.matches(r#"id="school-install""#).count(), 1);
        }
        // 001 FR-010b: the account page keeps the school's navigation and groups settings in cards.
        let account = site.get(&format!("{host}/account"), &cookie).await.body;
        assert!(account.contains("class=\"app-rail\"") && account.contains("account-card"));
        assert_eq!(account.matches("/js/install.js").count(), 1);
        if host == sidr {
            assert!(page.body.contains(r#"href="https://nour.manbitna.com/teacher/" target="_blank" rel="noopener""#));
            assert!(page.body.contains(r#"href="/administrator/office/today""#));
            let today = site.get(&format!("{sidr}/administrator/office/today"), &cookie).await;
            assert_eq!(today.status, StatusCode::OK);
            assert!(today.body.contains("data-install-rail"));
            assert_eq!(today.body.matches("/js/install.js").count(), 1, "the sidebar button installs from any page");
            assert!(today.body.contains(r#"href="/administrator/office/today" aria-current="page""#));
            assert!(!today.body.contains("/s/sidr/"));
        }
        cookies.push(cookie);
    }
    let foreign = site.get(&format!("{sidr}/s/nour/teacher/"), &cookies[0]).await;
    assert_eq!(foreign.status, StatusCode::NOT_FOUND);
    assert!(!foreign.body.contains("مدرسة النور"));
    let foreign_role = site.get(&format!("{sidr}/teacher/"), &cookies[0]).await;
    assert_eq!(foreign_role.status, StatusCode::FORBIDDEN);
    let legacy = format!("{sidr}/s/sidr/administrator/search?q=a%2Fb&filter=");
    let target = "/administrator/search?q=a%2Fb&filter=";
    let bookmark = site.get(&legacy, &cookies[0]).await;
    assert_eq!(bookmark.status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(bookmark.header("location"), target);
    let head = site.send(Request::head(legacy.as_str()).body(Body::empty()).unwrap()).await;
    assert_eq!(head.status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(head.header("location"), target);
    assert_eq!(
        site.get(&format!("{sidr}/s/sidr/administrator?notice=saved"), "").await.header("location"),
        "/administrator/?notice=saved"
    );
    assert_eq!(site.get(&format!("{sidr}/s/sidr"), "").await.header("location"), "/");
    let api = site.api(
        Method::GET,
        &format!("https://manbitna.com/api/v1/m/{}/context", ids::MEMBERSHIP_NOUR_YUSUF),
        cookies[1].strip_prefix("__Host-mb_session=").unwrap(),
        None,
    ).await;
    assert_eq!(api.status, StatusCode::OK);
    assert_eq!(api.json()["office_web_url"], format!("{nour}/teacher/"));
    let amina = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let roles = site.get(&format!("{sidr}/choose"), &amina).await;
    assert_eq!(roles.status, StatusCode::OK);
    assert!(roles.body.contains(r#"href="/teacher/""#) && roles.body.contains(r#"href="/guardian/""#));
    let sibling_post = Request::post(format!("{nour}/account/sign-out"))
        .header("host", "nour.manbitna.com").header("origin", sidr).header("cookie", &cookies[1])
        .body(Body::empty()).unwrap();
    assert_eq!(site.send(sibling_post).await.status, StatusCode::FORBIDDEN);
    site.form(&format!("{sidr}/account/sign-out"), &cookies[0], "").await;
    // A stale cookie goes through the chooser, which re-checks the session.
    assert_eq!(site.get(&format!("{sidr}/choose"), &cookies[0]).await.header("location"), "/sign-in");
    assert_eq!(site.get(&format!("{nour}/teacher/"), &cookies[1]).await.status, StatusCode::OK);
    let apex = site.cookie_for(ids::MEMBERSHIP_NOUR_YUSUF).await;
    let generic = site.get("https://manbitna.com/s/nour/teacher/", &apex).await;
    assert_eq!(generic.status, StatusCode::OK);
    assert!(!generic.body.contains("data-install-rail"));
    let bare = site.get("https://manbitna.com/account", &apex).await.body;
    assert!(bare.contains("account-card") && !bare.contains("app-rail"));
}

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_install_rechecks_access_when_launching_or_switching_roles() {
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let teacher = "https://sidr.manbitna.com/teacher/";
    assert_eq!(site.get(teacher, &cookie).await.status, StatusCode::OK);
    site.db.owner.execute(
        "UPDATE memberships SET status='ended', ends_on=current_date, ended_reason='test' WHERE id=$1",
        &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER],
    ).await.unwrap();
    assert_eq!(site.get(teacher, &cookie).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get("https://sidr.manbitna.com/choose", &cookie).await.header("location"), "/guardian/");
    site.db.owner.execute("UPDATE auth_sessions SET expires_at=now()-interval '1 minute'", &[]).await.unwrap();
    assert_eq!(site.get("https://sidr.manbitna.com/choose", &cookie).await.header("location"), "/sign-in");
    site.db.owner.execute("UPDATE schools SET status='suspended' WHERE id=$1", &[&ids::SIDR]).await.unwrap();
    assert_eq!(site.get("https://sidr.manbitna.com/school.webmanifest", "").await.json()["name"], "مدرسة السدر");
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    // Suspension keeps the ordinary web policy. Installation cannot grant a new role.
    let standard = site.get("https://manbitna.com/s/sidr/director/", &director).await;
    assert_eq!(site.get("https://sidr.manbitna.com/director/", &director).await.status, standard.status);
    assert_eq!(site.get(teacher, &director).await.status, StatusCode::FORBIDDEN);
}

// Playwright runs against localhost, where real production school hosts are disabled.
#[test]
fn render_school_install_fixture() {
    use askama::Template;
    #[derive(Template)]
    #[template(source = r#"{% import "components/install.html" as install %}
        {% if home %}{{ install::rail(tr.t("school-install-action")) }}{% endif %}
        {{ install::offer(tr, school, home, stores) }}"#, ext = "html")]
    struct Offer {
        tr: i18n::Translator,
        school: &'static str,
        home: bool,
        stores: app::layout::StoreListings,
    }

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/school-install");
    std::fs::create_dir_all(&dir).unwrap();
    for lang in i18n::Lang::ALL {
        let tr = i18n::Translator::new(lang, arabic::DigitSystem::Latn);
        for home in [true, false] {
            let page = if home { "home" } else { "account" };
            for (suffix, google_play, iphone) in [
                ("", false, false), ("-android", true, false), ("-iphone", false, true), ("-both", true, true),
            ] {
                let stores = app::layout::StoreListings {
                    google_play,
                    apple_id: std::num::NonZeroU64::new(if iphone { 123456789 } else { 0 }),
                };
                let html = Offer { tr, school: "مدرسة السدر A & B", home, stores }.render().unwrap();
                assert!(html.contains("A &#38; B") || html.contains("A &amp; B"), "{html}");
                assert!(!html.contains("school-install-title"));
                assert_eq!(html.contains("https://play.google.com/store/apps/details?id=com.manbitna.app"), google_play);
                assert_eq!(html.contains("https://apps.apple.com/app/id123456789"), iphone);
                std::fs::write(dir.join(format!("{}-{page}{suffix}.html", lang.code())), html).unwrap();
            }
        }
    }
}

#[cfg(not(feature = "demo"))]
#[tokio::test]
async fn wrong_school_host_cannot_consume_an_invitation_or_sign_in_a_nonmember() {
    use app::services::LogoStore as _;
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    let token = seed::ids::INVITATION_TOKEN_SIDR;
    let wrong = format!("https://nour.manbitna.com/i/{token}");
    let preview = site.get(&wrong, "").await;
    assert_eq!(preview.status, StatusCode::GONE);
    assert!(!preview.body.contains("سلمى قاسم"));
    assert_eq!(site.form(&wrong, "", "").await.status, StatusCode::GONE);
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let revoke = format!("https://nour.manbitna.com/s/sidr/director/admin/invitations/{}/revoke", ids::INVITATION_SIDR);
    assert_eq!(site.form(&revoke, &director, "reason=wrong+school").await.status, StatusCode::NOT_FOUND);
    let short_revoke = format!("https://nour.manbitna.com/director/admin/invitations/{}/revoke", ids::INVITATION_SIDR);
    assert_eq!(site.form(&short_revoke, &director, "reason=wrong+school").await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get(&format!("https://manbitna.com/i/{token}"), "").await.status, StatusCode::OK);
    let logo = format!("{}-0000000000000001.png", ids::SIDR);
    site.logos.put(&logo, vec![1], "image/png").await.unwrap();
    assert_eq!(site.get(&format!("https://sidr.manbitna.com/logos/{logo}"), "").await.status, StatusCode::OK);
    assert_eq!(site.get(&format!("https://nour.manbitna.com/logos/{logo}"), "").await.status, StatusCode::NOT_FOUND);
    let resend = format!("https://sidr.manbitna.com/s/sidr/director/admin/invitations/{}/resend", ids::INVITATION_SIDR);
    assert_eq!(site.form(&resend, &director, "").await.status, StatusCode::SEE_OTHER);
    let mail = site.mailer.outbox().pop().unwrap();
    let new_token = site.last_link_token(&mail.to);
    let url = format!("https://sidr.manbitna.com/i/{new_token}");
    assert!(mail.text.contains(&url) && mail.html.contains(&url));
    assert_eq!(site.form(&url, "", "").await.header("location"), "/teacher/");
    let email = enc(seed::SIDR_DIRECTOR_EMAIL);
    site.form("https://nour.manbitna.com/sign-in", "", &format!("email={email}")).await;
    let mail = site.mailer.outbox().pop().unwrap();
    assert!(mail.html.contains("مدرسة النور") && !mail.html.contains("مدرسة السدر"),
        "the requested host, not the recipient's only membership, determines branding");
    let code = site.last_code(seed::SIDR_DIRECTOR_EMAIL);
    let denied = site.form("https://nour.manbitna.com/sign-in/code", "", &format!("email={email}&code={code}")).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert!(denied.header("set-cookie").is_empty());
}

#[cfg(not(feature = "demo"))]
#[tokio::test]
async fn school_notice_locator_only_opens_on_the_recipients_school_host() {
    use access_tests::{inbox as fixtures, seed::students::ids::MEMBERSHIP_SIDR_FATIMA};
    use domain::inbox::{Flags, Selection};
    let Some(site) = site_at(Arc::new(Unlimited), WebOrigin::production("https://manbitna.com", true).unwrap()).await else { return };
    fixtures::verify_sidr_guardians(&site.db).await;
    let mut conn = site.db.app().await;
    let req = site.db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let notice = fixtures::publish(&req, Selection::AllGuardians, Flags::default()).await;
    req.commit().await.unwrap();
    let recipient = fixtures::notice_recipient(&site.db, notice.id, MEMBERSHIP_SIDR_FATIMA).await;
    let link = app::inbox::delivery::locator(MEMBERSHIP_SIDR_FATIMA, recipient);
    let cookie = site.cookie_for(MEMBERSHIP_SIDR_FATIMA).await;
    let wrong = site.get(&format!("https://nour.manbitna.com/inbox/open/{link}"), &cookie).await;
    assert_eq!(wrong.status, StatusCode::NOT_FOUND);
    assert!(wrong.header("location").is_empty());
    let right = site.get(&format!("https://sidr.manbitna.com/inbox/open/{link}"), &cookie).await;
    assert_eq!(right.header("location"), format!("/guardian/inbox/notices/{}", notice.id));
}

// ---------------------------------------------------------------------------------------------
// Sign-in (T041, T043)

#[tokio::test]
async fn family_home_distinguishes_no_class_unpublished_and_hidden_attendance() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let url = "/s/sidr/guardian/";
    let rest = site.get(url, &cookie).await;
    assert_eq!(rest.status, StatusCode::OK);
    assert!(rest.body.contains("لا توجد حصص اليوم."), "a day without a scheduled class");
    site.db.owner.execute(
        "INSERT INTO sessions(id,school_id,group_id,session_date,start_time,end_time,status,source) \
         VALUES(app.uuid_v7(),$1,$2,(now() AT TIME ZONE 'Africa/Algiers')::date,'08:00','09:00','scheduled','one_off')",
        &[&ids::SIDR, &seed::scheduling::groups::ids::SIDR_SECOND_B],
    ).await.unwrap();
    let scheduled = site.get(url, &cookie).await;
    assert!(scheduled.body.contains("لم يُنشر حضور اليوم بعد") && !scheduled.body.contains("لا توجد حصص اليوم."));
    site.db.owner.execute(
        "UPDATE guardian_links SET receives_attendance=false WHERE guardian_id=$1 AND student_id=$2",
        &[&seed::students::ids::GUARDIAN_AMINA, &seed::students::ids::STUDENT_SALMA],
    ).await.unwrap();
    let hidden = site.get(url, &cookie).await;
    assert!(!hidden.body.contains("data-testid=\"today-status\""));
    assert!(hidden.body.contains("سلمى بوزيد"), "other authorized information remains");
}

/// T083: code requests are limited per client address, before the database is asked, on web and API.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn code_requests_are_limited_per_client_address() {
    let Some(site) = site_with(Arc::new(MemoryRateLimiter::new(2, 60_000, Config::default().now_ms))).await else {
        return;
    };
    let from = |ip: &str, email: &str| {
        Request::builder()
            .method(Method::POST)
            .uri("/sign-in")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cf-connecting-ip", ip.to_string())
            .body(Body::from(format!("email={}", enc(email))))
            .unwrap()
    };
    for _ in 0..2 {
        let r = site.send(from("203.0.113.7", "nobody@example.test")).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER);
    }
    let refused = site.send(from("203.0.113.7", "nobody@example.test")).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS, "the third request of one client is refused");
    assert!(!refused.header("retry-after").is_empty(), "with a Retry-After");
    let other = site.send(from("203.0.113.8", "nobody@example.test")).await;
    assert_eq!(other.status, StatusCode::SEE_OTHER, "another client is not affected");
    // The API shares the limiter (the same key for the same client).
    let api = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/code/request")
        .header("content-type", "application/json")
        .header("cf-connecting-ip", "203.0.113.7")
        .body(Body::from(json!({"email": "nobody@example.test"}).to_string()))
        .unwrap();
    assert_eq!(site.send(api).await.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_answer_to_a_code_request_is_the_same_for_known_and_unknown_addresses() {
    let Some(site) = site().await else { return };
    let known = site.form("/sign-in", "", &format!("email={}", enc(seed::AMINA_EMAIL))).await;
    let unknown = site.form("/sign-in", "", &format!("email={}", enc("nobody@example.test"))).await;
    assert_eq!((known.status, unknown.status), (StatusCode::SEE_OTHER, StatusCode::SEE_OTHER));
    assert_eq!(known.body, unknown.body);
    assert_eq!(
        known.header("location").replace(&enc(seed::AMINA_EMAIL), "E"),
        unknown.header("location").replace(&enc("nobody@example.test"), "E")
    );
    let sent: Vec<String> = site.mailer.outbox().into_iter().map(|m| m.to).collect();
    assert_eq!(sent, [seed::AMINA_EMAIL], "only the known address got a code");

    let known = site.form("/sign-in", "", &format!("email={}&resend=1", enc(seed::AMINA_EMAIL))).await;
    let unknown = site.form("/sign-in", "", &format!("email={}&resend=1", enc("nobody@example.test"))).await;
    for (r, email) in [(known, seed::AMINA_EMAIL), (unknown, "nobody@example.test")] {
        assert_eq!(r.status, StatusCode::SEE_OTHER);
        assert!(r.header("location").starts_with(&format!("/sign-in/code?email={}&resent=", enc(email))));
        let code = site.get(&r.header("location"), "").await;
        assert!(code.body.contains("أحدث رمز") && code.body.contains("data-resend-wait"));
    }
    assert_eq!(site.mailer.outbox().iter().filter(|m| m.to == seed::AMINA_EMAIL).count(), 2);
    let elapsed = site.get("/sign-in/code?email=nobody%40example.test&resent=1", "").await;
    assert!(!elapsed.body.contains("data-resend-wait"), "refreshing an old page must not restart its cooldown");
    assert!(elapsed.body.contains("autofocus"), "001 FR-028: the code field has the focus");

    // The same on the API: 202 and the same body.
    let a = site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": seed::YUSUF_EMAIL}))).await;
    let b = site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": "nobody@example.test"}))).await;
    assert_eq!((a.status, b.status), (StatusCode::ACCEPTED, StatusCode::ACCEPTED));
    assert_eq!(a.body, b.body);
    assert_eq!(a.json()["resend_after_seconds"], 60);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_code_signs_a_director_in_to_their_home_and_works_once() {
    let Some(site) = site().await else { return };
    let email = seed::SIDR_DIRECTOR_EMAIL;
    let r = site.form("/sign-in", "", &format!("email={}", enc(email))).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    // The code page asks for the code, in Arabic.
    let page = site.get(&r.header("location"), "").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains(r#"dir="rtl""#) && page.body.contains("data-code"));

    let code = site.last_code(email);
    // Arabic-Indic digits are accepted.
    let arabic: String = code.chars().map(|c| char::from_u32(0x0660 + c.to_digit(10).unwrap()).unwrap()).collect();
    let ok = site.form("/sign-in/code", "", &format!("email={}&code={}", enc(email), enc(&arabic))).await;
    assert_eq!(ok.status, StatusCode::SEE_OTHER);
    assert_eq!(ok.header("location"), "/s/sidr/director/");
    let set = ok.header("set-cookie");
    assert!(set.starts_with("__Host-mb_session=") && set.contains("HttpOnly") && set.contains("Secure"));

    let home = site.get("/s/sidr/director/", &ok.cookie()).await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(home.body.contains("مدرسة السدر"), "the header shows the school");
    assert!(home.body.contains("المدير"), "and the active role");
    assert!(home.body.contains(r#"data-block="decisions""#) && home.body.contains(r#"data-block="timeline""#), "012 home blocks");
    assert!(home.body.contains(r#"data-palette="sidr""#));
    assert_eq!(home.header("cache-control"), "no-store");

    let again = site.form("/sign-in/code", "", &format!("email={}&code={}", enc(email), enc(&code))).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST, "single use");
    assert!(again.body.contains("الرمز غير صحيح"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn five_wrong_codes_lock_the_code_and_unknown_addresses_look_the_same_as_a_wrong_code() {
    let Some(site) = site().await else { return };
    let email = seed::AMINA_EMAIL;
    site.form("/sign-in", "", &format!("email={}", enc(email))).await;
    let code = site.last_code(email);
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for tried in 1..=5 {
        let r = site.form("/sign-in/code", "", &format!("email={}&code={wrong}", enc(email))).await;
        if tried < 5 {
            assert_eq!(r.status, StatusCode::BAD_REQUEST);
        } else {
            assert_eq!(r.status, StatusCode::GONE, "the fifth wrong attempt locks the code");
        }
    }
    let locked = site.form("/sign-in/code", "", &format!("email={}&code={}", enc(email), code)).await;
    assert_eq!(locked.status, StatusCode::GONE, "even the right code is refused");
    assert!(locked.body.contains("disabled"), "the field is disabled");

    // An unknown address: a generic invalid code, never locked or expired.
    let r = site.form("/sign-in/code", "", &format!("email={}&code=123456", enc("nobody@example.test"))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(r.body.contains("الرمز غير صحيح") && !r.body.contains("بقيت"));
    // A malformed code is a field error before the database.
    let r = site.form("/sign-in/code", "", &format!("email={}&code=12", enc(email))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_signs_in_returns_the_context_and_signs_out() {
    let Some(site) = site().await else { return };
    let email = seed::SIDR_DIRECTOR_EMAIL;
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
    let code = site.last_code(email);

    let wrong = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(json!({"email": email, "code": "000000", "device_label": "Pixel"}))).await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST);
    assert_eq!(wrong.json()["code"], "code_invalid");
    assert_eq!(wrong.json()["attempts_left"], 4);
    assert_eq!(wrong.header("content-type"), "application/problem+json");

    let ok = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(json!({"email": email, "code": code, "device_label": "Pixel"}))).await;
    assert_eq!(ok.status, StatusCode::OK);
    let session = ok.json();
    let token = session["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 43);
    let membership = session["memberships"][0]["membership_id"].as_str().unwrap().to_string();
    assert_eq!(session["memberships"][0]["role"], "director");
    assert_eq!(session["memberships"][0]["school"]["palette"]["id"], "sidr");

    let context = site.api(Method::GET, &format!("/api/v1/m/{membership}/context"), &token, None).await;
    assert_eq!(context.status, StatusCode::OK);
    let c = context.json();
    assert_eq!(c["school"]["slug"], "sidr");
    assert_eq!(c["settings"]["weekend_days"], json!([5, 6]));
    assert_eq!(c["settings"]["digit_system"], "latn");
    assert!(c["permissions"].as_array().unwrap().contains(&json!("manage_roles")));
    assert_eq!(c["office_web_url"], "http://localhost:8787/s/sidr/director/");
    // 012 R18: the form of address is left out until set.
    assert_eq!(c["person"], json!({}));

    let home = site.api(Method::GET, &format!("/api/v1/m/{membership}/home"), &token, None).await.json();
    assert_eq!(home["role"], "director");
    let ids: Vec<&str> = home["sections"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["todays_groups", "uncovered_sessions", "missing_registers", "notices", "balances"]);
    assert_eq!(home["sections"][0]["items"], json!([]));
    assert_eq!(home["sections"][0]["empty_state"]["key"], "empty-todays-groups");

    // Another membership of another account is refused; no token is 401.
    let other = site.api(Method::GET, &format!("/api/v1/m/{}/home", ids::MEMBERSHIP_NOUR_DIRECTOR), &token, None).await;
    assert_eq!(other.status, StatusCode::FORBIDDEN);
    let none = site.api(Method::GET, &format!("/api/v1/m/{membership}/home"), "", None).await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);

    // Sign-out ends this session only.
    let second = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(site.api(Method::POST, "/api/v1/auth/sign-out", &token, None).await.status, StatusCode::NO_CONTENT);
    let gone = site.api(Method::GET, &format!("/api/v1/m/{membership}/home"), &token, None).await;
    assert_eq!(gone.status, StatusCode::UNAUTHORIZED);
    let alive = site.api(Method::GET, &format!("/api/v1/m/{}/home", ids::MEMBERSHIP_SIDR_DIRECTOR), &second, None).await;
    assert_eq!(alive.status, StatusCode::OK, "the other device stays signed in");

    // Sign-out-all ends every session, and is audited.
    let third = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    assert_eq!(site.api(Method::POST, "/api/v1/auth/sign-out-all", &third, None).await.status, StatusCode::NO_CONTENT);
    for t in [&second, &third] {
        let r = site.api(Method::GET, &format!("/api/v1/m/{}/home", ids::MEMBERSHIP_SIDR_DIRECTOR), t, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    }
    let audited: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'sessions.revoked'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(audited, 1);
}

/// 015 FR-016: the session list tells the iPhone app from the Android app. An omitted `client` is `android`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_stores_the_client_kind_of_the_session() {
    let Some(site) = site().await else { return };
    let email = seed::SIDR_DIRECTOR_EMAIL;
    let stored = |token: String| {
        let site = &site;
        async move {
            let hash = Token::parse(&token).unwrap().hash().to_vec();
            let row = site.db.owner.query_one("SELECT client::text FROM auth_sessions WHERE token_hash = $1", &[&hash]).await.unwrap();
            row.get::<_, String>(0)
        }
    };
    for (client, expected) in [(Some("ios"), "ios"), (Some("android"), "android"), (None, "android")] {
        site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
        let mut body = json!({"email": email, "code": site.last_code(email), "device_label": "Phone"});
        if let Some(client) = client {
            body["client"] = json!(client);
        }
        let ok = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(body)).await;
        assert_eq!(ok.status, StatusCode::OK, "{client:?}: {}", ok.body);
        let token = ok.json()["token"].as_str().unwrap().to_string();
        assert_eq!(stored(token.clone()).await, expected, "{client:?}");
        let label = site.get("/account", &format!("__Host-mb_session={token}")).await.body;
        // The page lists every session of the account, so earlier iterations stay listed.
        assert!(label.contains(if expected == "ios" { "تطبيق آيفون" } else { "تطبيق أندرويد" }), "{client:?}");
        if client == Some("ios") {
            assert!(!label.contains("تطبيق أندرويد"), "the first session is not an Android one");
        }
    }
    // Only the two apps are clients of the API; the web is not chosen by the caller.
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
    let code = site.last_code(email);
    let refused = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(json!({"email": email, "code": code, "device_label": "Phone", "client": "web"}))).await;
    assert!(refused.status.is_client_error(), "{}", refused.status);

    let salma = site
        .api(Method::POST, "/api/v1/auth/invitations/accept", "", Some(json!({"token": seed::ids::INVITATION_TOKEN_SIDR, "device_label": "iPhone", "client": "ios"})))
        .await;
    assert_eq!(salma.status, StatusCode::OK, "{}", salma.body);
    assert_eq!(stored(salma.json()["token"].as_str().unwrap().to_string()).await, "ios");
}

/// 001 FR-010a, 015 FR-016: the API lists the caller's own live sessions, this one first, with the
/// app, the device name and the times; never another account's, never a token or its hash.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_lists_only_the_callers_own_live_sessions() {
    let Some(site) = site().await else { return };
    let email = seed::SIDR_DIRECTOR_EMAIL;
    let other = site.token_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let earlier = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
    let body = json!({"email": email, "code": site.last_code(email), "device_label": "iPhone de Salma", "client": "ios"});
    let ok = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(body)).await;
    let token = ok.json()["token"].as_str().unwrap().to_string();

    let listed = site.api(Method::GET, "/api/v1/auth/sessions", &token, None).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
    let sessions = listed.json()["sessions"].as_array().unwrap().clone();
    assert_eq!(sessions.len(), 2, "this account's two live sessions, not the other account's");
    assert_eq!((sessions[0]["is_current"].clone(), sessions[1]["is_current"].clone()), (json!(true), json!(false)));
    assert_eq!((sessions[0]["client"].clone(), sessions[0]["device_label"].clone()), (json!("ios"), json!("iPhone de Salma")));
    for s in &sessions {
        assert!(s["session_id"].is_string() && s["created_at"].is_string() && s["last_seen_at"].is_string());
    }
    for secret in [&token, &earlier, &other] {
        assert!(!listed.body.contains(secret.as_str()), "no token is returned");
    }
    let hash = Token::parse(&token).unwrap().hash();
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    assert!(!listed.body.contains(&hex) && !listed.body.contains("token"), "no hash is returned");

    // A session that ended is no longer listed; no token is refused.
    site.api(Method::POST, "/api/v1/auth/sign-out", &earlier, None).await;
    let after = site.api(Method::GET, "/api/v1/auth/sessions", &token, None).await.json();
    assert_eq!(after["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(site.api(Method::GET, "/api/v1/auth/sessions", "", None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(site.api(Method::GET, "/api/v1/auth/sessions", &earlier, None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_sign_out_ends_only_this_session_and_clears_the_cookie() {
    let Some(site) = site().await else { return };
    let a = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let b = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let r = site.form("/account/sign-out", &a, "").await;
    assert_eq!((r.status, r.header("location").as_str()), (StatusCode::SEE_OTHER, "/sign-in"));
    assert!(r.header("set-cookie").contains("Max-Age=0"));
    // The ended session is sent to sign in; the other one works.
    let ended = site.get("/s/sidr/director/", &a).await;
    assert_eq!((ended.status, ended.header("location").as_str()), (StatusCode::SEE_OTHER, "/sign-in"));
    assert_eq!(site.get("/s/sidr/director/", &b).await.status, StatusCode::OK);
}

// ---------------------------------------------------------------------------------------------
// Invitations and homes (T042, T045, T046)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_invitation_lands_the_teacher_on_their_home_and_direct_links_are_refused() {
    let Some(site) = site().await else { return };
    let link = format!("/i/{}", seed::ids::INVITATION_TOKEN_SIDR);

    let page = site.get(&link, "").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("مدرسة السدر") && page.body.contains("المعلّم") && page.body.contains("سلمى قاسم"));
    assert!(page.body.contains(r#"data-palette="sidr""#), "the school's identity");
    // Looking at it changes nothing.
    assert_eq!(site.get(&link, "").await.status, StatusCode::OK);

    let accepted = site.form(&link, "", "").await;
    assert_eq!((accepted.status, accepted.header("location").as_str()), (StatusCode::SEE_OTHER, "/s/sidr/teacher/"));
    let cookie = accepted.cookie();
    let home = site.get("/s/sidr/teacher/", &cookie).await;
    assert_eq!(home.status, StatusCode::OK);
    assert!(home.body.contains(r#"<html lang="ar" dir="rtl""#));
    assert!(home.body.contains("مدرسة السدر") && home.body.contains("المعلّم"));
    assert!(home.body.contains("الحصة القادمة") && home.body.contains("لا توجد حصة قادمة"));
    assert!(!home.body.contains("مكتب التغطية"), "no cover desk for a teacher");

    // V3: a direct link outside the role is a 403 with nothing of the page.
    // (The settings page of V3 arrives with US2; the people page stands in for administration.)
    for path in ["/s/sidr/director/", "/s/sidr/director/admin/people", "/s/nour/teacher/"] {
        let r = site.get(path, &cookie).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
        assert!(r.body.contains("تعذّر فتح هذه الصفحة") && r.body.contains(r#"dir="rtl""#));
        assert!(!r.body.contains("سلمى قاسم") && !r.body.contains("مجموعات اليوم") && !r.body.contains("section"), "{path}");
    }
    // As a teacher she cannot open administration of her own role either.
    assert_eq!(site.get("/s/sidr/teacher/admin/people", &cookie).await.status, StatusCode::FORBIDDEN);

    // Single use: the used link is the 410 page.
    let used = site.get(&link, "").await;
    assert_eq!(used.status, StatusCode::GONE);
    assert!(used.body.contains("هذه الدعوة غير متاحة") && used.body.contains("مكتب المدرسة"));
    assert_eq!(site.form(&link, "", "").await.status, StatusCode::GONE);
    // Not a token, and an unknown one: the same page.
    assert_eq!(site.get("/i/not-a-token", "").await.status, StatusCode::GONE);
    assert_eq!(site.get(&format!("/i/{}", "A".repeat(43)), "").await.status, StatusCode::GONE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_revoked_invitation_link_is_a_410() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let revoke = format!("/s/sidr/director/admin/invitations/{}/revoke", ids::INVITATION_SIDR);
    let short = site.form(&revoke, &director, "reason=x").await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY, "a reason is required");
    let r = site.form(&revoke, &director, &format!("reason={}", enc("بريد خاطئ"))).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let link = format!("/i/{}", seed::ids::INVITATION_TOKEN_SIDR);
    assert_eq!(site.get(&link, "").await.status, StatusCode::GONE);
    assert_eq!(site.form(&link, "", "").await.status, StatusCode::GONE);
    let revoked: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM audit_events WHERE action = 'invitation.revoked' AND reason = 'بريد خاطئ'", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(revoked, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn homes_follow_the_role_and_the_grants() {
    let Some(site) = site().await else { return };
    let admin = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let r = site.get("/s/sidr/administrator/", &admin).await;
    assert_eq!(r.status, StatusCode::OK);
    // Yusuf prefers French, so the words are French; the sections are the administrator's.
    assert!(r.body.contains(r#"lang="fr""#));
    // 012 FR-025: the administrator's home is the director's layout, restricted to what she may see.
    // 027 view 1, 033 FR-026: today's figures are the day summary; the marks have their own page.
    for block in ["decisions", "day-summary", "timeline"] {
        assert!(r.body.contains(&format!(r#"data-block="{block}""#)), "{block}");
    }
    // Yusuf is a teacher at Nour, in French (his preference).
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_YUSUF).await;
    let r = site.get("/s/nour/teacher/", &nour).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body.contains(r#"lang="fr""#) && r.body.contains(r#"data-palette="nour""#) && r.body.contains(r#"data-style="waha""#));
    // The guardian home (US3, T060): the child chooser lists Amina's daughter and no one else.
    let guardian = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let chooser = site.get("/s/sidr/guardian/", &guardian).await;
    assert_eq!(chooser.status, StatusCode::OK);
    // 012 FR-023: one child, so no switcher; her day is the first card.
    assert!(chooser.body.contains("سلمى بوزيد") && chooser.body.contains(r#"data-block="today""#));
    assert!(!chooser.body.contains("أمين بن علي") && !chooser.body.contains("ليلى سعدي"));
    let salma = "01930000-0000-7000-8000-000000090045";
    let amine = "01930000-0000-7000-8000-000000090041";
    let child = site.get(&format!("/s/sidr/guardian/child/{salma}"), &guardian).await;
    assert_eq!(child.status, StatusCode::OK);
    assert!(child.body.contains(r#"data-section="child-statement""#), "Amina is the payer");
    // An unlinked child, an unknown one and a malformed id: 403, 403, 404; nothing of the child.
    let refused = site.get(&format!("/s/sidr/guardian/child/{amine}"), &guardian).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(!refused.body.contains("أمين"));
    let unknown = site.get("/s/sidr/guardian/child/01930000-0000-7000-8000-0000000fffff", &guardian).await;
    assert_eq!(unknown.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get("/s/sidr/guardian/child/not-an-id", &guardian).await.status, StatusCode::NOT_FOUND);
    // The API lists the same children (T061), and a non-guardian membership is refused.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN).await;
    let api = site.api(Method::GET, &format!("/api/v1/m/{}/children", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN), &token, None).await;
    assert_eq!(api.status, StatusCode::OK);
    let list = api.json();
    assert_eq!(list.as_array().map(Vec::len), Some(1));
    assert_eq!(list[0]["name"], "سلمى بوزيد");
    assert_eq!(list[0]["student_id"], salma);
    let home = site.api(Method::GET, &format!("/api/v1/m/{}/home", ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN), &token, None).await;
    assert_eq!(home.json()["sections"][0]["items"][0]["student_id"], salma);
    let teacher_token = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let denied = site.api(Method::GET, &format!("/api/v1/m/{}/children", ids::MEMBERSHIP_SIDR_AMINA_TEACHER), &teacher_token, None).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    // No session: sent to sign in.
    let r = site.get("/s/sidr/teacher/", "").await;
    assert_eq!((r.status, r.header("location").as_str()), (StatusCode::SEE_OTHER, "/sign-in"));
}

// ---------------------------------------------------------------------------------------------
// People and invitation administration (T044, T047)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_director_adds_a_person_invites_them_and_they_sign_in() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    let page = site.get("/s/sidr/director/admin/people", &director).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("أمينة بوزيد") && page.body.contains("Amina Bouzid"));
    assert!(page.body.contains("amina@example.test"));
    assert!(page.body.contains(r##"href="#add-person" data-sheet-open"##));
    // 057: the header action opens the one invite form; no permission starts ticked.
    assert!(page.body.contains("/s/sidr/director/invite?back="));
    let form = site.get("/s/sidr/director/invite", &director).await;
    assert_eq!(form.status, StatusCode::OK);
    let invitation = form.body.split(r#"id="invite-sheet""#).nth(1).unwrap().split("</dialog>").next().unwrap();
    assert!(invitation.contains(r#"id="invite-q""#) && !invitation.contains(" checked"));
    // Search with and without diacritics, as a fragment too.
    let found = site.send(
        Request::builder()
            .uri(format!("/s/sidr/director/admin/people?q={}", enc("أَمينة")))
            .header("cookie", &director)
            .header("hx-request", "true")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(found.status, StatusCode::OK);
    assert!(found.body.contains("أمينة بوزيد") && !found.body.contains("يوسف مراد") && !found.body.contains("<html"));

    // A new person, then an invitation.
    let bad = site.form("/s/sidr/director/admin/people", &director, "name_ar=&name_latin=&email=oops").await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.body.contains(r#"id="add-person" aria-labelledby="add-person-title" open"#));
    assert!(bad.body.contains("أدخل الاسم") && bad.body.contains("أدخل بريدًا إلكترونيًا صحيحًا"));
    let added = site
        .form("/s/sidr/director/admin/people", &director, &format!("name_ar={}&email=hala%40example.test", enc("هالة رشيد")))
        .await;
    assert_eq!((added.status, added.header("location").as_str()), (StatusCode::SEE_OTHER, "/s/sidr/director/admin/people?notice=person-created"));
    let person: Uuid = site
        .db
        .owner
        .query_one("SELECT id FROM persons WHERE email = 'hala@example.test'", &[])
        .await
        .unwrap()
        .get(0);

    let invite = site
        .form("/s/sidr/director/invite", &director, &format!("back=/s/sidr/director/admin/people&person_id={person}&role=finance_officer&grants=tuition&starts_on=&ends_on="))
        .await;
    assert_eq!(invite.status, StatusCode::SEE_OTHER, "{}", invite.body);
    assert!(invite.header("location").ends_with("notice=invite-sent"));
    // The email carries the link; the pending membership holds the grant.
    let token = site.last_link_token("hala@example.test");
    assert_eq!(token.len(), 43);
    let granted: i64 = site
        .db
        .owner
        .query_one("SELECT count(*) FROM permission_grants g JOIN memberships m ON m.id = g.membership_id WHERE m.person_id = $1 AND g.permission = 'tuition'", &[&person])
        .await
        .unwrap()
        .get(0);
    assert_eq!(granted, 1);
    // 057 FR-007: inviting again while one waits changes nothing.
    let twice = site
        .form("/s/sidr/director/invite", &director, &format!("back=/s/sidr/director/admin/people&person_id={person}&role=finance_officer"))
        .await;
    assert_eq!(twice.status, StatusCode::SEE_OTHER, "{}", twice.body);
    let invitations: i64 = site.db.owner.query_one("SELECT count(*) FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE m.person_id = $1", &[&person]).await.unwrap().get(0);
    assert_eq!(invitations, 1);

    // She opens the link and lands on the finance home, which shows what her grant allows.
    let accepted = site.form(&format!("/i/{token}"), "", "").await;
    assert_eq!(accepted.header("location"), "/s/sidr/finance_officer/");
    let home = site.get("/s/sidr/finance_officer/", &accepted.cookie()).await;
    assert_eq!(home.status, StatusCode::OK);
    // 012 FR-025, FR-027, FR-050: no school counts and no link to the unbuilt finance areas; the
    // area her grant opens is still hers by its address.
    assert!(!home.body.contains("data-area=") && !home.body.contains("data-decision"));
    assert_eq!(site.get("/s/sidr/finance_officer/finance/tuition", &accepted.cookie()).await.status, StatusCode::OK);
    assert_eq!(site.get("/s/sidr/finance_officer/finance/pay", &accepted.cookie()).await.status, StatusCode::FORBIDDEN);

    // The trail has it all.
    let actions: Vec<String> = site
        .db
        .owner
        .query("SELECT action FROM audit_events WHERE action LIKE 'invitation.%' OR action LIKE 'person.%' ORDER BY occurred_at, id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    for expected in ["person.created", "invitation.created", "invitation.accepted"] {
        assert!(actions.iter().any(|a| a == expected), "{expected} in {actions:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_email_can_be_added_before_the_invitation_and_resend_replaces_the_link() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    site.form("/s/sidr/director/admin/people", &director, &format!("name_ar={}", enc("بلا بريد"))).await;
    let person: Uuid = site.db.owner.query_one("SELECT id FROM persons WHERE name_ar = 'بلا بريد'", &[]).await.unwrap().get(0);

    let no_email = site.form("/s/sidr/director/invite", &director, &format!("back=/s/sidr/director/admin/people&person_id={person}&role=teacher")).await;
    assert_eq!(no_email.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(no_email.body.contains("لا يوجد بريد إلكتروني لهذا الشخص"));

    let email_path = format!("/s/sidr/director/admin/people/{person}/email");
    assert_eq!(site.form(&email_path, &director, "email=nope").await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let taken = site.form(&email_path, &director, &format!("email={}", enc(seed::AMINA_EMAIL))).await;
    assert_eq!(taken.status, StatusCode::UNPROCESSABLE_ENTITY, "another person's address");
    assert_eq!(site.form(&email_path, &director, "email=new.person%40example.test").await.status, StatusCode::SEE_OTHER);

    assert_eq!(
        site.form("/s/sidr/director/invite", &director, &format!("back=/s/sidr/director/admin/people&person_id={person}&role=teacher&starts_on=2027-01-10&ends_on=2027-01-24")).await.status,
        StatusCode::SEE_OTHER
    );
    let first = site.last_link_token("new.person@example.test");
    let invitation: Uuid = site.db.owner.query_one("SELECT id FROM invitations ORDER BY created_at DESC LIMIT 1", &[]).await.unwrap().get(0);
    let resend = site.form(&format!("/s/sidr/director/admin/invitations/{invitation}/resend"), &director, "").await;
    assert_eq!(resend.status, StatusCode::SEE_OTHER);
    let second = site.last_link_token("new.person@example.test");
    assert_ne!(first, second);
    assert_eq!(site.get(&format!("/i/{first}"), "").await.status, StatusCode::GONE, "the old link stopped");
    assert_eq!(site.get(&format!("/i/{second}"), "").await.status, StatusCode::OK);
    let window: (String, Option<String>) = {
        let row = site.db.owner.query_one("SELECT starts_on::text, ends_on::text FROM memberships WHERE person_id = $1", &[&person]).await.unwrap();
        (row.get(0), row.get(1))
    };
    assert_eq!(window, ("2027-01-10".to_string(), Some("2027-01-24".to_string())));
}

/// Every person of the school, page after page.
async fn all_people(site: &Site, base: &str, token: &str) -> Vec<Value> {
    let mut items = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let uri = match &cursor {
            Some(c) => format!("{base}?cursor={c}"),
            None => base.to_string(),
        };
        let page = site.api(Method::GET, &uri, token, None).await.json();
        items.extend(page["items"].as_array().unwrap().iter().cloned());
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_string()),
            None => return items,
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guardians_email_needs_contact_visibility_and_other_schools_stay_out_of_view() {
    let Some(site) = site().await else { return };
    // The Sidr administrator holds no manage_roles: refused on the web and the API.
    let admin = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert_eq!(site.get("/s/sidr/administrator/admin/people", &admin).await.status, StatusCode::FORBIDDEN);
    let token = site.token_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let r = site.api(Method::GET, &format!("/api/v1/m/{}/admin/people", ids::MEMBERSHIP_SIDR_YUSUF), &token, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.json()["code"], "forbidden");

    // The director: Amina holds a guardian membership, and the director has contact_visibility.
    let director = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let base = format!("/api/v1/m/{}/admin/people", ids::MEMBERSHIP_SIDR_DIRECTOR);
    // The students and guardians of feature 002 fill several pages: read them all.
    let list = all_people(&site, &base, &director).await;
    let names: Vec<&str> = list.iter().filter_map(|p| p["name_latin"].as_str()).collect();
    assert!(names.contains(&"Amina Bouzid") && !names.contains(&"Karim Haddad") && !names.contains(&"Huda Mansour"));
    let amina = list.iter().find(|p| p["name_latin"] == "Amina Bouzid").unwrap();
    assert_eq!(amina["email"], "amina@example.test");
    assert_eq!(amina["memberships"].as_array().unwrap().len(), 2);

    // Take contact_visibility away: the guardian's email disappears, the teacher-only person's stays.
    site.db
        .owner
        .execute("UPDATE permission_grants SET revoked_at = now(), revoked_reason = 'test' WHERE membership_id = $1 AND permission = 'contact_visibility'", &[&ids::MEMBERSHIP_SIDR_DIRECTOR])
        .await
        .unwrap();
    let list = all_people(&site, &base, &director).await;
    let amina = list.iter().find(|p| p["name_latin"] == "Amina Bouzid").unwrap();
    assert!(amina.get("email").is_none(), "{amina}");
    let yusuf = list.iter().find(|p| p["name_latin"] == "Yusuf Mourad").unwrap();
    assert!(yusuf.get("email").is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_creates_a_person_invites_revokes_and_resends() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let m = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let created = site
        .api(Method::POST, &format!("/api/v1/m/{m}/admin/people"), &token, Some(json!({"name_ar": "هالة رشيد", "email": "hala@example.test"})))
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let person = created.json()["person_id"].as_str().unwrap().to_string();

    let bad = site.api(Method::POST, &format!("/api/v1/m/{m}/admin/people"), &token, Some(json!({"email": "x"}))).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let errors = bad.json();
    assert_eq!(errors["code"], "validation_failed");
    assert!(errors["errors"]["name_ar"].is_string() && errors["errors"]["email"].is_string());

    let inv = site
        .api(Method::POST, &format!("/api/v1/m/{m}/admin/invitations"), &token, Some(json!({"person_id": person, "role": "teacher", "starts_on": "2027-01-10", "ends_on": "2027-01-24"})))
        .await;
    assert_eq!(inv.status, StatusCode::CREATED, "{}", inv.body);
    let inv = inv.json();
    assert_eq!((inv["status"].as_str(), inv["role"].as_str()), (Some("pending"), Some("teacher")));
    let id = inv["invitation_id"].as_str().unwrap().to_string();
    let first = site.last_link_token("hala@example.test");

    let window = site
        .api(Method::POST, &format!("/api/v1/m/{m}/admin/invitations"), &token, Some(json!({"person_id": ids::PERSON_SIDR_YUSUF, "role": "teacher", "starts_on": "2027-02-10", "ends_on": "2027-02-01"})))
        .await;
    assert_eq!(window.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(window.json()["errors"]["ends_on"].is_string());

    let resent = site.api(Method::POST, &format!("/api/v1/m/{m}/admin/invitations/{id}/resend"), &token, None).await;
    assert_eq!(resent.status, StatusCode::CREATED);
    let new_id = resent.json()["invitation_id"].as_str().unwrap().to_string();
    assert_ne!(first, site.last_link_token("hala@example.test"));

    let revoked = site
        .api(Method::POST, &format!("/api/v1/m/{m}/admin/invitations/{new_id}/revoke"), &token, Some(json!({"reason": "changed my mind"})))
        .await;
    assert_eq!(revoked.status, StatusCode::OK);
    assert_eq!(revoked.json()["status"], "revoked");
    let again = site
        .api(Method::POST, &format!("/api/v1/m/{m}/admin/invitations/{new_id}/revoke"), &token, Some(json!({"reason": "again"})))
        .await;
    assert_eq!(again.status, StatusCode::GONE);

    // Accepting by the API, with a link that works, and one that does not.
    let ok_link = site.last_link_token("hala@example.test");
    let dead = site.api(Method::POST, "/api/v1/auth/invitations/accept", "", Some(json!({"token": ok_link, "device_label": "Pixel"}))).await;
    assert_eq!(dead.status, StatusCode::GONE);
    assert_eq!(dead.json()["code"], "invitation_unavailable");
    let junk = site.api(Method::POST, "/api/v1/auth/invitations/accept", "", Some(json!({"token": "junk", "device_label": "Pixel"}))).await;
    assert_eq!(junk.status, StatusCode::GONE);
    let salma = site
        .api(Method::POST, "/api/v1/auth/invitations/accept", "", Some(json!({"token": seed::ids::INVITATION_TOKEN_SIDR, "device_label": "Pixel"})))
        .await;
    assert_eq!(salma.status, StatusCode::OK);
    assert_eq!(salma.json()["memberships"][0]["role"], "teacher");
    assert_eq!(salma.json()["invited_membership_id"], salma.json()["memberships"][0]["membership_id"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fixture_invitation_tokens_follow_the_token_convention() {
    // Pure: no database. The printed link of the quickstart works because the token parses and
    // hashes the way the database stored it.
    for token in [seed::ids::INVITATION_TOKEN_SIDR, seed::ids::INVITATION_TOKEN_NOUR] {
        let parsed = Token::parse(token).expect("a 32-byte base64url token");
        assert_eq!(parsed.encode(), token);
        assert_eq!(Some(parsed.hash()), seed::token_hash(token));
    }
}

/// 036: the store reviewer's fixed code signs in through the app API only, with no email, and every
/// other address and the web keep 001's rules.
#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_store_reviewer_signs_in_to_the_app_with_the_fixed_code_only() {
    let Some(mut site) = site().await else { return };
    let reviewer = seed::SIDR_DIRECTOR_EMAIL;
    let review = app::code::ReviewSignIn::parse(&format!("{reviewer}:042917")).unwrap();
    site.app = site.app.layer(axum::Extension(review));
    let verify = |code: &str| json!({"email": reviewer, "code": code, "device_label": "Pixel"});

    // The fixed code, no email.
    let r = site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": reviewer}))).await;
    let other = site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": "nobody@example.test"}))).await;
    assert_eq!((r.status, r.body.clone()), (StatusCode::ACCEPTED, other.body), "the answer does not reveal the reviewer");
    assert!(site.mailer.outbox().iter().all(|m| m.to != reviewer));
    // The web neither issues nor accepts a code for the reviewer.
    site.form("/sign-in", "", &format!("email={}", enc(reviewer))).await;
    assert!(site.mailer.outbox().iter().all(|m| m.to != reviewer));
    let web = site.form("/sign-in/code", "", &format!("email={}&code=042917", enc(reviewer))).await;
    assert!(web.cookie().is_empty() && web.status.is_client_error());
    // The API signs in once; the code is single-use as any other.
    let ok = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(verify("042917"))).await;
    assert_eq!(ok.status, StatusCode::OK);
    assert!(!ok.json()["token"].as_str().unwrap_or_default().is_empty());
    let again = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(verify("042917"))).await;
    assert!(again.status.is_client_error());
    // Five wrong tries lock it, even with the right code after.
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": reviewer}))).await;
    for _ in 0..5 {
        site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(verify("111111"))).await;
    }
    assert!(site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(verify("042917"))).await.status.is_client_error());
    // Any other address still gets a random code by email.
    let email = seed::YUSUF_EMAIL;
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
    assert_ne!(site.last_code(email), "042917");
}

/// 036: without the setting, the reviewer's address is an ordinary one.
#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_reviewer_setting_sign_in_is_unchanged() {
    let Some(site) = site().await else { return };
    let email = seed::SIDR_DIRECTOR_EMAIL;
    site.api(Method::POST, "/api/v1/auth/code/request", "", Some(json!({"email": email}))).await;
    let code = site.last_code(email);
    let ok = site.api(Method::POST, "/api/v1/auth/code/verify", "", Some(json!({"email": email, "code": code}))).await;
    assert_eq!(ok.status, StatusCode::OK);
}

/// 057 US1 and US2: the chip and button on the lists, one tap with its toast, the form's
/// suggestions and permissions, and nothing at all for someone who may not invite.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_is_invited_from_where_they_are_seen() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    site.form("/s/sidr/director/admin/people", &director, &format!("name_ar={}&email=tap%40example.test", enc("وسيم التلمساني"))).await;
    let person: Uuid = site.db.owner.query_one("SELECT id FROM persons WHERE email = 'tap@example.test'", &[]).await.unwrap().get(0);

    let list = site.get(&format!("/s/sidr/director/admin/people?show=all&q={}", enc("وسيم")), &director).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(list.body.contains(&format!("/s/sidr/director/invite?person={person}")), "the row offers the invitation");

    let found = site.get(&format!("/s/sidr/director/invite/people?q={}", enc("وسيم")), &director).await;
    assert!(found.body.contains(&format!("person={person}")), "{}", found.body);
    let form = site.get(&format!("/s/sidr/director/invite?person={person}&role=teacher"), &director).await;
    assert_eq!(form.status, StatusCode::OK);
    assert!(form.body.contains(r#"value="tuition""#) == domain::Permission::Tuition.applies_to(domain::Role::Teacher));

    let tap = site
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/s/sidr/director/invite")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("sec-fetch-site", "same-origin")
                .header("hx-request", "true")
                .header("cookie", &director)
                .body(Body::from(format!("person_id={person}&role=teacher&back=https%3A%2F%2Fevil.example")))
                .unwrap(),
        )
        .await;
    assert_eq!(tap.status, StatusCode::NO_CONTENT, "{}", tap.body);
    assert!(tap.header("hx-trigger").contains("/cancel"), "the toast offers to undo");
    let invitation: Uuid = site.db.owner.query_one("SELECT i.id FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE m.person_id = $1", &[&person]).await.unwrap().get(0);
    let waiting = site.get(&format!("/s/sidr/director/admin/people?show=all&q={}", enc("وسيم")), &director).await;
    assert!(waiting.body.contains(&format!("/invite/{invitation}/resend")));

    // A second tap changes nothing and offers no undo of the earlier invitation.
    let twice = site.send(Request::builder().method(Method::POST).uri("/s/sidr/director/invite")
        .header("content-type", "application/x-www-form-urlencoded").header("sec-fetch-site", "same-origin")
        .header("hx-request", "true").header("cookie", &director)
        .body(Body::from(format!("person_id={person}&role=teacher"))).unwrap()).await;
    assert!(!twice.header("hx-trigger").contains("/cancel"), "{}", twice.header("hx-trigger"));

    // Resend replaces the link, and is recorded with the added address (FR-008, FR-020).
    let again = site.form(&format!("/s/sidr/director/invite/{invitation}/resend"), &director, "back=/s/sidr/director/").await;
    assert_eq!(again.status, StatusCode::SEE_OTHER, "{}", again.body);
    let invitation: Uuid = site.db.owner.query_one("SELECT i.id FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE m.person_id = $1 AND i.status = 'pending'", &[&person]).await.unwrap().get(0);
    let resent: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'invitation.resent' AND entity_id = $1", &[&invitation]).await.unwrap().get(0);
    assert_eq!(resent, 1);

    // Another school's page is never a place to return to.
    let undone = site.form(&format!("/s/sidr/director/invite/{invitation}/cancel"), &director, "back=/s/nour/director/").await;
    assert_eq!((undone.status, undone.header("location").as_str()), (StatusCode::SEE_OTHER, "/s/sidr/director?notice=invite-revoked"));
    let status: String = site.db.owner.query_one("SELECT status::text FROM invitations WHERE id = $1", &[&invitation]).await.unwrap().get(0);
    assert_eq!(status, "revoked");

    // A typed address is saved, recorded and used in one step (FR-009).
    site.form("/s/sidr/director/admin/people", &director, &format!("name_ar={}", enc("نوال المسيلي"))).await;
    let other: Uuid = site.db.owner.query_one("SELECT id FROM persons WHERE name_ar = $1", &[&"نوال المسيلي"]).await.unwrap().get(0);
    let sent = site.form("/s/sidr/director/invite", &director, &format!("person_id={other}&role=teacher&email=nawal%40example.test")).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER, "{}", sent.body);
    let added: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'person.updated' AND entity_id = $1", &[&other]).await.unwrap().get(0);
    assert_eq!(added, 1);

    // The desk administrator does not manage roles, so has no invite control (FR-018).
    let desk = site.cookie_for(access_tests::seed::students::ids::MEMBERSHIP_SIDR_DESK).await;
    assert_eq!(site.get("/s/sidr/administrator/invite", &desk).await.status, StatusCode::FORBIDDEN);

    // The apps read the same state (contracts/invite.md "JSON API").
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let api = site.send(Request::builder().uri(format!("/api/v1/m/{}/admin/people?show=all&q={}", ids::MEMBERSHIP_SIDR_DIRECTOR, enc("وسيم")))
        .header("authorization", format!("Bearer {token}")).body(Body::empty()).unwrap()).await;
    assert!(api.body.contains(r#""state":"none""#), "{}", api.body);

    // A permission the role cannot hold is refused and nothing is sent (FR-010).
    let wrong = domain::Permission::ALL.into_iter().find(|p| !p.applies_to(domain::Role::Teacher)).expect("an office permission");
    let body = format!("person_id={person}&role=teacher&grants={}&email=typed%40example.test", wrong.as_str());
    let refused = site.form("/s/sidr/director/invite", &director, &body).await;
    assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", refused.body);
    let open: i64 = site.db.owner.query_one("SELECT count(*) FROM memberships WHERE person_id = $1 AND status = 'invited'", &[&person]).await.unwrap().get(0);
    assert_eq!(open, 0);

    // Who sent, cancelled and added an address is recorded (FR-008).
    for action in ["invitation.resent", "invitation.revoked"] {
        let n: i64 = site.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = $1 AND entity_id = $2", &[&action, &invitation]).await.unwrap().get(0);
        assert_eq!(n, 1, "{action}");
    }

    let teacher = site.cookie_for(access_tests::seed::students::ids::MEMBERSHIP_SIDR_TEACHER2).await;
    assert_eq!(site.get("/s/sidr/teacher/invite", &teacher).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.form("/s/sidr/teacher/invite", &teacher, &format!("person_id={person}&role=teacher")).await.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// 057 US3: invite many at once

use access_tests::seed::students::ids as family;

impl Site {
    /// A fictional guardian of `student` in Sidr: the guardian's id and the person's.
    async fn guardian(&self, name: &str, email: Option<&str>, student: Uuid, verified: bool) -> (Uuid, Uuid) {
        let (guardian, person) = (access_tests::new_id(), access_tests::new_id());
        let by = ids::MEMBERSHIP_SIDR_DIRECTOR;
        self.db.owner.execute("INSERT INTO persons (id, school_id, name_ar, email, name_search) VALUES ($1, $2, $3, $4::text::citext, $3)", &[&person, &ids::SIDR, &name, &email]).await.unwrap();
        self.db.owner.execute("INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)", &[&guardian, &ids::SIDR, &person, &by]).await.unwrap();
        self.db.owner.execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by, verified_at, verified_by, verification_document) \
             SELECT app.uuid_v7(), $1, $2, $3, 'uncle', 9, current_date - 2, 'enrolment', $4, CASE WHEN $5 THEN now() END, CASE WHEN $5 THEN $4::uuid END, \
                    CASE WHEN $5 THEN 'id_card'::verification_document END",
            &[&ids::SIDR, &guardian, &student, &by, &verified],
        ).await.unwrap();
        (guardian, person)
    }

    async fn invitations_of(&self, person: Uuid) -> i64 {
        self.db.owner.query_one("SELECT count(*) FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE m.person_id = $1 AND i.status = 'pending'", &[&person]).await.unwrap().get(0)
    }

    fn mails_to(&self, email: &str) -> usize {
        self.mailer.outbox().iter().filter(|m| m.to == email).count()
    }
}

/// The figure of one line of the bulk page; 0 when the line is left out.
fn figure(body: &str, key: &str) -> usize {
    let Some(rest) = body.split(&format!(r#"data-count="{key}"><bdi>"#)).nth(1) else { return 0 };
    arabic::digits::fold_digits(rest.split('<').next().unwrap()).parse().unwrap()
}

fn figures(body: &str) -> [usize; 5] {
    ["invited", "queued", "already_sent", "has_account", "no_email"].map(|key| figure(body, key))
}

fn posted(name: &str, ids: &[Uuid]) -> String {
    ids.iter().map(|id| format!("{name}={id}")).collect::<Vec<_>>().join("&")
}

/// FR-008, FR-010, FR-011, FR-018, FR-019: the summary counts and sends nothing; the confirmation invites the
/// eligible once, holds what today's allowance does not take, and adds no permission.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_guardians_are_invited_after_a_summary() {
    let quota = Quota { daily_limit: 3, reserved_for_codes: 0 };
    let Some(site) = site_full(Arc::new(Unlimited), "http://localhost:8787".into(), quota).await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let mut chosen = Vec::new();
    let mut fresh = Vec::new();
    for n in 1..=5 {
        let (guardian, person) = site.guardian(&format!("وليّ تجريبي {n}"), Some(&format!("many{n}@example.test")), family::STUDENT_LEILA, n > 1).await;
        chosen.push(guardian);
        fresh.push(person);
    }
    let (no_email, no_email_person) = site.guardian("وليّ بلا بريد", None, family::STUDENT_LEILA, true).await;
    let (waiting, waiting_person) = site.guardian("وليّ مدعوّ", Some("waiting@example.test"), family::STUDENT_LEILA, true).await;
    site.db.owner.execute("UPDATE invitations SET sent_at = now() WHERE sent_at IS NULL", &[]).await.unwrap();
    // One email of the day is on its way, so two of today's three places are left.
    site.form("/s/sidr/director/invite", &director, &format!("person_id={waiting_person}&role=guardian")).await;
    chosen.extend([no_email, waiting, family::GUARDIAN_FATIMA, family::GUARDIAN_NOUR_SHARED_NUMBER]);

    let list = site.get("/s/sidr/director/guardians", &director).await;
    assert_eq!(list.body.matches("/s/sidr/director/guardians/invite-many").count(), 2, "the selection bar and the header action");
    let before = site.mailer.outbox().len();
    let summary = site.form("/s/sidr/director/guardians/invite-many", &director, &posted("id", &chosen)).await;
    assert_eq!(summary.status, StatusCode::OK, "{}", summary.body);
    assert_eq!(figures(&summary.body), [2, 3, 1, 1, 1], "{}", summary.body);
    assert!(summary.body.contains("صلة أحد المدعوّين بالطالب غير موثّقة"), "the unverified one is named as such");
    for person in &fresh {
        assert_eq!(site.invitations_of(*person).await, 0, "nothing is created before the confirmation");
        assert!(summary.body.contains(&person.to_string()));
    }
    assert!(!summary.body.contains(&no_email_person.to_string()));
    assert_eq!(site.mailer.outbox().len(), before, "nothing is sent before the confirmation");
    // The header action counts everyone in the list, so at least these.
    let everyone = site.get("/s/sidr/director/guardians/invite-many", &director).await;
    assert!(figure(&everyone.body, "invited") + figure(&everyone.body, "queued") >= 5, "{}", everyone.body);

    // Another school's guardian and a teacher slipped into the form are neither counted nor invited.
    let nour: Uuid = site.db.owner.query_one("SELECT person_id FROM guardians WHERE id = $1", &[&family::GUARDIAN_NOUR_SHARED_NUMBER]).await.unwrap().get(0);
    let mut people = fresh.clone();
    people.extend([nour, family::PERSON_SIDR_TEACHER2]);
    let body = format!("{}&back=https%3A%2F%2Fevil.example", posted("person_id", &people));
    let (one, two) = tokio::join!(
        site.form("/s/sidr/director/invite/bulk", &director, &body),
        site.form("/s/sidr/director/invite/bulk", &director, &body),
    );
    assert_eq!((one.status, two.status), (StatusCode::OK, StatusCode::OK), "{}{}", one.body, two.body);
    assert!(!one.body.contains("evil.example"));
    let made = |b: &str| figure(b, "invited") + figure(b, "queued");
    assert_eq!(made(&one.body) + made(&two.body), 5, "two confirmations at once invite each person once");
    let again = site.form("/s/sidr/director/invite/bulk", &director, &body).await;
    assert_eq!(figures(&again.body), [0, 0, 5, 0, 0], "a repeated confirmation finds them waiting");
    for (n, person) in fresh.iter().enumerate() {
        assert_eq!(site.invitations_of(*person).await, 1);
        assert_eq!(site.mails_to(&format!("many{}@example.test", n + 1)), 1, "one email per person");
    }
    assert_eq!(site.invitations_of(nour).await + site.invitations_of(family::PERSON_SIDR_TEACHER2).await, 0);
    let row = site.db.owner.query_one(
        "SELECT count(*) FILTER (WHERE i.queued_until > now()), \
                (SELECT count(*) FROM permission_grants g WHERE g.membership_id = ANY(array_agg(m.id))), \
                count(*) FILTER (WHERE m.role = 'guardian' AND m.ends_on IS NULL), \
                (SELECT count(*) FROM audit_events a WHERE a.action = 'invitation.created' AND a.entity_id = ANY(array_agg(i.id)) \
                    AND a.actor_membership_id = $2) \
           FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE m.person_id = ANY($1)",
        &[&fresh, &ids::MEMBERSHIP_SIDR_DIRECTOR],
    ).await.unwrap();
    let counts: [i64; 4] = [row.get(0), row.get(1), row.get(2), row.get(3)];
    assert_eq!(counts, [3, 0, 5, 5], "held until tomorrow, no permission, guardians without an end, recorded with who");

    // Someone who may not manage invitations sees no control and is refused (FR-018).
    for (membership, role) in [(family::MEMBERSHIP_SIDR_DESK, "administrator"), (family::MEMBERSHIP_SIDR_TEACHER2, "teacher")] {
        let cookie = site.cookie_for(membership).await;
        for list in ["guardians", "students"] {
            assert!(!site.get(&format!("/s/sidr/{role}/{list}"), &cookie).await.body.contains("invite-many"));
            assert_eq!(site.form(&format!("/s/sidr/{role}/{list}/invite-many"), &cookie, &posted("id", &chosen)).await.status, StatusCode::FORBIDDEN);
        }
        assert_eq!(site.form(&format!("/s/sidr/{role}/invite/bulk"), &cookie, &posted("person_id", &fresh)).await.status, StatusCode::FORBIDDEN);
    }
}

/// FR-012, FR-023: a pupil's row and a selection of pupils concern the guardians, never the pupil.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_selection_of_pupils_invites_their_guardians() {
    let Some(site) = site().await else { return };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let pupil = family::STUDENT_HUDA;
    site.db.owner.execute("UPDATE students SET status = 'enrolled' WHERE id = $1", &[&pupil]).await.unwrap();
    site.db.owner.execute("UPDATE guardian_links SET ends_on = starts_on, ended_reason = 'fixture' WHERE student_id = $1 AND ends_on IS NULL", &[&pupil]).await.unwrap();
    let (_, first) = site.guardian("وليّ أول", Some("first@example.test"), pupil, true).await;
    let list = format!("/s/sidr/director/students?q={}", enc("هدى"));
    let row = site.get(&list, &director).await;
    assert!(row.body.contains(&format!(r#"name="person_id" value="{first}""#)), "one guardian: one tap. {}", row.body);

    let (_, second) = site.guardian("وليّ ثان", None, pupil, true).await;
    let row = site.get(&list, &director).await;
    let short = format!("/s/sidr/director/invite/guardians?student_id={pupil}");
    assert!(row.body.contains(&short), "several: the short list");
    let picker = site.get(&short, &director).await;
    assert_eq!(picker.status, StatusCode::OK, "{}", picker.body);
    assert!(picker.body.contains(&first.to_string()) && picker.body.contains(&format!("/invite?person={second}")));
    assert!(picker.body.contains(r#"action="/s/sidr/director/invite/review""#));
    let review = site.form("/s/sidr/director/invite/review", &director, &posted("person_id", &[first, second])).await;
    assert_eq!(figures(&review.body), [1, 0, 0, 0, 1], "{}", review.body);

    // The apps read the same (openapi `guardians_account`).
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let path = format!("/api/v1/m/{}/students?q={}", ids::MEMBERSHIP_SIDR_DIRECTOR, enc("هدى"));
    let item = site.api(Method::GET, &path, &token, None).await.json()["items"][0]["guardians_account"].clone();
    assert_eq!(item["state"], "none");
    assert_eq!(item["to_invite"].as_array().unwrap().len(), 2);
    assert_eq!(item["to_invite"][1]["state"], "no_email");
    let desk = site.token_for(family::MEMBERSHIP_SIDR_DESK).await;
    let hidden = site.api(Method::GET, &format!("/api/v1/m/{}/students?q={}", family::MEMBERSHIP_SIDR_DESK, enc("هدى")), &desk, None).await;
    assert!(hidden.body.contains(&pupil.to_string()) && !hidden.body.contains("guardians_account"));

    let summary = site.form("/s/sidr/director/students/invite-many", &director, &posted("id", &[pupil])).await;
    assert_eq!(figures(&summary.body), [1, 0, 0, 0, 1], "{}", summary.body);
    assert_eq!(figures(&site.form("/s/sidr/director/students/invite-many", &director, "all=").await.body), [0; 5], "nothing selected is nobody");
    let sent = site.form("/s/sidr/director/invite/bulk", &director, &posted("person_id", &[first, second, family::PERSON_HUDA])).await;
    assert_eq!(figures(&sent.body), [1, 0, 0, 0, 1]);
    assert_eq!((site.invitations_of(first).await, site.invitations_of(family::PERSON_HUDA).await), (1, 0), "never the pupil");
}

/// FR-021 and contracts/invite.md: the preview writes nothing, 50 at a time, an expired invitation again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_previews_and_invites_many() {
    let Some(site) = site().await else { return };
    let token = site.token_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let bulk = format!("/api/v1/m/{}/admin/invitations/bulk", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let mut people = Vec::new();
    for n in 0..53 {
        people.push(site.guardian(&format!("وليّ {n}"), Some(&format!("api{n}@example.test")), family::STUDENT_LEILA, true).await.1);
    }
    let preview = site.api(Method::POST, &format!("{bulk}?preview=true"), &token, Some(json!({ "person_ids": people }))).await;
    assert_eq!(preview.status, StatusCode::OK, "{}", preview.body);
    assert_eq!(preview.json(), json!({ "invited": 53, "queued": 0, "no_email": 0, "already_sent": 0, "has_account": 0, "unverified": 0, "remaining": [] }));
    let open = || async { site.db.owner.query_one("SELECT count(*) FROM memberships WHERE person_id = ANY($1)", &[&people]).await.unwrap().get::<_, i64>(0) };
    assert_eq!(open().await, 0);
    let yes = site.api(Method::POST, &format!("{bulk}?preview=yes"), &token, Some(json!({ "person_ids": people }))).await;
    assert_eq!((yes.status, open().await), (StatusCode::UNPROCESSABLE_ENTITY, 0), "an unreadable preview never sends");

    let sent = site.api(Method::POST, &bulk, &token, Some(json!({ "person_ids": people }))).await.json();
    assert_eq!((&sent["invited"], sent["remaining"].as_array().unwrap().len()), (&json!(50), 3));
    let rest = site.api(Method::POST, &bulk, &token, Some(json!({ "person_ids": sent["remaining"], "role": "guardian" }))).await.json();
    assert_eq!((&rest["invited"], &rest["remaining"]), (&json!(3), &json!([])));
    assert_eq!(open().await, 53);

    // An expired invitation is sent again on the same membership; its old link is closed.
    site.db.owner.execute("UPDATE invitations SET created_at = now() - interval '9 days', expires_at = now() - interval '1 day' WHERE membership_id = (SELECT id FROM memberships WHERE person_id = $1)", &[&people[0]]).await.unwrap();
    let again = site.api(Method::POST, &bulk, &token, Some(json!({ "person_ids": [people[0]] }))).await.json();
    assert_eq!(again["invited"], 1, "{again}");
    assert_eq!((site.invitations_of(people[0]).await, open().await), (1, 53));

    // By pupil and by group, the same people; a group of another school names nobody.
    let by_pupil = site.api(Method::POST, &format!("{bulk}?preview=true"), &token, Some(json!({ "student_ids": [family::STUDENT_LEILA] }))).await.json();
    assert!(by_pupil["already_sent"].as_u64().unwrap() >= 53, "{by_pupil}");
    let elsewhere: Uuid = site.db.owner.query_one("SELECT id FROM groups WHERE school_id = $1 LIMIT 1", &[&ids::NOUR]).await.map_or(Uuid::nil(), |r| r.get(0));
    let nobody = site.api(Method::POST, &format!("{bulk}?preview=true"), &token, Some(json!({ "group_id": elsewhere }))).await.json();
    assert_eq!((&nobody["invited"], &nobody["already_sent"], &nobody["has_account"]), (&json!(0), &json!(0), &json!(0)));

    for wrong in [json!({}), json!({ "person_ids": [], "group_id": elsewhere }), json!({ "person_ids": people, "role": "teacher" })] {
        assert_eq!(site.api(Method::POST, &bulk, &token, Some(wrong)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let desk = site.token_for(family::MEMBERSHIP_SIDR_DESK).await;
    let refused = site.api(Method::POST, &format!("/api/v1/m/{}/admin/invitations/bulk?preview=true", family::MEMBERSHIP_SIDR_DESK), &desk, Some(json!({ "person_ids": people }))).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}
