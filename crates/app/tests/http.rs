//! The HTTP layer of feature 001 T028 against the real migrations: security headers and the CSP
//! nonce, the same-origin check, problem details, and request context resolution for
//! `/s/{slug}/{role}` and `/api/v1/m/{membershipId}` through `app.begin_request`.
//!
//! The database suites skip without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1` (see
//! `tests/access`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use access_tests::{TestDb, seed::ids};
use app::auth::{Auth, Token, session_cookie};
use app::http::{self, BoxFuture, Db, Holder, Lease, Problem, Source};
use app::{Config, router};
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Method, Request, Response, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use db::tokio_postgres::Client;
use http_body_util::BodyExt;
use tower::ServiceExt;
use uuid::Uuid;

// ---------------------------------------------------------------------------------------------
// Harness

async fn send(app: &Router, req: Request<Body>) -> (Response<Body>, String) {
    let res = app.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        Response::from_parts(parts, Body::empty()),
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn header_of(res: &Response<Body>, name: &str) -> String {
    res.headers()
        .get(name)
        .unwrap_or_else(|| panic!("missing header {name}"))
        .to_str()
        .unwrap()
        .to_string()
}

/// Opens a `manbitna_app` connection of the test database for every lease.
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

async fn context_page(
    auth: Auth,
    axum::Extension(db): axum::Extension<Db>,
) -> Result<String, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let text = format!(
        "{}|{}|{}|{}",
        request.actor.school.slug,
        request.actor.role.as_str(),
        request.actor.membership_id,
        request.actor.person_name_ar.clone().unwrap_or_default()
    );
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(text)
}

/// The production layer around two probe routes per surface and an unsafe one.
fn app_with(db: Option<Db>) -> Router {
    let config = Config::default();
    let mut r = Router::new()
        .route("/s/{slug}/{role}/", get(context_page))
        .route("/s/{slug}/{role}/echo", post(context_page))
        .route("/api/v1/m/{membershipId}/probe", get(context_page))
        .route("/api/v1/m/{membershipId}/echo", post(context_page))
        .route("/plain", get(|| async { "ok" }))
        .route("/plain", post(|| async { "posted" }))
        .route(
            "/nonce",
            get(|State(c): State<Config>| async move { (c.nonce)() }),
        )
        .layer(from_fn_with_state(config, http::secure))
        .with_state(config);
    if let Some(db) = db {
        r = r.layer(axum::Extension(db));
    }
    r
}

fn get_req(uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut b = Request::builder().uri(uri);
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    b.body(Body::empty()).unwrap()
}

fn post_req(uri: &str, headers: &[(&str, &str)]) -> Request<Body> {
    let mut b = Request::builder().method(Method::POST).uri(uri);
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    b.body(Body::empty()).unwrap()
}

#[cfg(not(feature = "demo"))]
#[tokio::test]
async fn school_routing_accepts_only_the_authoritative_apex_or_one_school_label() {
    let origin = app::school_host::WebOrigin::production("https://manbitna.com", true).unwrap();
    let app = app::router_for_origin(Config::default(), &origin);
    for (uri, host) in [
        ("/", "demo.manbitna.com"),
        ("/", "staging.manbitna.com"),
        ("/", "send.manbitna.com"),
        ("/", "nested.sidr.manbitna.com"),
        ("/", "badmanbitna.com"),
        ("/", "sidr.manbitna.com.example.test"),
        ("https://sidr.manbitna.com/", "manbitna.com"),
    ] {
        let (res, _) = send(
            &app,
            get_req(uri, &[("host", host), ("x-forwarded-host", "manbitna.com")]),
        )
        .await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{uri} {host}");
        assert!(res.headers().contains_key("content-security-policy"));
    }
    let (apex, _) = send(&app, get_req("/", &[("host", "MANBITNA.COM:443")])).await;
    assert_eq!(header_of(&apex, "location"), "/sign-in");
    let (school, _) = send(&app, get_req("/", &[("host", "SIDR.MANBITNA.COM")])).await;
    assert_eq!(
        school.status(),
        StatusCode::INTERNAL_SERVER_ERROR,
        "missing school database must not fall through to apex sign-in"
    );
    let off = app::school_host::WebOrigin::production("https://manbitna.com", false).unwrap();
    assert_eq!(off.for_school("sidr"), "https://manbitna.com");
    let (school, _) = send(
        &app::router_for_origin(Config::default(), &off),
        get_req("https://sidr.manbitna.com/", &[]),
    )
    .await;
    assert_eq!(school.status(), StatusCode::NOT_FOUND);
}

#[cfg(not(feature = "demo"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_apple_app_site_association_is_public_on_every_host_and_nothing_else_under_well_known_is()
 {
    use app::web::well_known::AppleAppIds;
    const PATH: &str = "/.well-known/apple-app-site-association";
    let origin = app::school_host::WebOrigin::production("https://manbitna.com", true).unwrap();
    let unset = app::router_for_origin(Config::default(), &origin);
    let empty = serde_json::json!({"applinks": {"details": []}});
    let body = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();

    let (res, text) = send(&unset, get_req(PATH, &[("host", "manbitna.com")])).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(header_of(&res, "content-type"), "application/json");
    assert_eq!(body(&text), empty, "unset publishes no placeholder");

    let configured = app::router_for_origin(Config::default(), &origin).layer(axum::Extension(
        AppleAppIds::from_csv(" ABCDE12345.com.manbitna.app , ABCDE12345.com.manbitna.app"),
    ));
    let expected = serde_json::json!({"applinks": {"details": [{
        "appIDs": ["ABCDE12345.com.manbitna.app"],
        "components": [{"/": "/i/*"}, {"/": "/inbox/open/*"}],
    }]}});
    let (res, text) = send(&configured, get_req(PATH, &[("host", "manbitna.com")])).await;
    assert_eq!(
        (res.status(), body(&text)),
        (StatusCode::OK, expected.clone()),
        "apex"
    );

    // Any other path under /.well-known/ stays refused on a school host, as before.
    for path in [
        "/.well-known/assetlinks.json",
        "/.well-known/apple-app-site-association/",
        "/.well-known/security.txt",
        "/.well-known/",
    ] {
        let (res, _) = send(&configured, get_req(path, &[("host", "sidr.manbitna.com")])).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "{path}");
    }

    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let with_db = configured.layer(axum::Extension(Db::new(TestSource(test_db.clone()))));
    let (res, text) = send(&with_db, get_req(PATH, &[("host", "sidr.manbitna.com")])).await;
    assert_eq!(
        (res.status(), body(&text)),
        (StatusCode::OK, expected),
        "school host"
    );
    let (res, _) = send(
        &with_db,
        get_req(PATH, &[("host", "nosuchschool.manbitna.com")]),
    )
    .await;
    assert_eq!(
        res.status(),
        StatusCode::NOT_FOUND,
        "an unknown school host does not answer"
    );
}

/// A live session of the membership's account with a token we know (as the owner role does at
/// sign-in), returning the token.
async fn session(db: &TestDb, membership: Uuid) -> Token {
    let token = Token::generate();
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             SELECT app.uuid_v7(), m.account_id, $2, 'web', now() + interval '30 days' \
               FROM memberships m WHERE m.id = $1 AND m.account_id IS NOT NULL",
            &[&membership, &token.hash().to_vec()],
        )
        .await
        .expect("insert session");
    token
}

fn cookie_of(token: &Token) -> String {
    format!("__Host-mb_session={}", token.encode())
}

fn bearer_of(token: &Token) -> String {
    format!("Bearer {}", token.encode())
}

// ---------------------------------------------------------------------------------------------
// No database needed

#[tokio::test]
async fn every_response_carries_the_security_headers_and_a_fresh_nonce() {
    let app = app_with(None);
    let (a, _) = send(&app, get_req("/plain", &[])).await;
    let (b, _) = send(&app, get_req("/plain", &[])).await;

    let csp = header_of(&a, "content-security-policy");
    let nonce_of = |csp: &str| {
        let i = csp.find("'nonce-").unwrap() + 7;
        csp[i..i + csp[i..].find('\'').unwrap()].to_string()
    };
    let (na, nb) = (
        nonce_of(&csp),
        nonce_of(&header_of(&b, "content-security-policy")),
    );
    assert_ne!(na, nb, "the nonce is per request");
    assert!(na.len() >= 22, "at least 128 bits");
    assert_eq!(
        csp,
        format!(
            "default-src 'self'; script-src 'self' 'nonce-{na}'; style-src 'self' 'nonce-{na}'; \
             img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; \
             object-src 'none'"
        )
    );
    assert_eq!(header_of(&a, "referrer-policy"), "same-origin");
    assert_eq!(header_of(&a, "x-frame-options"), "DENY");
    assert_eq!(header_of(&a, "x-content-type-options"), "nosniff");
    let id = Uuid::parse_str(&header_of(&a, "x-request-id")).unwrap();
    assert_eq!(id.get_version_num(), 7);
    assert_ne!(header_of(&a, "x-request-id"), header_of(&b, "x-request-id"));
}

#[tokio::test]
async fn config_nonce_is_the_nonce_of_the_csp_header() {
    let app = app_with(None);
    let (res, body) = send(&app, get_req("/nonce", &[])).await;
    assert!(header_of(&res, "content-security-policy").contains(&format!("'nonce-{body}'")));
}

#[tokio::test]
async fn design_pages_get_the_csp_and_their_inline_blocks_carry_its_nonce() {
    let app = router(Config {
        design_reference: true,
        ..Config::default()
    });
    let (res, html) = send(&app, get_req("/design", &[])).await;
    let csp = header_of(&res, "content-security-policy");
    let i = csp.find("'nonce-").unwrap() + 7;
    let nonce = &csp[i..i + csp[i..].find('\'').unwrap()];
    // The base layout has no inline style since 012 (the @font-face rules live in tokens.css); any
    // inline style a page adds must carry the nonce.
    assert_eq!(
        html.matches("<style").count(),
        html.matches(&format!(r#"<style nonce="{nonce}">"#)).count(),
        "inline style"
    );
    assert!(
        html.contains(&format!(
            r#"<script type="speculationrules" nonce="{nonce}">"#
        )),
        "speculation rules"
    );
    assert!(
        !html.contains("<script>"),
        "no inline script without a nonce"
    );
}

#[tokio::test]
async fn an_unknown_path_is_the_not_found_page_not_an_empty_body() {
    let app = router(Config::default());
    let (res, html) = send(
        &app,
        get_req("/s/sidr/director/nope", &[("accept-language", "ar")]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert!(
        html.contains(r#"dir="rtl""#) && html.contains("الصفحة غير موجودة"),
        "{html}"
    );
    assert!(header_of(&res, "content-security-policy").contains("'nonce-"));
    let (api, body) = send(&app, get_req("/api/v1/nope", &[])).await;
    assert_eq!(api.status(), StatusCode::NOT_FOUND);
    assert_eq!(header_of(&api, "content-type"), "application/problem+json");
    assert!(body.contains("not_found"), "{body}");
}

#[tokio::test]
async fn unsafe_methods_need_a_same_origin_request_on_the_web_only() {
    let app = app_with(None);
    let host = ("host", "manbitna.test");

    for (headers, ok, why) in [
        (
            vec![host, ("sec-fetch-site", "same-origin")],
            true,
            "same-origin fetch",
        ),
        (
            vec![host, ("origin", "https://manbitna.test")],
            true,
            "same Origin, no Sec-Fetch-Site",
        ),
        (
            vec![host, ("sec-fetch-site", "cross-site")],
            false,
            "cross-site fetch",
        ),
        (
            vec![host, ("sec-fetch-site", "same-site")],
            false,
            "sibling site",
        ),
        (
            vec![host, ("origin", "https://evil.test")],
            false,
            "foreign Origin",
        ),
        (vec![host, ("origin", "null")], false, "opaque Origin"),
        (vec![host], false, "neither header"),
    ] {
        let (res, body) = send(&app, post_req("/plain", &headers)).await;
        if ok {
            assert_eq!(res.status(), StatusCode::OK, "{why}");
            assert_eq!(body, "posted");
        } else {
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{why}");
            assert!(
                body.contains(r#"lang="ar" dir="rtl""#),
                "{why}: an Arabic page"
            );
            assert!(body.contains("تعذّر فتح هذه الصفحة"), "{why}");
            assert!(!body.contains("posted"), "{why}: the handler never ran");
            assert!(
                header_of(&res, "content-security-policy").contains("nonce-"),
                "{why}"
            );
        }
    }
    // Safe methods are never checked.
    let (res, _) = send(
        &app,
        get_req("/plain", &[host, ("sec-fetch-site", "cross-site")]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_error_page_nonce_matches_its_csp() {
    let app = app_with(None);
    let (res, body) = send(
        &app,
        post_req("/plain", &[("sec-fetch-site", "cross-site")]),
    )
    .await;
    let csp = header_of(&res, "content-security-policy");
    let i = csp.find("'nonce-").unwrap() + 7;
    let nonce = &csp[i..i + csp[i..].find('\'').unwrap()];
    assert!(body.contains(&format!(r#"nonce="{nonce}""#)));
}

#[tokio::test]
async fn the_api_is_exempt_from_the_origin_check_but_refuses_missing_bearer_with_problem_details() {
    let app = app_with(None);
    // No Origin and no Sec-Fetch-Site on an API POST: not a browser. It then fails on auth.
    let (res, body) = send(
        &app,
        post_req(
            &format!("/api/v1/m/{}/echo", ids::MEMBERSHIP_SIDR_DIRECTOR),
            &[],
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(header_of(&res, "content-type"), "application/problem+json");
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["code"], "unauthenticated");
    assert_eq!(json["status"], 401);
    assert_eq!(json["type"], "about:blank");
    assert_eq!(json["title"], "سجّل الدخول للمتابعة.");
}

#[tokio::test]
async fn problem_titles_follow_accept_language() {
    let app = app_with(None);
    let uri = format!("/api/v1/m/{}/probe", ids::MEMBERSHIP_SIDR_DIRECTOR);
    let (_, ar) = send(&app, get_req(&uri, &[])).await;
    let (_, fr) = send(
        &app,
        get_req(&uri, &[("accept-language", "fr-FR,fr;q=0.9")]),
    )
    .await;
    let title = |s: &str| {
        serde_json::from_str::<serde_json::Value>(s).unwrap()["title"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(title(&ar).contains("سجّل"));
    assert!(
        title(&fr).contains("connect") || title(&fr).contains("Connect"),
        "{}",
        title(&fr)
    );
    assert_ne!(title(&ar), title(&fr));
}

#[tokio::test]
async fn a_web_request_without_a_session_goes_to_sign_in() {
    let app = app_with(None);
    for headers in [
        vec![],
        vec![("cookie", "__Host-mb_session=not-a-token")],
        vec![("cookie", "other=1")],
        // A bearer never authenticates a web page.
        vec![(
            "authorization",
            "Bearer AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        )],
    ] {
        let (res, _) = send(&app, get_req("/s/sidr/director/", &headers)).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER, "{headers:?}");
        assert_eq!(header_of(&res, "location"), "/sign-in");
    }
}

#[tokio::test]
async fn an_unknown_role_segment_is_a_not_found_page() {
    let app = app_with(None);
    let token = Token::generate();
    let (res, body) = send(
        &app,
        get_req("/s/sidr/wizard/", &[("cookie", &cookie_of(&token))]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert!(body.contains("الصفحة غير موجودة"));
}

#[tokio::test]
async fn a_malformed_membership_id_is_a_validation_problem() {
    let app = app_with(None);
    let token = Token::generate();
    let (res, body) = send(
        &app,
        get_req(
            "/api/v1/m/not-a-uuid/probe",
            &[("authorization", &bearer_of(&token))],
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.contains("validation_failed"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn single_opens_lazily_reuses_the_client_and_allows_one_lease_at_a_time() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let opened = Arc::new(AtomicUsize::new(0));
    let opener = {
        let (test_db, opened) = (test_db.clone(), opened.clone());
        move || -> BoxFuture<'static, db::Result<Client>> {
            Box::pin(async move {
                opened.fetch_add(1, Ordering::SeqCst);
                Ok(test_db.app().await)
            })
        }
    };
    let db = Db::single(opener);
    assert_eq!(
        opened.load(Ordering::SeqCst),
        0,
        "nothing opens until a handler asks"
    );

    let first = db.lease().await.unwrap();
    assert!(
        db.lease().await.is_err(),
        "a second lease while the first is out"
    );
    let one: i32 = first.query_one("SELECT 1", &[]).await.unwrap().get(0);
    assert_eq!(one, 1);
    drop(first);

    let again = db.lease().await.unwrap();
    again.query_one("SELECT 2", &[]).await.unwrap();
    assert_eq!(
        opened.load(Ordering::SeqCst),
        1,
        "one connection per request"
    );
}

#[tokio::test]
async fn single_reports_an_opener_failure_to_every_caller() {
    let db =
        Db::single(|| Box::pin(async { Err(db::Error::Data("no route to the database".into())) }));
    assert!(db.lease().await.is_err());
    assert!(db.lease().await.is_err());
}

// ---------------------------------------------------------------------------------------------
// Context resolution against the database

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_context_resolves_slug_and_role_through_begin_request() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let app = app_with(Some(Db::new(TestSource(test_db.clone()))));

    let director = session(&test_db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (res, body) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&director))]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK, "{body}");
    let parts: Vec<&str> = body.split('|').collect();
    assert_eq!(parts[0], "sidr");
    assert_eq!(parts[1], "director");
    assert_eq!(parts[2], ids::MEMBERSHIP_SIDR_DIRECTOR.to_string());

    // The director holds no other role there, and has no membership in the other school.
    for uri in [
        "/s/sidr/teacher/",
        "/s/sidr/administrator/",
        "/s/nour/director/",
    ] {
        let (res, body) = send(&app, get_req(uri, &[("cookie", &cookie_of(&director))])).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{uri}");
        assert!(body.contains("تعذّر فتح هذه الصفحة"));
        assert!(
            !body.contains("sidr|") && !body.contains(&ids::MEMBERSHIP_SIDR_DIRECTOR.to_string())
        );
    }

    // Amina holds two roles in Sidr: each URL resolves its own membership.
    let amina = session(&test_db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let cookie = cookie_of(&amina);
    let (_, teacher) = send(&app, get_req("/s/sidr/teacher/", &[("cookie", &cookie)])).await;
    let (_, guardian) = send(&app, get_req("/s/sidr/guardian/", &[("cookie", &cookie)])).await;
    assert!(
        teacher.contains(&ids::MEMBERSHIP_SIDR_AMINA_TEACHER.to_string()),
        "{teacher}"
    );
    assert!(
        guardian.contains(&ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN.to_string()),
        "{guardian}"
    );

    // Yusuf: administrator in Sidr, teacher in Nour; the two schools never mix.
    let yusuf = session(&test_db, ids::MEMBERSHIP_SIDR_YUSUF).await;
    let cookie = cookie_of(&yusuf);
    let (res, body) = send(
        &app,
        get_req("/s/sidr/administrator/", &[("cookie", &cookie)]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK, "{body}");
    let (res, _) = send(&app, get_req("/s/nour/teacher/", &[("cookie", &cookie)])).await;
    assert_eq!(res.status(), StatusCode::OK, "one account, two schools");
    let (res, _) = send(
        &app,
        get_req("/s/nour/administrator/", &[("cookie", &cookie)]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unsafe_web_request_with_a_same_origin_header_runs_in_its_context() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let app = app_with(Some(Db::new(TestSource(test_db.clone()))));
    let director = session(&test_db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let cookie = cookie_of(&director);

    let (res, _) = send(
        &app,
        post_req(
            "/s/sidr/director/echo",
            &[("cookie", &cookie), ("sec-fetch-site", "cross-site")],
        ),
    )
    .await;
    assert_eq!(
        res.status(),
        StatusCode::FORBIDDEN,
        "the cookie is not enough"
    );
    let (res, body) = send(
        &app,
        post_req(
            "/s/sidr/director/echo",
            &[("cookie", &cookie), ("sec-fetch-site", "same-origin")],
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_sessions_are_401_and_missing_memberships_are_403() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let app = app_with(Some(Db::new(TestSource(test_db.clone()))));

    // Unknown token: 401 (web: sign-in), never a 403 that would confirm a school exists.
    let stranger = Token::generate();
    let (res, _) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&stranger))]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);

    // Revoked session.
    let director = session(&test_db, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (res, _) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&director))]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    test_db
        .owner
        .execute(
            "UPDATE auth_sessions SET revoked_at = now(), revoked_reason = 'test' WHERE token_hash = $1",
            &[&director.hash().to_vec()],
        )
        .await
        .unwrap();
    let (res, _) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&director))]),
    )
    .await;
    assert_eq!(
        res.status(),
        StatusCode::SEE_OTHER,
        "the very next request after revocation"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_a_membership_takes_effect_on_the_next_request() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let app = app_with(Some(Db::new(TestSource(test_db.clone()))));
    let amina = session(&test_db, ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let cookie = cookie_of(&amina);
    let (res, _) = send(&app, get_req("/s/sidr/teacher/", &[("cookie", &cookie)])).await;
    assert_eq!(res.status(), StatusCode::OK);

    test_db
        .owner
        .execute(
            "UPDATE memberships SET status = 'ended', ends_on = current_date, ended_reason = 'test' WHERE id = $1",
            &[&ids::MEMBERSHIP_SIDR_AMINA_TEACHER],
        )
        .await
        .unwrap();
    let (res, body) = send(&app, get_req("/s/sidr/teacher/", &[("cookie", &cookie)])).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN, "{body}");
    // Her other role in the school is untouched, and the session is still valid.
    let (res, _) = send(&app, get_req("/s/sidr/guardian/", &[("cookie", &cookie)])).await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_context_resolves_the_membership_id_with_a_bearer() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let app = app_with(Some(Db::new(TestSource(test_db.clone()))));
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let token = session(&test_db, teacher).await;
    let auth = ("authorization", bearer_of(&token));

    let (res, body) = send(
        &app,
        get_req(&format!("/api/v1/m/{teacher}/probe"), &[(auth.0, &auth.1)]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK, "{body}");
    assert!(body.starts_with("sidr|teacher|"));

    // Another account's membership, and a membership id that does not exist: the same 403.
    for other in [
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        ids::MEMBERSHIP_NOUR_YUSUF,
        Uuid::from_u128(0xdead),
    ] {
        let (res, body) = send(
            &app,
            get_req(&format!("/api/v1/m/{other}/probe"), &[(auth.0, &auth.1)]),
        )
        .await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{other}");
        assert_eq!(header_of(&res, "content-type"), "application/problem+json");
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["code"], "forbidden");
        assert_eq!(json["title"], "ليست لديك صلاحية فتح هذه الصفحة.");
    }

    // A cookie is not a bearer: the API ignores it.
    let (res, _) = send(
        &app,
        get_req(
            &format!("/api/v1/m/{teacher}/probe"),
            &[("cookie", &session_cookie(&token, 60))],
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // An unknown bearer is 401 with the French title when asked for.
    let (res, body) = send(
        &app,
        get_req(
            &format!("/api/v1/m/{teacher}/probe"),
            &[
                ("authorization", &bearer_of(&Token::generate())),
                ("accept-language", "fr"),
            ],
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert!(!body.contains("سجّل"), "{body}");
}

#[tokio::test]
async fn a_failing_database_is_a_500_that_says_nothing_of_the_cause() {
    let db = Db::single(|| {
        Box::pin(async {
            Err(db::Error::Data(
                "password authentication failed for secret_user".into(),
            ))
        })
    });
    let app = app_with(Some(db));
    let token = Token::generate();
    let (res, body) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&token))]),
    )
    .await;
    assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!body.contains("secret_user") && !body.contains("password"));
    assert!(body.contains("تعذّر إكمال الطلب"));
    let cause = res
        .extensions()
        .get::<app::http::InternalCause>()
        .expect("internal cause recorded for logs");
    assert!(cause.0.contains("secret_user"));
}

#[tokio::test]
async fn the_per_request_id_reaches_begin_request() {
    // The request id of the header is the one begin_request received (audit correlation).
    async fn id_page(auth: Auth) -> String {
        auth.request_id.to_string()
    }
    let config = Config::default();
    let app = Router::new()
        .route("/s/{slug}/{role}/", get(id_page))
        .layer(from_fn_with_state(config, http::secure))
        .with_state(config);
    let token = Token::generate();
    let (res, body) = send(
        &app,
        get_req("/s/sidr/director/", &[("cookie", &cookie_of(&token))]),
    )
    .await;
    assert_eq!(body, header_of(&res, "x-request-id"));
}
