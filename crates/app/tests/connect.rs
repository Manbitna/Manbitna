//! HTTP route, CSP, cookie, and host-boundary tests for connect-to-school (feature 065).

#![cfg(not(feature = "demo"))]

use app::school_host::WebOrigin;
use app::{Config, router_for_origin};
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn send(
    host: &str,
    method: Method,
    uri: &str,
    sec_fetch_site: Option<&str>,
    body: &str,
) -> (StatusCode, HeaderMap, String) {
    let origin = WebOrigin::production("https://manbitna.com", true).unwrap();
    let app = router_for_origin(Config::default(), &origin);
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", host)
        .header("content-type", "application/x-www-form-urlencoded");
    if let Some(site) = sec_fetch_site {
        builder = builder.header("sec-fetch-site", site);
    }
    let req = builder.body(Body::from(body.to_owned())).unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn connect_page_renders_in_all_languages_with_no_store_and_zero_cookies() {
    let cases = [
        ("/connect", "ar", "rtl", r#"href="/""#, "الدخول إلى مدرستك"),
        ("/connect?lang=fr", "fr", "ltr", r#"href="/fr""#, "Accéder à votre école"),
        ("/connect?lang=en", "en", "ltr", r#"href="/en""#, "Sign in to your school"),
    ];
    for (path, lang, dir, home_href, heading) in cases {
        let (status, headers, html) = send("manbitna.com", Method::GET, path, None, "").await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers.get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()), Some("no-store"), "{path}");
        assert!(headers.get(header::SET_COOKIE).is_none(), "{path}: must never set a cookie on manbitna.com");
        assert!(html.contains(&format!(r#"lang="{lang}" dir="{dir}""#)), "{path}");
        assert!(html.contains(home_href), "{path}: back link must return to active language home");
        assert!(html.contains(heading), "{path}");
        assert!(!html.contains(" style="), "{path}: no inline style attribute");
        assert!(!html.contains(" onclick="), "{path}: no inline event handler");
        assert!(!html.contains("connect-title") && !html.contains("connect-intro"), "{path}: no unresolved Fluent key");
    }
}

#[tokio::test]
async fn invalid_email_returns_422_with_no_store_and_zero_cookies() {
    let (status, headers, html) = send(
        "manbitna.com",
        Method::POST,
        "/connect",
        Some("same-origin"),
        "email=not-an-email&lang=en",
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(headers.get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()), Some("no-store"));
    assert!(headers.get(header::SET_COOKIE).is_none());
    assert!(html.contains("not-an-email"));
}

#[tokio::test]
async fn direct_get_to_schools_handoff_or_codeless_code_redirects_to_connect() {
    for (path, target) in [
        ("/connect/schools", "/connect?lang=ar"),
        ("/connect/schools?lang=fr", "/connect?lang=fr"),
        ("/connect/handoff?lang=en", "/connect?lang=en"),
        ("/connect/code?lang=fr", "/connect?lang=fr"),
    ] {
        let (status, headers, _) = send("manbitna.com", Method::GET, path, None, "").await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{path}");
        assert_eq!(headers.get(header::LOCATION).and_then(|v| v.to_str().ok()), Some(target), "{path}");
        assert_eq!(headers.get(header::CACHE_CONTROL).and_then(|v| v.to_str().ok()), Some("no-store"), "{path}");
        assert!(headers.get(header::SET_COOKIE).is_none(), "{path}");
    }
}

#[tokio::test]
async fn host_boundaries_and_cross_site_csrf_are_enforced() {
    // School subdomains reject apex connect routes.
    for path in ["/connect", "/connect/code", "/connect/schools", "/connect/handoff"] {
        let (status, _, _) = send("sidr.manbitna.com", Method::GET, path, None, "").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "school subdomain must reject {path}");
    }

    // Apex domain rejects /connect/enter when school subdomains are enabled.
    let (status, headers, _) = send("manbitna.com", Method::POST, "/connect/enter", Some("same-site"), "ticket=abc").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(headers.get(header::SET_COOKIE).is_none());

    let (status, _, _) = send("manbitna.com", Method::GET, "/connect/enter", None, "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Cross-site POST to /connect/enter on a school host without Sec-Fetch-Site: same-site is refused with 403.
    let (status, headers, _) = send("sidr.manbitna.com", Method::POST, "/connect/enter", Some("cross-site"), "ticket=abc").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(headers.get(header::SET_COOKIE).is_none());
}
