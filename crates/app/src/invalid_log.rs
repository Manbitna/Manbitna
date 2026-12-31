//! The detail of a refused request (feature 032 FR-040): for a 422, what was sent and what was shown
//! back. The only log entry that holds what people typed (constitution, Observability); credentials
//! are replaced before it is written.

use axum::body::{Body, Bytes, HttpBody, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::http::RequestId;
use crate::multipart;
use crate::obs::{Entry, Logger, RequestFacts, RouteTemplate};

/// axum's default body limit. A body declared larger, or of unknown size, is left to its handler.
const MAX_BODY: u64 = 2 * 1024 * 1024;
const MAX_CHARS: usize = 2_000;
const MAX_PART: usize = 32 * 1024;
const REDACTED: &str = "[redacted]";

pub async fn layer(request: Request, next: Next) -> Response {
    let Some(log) = request.extensions().get::<Logger>().cloned() else {
        return next.run(request).await;
    };
    let method = request.method().clone();
    let uri = request.uri().clone();
    let headers = request.headers().clone();
    let id = request.extensions().get::<RequestId>().map_or_else(Uuid::nil, |id| id.0);
    let facts = request.extensions().get::<RequestFacts>().cloned().unwrap_or_default();
    let Ok((request, sent)) = copy_body(request).await else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let response = next.run(request).await;
    if response.status() != StatusCode::UNPROCESSABLE_ENTITY {
        return response;
    }
    let route = response.extensions().get::<RouteTemplate>().cloned().or_else(|| facts.route());
    let (parts, body) = response.into_parts();
    // Our own answers are already in memory.
    let answer = to_bytes(body, usize::MAX).await.unwrap_or_default();

    let mut entry = Entry::invalid(id)
        .maybe_school(facts.school())
        .method(method.as_str())
        .route(&route.unwrap_or_else(RouteTemplate::unmatched))
        .detail("path", json!(safe_path(uri.path())))
        .detail("query", capped(fields(pairs(uri.query().unwrap_or_default().as_bytes()))))
        .detail("headers", capped(header_values(&headers)))
        .detail("body", if holds_health(uri.path()) { json!(REDACTED) } else { capped(sent.map_or_else(|| json!("[not copied]"), |sent| sent_body(&headers, &sent))) })
        .detail("answer", capped(shown(&parts.headers, &answer)));
    if let Some((person, membership, role)) = facts.actor() {
        entry = entry
            .detail("person", json!(person))
            .detail("membership", json!(membership))
            .detail("role", json!(role));
    }
    log.emit(&entry);

    Response::from_parts(parts, Body::from(answer))
}

/// The handler reads its body once, so a copy is taken first; `Bytes` are reference counted, and the
/// handler gets the same ones. Reads carry no body worth copying.
async fn copy_body(request: Request) -> Result<(Request, Option<Bytes>), ()> {
    if matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok((request, Some(Bytes::new())));
    }
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .or_else(|| request.body().size_hint().upper());
    if declared.is_none_or(|size| size > MAX_BODY) {
        return Ok((request, None));
    }
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, MAX_BODY as usize).await.map_err(|_| ())?;
    Ok((Request::from_parts(parts, Body::from(bytes.clone())), Some(bytes)))
}

/// Whether a field or header of this name holds a credential.
fn secret(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(name.as_str(), "code" | "otp" | "auth" | "p256dh" | "endpoint" | "keys" | "ticket" | "grant")
        || ["token", "secret", "password", "verifier", "cookie", "authorization", "assertion", "jwt", "signature", "apikey", "api-key", "api_key"].iter().any(|word| name.contains(word))
}

/// Whether what is sent to this path may say why a child is absent (059 FR-013): `…/absence-notices…` in the API,
/// `…/child/{id}/absences…` on the web, or any tool call of the assistant (only one too large is refused with a 422).
fn holds_health(path: &str) -> bool {
    path.ends_with("/mcp")
        || path.contains("/absence-notices") || path.split_once("/child/").is_some_and(|(_, rest)| rest.contains("/absences"))
}

/// A path without the tokens some of them carry (`/i/{token}`, `/inbox/open/{token}`).
fn safe_path(path: &str) -> String {
    let mut previous = "";
    path.split('/')
        .map(|segment| {
            let token = matches!(previous, "i" | "open" | "p") && !segment.is_empty();
            previous = segment;
            if token { REDACTED } else { segment }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_CHARS).collect()
}

/// Keeps one part of the entry within the log's line limit.
fn capped(value: Value) -> Value {
    let text = value.to_string();
    if text.len() <= MAX_PART {
        return value;
    }
    let end = (0..=MAX_PART).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
    json!({"cut_from_bytes": text.len(), "head": &text[..end]})
}

fn pairs(encoded: &[u8]) -> impl Iterator<Item = (String, Value)> + '_ {
    form_urlencoded::parse(encoded).map(|(name, value)| (name.into_owned(), json!(cut(&value))))
}

/// Named values as an object; a name sent more than once holds a list.
fn fields(pairs: impl Iterator<Item = (String, Value)>) -> Value {
    let mut map = Map::new();
    for (name, value) in pairs {
        let value = if secret(&name) { json!(REDACTED) } else { value };
        match map.get_mut(&name) {
            None => drop(map.insert(name, value)),
            Some(Value::Array(list)) => list.push(value),
            Some(first) => *first = Value::Array(vec![first.take(), value]),
        }
    }
    Value::Object(map)
}

fn header_values(headers: &HeaderMap) -> Value {
    fields(headers.iter().filter(|(name, _)| !matches!(name.as_str(), "cookie" | "authorization" | "proxy-authorization")).map(
        |(name, value)| {
            let value = String::from_utf8_lossy(value.as_bytes());
            // Addresses of the page the request came from can carry the same tokens as a path.
            let value = match name.as_str() {
                "referer" | "hx-current-url" => {
                    let (path, query) = value.split_once('?').unwrap_or((&value, ""));
                    json!({"path": cut(&safe_path(path)), "query": fields(pairs(query.as_bytes()))})
                }
                _ => json!(cut(&value)),
            };
            (name.as_str().to_owned(), value)
        },
    ))
}

fn content_type(headers: &HeaderMap) -> &str {
    headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default()
}

/// A JSON body with its credentials replaced and its strings cut.
fn redacted(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(name, value)| {
                    let value = if secret(&name) { json!(REDACTED) } else { redacted(value) };
                    (name, value)
                })
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.into_iter().map(redacted).collect()),
        Value::String(text) => json!(cut(&text)),
        other => other,
    }
}

fn sent_body(headers: &HeaderMap, body: &[u8]) -> Value {
    let kind = content_type(headers);
    let unread = || json!({"bytes": body.len()});
    match kind.split(';').next().unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "application/x-www-form-urlencoded" => fields(pairs(body)),
        "multipart/form-data" => multipart::boundary(kind).and_then(|b| multipart::parse(&b, body)).map_or_else(unread, |parts| {
            fields(parts.into_iter().map(|part| {
                let value = match part.filename {
                    Some(file) => json!({"file": cut(&file), "type": part.content_type, "bytes": part.data.len()}),
                    None => json!(cut(&String::from_utf8_lossy(&part.data))),
                };
                (part.name, value)
            }))
        }),
        _ => serde_json::from_slice(body).map_or_else(|_| unread(), redacted),
    }
}

/// What the person or app was told: the problem document, or the messages the page showed.
fn shown(headers: &HeaderMap, body: &[u8]) -> Value {
    if content_type(headers).contains("json") {
        // Here `code` is the problem's name, so nothing is replaced.
        return serde_json::from_slice(body).unwrap_or(Value::Null);
    }
    page_messages(&String::from_utf8_lossy(body))
}

/// The `{id, message}` of each error element of a page. Reading the rendered page covers every form's
/// own error type at once.
fn page_messages(html: &str) -> Value {
    // The page's reusable `<template>`s hold messages nobody was shown.
    let mut page = String::new();
    let mut rest = html;
    while let Some(start) = rest.find("<template") {
        page.push_str(&rest[..start]);
        rest = rest[start..].find("</template>").map_or("", |end| &rest[start + end + "</template>".len()..]);
    }
    page.push_str(rest);

    let mut found = Vec::new();
    let mut seen = 0;
    for (at, _) in page.match_indices('<') {
        let Some(length) = page[at..].find('>') else { break };
        let tag = &page[at + 1..at + length];
        let marked = tag.contains("data-kind=\"error\"") || tag.contains("data-report-problem");
        if !marked || at < seen || tag.split_ascii_whitespace().any(|word| word == "hidden") {
            continue;
        }
        let name = tag.split_ascii_whitespace().next().unwrap_or_default();
        let inner = &page[at + length + 1..];
        let end = inner.find(&format!("</{name}>")).unwrap_or(inner.len());
        // An element inside this one is part of the same message.
        seen = at + length + 1 + end;
        let message = cut(&text_of(&inner[..end]));
        if !message.is_empty() {
            let id = tag.split_once(" id=\"").and_then(|(_, rest)| rest.split('"').next());
            found.push(json!({"id": id, "message": message}));
        }
    }
    Value::Array(found)
}

/// The text between tags, on one line.
fn text_of(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obs::{Environment, Level, MemorySink};
    use axum::Router;
    use axum::routing::post;
    use std::sync::Arc;
    use tower::ServiceExt;

    const PAGE: &str = r#"<template id="form-failure"><p class="banner" data-kind="error">never shown</p></template>
<p class="fmsg" id="name_ar-error" data-kind="error"><svg></svg><span>الاسم مطلوب</span></p>
<p class="fmsg" id="file-error" data-kind="error" hidden><span></span></p>"#;

    async fn refuse(status: StatusCode, content_type: &str, body: &str) -> (Vec<String>, String) {
        let sink = MemorySink::new();
        let log = Logger::new(Arc::new(sink.clone()), Level::Info, Environment::Dev, "abc1234");
        let router = Router::new()
            .route("/i/{token}", post(move |sent: Bytes| async move {
                (status, [(header::CONTENT_TYPE, "text/html")], format!("{PAGE}<!--{}-->", sent.len()))
            }))
            .layer(axum::middleware::from_fn(layer));
        let request = Request::post("/i/marker-token?q=marker-query&token=marker-token")
            .header("content-type", content_type)
            .header("cookie", "session=marker-cookie")
            .header("authorization", "Bearer marker-bearer")
            .header("referer", "https://example.test/inbox/open/marker-token?x=1")
            .extension(log)
            .body(Body::from(body.to_owned()))
            .unwrap();
        let response = router.oneshot(request).await.unwrap();
        let answer = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (sink.lines(), String::from_utf8(answer.to_vec()).unwrap())
    }

    const FORM: &str = "name_ar=marker-name&phone=0555000000&phone=0666000000&code=marker-code&ticket=marker-ticket&grant=marker-grant&password=marker-password&auth=marker-push";

    #[tokio::test]
    async fn a_refused_form_is_logged_with_its_values_and_without_credentials() {
        let (lines, answer) = refuse(StatusCode::UNPROCESSABLE_ENTITY, "application/x-www-form-urlencoded", FORM).await;
        // The handler read the same body, and the person gets the same answer.
        assert!(answer.ends_with(&format!("<!--{}-->", FORM.len())));
        assert_eq!(lines.len(), 1);
        let entry: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(entry["ev"], "invalid");
        assert_eq!(entry["body"]["name_ar"], "marker-name");
        assert_eq!(entry["body"]["phone"], json!(["0555000000", "0666000000"]));
        assert_eq!(entry["query"]["q"], "marker-query");
        assert_eq!(entry["path"], "/i/[redacted]");
        assert_eq!(entry["answer"], json!([{"id": "name_ar-error", "message": "الاسم مطلوب"}]));
        for credential in ["marker-token", "marker-code", "marker-ticket", "marker-grant", "marker-password", "marker-push", "marker-cookie", "marker-bearer"] {
            assert!(!lines[0].contains(credential), "{credential}: {}", lines[0]);
        }
    }

    #[tokio::test]
    async fn multipart_and_json_bodies_are_read_and_files_are_only_described() {
        let multipart = "--b\r\nContent-Disposition: form-data; name=\"name_ar\"\r\n\r\nmarker-name\r\n--b\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\nmarker-bytes\r\n--b--\r\n";
        let (lines, _) = refuse(StatusCode::UNPROCESSABLE_ENTITY, "multipart/form-data; boundary=b", multipart).await;
        let entry: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(entry["body"]["name_ar"], "marker-name");
        assert_eq!(entry["body"]["photo"], json!({"file": "a.png", "type": "image/png", "bytes": 12}));
        assert!(!lines[0].contains("marker-bytes"));

        let (lines, _) = refuse(StatusCode::UNPROCESSABLE_ENTITY, "application/json", r#"{"note":"marker-note","refreshToken":"marker-refresh"}"#).await;
        let entry: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(entry["body"], json!({"note": "marker-note", "refreshToken": REDACTED}));
    }

    #[tokio::test]
    async fn no_other_status_writes_the_entry() {
        for status in [StatusCode::OK, StatusCode::BAD_REQUEST, StatusCode::CONFLICT, StatusCode::INTERNAL_SERVER_ERROR] {
            let (lines, _) = refuse(status, "application/x-www-form-urlencoded", FORM).await;
            assert!(lines.is_empty(), "{status}");
        }
    }

    #[test]
    fn a_reported_absence_is_logged_without_its_body() {
        for path in ["/api/v1/m/1/children/2/absence-notices", "/api/v1/m/1/absence-notices/3/cancel", "/s/x/guardian/child/2/absences", "/director/child/2/absences/3", "/mcp", "/s/x/mcp"] {
            assert!(holds_health(path), "{path}");
        }
        for path in ["/api/v1/m/1/absences", "/teacher/absences", "/guardian/child/2/attendance"] {
            assert!(!holds_health(path), "{path}");
        }
    }

    #[test]
    fn a_long_body_is_cut_to_the_line_limit() {
        let value = capped(json!(vec!["x".repeat(1_000); 100]));
        assert!(value["head"].as_str().unwrap().len() <= MAX_PART);
    }
}
