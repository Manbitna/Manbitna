//! Cloudflare Durable Object `SchoolLive` (hibernating WebSockets) and Worker live adapter
//! (feature 031, contracts/live.md, FR-009–010).
//!
//! One Durable Object per environment and school. Only the authenticated Worker derives object names
//! and opaque HMAC tags; clients never pass routing headers or receive payload data over WebSockets.

use std::sync::Arc;

use app::conversations::live::{
    FRAME_READY, FRAME_REFRESH, LIVE_SUBPROTOCOL, LiveHandle, LiveNotifier, MAX_WAKE_TAGS,
    SOCKET_LEASE_MS, membership_tag, school_object_name, session_tag,
};
use app::http::BoxFuture;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use worker::send::{SendFuture, SendWrapper};
use worker::{
    DurableObject, Env, Headers, Method, Request, RequestInit, Response, Result, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, durable_object,
};

pub const BINDING: &str = "CHAT_LIVE";

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SocketAttachment {
    exp_ms: u64,
    m_tag: String,
    s_tag: String,
}

#[derive(Deserialize, Serialize)]
struct WakeBody {
    tags: Vec<String>,
}

#[durable_object]
pub struct SchoolLive {
    state: State,
    _env: Env,
}

impl DurableObject for SchoolLive {
    fn new(state: State, env: Env) -> Self {
        Self { state, _env: env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let path = req.path();
        match path.as_str() {
            "/internal/connect" => self.handle_connect(req),
            "/internal/wake" => {
                let body: WakeBody = req.json().await?;
                self.handle_wake(&body.tags);
                Response::empty()
            }
            "/internal/invalidate" => {
                let body: WakeBody = req.json().await?;
                self.handle_invalidate(&body.tags);
                Response::empty()
            }
            _ => Response::error("not found", 404),
        }
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> Result<()> {
        // Wire contract (contracts/live.md): no client application frames; close with 1008.
        let _ = ws.close(Some(1008), Some("unexpected client frame"));
        Ok(())
    }

    async fn websocket_close(
        &self,
        ws: WebSocket,
        code: usize,
        reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        let _ = ws.close(Some(code as u16), Some(&reason));
        Ok(())
    }
}

impl SchoolLive {
    fn handle_connect(&self, req: Request) -> Result<Response> {
        let headers = req.headers();
        let Some(m_tag) = headers.get("x-mb-m-tag")? else {
            return Response::error("missing tag", 400);
        };
        let Some(s_tag) = headers.get("x-mb-s-tag")? else {
            return Response::error("missing session tag", 400);
        };
        let exp_ms: u64 = headers
            .get("x-mb-exp-ms")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let now_ms = crate::runtime::now_ms();
        if exp_ms <= now_ms {
            return Response::error("expired lease", 401);
        }

        let pair = WebSocketPair::new()?;
        let server = pair.server;
        let client = pair.client;
        let tags = [m_tag.as_str(), s_tag.as_str()];
        self.state.accept_websocket_with_tags(&server, &tags);
        let meta = SocketAttachment {
            exp_ms,
            m_tag,
            s_tag,
        };
        if server.serialize_attachment(&meta).is_err() {
            let _ = server.close(Some(1011), Some("attachment error"));
            return Response::error("attachment failed", 500);
        }
        let _ = server.send_with_str(FRAME_READY);

        let resp_headers = Headers::new();
        let _ = resp_headers.set("sec-websocket-protocol", LIVE_SUBPROTOCOL);
        Response::from_websocket(client).map(|r| r.with_headers(resp_headers))
    }

    fn handle_wake(&self, tags: &[String]) {
        let now_ms = crate::runtime::now_ms();
        for tag in tags.iter().take(MAX_WAKE_TAGS) {
            for ws in self.state.get_websockets_with_tag(tag) {
                match ws.deserialize_attachment::<SocketAttachment>() {
                    Ok(Some(meta)) if meta.exp_ms > now_ms && meta.m_tag == *tag => {
                        let _ = ws.send_with_str(FRAME_REFRESH);
                    }
                    _ => {
                        let _ = ws.close(Some(4401), Some("lease expired"));
                    }
                }
            }
        }
    }

    fn handle_invalidate(&self, tags: &[String]) {
        for tag in tags.iter().take(MAX_WAKE_TAGS) {
            for ws in self.state.get_websockets_with_tag(tag) {
                let _ = ws.close(Some(4401), Some("session invalidated"));
            }
        }
    }
}

/// Worker implementation of `app::conversations::LiveNotifier` backed by `CHAT_LIVE`.
pub struct WorkerLiveNotifier {
    env: SendWrapper<Env>,
    enabled: bool,
    secret: String,
    environment: String,
}

impl WorkerLiveNotifier {
    pub fn handle(env: &Env) -> LiveHandle {
        let enabled = env
            .var("CONVERSATIONS_LIVE_ENABLED")
            .ok()
            .is_some_and(|v| v.to_string() == "true")
            && env.durable_object(BINDING).is_ok();
        let secret = env
            .secret("OTP_PEPPER")
            .or_else(|_| env.var("OTP_PEPPER"))
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "dev-conversations-secret".to_string());
        let environment = env
            .var("ENVIRONMENT")
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "dev".to_string());
        LiveHandle(Arc::new(Self {
            env: SendWrapper::new(env.clone()),
            enabled,
            secret,
            environment,
        }))
    }

    async fn post_internal(&self, school_id: Uuid, path: &str, tags: &[String]) {
        if !self.enabled || tags.is_empty() {
            return;
        }
        let Ok(ns) = self.env.0.durable_object(BINDING) else {
            return;
        };
        let obj_name = school_object_name(&self.secret, &self.environment, school_id);
        let Ok(stub) = ns.get_by_name(&obj_name) else {
            return;
        };
        let Ok(body) = serde_json::to_string(&WakeBody {
            tags: tags.iter().take(MAX_WAKE_TAGS).cloned().collect(),
        }) else {
            return;
        };
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        if let Ok(req) =
            Request::new_with_init(&format!("https://school-live.internal{path}"), &init)
        {
            app::obs::subrequest();
            let _ = stub.fetch_with_request(req).await;
        }
    }
}

impl LiveNotifier for WorkerLiveNotifier {
    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn wake_memberships<'a>(
        &'a self,
        school_id: Uuid,
        membership_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        let tags = membership_tags.to_vec();
        Box::pin(SendFuture::new(async move {
            self.post_internal(school_id, "/internal/wake", &tags).await;
        }))
    }

    fn invalidate_sessions<'a>(
        &'a self,
        school_id: Uuid,
        session_tags: &'a [String],
    ) -> BoxFuture<'a, ()> {
        let tags = session_tags.to_vec();
        Box::pin(SendFuture::new(async move {
            self.post_internal(school_id, "/internal/invalidate", &tags)
                .await;
        }))
    }
}

/// Forward an authenticated WebSocket upgrade to the school's `SchoolLive` Durable Object.
/// Strips client routing headers and attaches server-derived opaque HMAC tags.
#[allow(dead_code)]
pub async fn forward_upgrade(
    env: &Env,
    school_id: Uuid,
    membership_id: Uuid,
    session_id: Uuid,
) -> Result<Response> {
    let secret = env
        .secret("OTP_PEPPER")
        .or_else(|_| env.var("OTP_PEPPER"))
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "dev-conversations-secret".to_string());
    let environment = env
        .var("ENVIRONMENT")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "dev".to_string());
    let ns = env.durable_object(BINDING)?;
    let obj_name = school_object_name(&secret, &environment, school_id);
    let stub = ns.get_by_name(&obj_name)?;

    let headers = Headers::new();
    headers.set("upgrade", "websocket")?;
    headers.set("sec-websocket-protocol", LIVE_SUBPROTOCOL)?;
    headers.set(
        "x-mb-m-tag",
        &membership_tag(&secret, school_id, membership_id),
    )?;
    headers.set("x-mb-s-tag", &session_tag(&secret, school_id, session_id))?;
    let exp_ms = crate::runtime::now_ms().saturating_add(SOCKET_LEASE_MS);
    headers.set("x-mb-exp-ms", &exp_ms.to_string())?;

    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    let req = Request::new_with_init("https://school-live.internal/internal/connect", &init)?;
    stub.fetch_with_request(req).await
}
