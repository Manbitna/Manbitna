//! End-to-end HTTP tests for the Manbitna Director MCP server (`POST /mcp` + PAT API, feature 026).
//!
//! Skips cleanly without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::TestDb;
use access_tests::seed::ids;
use app::auth::{SESSION_COOKIE, Token};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{
    DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota,
    render_invitation,
};
use app::school_host::WebOrigin;
use app::services::{Inline, MemoryLogoStore, Services, Settings, Unlimited};
use app::{Config, router, router_for_origin};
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
    fn enqueue<'a>(
        &'a self,
        m: &'a QueuedInvitation,
        _delay: u32,
    ) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(async move {
            let email = render_invitation(&m.to, &m.content, Some(m.invitation_id.to_string()))
                .map_err(|e| QueueError(e.to_string()))?;
            self.0
                .send(&email)
                .await
                .map_err(|e| QueueError(e.to_string()))
        })
    }
}

struct Site {
    app: Router,
    db: Arc<TestDb>,
}

async fn site() -> Option<Site> {
    let db = Arc::new(TestDb::start().await?);
    let mailer = DevMailer::new(|_| {});
    let services = Services {
        settings: Settings {
            app_origin: "http://localhost:8787".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router(Config::default())
        .layer(axum::Extension(services))
        .layer(axum::Extension(Db::new(TestSource(Arc::clone(&db)))));
    Some(Site { app, db })
}

impl Site {
    async fn api_session(&self, membership_id: Uuid) -> Token {
        let token = Token::generate();
        let hash = token.hash();
        let account_id: Uuid = self
            .db
            .owner
            .query_one(
                "SELECT account_id FROM memberships WHERE id = $1",
                &[&membership_id],
            )
            .await
            .unwrap()
            .get(0);
        self.db
            .owner
            .execute(
                "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
                 VALUES (app.uuid_v7(), $1, $2, 'android', now() + interval '1 day')",
                &[&account_id, &hash.as_slice()],
            )
            .await
            .unwrap();
        token
    }

    async fn send(&self, req: Request<Body>) -> (StatusCode, Value) {
        let resp: Response<Body> = self.app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
        };
        (status, body)
    }

    async fn mcp(&self, pat: &str, payload: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header("authorization", format!("Bearer {pat}"))
            .header("content-type", "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap();
        self.send(req).await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn director_mcp_end_to_end_parity_isolation_and_live_revocation() {
    let Some(s) = site().await else { return };

    // Unauthenticated /mcp -> 401; GET /mcp -> 405.
    let (st, _) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = s
        .send(
            Request::builder()
                .method(Method::GET)
                .uri("/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::METHOD_NOT_ALLOWED);

    // Teacher cannot mint a PAT via API.
    let teacher = s.api_session(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let (st, _) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/mcp-tokens")
                .header("authorization", format!("Bearer {}", teacher.encode()))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "membership_id": ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
                        "label": "Teacher try",
                        "expires_in_days": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Director creates a PAT via API.
    let director = s.api_session(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (st, created) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/mcp-tokens")
                .header("authorization", format!("Bearer {}", director.encode()))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "membership_id": ids::MEMBERSHIP_SIDR_DIRECTOR,
                        "label": "Director AI",
                        "expires_in_days": 30
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "create PAT: {created}");
    let pat = created["token"].as_str().unwrap().to_string();
    let token_id = created["id"].as_str().unwrap().to_string();

    // 1. Handshake: initialize, notification (202), ping, tools/list, resources/list.
    let (st, init) = s
        .mcp(
            &pat,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(init["result"]["serverInfo"]["name"], "manbitna");

    let (st, _) = s
        .mcp(
            &pat,
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await;
    assert_eq!(st, StatusCode::ACCEPTED);

    let (st, tools) = s
        .mcp(
            &pat,
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(tools["result"]["tools"].as_array().unwrap().len() >= 150);

    let (st, res_read) = s
        .mcp(
            &pat,
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "resources/read",
                "params": { "uri": "manbitna://context" }
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let ctx_text = res_read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(
        ctx_text.contains("sidr"),
        "context resource should belong to Sidr: {ctx_text}"
    );

    // 2. Call tools across core director domains.
    for (idx, (tool, args)) in [
        ("school_get_home_summary", json!({})),
        ("school_search", json!({ "q": "س" })),
        ("students_list", json!({})),
        ("staff_list", json!({})),
        ("groups_list", json!({})),
        ("schedule_today", json!({})),
        ("tuition_summary_get", json!({})),
        ("inventory_list", json!({})),
        ("admin_settings_get", json!({})),
        ("admin_audit_list", json!({})),
    ]
    .into_iter()
    .enumerate()
    {
        let (st, resp) = s
            .mcp(
                &pat,
                json!({
                    "jsonrpc": "2.0",
                    "id": 10 + idx,
                    "method": "tools/call",
                    "params": { "name": tool, "arguments": args }
                }),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "tool {tool} HTTP status");
        assert_eq!(
            resp["result"]["isError"],
            json!(false),
            "tool {tool} returned error: {resp}"
        );
    }

    // 3. Cross-tenant negative test: Sidr director cannot read Nour's student.
    let nour_student_id: Uuid =
        s.db.owner
            .query_one(
                "SELECT id FROM students WHERE school_id = $1 LIMIT 1",
                &[&ids::NOUR],
            )
            .await
            .unwrap()
            .get(0);
    let (st, cross) = s
        .mcp(
            &pat,
            json!({
                "jsonrpc": "2.0",
                "id": 50,
                "method": "tools/call",
                "params": { "name": "students_get", "arguments": { "studentId": nour_student_id } }
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        cross["result"]["isError"],
        json!(true),
        "cross-school read must fail: {cross}"
    );

    // 4. Live permission revocation: revoking `tuition` immediately blocks tuition tools.
    s.db
        .owner
        .execute(
            "UPDATE permission_grants SET revoked_at = now(), revoked_reason = 'test' \
              WHERE school_id = $1 AND membership_id = $2 AND permission = 'tuition' AND revoked_at IS NULL",
            &[&ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let (st, denied_tuition) = s
        .mcp(
            &pat,
            json!({
                "jsonrpc": "2.0",
                "id": 51,
                "method": "tools/call",
                "params": { "name": "tuition_summary_get", "arguments": {} }
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        denied_tuition["result"]["isError"],
        json!(true),
        "revoked tuition permission must block immediately: {denied_tuition}"
    );

    // 5. Revoke PAT via API -> next /mcp call returns 401.
    let (st, _) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auth/mcp-tokens/{token_id}/revoke"))
                .header("authorization", format!("Bearer {}", director.encode()))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "reason": "rotation" }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = s
        .mcp(
            &pat,
            json!({ "jsonrpc": "2.0", "id": 99, "method": "ping" }),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_subdomain_allows_account_mcp_tokens_and_scoped_mcp_endpoint() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let db = Arc::new(db);
    let mailer = DevMailer::new(|_| {});
    let origin = WebOrigin::production("https://manbitna.com", true).unwrap();
    let services = Services {
        settings: Settings {
            app_origin: origin.clone(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        },
        mailer: Arc::new(mailer.clone()),
        inbox: None,
        invitations: InvitationSender::new(Arc::new(InlineQueue(mailer.clone())), Quota::default()),
        profile_photos: Some(Arc::new(MemoryLogoStore::default())),
        logos: Arc::new(MemoryLogoStore::default()),
        code_limiter: Arc::new(Unlimited),
        background: Arc::new(Inline),
    };
    let app = router_for_origin(Config::default(), &origin)
        .layer(axum::Extension(services))
        .layer(axum::Extension(Db::new(TestSource(Arc::clone(&db)))));

    // Web session for Sidr director.
    let web_token = Token::generate();
    let hash = web_token.hash();
    let account_id: Uuid = db
        .owner
        .query_one(
            "SELECT account_id FROM memberships WHERE id = $1",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap()
        .get(0);
    db.owner
        .execute(
            "INSERT INTO auth_sessions (id, account_id, token_hash, client, expires_at) \
             VALUES (app.uuid_v7(), $1, $2, 'web', now() + interval '1 day')",
            &[&account_id, &hash.as_slice()],
        )
        .await
        .unwrap();

    // 1. Create PAT via /account/mcp-tokens on school subdomain https://sidr.manbitna.com.
    let form = format!(
        "membership_id={}&label=Subdomain+AI&expires_in_days=30",
        ids::MEMBERSHIP_SIDR_DIRECTOR
    );
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("https://sidr.manbitna.com/account/mcp-tokens")
                .header("host", "sidr.manbitna.com")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", format!("{SESSION_COOKIE}={}", web_token.encode()))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::CREATED,
        "POST /account/mcp-tokens on school subdomain"
    );
    let html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    let marker = "data-testid=\"mcp-token-value\">";
    let start = html.find(marker).expect("token revealed on page") + marker.len();
    let end = html[start..].find("</code>").expect("closing code tag") + start;
    let pat = html[start..end].trim().to_string();
    assert!(Token::parse(&pat).is_some(), "valid 32-byte token rendered");

    // 2. Call POST https://sidr.manbitna.com/mcp with Sidr PAT -> 200 OK.
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("https://sidr.manbitna.com/mcp")
                .header("host", "sidr.manbitna.com")
                .header("authorization", format!("Bearer {pat}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 3. Call POST https://nour.manbitna.com/mcp with Sidr PAT -> 403 Forbidden.
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("https://nour.manbitna.com/mcp")
                .header("host", "nour.manbitna.com")
                .header("authorization", format!("Bearer {pat}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 4. Revoke via /account/mcp-tokens/{id}/revoke on school subdomain -> 303 See Other.
    let token_id: Uuid = db
        .owner
        .query_one(
            "SELECT id FROM auth_sessions WHERE client = 'mcp' AND account_id = $1 LIMIT 1",
            &[&account_id],
        )
        .await
        .unwrap()
        .get(0);
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "https://sidr.manbitna.com/account/mcp-tokens/{token_id}/revoke"
                ))
                .header("host", "sidr.manbitna.com")
                .header("sec-fetch-site", "same-origin")
                .header("cookie", format!("{SESSION_COOKIE}={}", web_token.encode()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);

    // 5. Revoked PAT on subdomain now returns 401.
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("https://sidr.manbitna.com/mcp")
                .header("host", "sidr.manbitna.com")
                .header("authorization", format!("Bearer {pat}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
