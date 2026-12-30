use std::collections::HashMap;
use axum::{Extension, Router, extract::{Path, Query}, http::{HeaderMap, StatusCode}, response::Response, routing::{get, post}};
use db::notification_center as center;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{Config, auth::Auth, http::{Db, Problem, ProblemCode}, notification_center as view};
use super::reply;

const BASE: &str = "/api/v1/m/{membershipId}/notifications";

pub fn routes() -> Router<Config> {
    Router::new()
        .route(BASE, get(list))
        .route(&format!("{BASE}/print"), post(print_list))
        .route(&format!("{BASE}/read-all"), post(read_all))
        .route(&format!("{BASE}/{{alertId}}/open"), post(open))
        .route(&format!("{BASE}/{{alertId}}/read"), post(read))
}

fn command(auth: &Auth, headers: &HeaderMap) -> Result<Uuid, Problem> {
    headers.get("idempotency-key").and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

fn office(auth: &Auth, request: &db::context::Request<'_>) -> Result<(), Problem> {
    if request.actor.role.is_office() {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn list(
    auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let filter = center::Filter::parse(query.get("filter").map(String::as_str).unwrap_or("all"))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let cursor = query.get("cursor").map(|value| {
        view::parse_cursor(filter, value).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
    }).transpose()?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let tr = crate::page::translator_for_actor(&request.actor);
    let entries = center::page(&request, filter, cursor).await.map_err(|e| auth.internal(e))?;
    let badge = center::badge(&request).await.map_err(|e| auth.internal(e))?;
    let actor = request.actor.clone();
    request.commit().await.map_err(|e| auth.internal(e))?;
    let next = (entries.len() > 25).then(|| view::cursor(filter, entries[24].id));
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let items: Vec<_> = entries.into_iter().take(25).map(|entry| json!({
        "id": entry.id, "kind": entry.kind.code(), "title": tr.t(view::title(entry.kind)),
        "subject": Some(view::subject(&entry, &fmt)).filter(|s| !s.is_empty()),
        "occurredAt": entry.occurred_at.to_rfc3339(), "unread": entry.unread, "needsFollowUp": entry.pending,
        "urgent": matches!(entry.kind, center::Kind::PresenceEscalation),
    })).collect();
    let mut page = json!({"items":items, "unreadBadge": badge});
    if let Some(next) = next {
        page["nextCursor"] = Value::String(next);
    }
    Ok(reply(StatusCode::OK, &page))
}

async fn update_one(
    auth: Auth, db: Db, params: HashMap<String, String>, headers: HeaderMap, resolve: bool, mcp: bool,
) -> Result<Response, Problem> {
    let key = command(&auth, &headers)?;
    let id = params.get("alertId").and_then(|value| value.parse().ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let operation = if resolve { center::ReadOperation::Open } else { center::ReadOperation::Mark };
    let (entry, changed) = center::read(&request, id, key, operation).await.map_err(|e| crate::inbox::problem(&auth, e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if mcp && changed {
        audit_read(&request, &auth, "notification_center.read", id).await?;
    }
    let badge = center::badge(&request).await.map_err(|e| auth.internal(e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;
    let mut response = json!({"unreadBadge": badge});
    if resolve {
        let (screen, id) = view::destination(&entry);
        let mut target = json!({"screen":screen});
        if let Some(id) = id {
            target["recordId"] = json!(id);
        }
        if let Some(day) = view::desk_day(&entry) {
            target["date"] = json!(day.to_string());
        }
        response["target"] = target;
    }
    Ok(reply(StatusCode::OK, &response))
}

async fn open(
    auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>, headers: HeaderMap,
) -> Result<Response, Problem> {
    update_one(auth, db, params, headers, true, false).await
}

async fn read(
    auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>, headers: HeaderMap,
    mcp: Option<Extension<crate::mcp::dispatch::McpCall>>,
) -> Result<Response, Problem> {
    update_one(auth, db, params, headers, false, mcp.is_some()).await
}

async fn read_all(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, mcp: Option<Extension<crate::mcp::dispatch::McpCall>>) -> Result<Response, Problem> {
    let key = command(&auth, &headers)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    office(&auth, &request)?;
    let changed = center::read_all(&request, key).await.map_err(|e| crate::inbox::problem(&auth, e))?;
    if mcp.is_some() && changed {
        audit_read(&request, &auth, "notification_center.read_all", request.actor.membership_id).await?;
    }
    let badge = center::badge(&request).await.map_err(|e| auth.internal(e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({"unreadBadge": badge})))
}

async fn audit_read(request: &db::context::Request<'_>, auth: &Auth, action: &str, reference: Uuid) -> Result<(), Problem> {
    let event = db::audit::AuditEvent::new(action, "notification_center", reference);
    db::audit::audit(&request.tx, request, request.request_id, &event)
        .await.map_err(|e| auth.internal(e))
}

async fn print_list(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::notification_center::print_list(auth, &db, &services, &form).await
}
