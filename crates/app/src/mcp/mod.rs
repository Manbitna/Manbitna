//! Remote hosted Model Context Protocol (MCP) Streamable HTTP server for Manbitna (feature 026).
//!
//! Endpoint: `POST /mcp` (stateless Streamable HTTP, MCP `2025-03-26`, JSON-RPC 2.0).
//! Authenticated via a revocable Personal Access Token (`client = 'mcp'`) bound to a single
//! active director membership in a single school. Every tool call dispatches in-process to
//! `crate::api::routes()`, enforcing Postgres RLS, live permission grants, immutable history,
//! audit logging, and demo mailbox isolation.

pub mod catalog;
pub mod dispatch;
pub mod protocol;

use axum::Router;
use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Value, json};

use crate::Config;
use crate::auth::Token;
use crate::http::{Db, Problem, ProblemCode, Surface, translator_for};
use crate::mcp::protocol::{
    ERR_INTERNAL, ERR_INVALID_PARAMS, ERR_INVALID_REQUEST, ERR_METHOD_NOT_FOUND, ERR_PARSE,
    JsonRpcRequest, JsonRpcResponse, PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION,
};
use crate::school_host::SchoolHost;

const MAX_REQUEST_BYTES: usize = 1024 * 1024;

pub fn routes() -> Router<Config> {
    Router::new().route(
        "/mcp",
        post(handle_post)
            .get(method_not_allowed)
            .delete(method_not_allowed),
    )
}

async fn method_not_allowed(headers: HeaderMap) -> Response {
    let mut resp = Problem::new(
        ProblemCode::NotFound,
        Surface::Api,
        translator_for(&headers),
    )
    .into_response();
    *resp.status_mut() = StatusCode::METHOD_NOT_ALLOWED;
    resp.headers_mut()
        .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
    resp
}

fn bearer_token(headers: &HeaderMap) -> Option<Token> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, tok) = raw.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| Token::parse(tok))?
}

fn json_rpc_reply(resp: &JsonRpcResponse) -> Response {
    let mut out = (
        StatusCode::OK,
        serde_json::to_string(resp).unwrap_or_default(),
    )
        .into_response();
    out.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    out.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    out
}

async fn handle_post(State(config): State<Config>, req: Request) -> Result<Response, Problem> {
    let (parts, body) = req.into_parts();
    let tr = translator_for(&parts.headers);
    let api_problem = |code| Problem::new(code, Surface::Api, tr);

    let token =
        bearer_token(&parts.headers).ok_or_else(|| api_problem(ProblemCode::Unauthenticated))?;
    let db = parts
        .extensions
        .get::<Db>()
        .cloned()
        .ok_or_else(|| api_problem(ProblemCode::Internal))?;

    // Resolve the PAT and drop the DB lease immediately so Db::single on Cloudflare Workers
    // can hand the same Hyperdrive connection to the dispatched API handler.
    let resolved = {
        let conn = db
            .lease()
            .await
            .map_err(|_| api_problem(ProblemCode::Internal))?;
        db::mcp::resolve_token(&*conn, &token.hash())
            .await
            .map_err(|_| api_problem(ProblemCode::Internal))?
    }
    .ok_or_else(|| api_problem(ProblemCode::Unauthenticated))?;

    if let Some(host) = parts.extensions.get::<SchoolHost>()
        && host.slug() != resolved.school_slug
    {
        return Err(api_problem(ProblemCode::Forbidden));
    }

    let bytes = to_bytes(body, MAX_REQUEST_BYTES)
        .await
        .map_err(|_| api_problem(ProblemCode::ValidationFailed))?;

    let rpc: JsonRpcRequest = match serde_json::from_slice(&bytes) {
        Ok(r) => r,
        Err(e) => {
            return Ok(json_rpc_reply(&JsonRpcResponse::err(
                Value::Null,
                ERR_PARSE,
                format!("Parse error: {e}"),
                None,
            )));
        }
    };

    if rpc.jsonrpc != "2.0" {
        return Ok(json_rpc_reply(&JsonRpcResponse::err(
            rpc.id.unwrap_or(Value::Null),
            ERR_INVALID_REQUEST,
            "Invalid Request: jsonrpc must be \"2.0\"",
            None,
        )));
    }

    // Notifications (no `id`) receive 202 Accepted with empty body per Streamable HTTP spec.
    let Some(id) = rpc.id else {
        return Ok(StatusCode::ACCEPTED.into_response());
    };

    let accept_language = parts
        .headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    let reply = match rpc.method.as_str() {
        "initialize" => JsonRpcResponse::ok(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                },
                "serverInfo": {
                    "name": SERVER_NAME,
                    "version": SERVER_VERSION,
                },
                "instructions": "Manbitna Director MCP server. Scoped to a single school director membership. All monetary amounts are exact integer minor units; Arabic-tolerant search is supported.",
            }),
        ),
        "ping" => JsonRpcResponse::ok(id, json!({})),
        "tools/list" => {
            let tools: Vec<Value> = catalog::TOOLS.iter().map(|t| t.to_mcp_json()).collect();
            JsonRpcResponse::ok(id, json!({ "tools": tools }))
        }
        "tools/call" => {
            let Some(name) = rpc.params.get("name").and_then(Value::as_str) else {
                return Ok(json_rpc_reply(&JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    "missing tool `name`",
                    None,
                )));
            };
            let Some(tool) = catalog::find_tool(name) else {
                return Ok(json_rpc_reply(&JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    format!("unknown tool `{name}`"),
                    None,
                )));
            };
            let arguments = rpc
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match dispatch::call_tool(
                tool,
                arguments,
                &token,
                resolved.membership_id,
                accept_language.as_deref(),
                config,
                parts.extensions,
            )
            .await
            {
                Ok(outcome) => {
                    let text = serde_json::to_string_pretty(&outcome.payload)
                        .unwrap_or_else(|_| outcome.payload.to_string());
                    JsonRpcResponse::ok(
                        id,
                        json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": outcome.payload,
                            "isError": outcome.is_error,
                        }),
                    )
                }
                Err(msg) => JsonRpcResponse::err(id, ERR_INVALID_PARAMS, msg, None),
            }
        }
        "resources/list" => {
            let resources: Vec<Value> =
                catalog::RESOURCES.iter().map(|r| r.to_mcp_json()).collect();
            JsonRpcResponse::ok(id, json!({ "resources": resources }))
        }
        "resources/read" => {
            let Some(uri) = rpc.params.get("uri").and_then(Value::as_str) else {
                return Ok(json_rpc_reply(&JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    "missing resource `uri`",
                    None,
                )));
            };
            let Some(resource) = catalog::find_resource(uri) else {
                return Ok(json_rpc_reply(&JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    format!("unknown resource `{uri}`"),
                    None,
                )));
            };
            match dispatch::read_resource(
                resource,
                &token,
                resolved.membership_id,
                accept_language.as_deref(),
                config,
                parts.extensions,
            )
            .await
            {
                Ok(outcome) if !outcome.is_error => {
                    let text = serde_json::to_string_pretty(&outcome.payload)
                        .unwrap_or_else(|_| outcome.payload.to_string());
                    JsonRpcResponse::ok(
                        id,
                        json!({
                            "contents": [{
                                "uri": resource.uri,
                                "mimeType": "application/json",
                                "text": text,
                            }]
                        }),
                    )
                }
                Ok(outcome) => JsonRpcResponse::err(
                    id,
                    ERR_INTERNAL,
                    format!(
                        "resource read failed with status {}",
                        outcome.status.as_u16()
                    ),
                    Some(outcome.payload),
                ),
                Err(msg) => JsonRpcResponse::err(id, ERR_INTERNAL, msg, None),
            }
        }
        other => JsonRpcResponse::err(
            id,
            ERR_METHOD_NOT_FOUND,
            format!("method not found: `{other}`"),
            None,
        ),
    };

    Ok(json_rpc_reply(&reply))
}
