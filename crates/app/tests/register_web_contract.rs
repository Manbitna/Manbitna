//! 015 FR-025: JSON register requests always receive machine-readable refusals.
#![cfg(not(feature = "demo"))]

use app::{Config, router_for_origin, school_host::WebOrigin};
use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

const REGISTER: &str = "/teacher/sessions/01930000-0000-7000-8000-000000000001/register";

#[tokio::test]
async fn island_errors_use_json_on_the_apex_and_school_host_without_changing_forms() {
    let origin = WebOrigin::production("https://manbitna.com", true).unwrap();
    let app = router_for_origin(Config::default(), &origin);
    for (host, prefix) in [
        ("manbitna.com", "/s/sidr"),
        ("sidr.manbitna.com", ""),
        ("sidr.manbitna.com", "/s/sidr"),
    ] {
        for (suffix, content_type, from, expected, code) in [
            (
                "/sync",
                "application/json",
                host,
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ),
            (
                "/sync",
                "application/json",
                "other.manbitna.com",
                StatusCode::FORBIDDEN,
                "forbidden",
            ),
            (
                "/corrections",
                "application/json; charset=utf-8",
                host,
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
            ),
            (
                "/corrections",
                "application/x-www-form-urlencoded",
                host,
                StatusCode::SEE_OTHER,
                "",
            ),
            (
                "",
                "application/x-www-form-urlencoded",
                host,
                StatusCode::SEE_OTHER,
                "",
            ),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::post(format!("https://{host}{prefix}{REGISTER}{suffix}"))
                        .header(header::HOST, host)
                        .header(header::ORIGIN, format!("https://{from}"))
                        .header(header::CONTENT_TYPE, content_type)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                expected,
                "{host}{suffix} ({content_type})"
            );
            if code.is_empty() {
                assert_eq!(response.headers()[header::LOCATION], "/sign-in");
            } else {
                assert!(!response.headers().contains_key(header::LOCATION));
                assert_eq!(
                    response.headers()[header::CONTENT_TYPE],
                    "application/problem+json"
                );
                let bytes = response.into_body().collect().await.unwrap().to_bytes();
                let problem: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(problem["code"], code);
                assert_eq!(problem["status"], expected.as_u16());
            }
        }
    }
}
