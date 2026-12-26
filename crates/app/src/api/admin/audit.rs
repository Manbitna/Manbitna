//! The audit trail, API (feature 001 T073; openapi `/m/{membershipId}/admin/audit`; FR-020, FR-025).
//!
//! The same rows and filters as the web page (`crate::web::admin::audit`): newest first, by
//! `person_id` (who did it or to whom), `action`, `from` and `to` (inclusive dates on the school's
//! clock), paged with the opaque `cursor` of the previous page's `next_cursor`. Director, or
//! administrator with `manage_roles`.

use std::collections::HashMap;

use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::audit_trail::{AuditQuery, AuditRow, list};
use domain::Action;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::memberships::parse_day;
use crate::page::{display_name, may, translator_for_actor};

const PAGE_SIZE: i64 = 30;

pub fn routes() -> Router<Config> {
    Router::new().route("/api/v1/m/{membershipId}/admin/audit", get(audit)).route("/api/v1/m/{membershipId}/admin/audit/print", post(print))
}

/// openapi `AuditEvent`. `actor_name` is null for the system and for "Manbitna support"; an
/// operator acting as a member carries the member's name (053 FR-016).
pub fn event_json(row: &AuditRow) -> Value {
    let named = row.actor_kind == "user" || row.acted_as_member;
    let actor_name = match named {
        true => Some(display_name(row.actor_name_ar.as_deref(), row.actor_name_latin.as_deref()))
            .filter(|n| !n.is_empty()),
        false => None,
    };
    json!({
        "occurred_at": row.occurred_at.to_rfc3339(),
        "actor_kind": row.actor_kind,
        "actor_name": actor_name,
        "action": row.action,
        "entity_type": row.entity_type,
        "entity_id": row.entity_id,
        "reason": row.reason,
        "changes": row.changes,
    })
}

async fn audit(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewAudit) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let invalid = |field: &str| {
        let mut problem = auth.problem(ProblemCode::ValidationFailed);
        problem.translator = tr;
        problem.errors.insert(field.to_string(), tr.t("validation-date-invalid"));
        problem
    };
    let person_id = match query.get("person_id").filter(|p| !p.is_empty()) {
        Some(p) => Some(Uuid::parse_str(p).map_err(|_| {
            let mut problem = auth.problem(ProblemCode::ValidationFailed);
            problem.translator = tr;
            problem.errors.insert("person_id".to_string(), tr.t("validation-required"));
            problem
        })?),
        None => None,
    };
    let from = parse_day(query.get("from").map_or("", String::as_str)).map_err(|_| invalid("from"))?;
    let to = parse_day(query.get("to").map_or("", String::as_str)).map_err(|_| invalid("to"))?;
    let offset = query.get("cursor").and_then(|c| c.parse::<i64>().ok()).unwrap_or(0).max(0);

    let mut events = list(
        &req.tx,
        &req.actor.school.timezone,
        &AuditQuery {
            person_id,
            action: query.get("action").cloned(),
            from,
            to,
            ids: None,
            limit: PAGE_SIZE + 1,
            offset,
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let has_more = events.len() as i64 > PAGE_SIZE;
    events.truncate(PAGE_SIZE as usize);
    Ok(reply(
        StatusCode::OK,
        &json!({
            "items": events.iter().map(event_json).collect::<Vec<_>>(),
            "next_cursor": has_more.then(|| (offset + PAGE_SIZE).to_string()),
        }),
    ))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::admin::audit::print_events(req, &auth, &services, &form).await
}
