//! Private values never reach a log line (feature 032 FR-006, SC-003), across the real router.
//!
//! Marker values go into web form fields, API bodies, query strings, headers and cookies of several
//! routes; every captured line is searched for them. Helpers are copied from `request_summary.rs`
//! (each test file is its own binary).

use app::obs::{Environment, Level, Logger, MemorySink, RequestFacts, request_summary};
use app::{Config, router};
use axum::body::Body;
use axum::http::{Method, Request};
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

const MARKER: &str = "marker-private-value";

const ROUTES: &[(Method, &str)] = &[
    (Method::GET, "/sign-in"),
    (Method::POST, "/sign-in"),
    (Method::POST, "/sign-out"),
    (
        Method::GET,
        "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/children",
    ),
    (
        Method::POST,
        "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/children",
    ),
    (Method::GET, "/s/some-school/office/students"),
    (Method::POST, "/s/some-school/office/students"),
    (Method::GET, "/no/such/page"),
    // 038 guardian presence request: the note, reason and someone-else name never reach a log line.
    (
        Method::POST,
        "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/students/0190aaaa-0000-7000-8000-000000000002/presence-requests",
    ),
    (
        Method::POST,
        "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/presence-requests/0190aaaa-0000-7000-8000-000000000003/answers",
    ),
    (Method::POST, "/s/some-school/director/presence/0190aaaa-0000-7000-8000-000000000003/cancel"),
    // 047: a family's note on an activity answer (FR-014).
    (
        Method::POST,
        "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/activities/invitations/0190aaaa-0000-7000-8000-000000000003/answer",
    ),
    (Method::POST, "/s/some-school/guardian/activities/0190aaaa-0000-7000-8000-000000000003/answer"),
    // 059: why a child is absent (FR-013).
    (Method::POST, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/children/0190aaaa-0000-7000-8000-000000000002/absence-notices"),
    (Method::POST, "/s/some-school/guardian/child/0190aaaa-0000-7000-8000-000000000002/absences"),
    (Method::PUT, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/absence-notices/0190aaaa-0000-7000-8000-000000000003"),
    (Method::POST, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/absence-notices/0190aaaa-0000-7000-8000-000000000003/cancel"),
    (Method::POST, "/s/some-school/director/child/0190aaaa-0000-7000-8000-000000000002/absences/0190aaaa-0000-7000-8000-000000000003"),
    (Method::POST, "/s/some-school/director/child/0190aaaa-0000-7000-8000-000000000002/absences/0190aaaa-0000-7000-8000-000000000003/cancel"),
    (Method::POST, "/mcp"),
    // 040 behaviour notes: note text, motives, reasons and staff messages (FR-031).
    (Method::POST, "/s/some-school/teacher/behaviour-notes"),
    (Method::POST, "/s/some-school/teacher/behaviour-notes/preview"),
    (Method::POST, "/s/some-school/director/behaviour-notes/0190aaaa-0000-7000-8000-000000000002/messages"),
    (Method::POST, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/behaviour-notes"),
    (Method::POST, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/behaviour-notes/0190aaaa-0000-7000-8000-000000000002/corrections"),
    (Method::POST, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/behaviour-notes/0190aaaa-0000-7000-8000-000000000002/staff-messages"),
    (Method::GET, "/api/v1/m/0190aaaa-0000-7000-8000-000000000001/behaviour-notes/export?purpose=marker-private-value"),
];

const BODIES: &[(&str, &str)] = &[
    (
        "application/x-www-form-urlencoded",
        "email=marker-private-value%40example.test&name=marker-private-value&code=marker-private-value",
    ),
    (
        "application/json",
        r#"{"name":"marker-private-value","message":"marker-private-value","email":"marker-private-value@example.test"}"#,
    ),
    // 038: a presence request's free text and the someone-else name (SC-005).
    (
        "application/json",
        r#"{"urgency":"urgent","reason":"medicalEmergency","note":"marker-private-value","otherName":"marker-private-value","subject":"marker-private-value"}"#,
    ),
    // 040 behaviour notes
    (
        "application/x-www-form-urlencoded",
        "body=marker-private-value&reason=marker-private-value&text=marker-private-value&motives=marker-private-value",
    ),
    (
        "application/json",
        r#"{"body":"marker-private-value","reason":"marker-private-value","text":"marker-private-value","directionWord":"marker-private-value","motives":["marker-private-value"]}"#,
    ),
];

#[tokio::test]
async fn markers_in_any_part_of_a_request_never_reach_a_captured_line() {
    let sink = MemorySink::new();
    let log = Logger::new(
        Arc::new(sink.clone()),
        Level::Debug,
        Environment::Dev,
        "abc1234",
    );
    let mut n = 0u128;
    for (method, path) in ROUTES {
        for (content_type, body) in BODIES {
            n += 1;
            let facts = RequestFacts::default();
            let uri = format!("{path}?q={MARKER}&email={MARKER}%40example.test");
            let request = Request::builder()
                .method(method.clone())
                .uri(&uri)
                .header("content-type", *content_type)
                .header("host", "manbitna.com")
                .header("origin", "https://manbitna.com")
                .header("cookie", format!("session={MARKER}; other={MARKER}"))
                .header("authorization", format!("Bearer {MARKER}"))
                .header("x-custom", MARKER)
                .header("user-agent", MARKER)
                .header("referer", format!("https://manbitna.com/?x={MARKER}"))
                .extension(facts.clone())
                .body(Body::from(*body))
                .unwrap();
            let response = router(Config::default()).oneshot(request).await.unwrap();
            log.emit(&request_summary(
                Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0000 | n),
                &facts,
                (0, 0),
                0,
                method.as_str(),
                path,
                Some(&response),
                1,
                false,
            ));
        }
    }
    let lines = sink.lines();
    assert_eq!(lines.len(), ROUTES.len() * BODIES.len());
    for line in &lines {
        assert!(!line.contains("marker"), "{line}");
        assert!(!line.contains("example.test"), "{line}");
    }
}
