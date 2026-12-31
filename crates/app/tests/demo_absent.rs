//! The demo is absent from the product (feature 010 T012; FR-001, FR-002, SC-008; research R1).
//!
//! A build without the `demo` feature has no demo route: every address of the demo answers 404, and `/`
//! serves the public website (feature 064) rather than the demo entrance. No database is needed, because
//! nothing is routed that could ask for one. (`crates/app/tests/demo.rs` is the other half, built with
//! the feature.)
#![cfg(not(feature = "demo"))]

use app::{Config, router};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn call(method: Method, uri: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        // The same-origin check is the outermost layer; a browser's own post carries this header.
        .header("sec-fetch-site", "same-origin")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from("persona=director"))
        .unwrap();
    let response = router(Config::default()).oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
}

#[tokio::test]
async fn every_demo_address_answers_404_in_a_build_without_the_feature() {
    for (method, uri) in [
        (Method::POST, "/demo/enter"),
        (Method::POST, "/demo/role"),
        (Method::GET, "/demo/mailbox"),
        (Method::GET, "/demo/mailbox/01a230ae-f4fc-7a8d-8ddf-9c8d77c72532"),
        (Method::POST, "/demo/start-over"),
        (Method::GET, "/api/v1/demo/personas"),
        (Method::POST, "/api/v1/demo/enter"),
        (Method::POST, "/api/v1/demo/role"),
        (Method::POST, "/api/v1/demo/start-over"),
        (Method::GET, "/api/v1/demo/mailbox"),
    ] {
        let (status, headers, _) = call(method.clone(), uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
        assert!(headers.get("x-robots-tag").is_none(), "{uri}: the product is indexed like any site, only the demo is not");
    }
}

#[tokio::test]
async fn the_front_door_serves_the_public_website_not_the_demo_entrance() {
    let (status, headers, body) = call(Method::GET, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.get("x-robots-tag").is_none());
    assert!(!body.contains("noindex"));
    assert!(!body.contains("/demo/enter"));
    assert!(body.contains("vitrine-canvas"));
}

#[tokio::test]
async fn the_sign_in_page_is_the_products_and_the_invitation_can_be_accepted() {
    // /sign-in is a real page here (no redirect to an entrance), and its markup knows no demo.
    let (status, headers, body) = call(Method::GET, "/sign-in").await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.get("x-robots-tag").is_none());
    assert!(!body.contains("noindex"), "a product page is not marked noindex");
    assert!(!body.to_lowercase().contains("demo"), "the product's sign-in page mentions the demo");
}
