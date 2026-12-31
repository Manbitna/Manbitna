//! End-to-end HTTP tests for the Manbitna Director MCP server (`POST /mcp` + PAT API, feature 026).
//!
//! Skips cleanly without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

#![allow(dead_code)]

use std::sync::Arc;

use access_tests::seed::ids;
use access_tests::TestDb;
use app::auth::{SESSION_COOKIE, Token};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::mail::{DevMailer, EmailQueue, InvitationSender, Mailer, QueueError, QueuedInvitation, Quota, render_invitation};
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
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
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
            .query_one("SELECT account_id FROM memberships WHERE id = $1", &[&membership_id])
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
            serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }))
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
        .send(Request::builder().method(Method::POST).uri("/mcp").body(Body::empty()).unwrap())
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _) = s
        .send(Request::builder().method(Method::GET).uri("/mcp").body(Body::empty()).unwrap())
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
        .mcp(&pat, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await;
    assert_eq!(st, StatusCode::ACCEPTED);

    let (st, tools) = s
        .mcp(&pat, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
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
    assert!(ctx_text.contains("sidr"), "context resource should belong to Sidr: {ctx_text}");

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
        ("activity_list", json!({})),
        ("activity_options_get", json!({})),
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
    let nour_student_id: Uuid = s
        .db
        .owner
        .query_one("SELECT id FROM students WHERE school_id = $1 LIMIT 1", &[&ids::NOUR])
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
    assert_eq!(cross["result"]["isError"], json!(true), "cross-school read must fail: {cross}");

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
        .mcp(&pat, json!({ "jsonrpc": "2.0", "id": 99, "method": "ping" }))
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn school_subdomain_allows_account_mcp_tokens_and_scoped_mcp_endpoint() {
    let Some(db) = TestDb::start().await else { return };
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
        pdf: std::sync::Arc::new(app::pdf::FakePdf),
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
    assert_eq!(resp.status(), StatusCode::CREATED, "POST /account/mcp-tokens on school subdomain");
    let html = String::from_utf8(
        resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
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
                .uri(format!("https://sidr.manbitna.com/account/mcp-tokens/{token_id}/revoke"))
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

// 039 exceptional session
impl Site {
    /// A director PAT minted over the API.
    async fn director_pat(&self) -> String {
        let director = self.api_session(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let (st, created) = self
            .send(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/mcp-tokens")
                    .header("authorization", format!("Bearer {}", director.encode()))
                    .header("content-type", "application/json")
                    .body(Body::from(json!({ "membership_id": ids::MEMBERSHIP_SIDR_DIRECTOR, "label": "Extra sessions", "expires_in_days": 30 }).to_string()))
                    .unwrap(),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "{created}");
        created["token"].as_str().unwrap().to_string()
    }

    async fn tool(&self, pat: &str, name: &str, arguments: Value) -> Value {
        let (st, resp) = self.mcp(pat, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).await;
        assert_eq!(st, StatusCode::OK, "{name}: {resp}");
        resp["result"].clone()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notification_center_tools_hide_suggestion_text_and_audit_first_read_only() {
    let Some(s) = site().await else { return };
    let pat = s.director_pat().await;
    let source = access_tests::new_id();
    let teacher = ids::MEMBERSHIP_SIDR_AMINA_TEACHER;
    let director = ids::MEMBERSHIP_SIDR_DIRECTOR;
    let text = "Fictional private suggestion to omit";
    s.db.owner.execute(
        "INSERT INTO suggestions (id, school_id, author_person_id, author_role, body)
         SELECT $1, school_id, person_id, role, $3 FROM memberships WHERE id = $2",
        &[&source, &teacher, &text],
    ).await.unwrap();
    let mut conn = s.db.app().await;
    let req = s.db.act_as(&mut conn, teacher).await;
    db::notification_center::project(&req.tx, &[director], db::notification_center::Kind::Suggestion, source, &[source])
        .await.unwrap();
    req.commit().await.unwrap();

    let listed = s.tool(&pat, "notification_center_list", json!({"filter":"unread"})).await;
    assert_eq!(listed["isError"], false, "{listed}");
    assert!(!listed.to_string().contains(text));
    let page = &listed["structuredContent"];
    assert_eq!(page["unreadBadge"], 0);
    assert_eq!(page["items"][0]["kind"], "suggestion_submitted");
    let alert = page["items"][0]["id"].as_str().unwrap();
    let command = access_tests::new_id();
    for _ in 0..2 {
        let marked = s.tool(&pat, "notification_center_mark_read", json!({"alertId":alert, "commandKey":command})).await;
        assert_eq!(marked["isError"], false, "{marked}");
    }
    let audit: i64 = s.db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = 'notification_center.read'", &[])
        .await.unwrap().get(0);
    assert_eq!(audit, 1);
    let all = s.tool(&pat, "notification_center_mark_all_read", json!({"commandKey":access_tests::new_id()})).await;
    assert_eq!(all["isError"], false, "{all}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extra_session_tools_run_the_api_with_the_mcp_channel_and_refuse_a_non_director() {
    use access_tests::seed::scheduling::groups::ids as gid;
    use access_tests::seed::scheduling::staff::ids as staff;
    let Some(s) = site().await else { return };

    // A teacher holds no PAT, and her app session is not one.
    let teacher = s.api_session(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let (st, _) = s.mcp(&teacher.encode(), json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let pat = s.director_pat().await;
    let (_, listed) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    let tool = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed")).clone();
    for name in [
        "extra_sessions_list", "extra_session_get", "extra_session_check", "extra_session_add", "extra_session_edit", "extra_session_cancel",
        "extra_session_mark_seen", "extra_sessions_mark_all_seen", "extra_session_types_list", "extra_session_type_add",
        "extra_session_type_rename", "extra_session_type_hide", "extra_session_type_show",
    ] {
        let t = tool(name);
        let read_only = ["extra_sessions_list", "extra_session_get", "extra_session_check", "extra_session_types_list"].contains(&name);
        assert_eq!(t["annotations"]["readOnlyHint"], read_only, "{name}: {t}");
        assert_eq!(t["annotations"]["destructiveHint"], name == "extra_session_cancel", "{name}: {t}");
    }

    // Types: every one with its state; hide and show a new one.
    let types = s.tool(&pat, "extra_session_types_list", json!({})).await;
    assert_eq!(types["isError"], false, "{types}");
    let type_id = types["structuredContent"][0]["id"].as_str().unwrap().to_string();
    let added = s.tool(&pat, "extra_session_type_add", json!({ "label": "تحضير المسابقة" })).await;
    let new_type = added["structuredContent"]["id"].as_str().unwrap_or_else(|| panic!("{added}")).to_string();
    assert_eq!(s.tool(&pat, "extra_session_type_hide", json!({ "typeId": new_type })).await["structuredContent"]["active"], false);
    assert_eq!(s.tool(&pat, "extra_session_type_show", json!({ "typeId": new_type })).await["structuredContent"]["active"], true);
    s.tool(&pat, "extra_session_type_hide", json!({ "typeId": new_type })).await;
    let all = s.tool(&pat, "extra_session_types_list", json!({})).await;
    assert!(all["structuredContent"].as_array().unwrap().iter().any(|t| t["id"] == new_type.as_str() && t["active"] == false), "hidden types too: {all}");

    // Check, add, cancel: the same API, the channel `mcp`, the families' notice announced.
    let sunday = access_tests::timetable::on_or_after(chrono::Utc::now().date_naive() + chrono::Duration::days(14), 7);
    let input = json!({ "group_id": gid::SIDR_FIRST_A, "date": sunday.to_string(), "start": "13:00", "end": "14:00", "teacher_id": staff::STAFF_SIDR_AMINA, "type_id": type_id });
    let checked = s.tool(&pat, "extra_session_check", input.clone()).await;
    assert!(checked["structuredContent"]["free_teachers"].is_array(), "{checked}");
    let added = s.tool(&pat, "extra_session_add", input).await;
    assert_eq!(added["isError"], false, "{added}");
    let id = added["structuredContent"]["session_id"].as_str().unwrap().to_string();
    let got = s.tool(&pat, "extra_session_get", json!({ "sessionId": id })).await;
    assert_eq!(got["structuredContent"]["added_by_role"], "office", "{got}");
    let cancelled = s.tool(&pat, "extra_session_cancel", json!({ "sessionId": id, "reason": "تأجيل" })).await;
    assert_eq!(cancelled["structuredContent"]["status"], "cancelled", "{cancelled}");
    let channels: Vec<String> = s
        .db
        .owner
        .query("SELECT channel::text FROM extra_session_events WHERE session_id = $1::text::uuid ORDER BY at", &[&id])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(channels, ["mcp", "mcp"]);
    let announced: i64 = s
        .db
        .owner
        .query_one("SELECT count(*) FROM attendance_outbox WHERE kind = 'extra_session.notify' AND payload->>'session_id' = $1", &[&id])
        .await
        .unwrap()
        .get(0);
    assert!(announced >= 1, "the families' notice goes through the outbox, never a sender of its own");
}

/// 059 FR-013, FR-016: the assistant lists, records, changes and cancels announced absences, and no result says why,
/// a refusal that carries the report included.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pupil_absence_tools_never_return_the_reason() {
    let Some(s) = site().await else { return };
    let pat = s.director_pat().await;
    let (_, listed) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
    let tools = listed["result"]["tools"].as_array().unwrap().clone();
    let hints = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} missing"))["annotations"].clone();
    assert_eq!(hints("pupil_absence_notices_list")["readOnlyHint"], json!(true));
    assert_eq!(hints("pupil_absence_notice_cancel")["destructiveHint"], json!(true));

    let amine = access_tests::seed::students::ids::STUDENT_AMINE;
    let id = access_tests::new_id();
    let today = chrono::Utc::now().date_naive();
    let day = |n: u64| (today + chrono::Days::new(n)).to_string();
    let report = |id: Uuid| json!({ "studentId": amine, "clientId": id, "firstDay": day(3), "lastDay": day(4), "category": "illness", "channel": "phone" });
    let quiet = |what: &str, v: &Value| {
        let text = v.to_string();
        assert!(!text.contains("illness") && !text.contains("مرض") && !text.contains("سبب مكتوب") && !text.contains("\"category"), "{what}: {text}");
    };
    let made = s.tool(&pat, "pupil_absence_notice_report", report(id)).await;
    assert_eq!(made["isError"], json!(false), "{made}");
    quiet("report", &made);
    let overlap = s.tool(&pat, "pupil_absence_notice_report", report(access_tests::new_id())).await;
    assert!(overlap["isError"] == json!(true) && overlap.to_string().contains("absence_overlap"), "{overlap}");
    quiet("overlap", &overlap);
    let changed = s
        .tool(&pat, "pupil_absence_notice_change", json!({ "noticeId": id, "version": "1", "firstDay": day(3), "lastDay": day(3), "category": "illness", "reason": "سبب مكتوب" }))
        .await;
    assert_eq!(changed["isError"], json!(false), "{changed}");
    quiet("change", &changed);
    let list = s.tool(&pat, "pupil_absence_notices_list", json!({ "studentId": amine })).await;
    assert!(list.to_string().contains(&id.to_string()));
    quiet("list", &list);
    quiet("absent pupils", &s.tool(&pat, "attendance_absent_pupils_list", json!({ "view": "announced", "date": day(3) })).await);
    let gone = s.tool(&pat, "pupil_absence_notice_cancel", json!({ "noticeId": id, "version": 2, "reason": "سبب مكتوب" })).await;
    assert_eq!(gone["isError"], json!(false), "{gone}");
    quiet("cancel", &gone);
    let row = s.db.owner.query_one("SELECT channel::text, category::text, office_reason FROM pupil_absence_notices WHERE notice_id = $1 AND version = 3", &[&id]).await.unwrap();
    assert_eq!((row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, String>(2)), ("assistant".into(), "illness".into(), "سبب مكتوب".into()));
}

// 038 guardian presence request (FR-039): the presence tools, their annotations, and no urgent reason in
// any MCP result.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presence_tools_annotated_and_urgent_reason_never_returned() {
    let Some(s) = site().await else { return };
    access_tests::inbox::verify_sidr_guardians(&s.db).await;
    let family = access_tests::seed::students::ids::GUARDIAN_FATIMA;
    let amine = access_tests::seed::students::ids::STUDENT_AMINE;
    let director = s.api_session(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (st, created) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/mcp-tokens")
                .header("authorization", format!("Bearer {}", director.encode()))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "membership_id": ids::MEMBERSHIP_SIDR_DIRECTOR, "label": "Presence", "expires_in_days": 30 }).to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "create PAT: {created}");
    let pat = created["token"].as_str().unwrap().to_string();

    let (_, tools) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
    let tools = tools["result"]["tools"].as_array().unwrap().clone();
    let tool = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} missing")).clone();
    for name in ["presence_list", "presence_get", "presence_group_get", "presence_recipients_preview"] {
        assert_eq!(tool(name)["annotations"]["readOnlyHint"], json!(true), "{name}");
    }
    for name in ["presence_send", "presence_remind", "presence_handover_record", "presence_close"] {
        let t = tool(name);
        assert_eq!(t["annotations"]["readOnlyHint"], json!(false), "{name}");
        assert_eq!(t["annotations"]["destructiveHint"], json!(false), "{name}");
    }
    assert_eq!(tool("presence_cancel")["annotations"]["destructiveHint"], json!(true));

    let call = |id: i64, name: &str, args: Value| {
        json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } })
    };
    let (st, sent) = s
        .mcp(
            &pat,
            call(2, "presence_send", json!({
                "studentId": amine, "urgency": "urgent", "reason": "medicalEmergency",
                "recipientGuardianIds": [family], "confirmNoRecipient": true
            })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sent["result"]["isError"], json!(false), "send: {sent}");
    let text = sent.to_string();
    assert!(!text.contains("medicalEmergency") && !text.contains("حالة صحية طارئة"), "send leaked the reason: {text}");
    let request: Uuid = s
        .db
        .owner
        .query_one("SELECT id FROM presence_requests WHERE student_id = $1 AND state = 'open'", &[&amine])
        .await
        .unwrap()
        .get(0);
    for (id, name, args) in [(3, "presence_get", json!({ "requestId": request })), (4, "presence_list", json!({}))] {
        let (st, out) = s.mcp(&pat, call(id, name, args)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(out["result"]["isError"], json!(false), "{name}: {out}");
        let text = out.to_string();
        assert!(!text.contains("medicalEmergency") && !text.contains("حالة صحية طارئة"), "{name} leaked the reason: {text}");
    }
    let (_, cancelled) = s.mcp(&pat, call(5, "presence_cancel", json!({ "requestId": request, "reason": "أُرسل خطأً" }))).await;
    assert_eq!(cancelled["result"]["isError"], json!(false), "cancel: {cancelled}");
}

// 040 behaviour notes
mod behaviour_notes_040 {
    use super::*;
    use app::http::BoxFuture;
    use std::sync::Mutex;

    /// Keeps the inbox work the handlers announce (the queue a demo build drains into its mailbox).
    #[derive(Default)]
    struct InboxQueue(Mutex<Vec<app::inbox::delivery::Work>>);

    impl app::jobs::EventsJobs for InboxQueue {
        fn send<'a>(&'a self, _: &'a [app::jobs::EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
            Box::pin(async { Ok(()) })
        }
        fn send_inbox<'a>(&'a self, work: &'a [app::inbox::delivery::Work]) -> BoxFuture<'a, Result<(), QueueError>> {
            self.0.lock().unwrap().extend_from_slice(work);
            Box::pin(async { Ok(()) })
        }
    }

    async fn call(s: &Site, pat: &str, id: u64, tool: &str, args: Value) -> Value {
        let (st, resp) = s
            .mcp(pat, json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } }))
            .await;
        assert_eq!(st, StatusCode::OK, "{tool}: {resp}");
        resp["result"].clone()
    }

    /// 040 FR-038, T069: the 15 tools with 026 FR-017's hints, the export left out (026 FR-019), a
    /// director's send and reads over MCP, the administrator refused by the routes MCP dispatches to,
    /// school search never matching note text (FR-031), and a send to guardians leaving only inbox
    /// work for the queue, never a direct sender (026 FR-018: a demo build drains that queue into its
    /// mailbox, `demo_mailbox.rs`).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn director_behaviour_tools_over_mcp() {
        let Some(base) = site().await else { return };
        let mailer = DevMailer::new(|_| {});
        let queue = Arc::new(InboxQueue::default());
        let events: app::jobs::EventsQueue = queue.clone();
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
            pdf: std::sync::Arc::new(app::pdf::FakePdf),
        };
        let app = router(Config::default())
            .layer(axum::Extension(events))
            .layer(axum::Extension(services))
            .layer(axum::Extension(Db::new(TestSource(Arc::clone(&base.db)))));
        let s = Site { app, db: Arc::clone(&base.db) };

        let director = s.api_session(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let (st, created) = s
            .send(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/mcp-tokens")
                    .header("authorization", format!("Bearer {}", director.encode()))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({ "membership_id": ids::MEMBERSHIP_SIDR_DIRECTOR, "label": "Notes", "expires_in_days": 30 }).to_string(),
                    ))
                    .unwrap(),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "{created}");
        let pat = created["token"].as_str().unwrap().to_string();

        // The catalog: 15 tools, read-only reads, destructive sends to families and withdrawals.
        let (_, tools) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
        let tools = tools["result"]["tools"].as_array().unwrap().clone();
        let hints = |name: &str| {
            let t = tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed"));
            (t["annotations"]["readOnlyHint"].as_bool().unwrap(), t["annotations"]["destructiveHint"].as_bool().unwrap())
        };
        for name in [
            "list_behaviour_notes", "get_behaviour_note", "list_student_behaviour_notes", "get_behaviour_compose",
            "preview_behaviour_notes", "get_behaviour_forward_preview", "list_behaviour_staff_messages",
        ] {
            assert_eq!(hints(name), (true, false), "{name}");
        }
        for name in ["send_behaviour_notes", "withdraw_behaviour_note", "forward_behaviour_note"] {
            assert_eq!(hints(name), (false, true), "{name}");
        }
        for name in [
            "correct_behaviour_note", "acknowledge_behaviour_note", "set_behaviour_follow_up",
            "record_behaviour_contact_outcome", "send_behaviour_staff_message",
        ] {
            assert_eq!(hints(name), (false, false), "{name}");
        }
        let behaviour: Vec<_> = tools.iter().filter(|t| t["name"].as_str().unwrap().contains("behaviour")).collect();
        assert_eq!(behaviour.len(), 15);
        assert!(tools.iter().all(|t| !t["name"].as_str().unwrap().contains("export_behaviour")), "the export is excluded");

        // A pupil with a guardian, so a send to the family has someone to reach.
        let pupil: Uuid = s
            .db
            .owner
            .query_one(
                "SELECT s.id FROM students s JOIN guardian_links l ON l.school_id = s.school_id AND l.student_id = s.id
                 WHERE s.school_id = $1 AND s.status = 'enrolled' ORDER BY s.id LIMIT 1",
                &[&ids::SIDR],
            )
            .await
            .unwrap()
            .get(0);
        s.db
            .owner
            .execute(
                "UPDATE guardian_links SET verified_at = now(), verification_document = 'id_card', verified_by = $2
                 WHERE student_id = $1 AND verified_at IS NULL",
                &[&pupil, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();

        let compose = call(&s, &pat, 2, "get_behaviour_compose", json!({ "studentId": pupil })).await;
        assert_eq!(compose["isError"], false, "{compose}");
        let secret = "ZEBRA040 كسر قلم زميله";
        let sent = call(&s, &pat, 3, "send_behaviour_notes", json!({
            "notes": [{ "clientNoteId": access_tests::new_id(), "studentId": pupil }],
            "kind": "incident", "motives": "[\"incident.damaged_items\"]", "text": secret, "audience": "both",
        }))
        .await;
        assert_eq!(sent["isError"], false, "{sent}");
        let note = sent["structuredContent"][0]["id"].as_str().unwrap().to_string();
        // Only inbox work for the queue; nothing sent directly.
        assert!(!queue.0.lock().unwrap().is_empty(), "the family's push is left to the queue");
        assert!(mailer.outbox().is_empty(), "no direct send");

        let listed = call(&s, &pat, 4, "list_behaviour_notes", json!({ "kind": "incident" })).await;
        assert_eq!(listed["structuredContent"]["items"][0]["id"], note.as_str(), "{listed}");
        let read = call(&s, &pat, 5, "get_behaviour_note", json!({ "noteId": note })).await;
        assert_eq!(read["structuredContent"]["versions"][0]["text"], secret);
        let reads: i64 = s.db.owner.query_one("SELECT count(*) FROM behaviour_note_reads", &[]).await.unwrap().get(0);
        assert_eq!(reads, 1, "an MCP read is recorded in the note's history");
        let ack = call(&s, &pat, 6, "acknowledge_behaviour_note", json!({ "noteId": note })).await;
        assert_eq!(ack["structuredContent"]["status"], "acknowledged_by_direction", "{ack}");
        // FR-045: the assistant closes a follow-up as done.
        for (id, body) in [(7, json!({ "noteId": note, "on": "2030-01-15" })), (8, json!({ "noteId": note, "done": "true" }))] {
            let follow = call(&s, &pat, id, "set_behaviour_follow_up", body).await;
            assert_eq!(follow["isError"], false, "{follow}");
            if id == 8 {
                let events = follow["structuredContent"]["events"].as_array().unwrap();
                assert!(follow["structuredContent"]["followUpOn"].is_null() && events.iter().any(|e| e["followUpDone"] == true), "{follow}");
            }
        }

        // FR-031: school search never matches the note's text or motives.
        for (i, q) in ["ZEBRA040", "كسر قلم", "incident.damaged_items"].iter().enumerate() {
            let found = call(&s, &pat, 10 + i as u64, "school_search", json!({ "q": q })).await;
            assert_eq!(found["isError"], false);
            let text = found["structuredContent"].to_string();
            assert!(!text.contains(&note) && !text.contains(pupil.to_string().as_str()), "{q}: {text}");
        }

        // The administrator is refused by the route the tools dispatch to.
        let admin = s.api_session(ids::MEMBERSHIP_SIDR_YUSUF).await;
        let (st, _) = s
            .send(
                Request::builder()
                    .uri(format!("/api/v1/m/{}/behaviour-notes", ids::MEMBERSHIP_SIDR_YUSUF))
                    .header("authorization", format!("Bearer {}", admin.encode()))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        let withdrawn = call(&s, &pat, 20, "withdraw_behaviour_note", json!({ "noteId": note, "reason": "سجّلتها خطأ" })).await;
        assert_eq!(withdrawn["structuredContent"]["status"], "withdrawn", "{withdrawn}");
    }
}

// 040 behaviour notes (demo build)
/// 040 FR-038, FR-040 and 026 FR-018, T069: in a demo copy, a behaviour note sent to the family through
/// the route `send_behaviour_notes` dispatches to reaches the guardian only as a push in that copy's
/// demo mailbox, with no note text in it. Run with `--features demo`.
#[cfg(feature = "demo")]
mod behaviour_notes_040_demo {
    use super::*;
    use access_tests::demo::{ANCHOR, day_in_week};
    use access_tests::new_id;
    use app::http::BoxFuture;
    use app::inbox::delivery;
    use std::sync::Mutex;

    fn clock() -> u64 {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let today = chrono::DateTime::from_timestamp_millis(i64::try_from(now).unwrap()).unwrap().date_naive();
        let wednesday = day_in_week((today - ANCHOR).num_days().div_euclid(7));
        u64::try_from(wednesday.and_hms_opt(9, 0, 0).unwrap().and_utc().timestamp_millis()).unwrap()
    }

    #[derive(Default)]
    struct InboxQueue(Mutex<Vec<delivery::Work>>);

    impl app::jobs::EventsJobs for InboxQueue {
        fn send<'a>(&'a self, _: &'a [app::jobs::EventsMessage]) -> BoxFuture<'a, Result<(), QueueError>> {
            Box::pin(async { Ok(()) })
        }
        fn send_inbox<'a>(&'a self, work: &'a [delivery::Work]) -> BoxFuture<'a, Result<(), QueueError>> {
            self.0.lock().unwrap().extend_from_slice(work);
            Box::pin(async { Ok(()) })
        }
    }

    fn settings() -> Settings {
        Settings {
            app_origin: "http://localhost:8857".into(),
            otp_pepper: "test-pepper".into(),
            check_in_secret: "fictional-check-in-secret".into(),
        }
    }

    async fn request(app: &Router, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, String) {
        let res = app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
    }

    fn cookie(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
        headers
            .get_all("set-cookie")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|c| c.strip_prefix(&format!("{name}=")).map(|rest| rest.split(';').next().unwrap_or_default().to_string()))
            .filter(|v| !v.is_empty())
    }

    /// A demo form post with the browser's cookies; keeps the cookies it sets.
    async fn post_form(app: &Router, jar: &mut (Option<String>, Option<String>), uri: &str, body: &str) -> (StatusCode, String) {
        let mut cookies = Vec::new();
        if let Some(s) = &jar.0 {
            cookies.push(format!("__Host-mb_session={s}"));
        }
        if let Some(v) = &jar.1 {
            cookies.push(format!("mb_demo={v}"));
        }
        let req = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("sec-fetch-site", "same-origin")
            .header("cf-connecting-ip", "192.0.2.140")
            .header("cookie", cookies.join("; "))
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, headers, _) = request(app, req).await;
        if let Some(s) = cookie(&headers, "__Host-mb_session") {
            jar.0 = Some(s);
        }
        if let Some(v) = cookie(&headers, "mb_demo") {
            jar.1 = Some(v);
        }
        let location = headers.get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        (status, location)
    }

    async fn api(app: &Router, session: &str, method: Method, path: &str, payload: Value) -> (StatusCode, String) {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {session}"))
            .header("content-type", "application/json")
            .header("idempotency-key", new_id().to_string())
            .body(Body::from(payload.to_string()))
            .unwrap();
        let (status, _, body) = request(app, req).await;
        (status, body)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_note_to_the_family_lands_only_in_the_copys_mailbox() {
        let Some(mut db) = TestDb::start_demo().await else { return };
        db.write_template().await;
        let db = Arc::new(db);
        let (mailer, invitations, inbox) = app::demo::mailer::outbound(Db::new(TestSource(db.clone())), clock);
        let services = Services {
            settings: settings(),
            mailer,
            inbox: Some(inbox),
            invitations,
            profile_photos: Some(Arc::new(MemoryLogoStore::default())),
            logos: Arc::new(MemoryLogoStore::default()),
            code_limiter: Arc::new(Unlimited),
            background: Arc::new(Inline),
            pdf: std::sync::Arc::new(app::pdf::FakePdf),
        };
        let queue = Arc::new(InboxQueue::default());
        let events: app::jobs::EventsQueue = queue.clone();
        let app = router(Config { now_ms: clock, ..Config::default() })
            .layer(axum::Extension(events))
            .layer(axum::Extension(Db::new(TestSource(db.clone()))))
            .layer(axum::Extension(services))
            .layer(axum::Extension(app::demo::Settings { max_copies: 150, copies_per_hour: 1000 }));

        // The guardian of a copy with a demo device, then the director of the same copy.
        let mut jar = (None, None);
        let (status, location) = post_form(&app, &mut jar, "/demo/enter", "persona=guardian&lang=en").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        let slug = location.split('/').nth(2).unwrap_or_default().to_string();
        let persona = |key: &'static str| {
            let db = db.clone();
            let slug = slug.clone();
            async move {
                db.owner
                    .query_one(
                        "SELECT p.membership_id FROM demo_personas p JOIN schools s ON s.id = p.school_id WHERE s.slug = $1 AND p.key = $2",
                        &[&slug, &key],
                    )
                    .await
                    .unwrap()
                    .get::<_, Uuid>(0)
            }
        };
        let (guardian, director) = (persona("guardian").await, persona("director").await);
        let school: Uuid = db.owner.query_one("SELECT id FROM schools WHERE slug = $1", &[&slug]).await.unwrap().get(0);
        let (status, body) =
            api(&app, jar.0.as_deref().unwrap(), Method::POST, &format!("/api/v1/m/{guardian}/inbox/devices"), json!({ "kind": "demo" })).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let (status, _) = post_form(&app, &mut jar, "/demo/role", "persona=director&lang=en").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        let child: Uuid = db
            .owner
            .query_one(
                "SELECT l.student_id FROM memberships m JOIN guardians g ON g.school_id = m.school_id AND g.person_id = m.person_id
                 JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NOT NULL AND l.ends_on IS NULL
                 JOIN students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
                 WHERE m.id = $1 ORDER BY l.student_id LIMIT 1",
                &[&guardian],
            )
            .await
            .unwrap()
            .get(0);
        let before: i64 = db.owner.query_one("SELECT count(*) FROM demo_mailbox WHERE school_id = $1", &[&school]).await.unwrap().get(0);

        // The route of `send_behaviour_notes` (the MCP dispatcher calls this same route).
        let tool = app::mcp::catalog::find_tool("send_behaviour_notes").unwrap();
        let secret = "ZEBRA040 نصّ لا يخرج في التنبيه";
        let (status, body) = api(
            &app,
            jar.0.as_deref().unwrap(),
            Method::POST,
            &format!("/api/v1/m/{director}{}", tool.path),
            json!({
                "notes": [{ "clientNoteId": new_id(), "studentId": child }],
                "kind": "praise", "motives": ["praise.tidy"], "text": secret, "audience": "guardians",
            }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");

        // Drain the queue as the Worker would, with the demo build's ports.
        let source = Db::new(TestSource(db.clone()));
        let (_, _, ports) = app::demo::mailer::outbound(source.clone(), clock);
        let mut work: std::collections::VecDeque<_> = std::mem::take(&mut *queue.0.lock().unwrap()).into();
        assert!(!work.is_empty(), "the family's push is left to the queue");
        while let Some(message) = work.pop_front() {
            work.extend(delivery::process(&source, &ports, &settings(), message, clock()).await.unwrap());
        }
        let rows = db
            .owner
            .query("SELECT kind, body FROM demo_mailbox WHERE school_id = $1 ORDER BY created_at, id OFFSET $2", &[&school, &before])
            .await
            .unwrap();
        assert!(rows.iter().any(|r| r.get::<_, &str>(0) == "inbox_push"), "a push in the copy's mailbox");
        for r in &rows {
            let body: &str = r.get(1);
            assert!(!body.contains("ZEBRA040") && !body.contains("praise."), "{body}");
        }
        let elsewhere: i64 = db.owner.query_one("SELECT count(*) FROM demo_mailbox WHERE school_id <> $1", &[&school]).await.unwrap().get(0);
        let template: i64 = db
            .owner
            .query_one("SELECT count(*) FROM demo_mailbox WHERE school_id = $1", &[&access_tests::demo::TEMPLATE])
            .await
            .unwrap()
            .get(0);
        assert_eq!(elsewhere, template, "nothing in another copy's mailbox");
    }
}

/// 047 T033: the invite and remind tools say they send, and go through the same operations.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn activity_invitations_are_sent_and_reminded_over_mcp() {
    let Some(s) = site().await else { return };
    s.db
        .owner
        .execute(
            "UPDATE guardian_links SET verified_at = now(), verified_by = $1, verification_document = 'id_card' \
              WHERE school_id = $2 AND verified_at IS NULL AND ends_on IS NULL",
            &[&ids::MEMBERSHIP_SIDR_DIRECTOR, &ids::SIDR],
        )
        .await
        .unwrap();
    // Group chat is off until the school turns it on.
    s.db.owner
        .execute("INSERT INTO conversation_settings (school_id, group_chat_enabled, notice_discussions_enabled) VALUES ($1, true, false)", &[&ids::SIDR])
        .await
        .unwrap();
    let pat = s.director_pat().await;
    let call = |id: i64, name: &str, args: Value| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let (_, tools) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await;
    for name in ["activity_invite", "activity_remind", "activity_ask_supervisors", "activity_create_group", "activity_update", "activity_cancel"] {
        let tool = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} missing")).clone();
        assert_eq!(tool["annotations"]["destructiveHint"], json!(true), "{name}");
    }
    let day: String = s.db.owner.query_one("SELECT (current_date + 7)::text", &[]).await.unwrap().get(0);
    let id = access_tests::new_id();
    let input = json!({
        "client_id": id, "name": "زيارة", "place": "الحديقة", "day": day, "starts": "09:00", "ends": "11:00",
        "consent_required": true, "reply_by": day, "group_ids": [], "student_ids": [access_tests::seed::students::ids::STUDENT_SALMA], "supervisors": [],
    });
    let mut later = input.clone();
    later["activityId"] = json!(id);
    later["starts"] = json!("10:00");
    for (n, name, args) in [
        (2, "activity_create", input),
        (3, "activity_publish", json!({ "activityId": id })),
        (4, "activity_invite", json!({ "activityId": id })),
        (5, "activity_remind", json!({ "activityId": id })),
        // A second call keeps the group already there.
        (6, "activity_create_group", json!({ "activityId": id, "kind": "supervisors" })),
        (7, "activity_create_group", json!({ "activityId": id, "kind": "supervisors" })),
        (8, "activity_update", later),
        (9, "activity_cancel", json!({ "activityId": id, "reason": "مطر" })),
    ] {
        let (st, out) = s.mcp(&pat, call(n, name, args)).await;
        assert_eq!(st, StatusCode::OK, "{name}: {out}");
        assert_eq!(out["result"]["isError"], json!(false), "{name}: {out}");
    }
    let reminded: i64 = s.db.owner.query_one("SELECT count(*) FROM inbox_reminders", &[]).await.unwrap().get(0);
    // The reminder asked for, and the cancellation's.
    assert_eq!(reminded, 2);
    let (state, round): (String, i16) = {
        let row = s.db.owner.query_one("SELECT state, round FROM activities WHERE id = $1::text::uuid", &[&id.to_string()]).await.unwrap();
        (row.get(0), row.get(1))
    };
    assert_eq!((state.as_str(), round), ("cancelled", 2));
    let groups: i64 = s.db.owner.query_one("SELECT count(*) FROM conversation_segments WHERE activity_id = $1::text::uuid", &[&id.to_string()]).await.unwrap().get(0);
    assert_eq!(groups, 1);
}

/// 054 FR-027: the director finds a person, opens the private conversation, writes and reads it; no tool reviews
/// other people's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn director_private_message_tools() {
    let Some(s) = site().await else { return };
    let pat = s.director_pat().await;
    let found = s.tool(&pat, "messages_recipients", json!({})).await;
    let items = found["structuredContent"]["items"].as_array().unwrap_or_else(|| panic!("{found}"));
    let person = items.iter().find(|p| p["joined"] == true).unwrap_or_else(|| panic!("{found}"));
    let opened = s.tool(&pat, "conversation_open_direct", json!({"personId": person["personId"], "as": person["as"]})).await;
    let id = opened["structuredContent"]["conversationId"].as_str().unwrap_or_else(|| panic!("{opened}")).to_string();
    let text = "رسالة خيالية من الوكيل";
    let sent = s.tool(&pat, "conversation_send", json!({"conversationId": id, "clientId": access_tests::new_id(), "text": text})).await;
    assert_eq!(sent["isError"], false, "{sent}");
    let read = s.tool(&pat, "conversation_get", json!({"conversationId": id})).await;
    assert!(read.to_string().contains(text), "{read}");
    let listed = s.tool(&pat, "messages_list", json!({"kind": "private"})).await;
    assert!(listed.to_string().contains(&id), "{listed}");
    let (_, tools) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await;
    assert!(!tools["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"].as_str().is_some_and(|n| n.starts_with("conversation") && n.contains("review"))));
}

/// 066 FR-047: changing a lesson through the assistant is the same code, record and channel rules.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lesson_is_moved_and_put_back_through_the_assistant() {
    let Some(s) = site().await else { return };
    let (_, keys, sunday, _) = access_tests::timetable::published_sidr_week(&s.db, 7).await;
    let director = s.api_session(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let (st, created) = s
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/mcp-tokens")
                .header("authorization", format!("Bearer {}", director.encode()))
                .header("content-type", "application/json")
                .body(Body::from(json!({ "membership_id": ids::MEMBERSHIP_SIDR_DIRECTOR, "label": "Director AI", "expires_in_days": 30 }).to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "create PAT: {created}");
    let pat = created["token"].as_str().unwrap().to_string();

    let (_, listed) = s.mcp(&pat, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await;
    let tools = listed["result"]["tools"].as_array().unwrap();
    for (name, read_only) in [
        ("timetable_week_get", true),
        ("lesson_change_options", true),
        ("lesson_change_preview", false),
        ("lesson_change_apply", false),
        ("lesson_changes_list", true),
        ("lesson_change_undo", false),
    ] {
        let t = tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed"));
        assert_eq!(t["annotations"]["readOnlyHint"], read_only, "{name}: {t}");
    }

    let lesson: Uuid = s.db.owner.query_one("SELECT id FROM sessions WHERE slot_key = $1 AND session_date = $2", &[&keys["first_sun"], &sunday]).await.unwrap().get(0);
    let week = s.tool(&pat, "timetable_week_get", json!({ "week": sunday.to_string() })).await;
    assert_eq!(week["isError"], false, "{week}");
    let mut change = json!({ "action": "move", "sessionId": lesson, "date": sunday.to_string(), "start": "12:00", "end": "13:00" });
    let preview = s.tool(&pat, "lesson_change_preview", change.clone()).await;
    assert_eq!(preview["isError"], false, "{preview}");
    change["clientId"] = json!(access_tests::new_id());
    change["scope"] = json!("weekly");
    change["notifyFamilies"] = json!("false");
    change["fingerprints"] = json!(preview["structuredContent"]["fingerprints"].to_string());
    let applied = s.tool(&pat, "lesson_change_apply", change).await;
    assert_eq!(applied["isError"], false, "{applied}");
    let id = applied["structuredContent"]["id"].as_str().unwrap().to_string();
    let recent = s.tool(&pat, "lesson_changes_list", json!({})).await;
    assert_eq!(recent["structuredContent"]["items"][0]["id"], id.as_str(), "{recent}");
    let undone = s.tool(&pat, "lesson_change_undo", json!({ "changeId": id, "clientId": access_tests::new_id() })).await;
    assert_eq!(undone["structuredContent"]["undone"], true, "{undone}");
    let channels: Vec<String> = s.db.owner.query("SELECT channel FROM timetable_changes ORDER BY created_at", &[]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(channels, ["mcp", "mcp"]);
}
