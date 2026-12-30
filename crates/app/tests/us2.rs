//! User story 2 over HTTP, against the real router, templates and migrations (feature 001 T054 to
//! T057): the school configures its identity and calendar basics, on the web and on the API, and
//! every page then applies the school's own settings.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::{self, ids};
use app::auth::Token;
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
use app::services::{Inline, LogoStore, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router};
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
    db: Arc<TestDb>,
    logos: MemoryLogoStore,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let logos = MemoryLogoStore::default();
    let services = Services {
        settings: Settings { app_origin: "http://localhost:8787".into(), otp_pepper: "test-pepper".into(), check_in_secret: "fictional-check-in-secret".into() },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer)), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(logos.clone()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
    };
    let app = router(Config::default())
        .layer(axum::Extension(Db::new(TestSource(db.clone()))))
        .layer(axum::Extension(services));
    Some(Site { app, db, logos })
}

struct Reply {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    bytes: Vec<u8>,
}

impl Reply {
    fn body(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or_else(|_| panic!("not JSON: {}", self.body()))
    }
}

/// The text of the element that carries `data-testid="id"`.
fn testid(html: &str, id: &str) -> String {
    let marker = format!(r#"data-testid="{id}""#);
    let at = html.find(&marker).unwrap_or_else(|| panic!("no {id} in the page"));
    let open_end = html[at..].find('>').unwrap() + at + 1;
    let close = html[open_end..].find("</d").map_or(html.len(), |i| i + open_end);
    let mut text = String::new();
    let mut in_tag = false;
    for c in html[open_end..close].chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.trim().to_string()
}

impl Site {
    async fn send(&self, req: Request<Body>) -> Reply {
        let res: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        Reply { status: parts.status, headers: parts.headers, bytes: body.collect().await.unwrap().to_bytes().to_vec() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> Reply {
        let mut b = Request::builder().uri(uri);
        if !cookie.is_empty() {
            b = b.header("cookie", cookie);
        }
        self.send(b.body(Body::empty()).unwrap()).await
    }

    async fn form(&self, uri: &str, cookie: &str, body: &str) -> Reply {
        let b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cookie", cookie);
        self.send(b.body(Body::from(body.to_string())).unwrap()).await
    }

    /// A multipart upload of one file field `logo`.
    async fn upload(&self, uri: &str, cookie: &str, filename: &str, content_type: &str, data: &[u8]) -> Reply {
        let mut body = format!(
            "--XyZ\r\nContent-Disposition: form-data; name=\"logo\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n--XyZ--\r\n");
        let b = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "multipart/form-data; boundary=XyZ")
            .header("sec-fetch-site", "same-origin")
            .header("cookie", cookie);
        self.send(b.body(Body::from(body)).unwrap()).await
    }

    async fn api(&self, method: Method, uri: &str, token: &str, body: Option<Value>) -> Reply {
        let mut b = Request::builder().method(method).uri(uri).header("content-type", "application/json");
        if !token.is_empty() {
            b = b.header("authorization", format!("Bearer {token}"));
        }
        let body = body.map_or_else(Body::empty, |v| Body::from(v.to_string()));
        self.send(b.body(body).unwrap()).await
    }

    async fn api_raw(&self, method: Method, uri: &str, token: &str, content_type: &str, data: Vec<u8>) -> Reply {
        let b = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", content_type)
            .header("authorization", format!("Bearer {token}"));
        self.send(b.body(Body::from(data)).unwrap()).await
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

    /// Settings events of a school, as `(changes)`, oldest first.
    async fn settings_events(&self, school: Uuid) -> Vec<Value> {
        self.db
            .owner
            .query(
                "SELECT changes FROM audit_events WHERE school_id = $1 AND action = 'settings.updated' ORDER BY occurred_at, id",
                &[&school],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect()
    }

    async fn school_value(&self, school: Uuid, column: &str) -> String {
        self.db
            .owner
            .query_one(&format!("SELECT coalesce({column}::text, '') FROM schools WHERE id = $1"), &[&school])
            .await
            .unwrap()
            .get(0)
    }
}

const SIDR_SETTINGS: &str = "/s/sidr/director/admin/settings";
const NOUR_SETTINGS: &str = "/s/nour/director/admin/settings";

fn png() -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    b.extend_from_slice(b"\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\nIDATx\x9cc\0\x01\0\0\x05\0\x01");
    b
}

const SVG_OK: &str = r##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M7 13c9 0 17 4 23 10v5z" fill="#1D5C4A"/></svg>"##;
const SVG_SCRIPT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><path d="M0 0"/></svg>"##;

fn enc(s: &str) -> String {
    app::forms::url_encode(s)
}

// ---------------------------------------------------------------------------------------------
// Two schools look and format differently (V6)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sidr_and_nour_each_show_their_own_palette_digits_months_and_weekend() {
    let Some(site) = site().await else { return };
    let sidr = site.get(SIDR_SETTINGS, &site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await).await;
    let nour = site.get(NOUR_SETTINGS, &site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await).await;
    assert_eq!((sidr.status, nour.status), (StatusCode::OK, StatusCode::OK));
    let (s, n) = (sidr.body(), nour.body());

    // The layout takes the palette from the school row; every school wears the default style and
    // the stored typeface is ignored (012 research R13, R14).
    assert!(s.contains(r#"data-palette="sidr""#) && s.contains(r#"data-style="waha""#));
    assert!(n.contains(r#"data-palette="nour""#) && n.contains(r#"data-style="waha""#));
    assert!(!s.contains("data-typeface") && !n.contains("data-typeface"));
    // No style or typeface choice is offered while one style is.
    assert!(!s.contains(r#"name="style""#) && !s.contains(r#"name="typeface""#));
    assert!(!s.contains(r#"data-palette="nour""#) && !n.contains(r#"data-palette="sidr""#));

    // Digits, month names and the weekend follow the school.
    assert_eq!(testid(&s, "preview-digits"), "0123456789");
    assert_eq!(testid(&n, "preview-digits"), "٠١٢٣٤٥٦٧٨٩");
    assert_eq!(testid(&s, "preview-months"), "جانفي · أوت · ديسمبر");
    assert_eq!(testid(&n, "preview-months"), "كانون الثاني · آب · كانون الأول");
    assert_eq!(testid(&s, "preview-weekend"), "الجمعة، السبت");
    assert_eq!(testid(&n, "preview-weekend"), "السبت، الأحد");
    // Sidr shows both calendars, Nour only the Gregorian one; each in its own digits.
    let (sd, nd) = (testid(&s, "preview-date"), testid(&n, "preview-date"));
    assert!(sd.contains(" · ") && sd.ends_with("هـ") && sd.chars().any(|c| c.is_ascii_digit()), "{sd}");
    assert!(!nd.contains('·') && !nd.contains("هـ") && nd.chars().any(|c| ('٠'..='٩').contains(&c)), "{nd}");
    assert!(!nd.chars().any(|c| c.is_ascii_digit()), "{nd}");
    // The clock is in each school's zone: Algiers is UTC+1 all year, Paris UTC+1 or +2.
    assert_eq!(testid(&s, "preview-offset"), "+01:00");
    assert!(["+٠١:٠٠", "+٠٢:٠٠"].contains(&testid(&n, "preview-offset").as_str()), "{}", testid(&n, "preview-offset"));

    // Only offered palettes are tiles, plus the school's own; the school's choice is the checked one.
    for (page, own) in [(&s, "sidr"), (&n, "nour")] {
        assert!(page.contains(&format!(r#"value="{own}" checked"#)), "{own} is selected");
        assert_eq!(page.matches(r#"name="palette""#).count(), design::PALETTES.iter().filter(|p| p.offered).count());
    }
    // Each page shows only its own school's name.
    assert!(s.contains("مدرسة السدر") && !s.contains("مدرسة النور"));
    assert!(n.contains("مدرسة النور") && !n.contains("مدرسة السدر"));
}

// ---------------------------------------------------------------------------------------------
// Saving settings, on the web

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_director_saves_settings_and_every_page_then_applies_them() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // The branding picker posts only the palette; a posted typeface is ignored (012 research R13).
    let r = site.form(SIDR_SETTINGS, &cookie, "palette=layl&typeface=rubik").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    assert_eq!(r.header("location"), format!("{SIDR_SETTINGS}?notice=settings-saved"));
    assert_eq!(site.school_value(ids::SIDR, "typeface").await, "readex_pro");
    let home = site.get("/s/sidr/director/", &cookie).await.body();
    assert!(home.contains(r#"data-palette="layl""#) && home.contains(r#"data-style="waha""#), "every page wears the new look");
    let page = site.get(&r.header("location"), &cookie).await.body();
    assert!(page.contains("تم حفظ الإعدادات"));

    // One save for the details and the colours, and the logo in a form of its own (015 FR-042).
    assert_eq!(page.matches(r#"form="settings-form""#).count(), page.matches(r#"name="palette""#).count() + 1);
    assert!(page.contains(r##"hx-target="#logo-section" hx-select="#logo-section""##));

    // The settings form posts every field, the palette among them.
    let form = format!(
        "section=main&name_ar={}&name_latin=Sidr+School&contact_phone={}&contact_email=office%40sidr.example.test\
         &contact_address={}&timezone=Africa%2FTunis&currency=TND&phone_region=TN&weekend_days=5&weekend_days=6&weekend_days=7\
         &digit_system=arab&month_names=mashreq&calendar_display=hijri&default_language=ar\
         &enabled_languages=ar&enabled_languages=en&attendance_mode=per_session&palette=bahr",
        enc("مدرسة السدر الأهلية"),
        enc("+216 71 123 456"),
        enc("شارع الحرية، تونس"),
    );
    let r = site.form(SIDR_SETTINGS, &cookie, &form).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body());
    assert_eq!(site.school_value(ids::SIDR, "weekend_days").await, "{5,6,7}");
    assert_eq!(site.school_value(ids::SIDR, "currency_minor_units").await, "3");
    assert_eq!(site.school_value(ids::SIDR, "palette_id").await, "bahr", "the details and the colours are saved at once (015 FR-042)");
    assert_eq!(site.school_value(ids::SIDR, "contact_phone").await, "+216 71 123 456");
    let page = site.get(SIDR_SETTINGS, &cookie).await.body();
    assert_eq!(testid(&page, "preview-digits"), "٠١٢٣٤٥٦٧٨٩");
    assert_eq!(testid(&page, "preview-weekend"), "الجمعة، السبت، الأحد");
    assert!(testid(&page, "preview-date").ends_with("هـ"), "the Hijri calendar only");
    assert!(page.contains("مدرسة السدر الأهلية"), "the header shows the new name");
    let events = site.settings_events(ids::SIDR).await;
    assert_eq!(events.len(), 2, "one event per save");
    assert_eq!(events[0]["palette_id"], json!(["sidr", "layl"]));
    assert_eq!(events[1]["timezone"], json!(["Africa/Algiers", "Africa/Tunis"]));
    assert!(!events[1].to_string().contains("+216") && !events[1].to_string().contains("office@"), "no clear contact data");

    // Nour is untouched.
    assert_eq!(site.school_value(ids::NOUR, "palette_id").await, "nour");
    assert!(site.settings_events(ids::NOUR).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_setting_shows_the_arabic_message_by_its_field_and_changes_nothing() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;

    // A colour that is not a catalog palette.
    for body in ["palette=%231D5C4A", "palette=nope"] {
        let r = site.form(SIDR_SETTINGS, &cookie, body).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        let page = r.body();
        assert!(page.contains("غير متاحة") || page.contains("غير متاح"), "{body}");
        assert!(page.contains(r#"dir="rtl""#));
    }
    // The main form: the messages sit next to their fields and the typed text is kept.
    let form = format!(
        "section=main&name_ar={}&timezone=Mars%2FOlympus&currency=dzd1&phone_region=d1&weekend_days=1&weekend_days=2&weekend_days=3&weekend_days=4\
         &default_language=fr&enabled_languages=ar&contact_email=nope&palette=bahr",
        enc("اسم مُدخل")
    );
    let r = site.form(SIDR_SETTINGS, &cookie, &form).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let page = r.body();
    for message in [
        "هذه المنطقة الزمنية غير متاحة",
        "أدخل رمز العملة",
        "أدخل رمز البلد",
        "اختر ثلاثة أيام على الأكثر",
        "اللغة الافتراضية يجب أن تكون ضمن اللغات المتاحة",
        "أدخل بريدًا إلكترونيًا صحيحًا",
    ] {
        assert!(page.contains(message), "{message}");
    }
    assert!(page.contains("اسم مُدخل"), "what the person typed is kept");
    assert!(page.contains(r#"value="bahr" checked"#), "and so is the palette (015 FR-042)");
    assert!(page.contains(r#"aria-invalid="true""#));
    assert_eq!(site.school_value(ids::SIDR, "timezone").await, "Africa/Algiers");
    assert_eq!(site.school_value(ids::SIDR, "name_ar").await, "مدرسة السدر");
    assert!(site.settings_events(ids::SIDR).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_director_or_an_administrator_with_manage_roles_reaches_settings_and_campuses() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let admin = site.cookie_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    for (cookie, role) in [(&teacher, "teacher"), (&admin, "administrator")] {
        for path in ["settings", "campuses"] {
            let url = format!("/s/sidr/{role}/admin/{path}");
            assert_eq!(site.get(&url, cookie).await.status, StatusCode::FORBIDDEN, "{url}");
            let r = site.form(&url, cookie, "section=main&name_ar=x").await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{url}");
        }
    }
    // The director of the other school cannot reach Sidr's settings either.
    let nour = site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(site.get(SIDR_SETTINGS, &nour).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.get(SIDR_SETTINGS, "").await.status, StatusCode::SEE_OTHER, "no session: sign in");
    assert_eq!(site.school_value(ids::SIDR, "name_ar").await, "مدرسة السدر");

    // The API says the same.
    let token = site.token_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let url = format!("/api/v1/m/{}/admin/settings", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    assert_eq!(site.api(Method::GET, &url, &token, None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(site.api(Method::PATCH, &url, &token, Some(json!({"name_ar": "x"}))).await.status, StatusCode::FORBIDDEN);
    let url = format!("/api/v1/m/{}/admin/campuses", ids::MEMBERSHIP_SIDR_AMINA_TEACHER);
    assert_eq!(site.api(Method::POST, &url, &token, Some(json!({"name": "x"}))).await.status, StatusCode::FORBIDDEN);
}

// ---------------------------------------------------------------------------------------------
// The logo

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_logo_is_uploaded_served_under_the_csp_and_shown_in_the_header_and_on_the_invitation() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let upload = format!("{SIDR_SETTINGS}/logo");

    // Before: the Manbitna icon in the school's palette, and nothing to remove.
    let before = site.get("/s/sidr/director/", &cookie).await.body();
    assert!(!before.contains("mark-logo"));
    let invite = format!("/i/{}", seed::ids::INVITATION_TOKEN_SIDR);
    assert!(!site.get(&invite, "").await.body().contains("mark-logo"));

    let r = site.upload(&upload, &cookie, "logo.png", "image/png", &png()).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body());
    let key = site.school_value(ids::SIDR, "logo_object_key").await;
    assert!(key.starts_with(&ids::SIDR.to_string()) && key.ends_with(".png"), "{key}");

    // Served from /logos/{key} with the right type, no sniffing, a locked-down policy and a long cache.
    let logo = site.get(&format!("/logos/{key}"), "").await;
    assert_eq!(logo.status, StatusCode::OK);
    assert_eq!(logo.bytes, png());
    assert_eq!(logo.header("content-type"), "image/png");
    assert_eq!(logo.header("x-content-type-options"), "nosniff");
    assert_eq!(logo.header("content-security-policy"), "default-src 'none'; style-src 'unsafe-inline'; sandbox");
    assert!(logo.header("cache-control").contains("immutable"));

    // Every school page shows it; so do the settings page and the invitation landing.
    let home = site.get("/s/sidr/director/", &cookie).await.body();
    assert!(home.contains(&format!(r#"class="mark-logo" src="/logos/{key}""#)), "the header wears the logo");
    let settings = site.get(SIDR_SETTINGS, &cookie).await.body();
    assert!(settings.contains(&format!(r#"src="/logos/{key}""#)) && settings.contains("data-testid=\"logo-preview\""));
    let landing = site.get(&invite, "").await.body();
    assert!(landing.contains(&format!(r#"src="/logos/{key}""#)), "the invitation wears it too");
    // Pages keep their own strict policy: the logo is a same-origin image.
    let page_csp = site.get(SIDR_SETTINGS, &cookie).await.header("content-security-policy");
    assert!(page_csp.contains("img-src 'self'"));

    // A new logo replaces it: the old object goes, the new one is served, and both are audited.
    let svg = site.upload(&upload, &cookie, "logo.svg", "image/svg+xml", SVG_OK.as_bytes()).await;
    assert_eq!(svg.status, StatusCode::SEE_OTHER, "{}", svg.body());
    let new_key = site.school_value(ids::SIDR, "logo_object_key").await;
    assert!(new_key.ends_with(".svg") && new_key != key);
    assert_eq!(site.get(&format!("/logos/{key}"), "").await.status, StatusCode::NOT_FOUND, "the replaced logo is gone");
    let served = site.get(&format!("/logos/{new_key}"), "").await;
    assert_eq!((served.status, served.header("content-type").as_str()), (StatusCode::OK, "image/svg+xml"));
    let events = site.settings_events(ids::SIDR).await;
    assert_eq!(events.len(), 2);
    assert_eq!(events[1]["logo_object_key"], json!([key, new_key]));

    // Remove it: the icon is back.
    let r = site.form(&format!("{upload}/remove"), &cookie, "").await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    assert_eq!(site.school_value(ids::SIDR, "logo_object_key").await, "");
    assert!(!site.get("/s/sidr/director/", &cookie).await.body().contains("mark-logo"));
    assert_eq!(site.get(&format!("/logos/{new_key}"), "").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_logo_that_is_too_big_of_the_wrong_type_or_an_unsafe_svg_is_refused() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let upload = format!("{SIDR_SETTINGS}/logo");

    let mut big = png();
    big.resize(512 * 1024 + 1, 0);
    let r = site.upload(&upload, &cookie, "big.png", "image/png", &big).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(r.body().contains("أكبر من 512"));
    // Exactly 512 KB is accepted.
    big.truncate(512 * 1024);
    assert_eq!(site.upload(&upload, &cookie, "ok.png", "image/png", &big).await.status, StatusCode::SEE_OTHER);
    let kept = site.school_value(ids::SIDR, "logo_object_key").await;

    for (name, ctype, data, message) in [
        ("note.png", "image/png", b"this is not an image".to_vec(), "ليس صورة"),
        ("shot.gif", "image/gif", b"GIF89a\x01\0\x01\0\0\0\0;".to_vec(), "ليس صورة"),
        ("page.html", "text/html", b"<html><svg></svg></html>".to_vec(), "SVG"),
        ("evil.svg", "image/svg+xml", SVG_SCRIPT.as_bytes().to_vec(), "SVG"),
        ("liar.png", "image/svg+xml", png(), "ليس صورة"),
        ("empty.png", "image/png", Vec::new(), "اختر صورة"),
    ] {
        let r = site.upload(&upload, &cookie, name, ctype, &data).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{name}: {}", r.status);
        assert!(r.body().contains(message), "{name}");
    }
    assert_eq!(site.school_value(ids::SIDR, "logo_object_key").await, kept, "a refused file changes nothing");
    // The refused files were never kept: the store holds only the one accepted logo.
    assert!(site.logos.get(&kept).await.unwrap().is_some());

    // The logo route serves nothing it did not make.
    for path in ["/logos/x.png", "/logos/..%2Fsecret", "/logos/00000000-0000-0000-0000-000000000000-0000000000000000.png"] {
        assert_eq!(site.get(path, "").await.status, StatusCode::NOT_FOUND, "{path}");
    }
}

// ---------------------------------------------------------------------------------------------
// Campuses

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn campuses_are_added_listed_and_archived_per_school() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = "/s/sidr/director/admin/campuses";
    let page = site.get(url, &cookie).await.body();
    assert!(page.contains("المقر الرئيسي") && !page.contains("الحرم الرئيسي"), "only this school's campus");

    let r = site.form(url, &cookie, &format!("name={}", enc("الفرع الشرقي"))).await;
    assert_eq!((r.status, r.header("location").as_str()), (StatusCode::SEE_OTHER, format!("{url}?notice=campus-added").as_str()));
    let dup = site.form(url, &cookie, &format!("name={}", enc("الفرع الشرقي"))).await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(dup.body().contains("يوجد فرع نشط بهذا الاسم"));
    let blank = site.form(url, &cookie, "name=+++").await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);

    let page = site.get(url, &cookie).await.body();
    let at = page.find("/archive\"").expect("an archive action");
    let id = &page[at - 36..at];
    let empty_reason = site.form(&format!("{url}/{id}/archive"), &cookie, "").await;
    assert_eq!(empty_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    let archived = site.form(&format!("{url}/{id}/archive"), &cookie, "reason=Relocation").await;
    assert_eq!(archived.status, StatusCode::SEE_OTHER);
    let page = site.get(url, &cookie).await.body();
    assert!(page.contains("مؤرشف"));
    // Another school's campus id is not found.
    let other = site.form(&format!("{url}/{}/archive", ids::CAMPUS_NOUR), &cookie, "reason=Relocation").await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
    let events: Vec<String> = site
        .db
        .owner
        .query("SELECT action FROM audit_events WHERE action LIKE 'campus.%' ORDER BY occurred_at, id", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(events, ["campus.created", "campus.archived"]);
}

// ---------------------------------------------------------------------------------------------
// The API

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_serves_the_catalog_and_reads_and_changes_settings_like_the_web() {
    let Some(site) = site().await else { return };
    let catalog = site.api(Method::GET, "/api/v1/branding/catalog", "", None).await;
    assert_eq!(catalog.status, StatusCode::OK);
    let c = catalog.json();
    let offered = design::PALETTES.iter().filter(|p| p.offered).count();
    assert_eq!(c["palettes"].as_array().unwrap().len(), offered);
    assert!(c["palettes"].as_array().unwrap().iter().all(|p| p["status"] == "offered" && p["light"]["main"].is_string() && p["dark"]["main"].is_string()));
    // Installed apps still read `typefaces`; there is no typeface choice any more (012 research R13).
    assert_eq!(c["typefaces"], json!([]));

    let membership = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(membership).await;
    let url = format!("/api/v1/m/{membership}/admin/settings");
    let settings = site.api(Method::GET, &url, &token, None).await.json();
    assert_eq!(settings["slug"], "sidr");
    assert_eq!(settings["palette"]["id"], "sidr");
    assert_eq!(settings["typeface"], "readex_pro");
    assert_eq!(settings["weekend_days"], json!([5, 6]));
    assert_eq!(settings["enabled_languages"], json!(["ar", "fr"]));
    assert_eq!(settings["attendance_mode"], "daily");
    assert_eq!(settings["logo_url"], Value::Null);

    // PATCH changes only the fields sent, and answers with the settings as saved.
    let saved = site
        .api(
            Method::PATCH,
            &url,
            &token,
            Some(json!({"palette_id": "layl", "typeface": "rubik", "weekend_days": [6, 7], "contact_email": "office@sidr.example.test", "name_latin": null})),
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK, "{}", saved.body());
    let s = saved.json();
    // The typeface is still sent by installed apps, accepted and ignored.
    assert_eq!((s["palette"]["id"].as_str(), s["typeface"].as_str()), (Some("layl"), Some("readex_pro")));
    assert_eq!(s["weekend_days"], json!([6, 7]));
    assert_eq!(s["name_latin"], Value::Null);
    assert_eq!(s["contact_email"], "office@sidr.example.test");
    assert_eq!(s["timezone"], "Africa/Algiers", "a field that was not sent is unchanged");
    // The web page shows the same thing at once.
    let web = site.get(SIDR_SETTINGS, &site.cookie_for(membership).await).await.body();
    assert!(web.contains(r#"data-palette="layl""#));
    assert_eq!(site.settings_events(ids::SIDR).await.len(), 1);

    // A refusal is validation_failed with a message per field, in Arabic.
    let bad = site
        .api(
            Method::PATCH,
            &url,
            &token,
            Some(json!({"palette_id": "#FF00FF", "typeface": "Comic Sans", "timezone": "Mars/Olympus", "weekend_days": [1, 2, 3, 4],
                        "phone_region": "dz", "enabled_languages": ["en"], "currency": "dzd", "digit_system": "roman"})),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(bad.header("content-type"), "application/problem+json");
    let p = bad.json();
    assert_eq!(p["code"], "validation_failed");
    for field in ["palette_id", "timezone", "weekend_days", "phone_region", "default_language", "currency", "digit_system"] {
        assert!(p["errors"][field].is_string(), "{field}: {p}");
    }
    assert!(p["errors"]["typeface"].is_null(), "the typeface is ignored, not refused: {p}");
    assert!(p["errors"]["palette_id"].as_str().unwrap().contains("غير متاحة"));
    // An unknown field and a wrong type are refused too, never a 500.
    for body in [json!({"slug": "evil"}), json!({"weekend_days": "5"}), json!({"palette_id": 7})] {
        assert_eq!(site.api(Method::PATCH, &url, &token, Some(body)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(site.settings_events(ids::SIDR).await.len(), 1, "refused changes leave no event");

    // Another school's token and membership: refused.
    let nour = site.token_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert_eq!(site.api(Method::GET, &url, &nour, None).await.status, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_api_uploads_and_removes_the_logo_and_manages_campuses() {
    let Some(site) = site().await else { return };
    let membership = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let token = site.token_for(membership).await;
    let base = format!("/api/v1/m/{membership}/admin");

    let r = site.api_raw(Method::PUT, &format!("{base}/settings/logo"), &token, "image/png", png()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body());
    let identity = r.json();
    let url = identity["logo_url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/logos/") && url.ends_with(".png"));
    assert_eq!(site.get(&url, "").await.header("content-type"), "image/png");
    assert_eq!(identity["palette"]["id"], "sidr");

    let mut big = png();
    big.resize(512 * 1024 + 1, 0);
    let r = site.api_raw(Method::PUT, &format!("{base}/settings/logo"), &token, "image/png", big).await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(r.json()["code"], "file_too_large");
    assert!(r.json()["title"].as_str().unwrap().contains("512"));
    for (ctype, data) in [("image/png", b"nope".to_vec()), ("image/svg+xml", SVG_SCRIPT.as_bytes().to_vec()), ("text/plain", png())] {
        let r = site.api_raw(Method::PUT, &format!("{base}/settings/logo"), &token, ctype, data).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{ctype}");
        assert_eq!(r.json()["code"], "validation_failed");
        assert!(r.json()["errors"]["logo"].is_string());
    }
    assert_eq!(site.get(&url, "").await.status, StatusCode::OK, "a refused file leaves the logo as it was");

    let r = site.api(Method::DELETE, &format!("{base}/settings/logo"), &token, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["logo_url"], Value::Null);
    assert_eq!(site.get(&url, "").await.status, StatusCode::NOT_FOUND);

    // Campuses.
    let list = site.api(Method::GET, &format!("{base}/campuses"), &token, None).await.json();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "المقر الرئيسي");
    let created = site.api(Method::POST, &format!("{base}/campuses"), &token, Some(json!({"name": "الفرع الغربي"}))).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let id = created.json()["campus_id"].as_str().unwrap().to_string();
    let dup = site.api(Method::POST, &format!("{base}/campuses"), &token, Some(json!({"name": "الفرع الغربي"}))).await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(dup.json()["errors"]["name"].as_str().unwrap().contains("يوجد فرع نشط"));
    let blank = site.api(Method::POST, &format!("{base}/campuses"), &token, Some(json!({"name": " "}))).await;
    assert_eq!(blank.status, StatusCode::UNPROCESSABLE_ENTITY);
    let archive_reason = json!({"reason":"Relocation"});
    let no_reason = site.api(Method::POST, &format!("{base}/campuses/{id}/archive"), &token, Some(json!({"reason":"  "}))).await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(no_reason.json()["errors"]["reason"].is_string());
    let archived = site.api(Method::POST, &format!("{base}/campuses/{id}/archive"), &token, Some(archive_reason.clone())).await;
    assert_eq!(archived.status, StatusCode::OK);
    assert!(archived.json()["archived_at"].is_string());
    let again = site.api(Method::POST, &format!("{base}/campuses/{id}/archive"), &token, Some(archive_reason)).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    let list = site.api(Method::GET, &format!("{base}/campuses"), &token, None).await.json();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(list[0]["archived_at"].is_null() && list[1]["archived_at"].is_string(), "active first");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_school_renders_its_own_palette_and_its_previews() {
    // 012 T045, T047, FR-008, FR-009, FR-012: each school's pages carry only its own palette; the
    // settings picker previews every offered palette as its own band, button and chip, scoped with
    // `data-pal`, and tokens.css answers that scope with each palette's own colours.
    let Some(site) = site().await else { return };
    let sidr = site.get(SIDR_SETTINGS, &site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await).await.body();
    let nour = site.get(NOUR_SETTINGS, &site.cookie_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await).await.body();
    assert!(sidr.contains(r#"data-palette="sidr""#) && !sidr.contains(r#"data-palette="nour""#));
    assert!(nour.contains(r#"data-palette="nour""#) && !nour.contains(r#"data-palette="sidr""#));
    let offered: Vec<&str> = design::PALETTES.iter().filter(|p| p.offered).map(|p| p.id).collect();
    for p in &offered {
        assert!(sidr.contains(&format!(r#"class="pal-tile" data-pal="{p}""#)), "a preview tile for {p}");
    }
    assert_eq!(sidr.matches("pal-band lattice").count(), offered.len(), "one band per tile");
    assert!(sidr.matches(r#"class="pal-sample""#).count() == offered.len());

    let css = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/css/tokens.css")).unwrap();
    let main_of = |id: &str| {
        let block = css.split(&format!(r#"[data-pal="{id}"] {{"#)).nth(1).unwrap_or_else(|| panic!("no data-pal block for {id}"));
        block.split("--mb-main:").nth(1).unwrap().split(';').next().unwrap().trim().to_string()
    };
    assert_ne!(main_of("sidr"), main_of("nour"), "each school's colour is its own");
}

// ---------------------------------------------------------------------------------------------
// 015 FR-042, FR-043 and 050 FR-002: nothing typed is lost, preferences and the account page read well

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_attendance_setting_keeps_what_was_typed_and_marks_the_field() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let url = "/s/sidr/director/admin/attendance-settings";
    let form = |grace: &str| {
        format!(
            "release_policy=office_review&correction_window_teaching_days=3&daily_cutoff_time=09%3A30&session_grace_minutes={grace}\
             &check_in_lead_minutes=20&excuse_roles=teacher&label_present={}&cover_coordinator_membership_id=&coordinator_change_reason={}",
            enc("هنا"),
            enc("سبب مكتوب")
        )
    };
    let r = site.form(url, &cookie, &form("99999")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let page = r.body();
    // The refused field is marked, with its message in the school's Western digits.
    let field = &page[page.find(r#"id="session_grace_minutes""#).unwrap()..];
    let field = &field[..field.find('>').unwrap()];
    assert!(field.contains(r#"value="99999""#) && field.contains(r#"aria-invalid="true""#), "{field}");
    assert!(page.contains("من 0 إلى 240 دقيقة"));
    assert!(!page.contains("٢٤٠"));
    // Everything else is as it was typed, not as it is stored.
    for kept in [r#"value="office_review" checked"#, r#"value="3""#, r#"value="09:30""#, r#"value="20""#, "هنا", "سبب مكتوب"] {
        assert!(page.contains(kept), "{kept}");
    }
    assert!(!page.contains(r#"value="administrator" checked"#));
    // Arabic digits are a number too, and a good form saves.
    let r = site.form(url, &cookie, &form("%D9%A2%D9%A0")).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body());
    assert!(site.get(url, &cookie).await.body().contains(r#"name="session_grace_minutes" type="text" value="20""#));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notification_preferences_have_two_columns_and_only_the_roles_own_categories() {
    let Some(site) = site().await else { return };
    let teacher = site.cookie_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let page = site.get("/s/sidr/teacher/notifications/preferences", &teacher).await.body();
    assert!(page.contains(r#"value="register_reminders""#));
    assert!(!page.contains(r#"value="attendance""#) && !page.contains(r#"value="student_progress""#), "050 FR-002");
    let guardian = site.cookie_for(seed::students::ids::MEMBERSHIP_SIDR_FATIMA).await;
    let page = site.get("/s/sidr/guardian/notifications/preferences", &guardian).await.body();
    assert!(page.contains(r#"value="attendance""#) && page.contains(r#"value="student_progress""#));
    assert!(!page.contains(r#"value="register_reminders""#) && !page.contains(r#"value="cover_action""#));

    // Every class of the page has a rule: the row layout was lost once.
    let css = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/css/components.css")).unwrap()
        + &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../static/css/base.css")).unwrap();
    let html = include_str!("../templates/inbox/preferences.html");
    for class in html.split("class=\"").skip(1).flat_map(|c| c[..c.find('"').unwrap()].split(' ')) {
        assert!(css.contains(&format!(".{class}")), "no rule for .{class}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_account_page_shows_session_times_on_the_schools_clock() {
    let Some(site) = site().await else { return };
    let cookie = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get("/account", &cookie).await.body();
    let at: String = site
        .db
        .owner
        .query_one("SELECT to_char(max(last_seen_at) AT TIME ZONE 'Africa/Algiers', 'HH24:MI') FROM auth_sessions", &[])
        .await
        .unwrap()
        .get(0);
    let row = &page[page.find(r#"data-testid="session""#).unwrap()..];
    assert!(row.contains(&at), "{at} is not on the page");
    assert!(!page.contains(" UTC"));
}

/// 001 FR-020a: names for ids, no code, and nothing the viewer may not open.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_audit_log_reads_in_names_and_hides_what_the_viewer_may_not_see() {
    use access_tests::seed::scheduling::calendar::ids as cal;
    let Some(site) = site().await else { return };
    let o = &site.db.owner;
    let one = |sql: &'static str| async move { o.query_one(sql, &[&ids::SIDR]).await.unwrap() };
    let student = one("SELECT s.id, p.name_ar FROM students s JOIN persons p ON p.id = s.person_id WHERE s.school_id = $1 ORDER BY s.id LIMIT 1").await;
    let group = one("SELECT id, label FROM groups WHERE school_id = $1 ORDER BY id LIMIT 1").await;
    let staff = one("SELECT s.id, p.name_ar FROM staff s JOIN persons p ON p.id = s.person_id WHERE s.school_id = $1 ORDER BY s.id LIMIT 1").await;
    let theirs = o.query_one("SELECT s.id, p.name_ar FROM students s JOIN persons p ON p.id = s.person_id WHERE s.school_id = $1 LIMIT 1", &[&ids::NOUR]).await.unwrap();
    let (student_id, student_name): (Uuid, String) = (student.get(0), student.get(1));
    let (group_id, group_label): (Uuid, String) = (group.get(0), group.get(1));
    let (staff_id, staff_name): (Uuid, String) = (staff.get(0), staff.get(1));
    let (other_id, other_name): (Uuid, String) = (theirs.get(0), theirs.get(1));
    let write = |action: &'static str, entity: &'static str, id: Uuid, reason: Option<&'static str>, changes: Value| async move {
        o.execute(
            "INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type, entity_id, reason, changes, request_id) \
             SELECT $1, 'user', m.account_id, m.id, $3, $4, $5, $6, $7, app.uuid_v7() FROM memberships m WHERE m.id = $2",
            &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR, &action, &entity, &id, &reason, &changes],
        )
        .await
        .unwrap();
    };
    write("group_enrolment.created", "group_enrolment", Uuid::nil(), None, json!({"student_id": [null, student_id], "group_id": [null, group_id], "starts_on": [null, "2026-09-01"]})).await;
    write("group_enrolment.created", "group_enrolment", Uuid::nil(), None, json!({"student_id": [null, other_id]})).await;
    write("absence.updated", "teacher_absence", Uuid::nil(), Some("مرض مفاجئ"), json!({"staff_id": [null, staff_id], "reason": ["زكام", "التهاب رئوي"]})).await;
    write("attendance.corrected", "attendance_mark", Uuid::nil(), Some("شهادة طبية"), json!({"mark": ["absent", "excused"], "student_id": [null, student_id]})).await;
    write("behaviour_note.sent", "behaviour_note", Uuid::nil(), None, json!({"student_id": [null, student_id]})).await;
    write("tuition.payment.recorded", "payment", Uuid::nil(), None, json!({"amount": [null, 123400], "method": [null, "cash"]})).await;
    write("activity.answer_recorded", "activity", Uuid::nil(), None, json!({"answer": [null, "agree"], "student": [null, student_id]})).await;
    write("timetable.published", "timetable", Uuid::nil(), None, json!({"slots": [null, {"added": 3}], "publication_id": [null, cal::SIDR_TERM_1], "future_field": [null, "secret-code"]})).await;

    let rows = |page: &str, action: &str| -> Vec<String> {
        page.split("<tr").skip(1).filter(|r| r.contains(&format!(">{action}<"))).map(|r| r.split("</tr>").next().unwrap().to_string()).collect()
    };
    let director = site.cookie_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let page = site.get("/s/sidr/director/admin/audit", &director).await.body();
    let enrolments = rows(&page, "تسجيل طالب في مجموعة");
    assert!(enrolments.iter().any(|r| r.contains(&student_name) && r.contains(&group_label) && r.contains("1 سبتمبر 2026")), "{enrolments:?}");
    // An id of another school names nobody, and no raw id or code is ever printed.
    assert!(!page.contains(&other_name) || student_name == other_name);
    for raw in [student_id, group_id, staff_id, other_id, cal::SIDR_TERM_1] {
        assert!(!enrolments.iter().chain(&rows(&page, "نشر جدول أسبوعي")).any(|r| r.contains(&raw.to_string())), "{raw}");
    }
    let table = page.split("<tbody").nth(1).unwrap().split("</tbody>").next().unwrap();
    for code in ["secret-code", "future_field", "publication_id", "activity.answer_recorded", "student_id"] {
        assert!(!table.contains(code), "{code}");
    }
    assert!(rows(&page, "تسجيل ردّ أسرة على نشاط").iter().any(|r| r.contains("يشارك") && r.contains(&student_name)));
    // The time is written in full: the day and the hour.
    assert!(page.contains(r#"value="activity.answer_recorded""#), "and the action can be filtered by");

    // Nothing about anyone's health: neither the field nor the free reason of an absence.
    let absences = rows(&page, "تعديل بلاغ غياب");
    assert!(absences.iter().any(|r| r.contains(&staff_name)), "{absences:?}");
    for health in ["زكام", "التهاب رئوي", "مرض مفاجئ", "شهادة طبية"] {
        assert!(!page.contains(health), "{health}");
    }
    assert!(page.contains("السبب محفوظ مع سجل الحضور أو الغياب"));

    // The director reads the note's pupil and the amount; an administrator who manages roles but neither
    // directs notes nor handles tuition reads only that it happened.
    assert!(rows(&page, "إرسال ملاحظة معلّم")[0].contains(&student_name) && rows(&page, "تسجيل دفعة").iter().any(|r| r.contains("234")), "the amount");
    let yusuf = access_tests::tuition::member(o, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "administrator", &["manage_roles"]).await;
    let page = site.get("/s/sidr/administrator/admin/audit", &site.cookie_for(yusuf).await).await.body();
    let note = rows(&page, "إرسال ملاحظة معلّم");
    assert!(!note.is_empty() && !note.iter().any(|r| r.contains(&student_name)), "{student_name} in {note:?}");
    let payment = rows(&page, "تسجيل دفعة");
    assert!(!payment.is_empty() && !payment.iter().any(|r| r.contains("234") || r.contains("نقدًا")), "{payment:?}");
}
