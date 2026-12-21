//! MCP 2025-03-26 JSON-RPC 2.0 protocol types and declarative tool/resource definitions.

use axum::http::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "manbitna";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// JSON-RPC 2.0 standard error codes.
pub const ERR_PARSE: i32 = -32700;
pub const ERR_INVALID_REQUEST: i32 = -32600;
pub const ERR_METHOD_NOT_FOUND: i32 = -32601;
pub const ERR_INVALID_PARAMS: i32 = -32602;
pub const ERR_INTERNAL: i32 = -32603;

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl JsonRpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self { jsonrpc: "2.0", id, result: Some(result), error: None }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError { code, message: message.into(), data }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl HttpMethod {
    pub fn into_method(self) -> Method {
        match self {
            HttpMethod::Get => Method::GET,
            HttpMethod::Post => Method::POST,
            HttpMethod::Put => Method::PUT,
            HttpMethod::Patch => Method::PATCH,
            HttpMethod::Delete => Method::DELETE,
        }
    }

    pub fn has_body(self) -> bool {
        matches!(self, HttpMethod::Post | HttpMethod::Put | HttpMethod::Patch)
    }
}

/// Declarative definition of one director MCP tool mapped to an internal `/api/v1/m/{m}` route.
#[derive(Clone, Copy, Debug)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub method: HttpMethod,
    /// Path after `/api/v1/m/{membershipId}` (e.g. `"/students/{studentId}"`).
    pub path: &'static str,
    /// Required path parameter names matching `{name}` placeholders in `path`.
    pub path_params: &'static [&'static str],
    /// Optional query string parameter names (serialized as string query params).
    pub query_params: &'static [&'static str],
    /// MCP safety annotations.
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
}

impl ToolDef {
    pub fn to_mcp_json(&self) -> Value {
        let mut props = Map::new();
        let mut required = Vec::new();
        for &p in self.path_params {
            props.insert(p.to_string(), json!({ "type": "string" }));
            required.push(Value::String(p.to_string()));
        }
        for &q in self.query_params {
            props.insert(q.to_string(), json!({ "type": "string" }));
        }
        if self.method.has_body() {
            props.extend(crate::mcp::body_types::schema_properties(self.name));
        }
        if matches!(self.name, "notification_center_mark_read" | "notification_center_mark_all_read") {
            props.insert("commandKey".into(), json!({"type": "string", "format": "uuid"}));
            required.push(Value::String("commandKey".into()));
        }
        let mut schema = Map::new();
        schema.insert("type".to_string(), Value::String("object".to_string()));
        schema.insert("properties".to_string(), Value::Object(props));
        if !required.is_empty() {
            schema.insert("required".to_string(), Value::Array(required));
        }
        schema.insert("additionalProperties".to_string(), Value::Bool(self.method.has_body()));

        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": Value::Object(schema),
            "annotations": {
                "readOnlyHint": self.read_only,
                "destructiveHint": self.destructive,
                "idempotentHint": self.idempotent,
                "openWorldHint": false,
            }
        })
    }
}

/// Declarative definition of a read-only MCP resource.
#[derive(Clone, Copy, Debug)]
pub struct ResourceDef {
    pub uri: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// GET path after `/api/v1/m/{membershipId}`.
    pub path: &'static str,
}

impl ResourceDef {
    pub fn to_mcp_json(&self) -> Value {
        json!({
            "uri": self.uri,
            "name": self.name,
            "description": self.description,
            "mimeType": "application/json",
        })
    }
}
