//! In-process Axum dispatcher from MCP tools/resources to `crate::api::routes()`.
//!
//! Every tool call executes through the exact same HTTP route, `Auth::begin` (RLS + live role and
//! permission re-check), `domain::can`, audit trail, and demo mailbox as the web and mobile apps.

use axum::body::{Body, to_bytes};
use axum::http::{Extensions, Request, StatusCode, header};
use serde_json::{Map, Value, json};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::Config;
use crate::auth::Token;
use crate::mcp::protocol::{HttpMethod, ResourceDef, ToolDef};

const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub struct DispatchOutcome {
    pub status: StatusCode,
    pub payload: Value,
    pub is_error: bool,
}

/// Dispatches a tool call in-process to `crate::api::routes()`.
pub async fn call_tool(
    tool: &ToolDef,
    arguments: Value,
    token: &Token,
    membership_id: Uuid,
    accept_language: Option<&str>,
    config: Config,
    extensions: Extensions,
) -> Result<DispatchOutcome, String> {
    let mut args = match arguments {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => return Err("tool arguments must be a JSON object".to_string()),
    };

    // 1. Interpolate path parameters.
    let mut resolved_path = format!("/api/v1/m/{membership_id}{}", tool.path);
    for &param in tool.path_params {
        let raw = args
            .remove(param)
            .ok_or_else(|| format!("missing required parameter `{param}`"))?;
        let text = scalar_to_string(&raw)
            .ok_or_else(|| format!("parameter `{param}` must be a string or number"))?;
        if text.is_empty() || text.contains('/') || text.contains("..") {
            return Err(format!("invalid path parameter `{param}`"));
        }
        let encoded: String = form_urlencoded::byte_serialize(text.as_bytes()).collect();
        resolved_path = resolved_path.replace(&format!("{{{param}}}"), &encoded);
    }

    // 2. Extract optional query parameters.
    let mut query_pairs: Vec<(String, String)> = Vec::new();
    for &param in tool.query_params {
        if let Some(val) = args.remove(param)
            && !val.is_null()
            && let Some(text) = scalar_to_string(&val)
        {
            query_pairs.push((param.to_string(), text));
        }
    }
    if !query_pairs.is_empty() {
        let mut ser = form_urlencoded::Serializer::new(String::new());
        for (k, v) in &query_pairs {
            ser.append_pair(k, v);
        }
        resolved_path.push('?');
        resolved_path.push_str(&ser.finish());
    }

    // 3. Build JSON body for write methods. Accepts either a nested `body` object or flat fields.
    let body = if tool.method.has_body() {
        let body_value = if args.len() == 1 && args.contains_key("body") {
            // A client that cannot send an object may send it as JSON text.
            match args.remove("body") {
                Some(Value::String(text)) => serde_json::from_str(&text).unwrap_or(Value::String(text)),
                other => other.unwrap_or(Value::Object(Map::new())),
            }
        } else {
            Value::Object(args)
        };
        let body_value = match body_value {
            Value::Object(mut fields) => {
                crate::mcp::body_types::coerce(tool.name, &mut fields);
                Value::Object(fields)
            }
            other => other,
        };
        Body::from(body_value.to_string())
    } else {
        Body::empty()
    };

    dispatch_raw(
        tool.method,
        &resolved_path,
        body,
        token,
        accept_language,
        config,
        extensions,
    )
    .await
}

/// Dispatches a read-only MCP resource in-process to `crate::api::routes()`.
pub async fn read_resource(
    resource: &ResourceDef,
    token: &Token,
    membership_id: Uuid,
    accept_language: Option<&str>,
    config: Config,
    extensions: Extensions,
) -> Result<DispatchOutcome, String> {
    let resolved_path = format!("/api/v1/m/{membership_id}{}", resource.path);
    dispatch_raw(
        HttpMethod::Get,
        &resolved_path,
        Body::empty(),
        token,
        accept_language,
        config,
        extensions,
    )
    .await
}

async fn dispatch_raw(
    method: HttpMethod,
    uri: &str,
    body: Body,
    token: &Token,
    accept_language: Option<&str>,
    config: Config,
    extensions: Extensions,
) -> Result<DispatchOutcome, String> {
    let mut builder = Request::builder()
        .method(method.into_method())
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {}", token.encode()));
    if method.has_body() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(lang) = accept_language {
        builder = builder.header(header::ACCEPT_LANGUAGE, lang);
    }
    let mut req = builder
        .body(body)
        .map_err(|e| format!("failed to construct internal request: {e}"))?;
    *req.extensions_mut() = extensions;

    let router = crate::api::routes().with_state(config);
    let resp = router
        .oneshot(req)
        .await
        .map_err(|e| format!("internal dispatch failed: {e}"))?;
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), MAX_RESPONSE_BYTES)
        .await
        .map_err(|e| format!("failed to read internal response: {e}"))?;

    let payload = if bytes.is_empty() {
        json!({ "ok": status.is_success(), "status": status.as_u16() })
    } else {
        serde_json::from_slice::<Value>(&bytes).unwrap_or_else(|_| {
            json!({
                "status": status.as_u16(),
                "text": String::from_utf8_lossy(&bytes),
            })
        })
    };

    Ok(DispatchOutcome {
        status,
        payload,
        is_error: !status.is_success(),
    })
}

fn scalar_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
