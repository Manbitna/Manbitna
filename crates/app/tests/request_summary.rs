//! The request summary line (feature 032 FR-001 to FR-004, FR-006), against the real router.
//!
//! The Worker adapter calls `app::obs::request_summary`; these tests call it the same way on what the
//! router returns, so the field set, the route template and the refusal reasons are checked without a
//! Workers runtime or a database (the routes below answer before they need one).

#![cfg(not(feature = "demo"))] // a demo build serves a different sign-in; its logger is checked by demo_logs.rs

use app::obs::{Counters, Environment, Level, Logger, MemorySink, RequestFacts, request_summary};
use app::{Config, router};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

fn fresh_id() -> Uuid {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Uuid::from_u128(
        0x0190_0000_0000_7000_8000_0000_0000_0000
            | u128::from(NEXT.fetch_add(1, Ordering::Relaxed)),
    )
}

const MARKER: &str = "marker-private-value";

struct Run {
    line: Value,
    request_id_header: String,
}

async fn run(method: Method, uri: &str, headers: &[(&str, &str)]) -> Run {
    let facts = RequestFacts::default();
    let mut builder = Request::builder()
        .method(method.clone())
        .uri(uri)
        .extension(facts.clone());
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = router(Config::default())
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let request_id_header = response
        .headers()
        .get("x-request-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let counters = Counters::default();
    let sink = MemorySink::new();
    let log = Logger::new(
        Arc::new(sink.clone()),
        Level::Info,
        Environment::Dev,
        "abc1234",
    );
    log.emit(&request_summary(
        Uuid::parse_str(&request_id_header).unwrap(),
        &facts,
        (0, 0),
        counters.subrequests(),
        method.as_str(),
        uri.split('?').next().unwrap(),
        Some(&response),
        3,
        false,
    ));
    let lines = sink.lines();
    assert_eq!(lines.len(), 1, "one summary line per request");
    Run {
        line: serde_json::from_str(&lines[0]).unwrap(),
        request_id_header,
    }
}

#[tokio::test]
async fn a_missing_page_is_one_refused_line_with_the_route_unmatched_and_no_identifier() {
    let id = fresh_id();
    let run = run(Method::GET, &format!("/no/such/page/{id}"), &[]).await;
    assert_eq!(run.line["ev"], "request");
    assert_eq!(run.line["status"], 404);
    assert_eq!(run.line["outcome"], "refused");
    assert_eq!(run.line["route"], "unmatched");
    assert_eq!(run.line["code"], "not_found");
    assert_eq!(run.line["req"], run.request_id_header.as_str());
    assert!(
        !run.line.to_string().contains(&id.to_string()),
        "the raw path never reaches the log"
    );
}

#[tokio::test]
async fn a_matched_route_logs_its_template_not_the_path_with_identifiers() {
    let id = fresh_id();
    let run = run(Method::GET, &format!("/api/v1/m/{id}/children"), &[]).await;
    assert_eq!(run.line["route"], "/api/v1/m/{membershipId}/children");
    assert_eq!(run.line["surface"], "api");
    assert_eq!(run.line["status"], 401);
    assert!(!run.line.to_string().contains(&id.to_string()));
}

#[tokio::test]
async fn a_cross_origin_post_is_a_refusal_with_its_reason() {
    let run = run(
        Method::POST,
        "/sign-in",
        &[
            ("origin", "https://evil.example.test"),
            ("host", "manbitna.com"),
        ],
    )
    .await;
    assert_eq!(run.line["status"], 403);
    assert_eq!(run.line["outcome"], "refused");
    assert_eq!(run.line["deny"], "cross_origin");
    assert_eq!(run.line["code"], "forbidden");
    assert_eq!(run.line["surface"], "web");
}

#[tokio::test]
async fn a_sign_in_page_is_ok_and_carries_the_fixed_fields() {
    let run = run(Method::GET, "/sign-in", &[]).await;
    assert_eq!(run.line["outcome"], "ok");
    assert_eq!(run.line["route"], "/sign-in");
    assert_eq!(run.line["method"], "GET");
    for key in [
        "ev", "lvl", "env", "rev", "req", "surface", "method", "route", "status", "ms", "db_q",
        "db_ms", "sub", "outcome",
    ] {
        assert!(run.line.get(key).is_some(), "missing {key}");
    }
    assert!(
        run.line.get("school").is_none(),
        "no school context, no school id"
    );
}

#[tokio::test]
async fn a_well_formed_client_request_id_is_logged_beside_the_servers_own() {
    let client = fresh_id().to_string();
    let run = run(Method::GET, "/sign-in", &[("x-client-request-id", &client)]).await;
    assert_eq!(run.line["creq"], client.as_str());
    assert_ne!(
        run.line["req"],
        client.as_str(),
        "the server keeps its own id"
    );
    assert_eq!(run.request_id_header, run.line["req"].as_str().unwrap());
}

#[tokio::test]
async fn a_malformed_or_oversized_client_request_id_is_ignored() {
    for value in [
        "not-a-uuid",
        &"a".repeat(200),
        &format!("{}x", fresh_id()),
        "",
    ] {
        let run = run(Method::GET, "/sign-in", &[("x-client-request-id", value)]).await;
        assert!(run.line.get("creq").is_none(), "{value:?}");
    }
}

#[tokio::test]
async fn every_response_carries_the_servers_request_id_whatever_the_outcome() {
    let id = fresh_id();
    for (method, uri) in [
        (Method::GET, "/sign-in".to_owned()),
        (Method::GET, format!("/api/v1/m/{id}/children")),
        (Method::GET, "/nothing/here".to_owned()),
        (Method::POST, "/sign-in".to_owned()),
    ] {
        let response = router(Config::default())
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(&uri)
                    .header("origin", "https://elsewhere.test")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            response.headers().get("x-request-id").is_some(),
            "{uri} {}",
            response.status()
        );
        assert_ne!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}

#[tokio::test]
async fn a_marker_in_the_url_headers_or_cookie_never_reaches_the_line() {
    let run = run(
        Method::GET,
        &format!("/sign-in?q={MARKER}&email={MARKER}%40example.test"),
        &[
            ("cookie", &format!("session={MARKER}")),
            ("authorization", &format!("Bearer {MARKER}")),
            ("x-custom", MARKER),
            ("referer", &format!("https://manbitna.com/?x={MARKER}")),
        ],
    )
    .await;
    assert!(!run.line.to_string().contains("marker"), "{}", run.line);
}

#[tokio::test]
async fn a_marker_in_a_form_or_json_body_never_reaches_the_line() {
    for (content_type, body) in [
        (
            "application/x-www-form-urlencoded",
            format!("email={MARKER}%40example.test&code={MARKER}"),
        ),
        (
            "application/json",
            format!("{{\"name\":\"{MARKER}\",\"message\":\"{MARKER}\"}}"),
        ),
    ] {
        let facts = RequestFacts::default();
        let request = Request::builder()
            .method(Method::POST)
            .uri("/sign-in")
            .header("content-type", content_type)
            .header("origin", "https://manbitna.com")
            .header("host", "manbitna.com")
            .extension(facts.clone())
            .body(Body::from(body))
            .unwrap();
        let response = router(Config::default()).oneshot(request).await.unwrap();
        let sink = MemorySink::new();
        let log = Logger::new(
            Arc::new(sink.clone()),
            Level::Info,
            Environment::Dev,
            "abc1234",
        );
        log.emit(&request_summary(
            fresh_id(),
            &facts,
            (0, 0),
            0,
            "POST",
            "/sign-in",
            Some(&response),
            1,
            false,
        ));
        assert!(
            !sink.lines().join("\n").contains("marker"),
            "{content_type}"
        );
    }
}

struct PanickingSink;

impl app::obs::LogSink for PanickingSink {
    fn write(&self, _level: Level, _line: &str) {
        panic!("the sink is broken");
    }
}

#[tokio::test]
async fn a_failing_sink_never_changes_the_response() {
    let facts = RequestFacts::default();
    let request = || {
        Request::builder()
            .uri("/sign-in")
            .extension(facts.clone())
            .body(Body::empty())
            .unwrap()
    };
    let before = router(Config::default()).oneshot(request()).await.unwrap();
    let (status, id) = (
        before.status(),
        before.headers().get("x-request-id").is_some(),
    );
    let log = Logger::new(
        Arc::new(PanickingSink),
        Level::Info,
        Environment::Dev,
        "abc1234",
    );
    log.emit(&request_summary(
        fresh_id(),
        &facts,
        (0, 0),
        0,
        "GET",
        "/sign-in",
        Some(&before),
        1,
        false,
    ));
    // The response is still intact after the broken sink was asked to write.
    assert_eq!(before.status(), status);
    assert_eq!(before.status(), StatusCode::OK);
    assert!(id);
}
