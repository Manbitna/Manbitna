//! Sensitive permission grants, API (feature 001 T076; openapi `/m/{membershipId}/admin/grants`;
//! FR-017, FR-020, FR-025). The same rules and audit trail as the web pages: both call
//! `crate::grants`.
//!
//! - `GET …/admin/grants`: the school's grants, newest first.
//! - `POST …/admin/grants`: `{membership_id, permission, reason, ends_at?, scope?: {group_id}}`; 201.
//!   The cover-desk exception applies: a `cover_announcements` grant with a `scope.group_id` and an
//!   `ends_at` may be created by the cover desk without `manage_roles`.
//! - `POST …/admin/grants/{grantId}/revoke`: `{reason}`; 200. Refusing to leave the school with nobody
//!   able to manage roles is 409 `last_manager`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use db::grants::GrantRow;
use domain::{Action, Permission};
use i18n::Translator;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::grants::{GrantFailure, GrantInput, GrantRefusal, create_grant, is_last_manager, revoke_grant};
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{display_name, may, translator_for_actor};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin/grants";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/print"), post(print_list))
        .route(&format!("{base}/{{grantId}}/revoke"), post(revoke))
}

/// openapi `Grant`.
pub fn grant_json(g: &GrantRow, tr: Translator) -> Value {
    let by = display_name(g.granted_by_name_ar.as_deref(), g.granted_by_name_latin.as_deref());
    json!({
        "grant_id": g.grant_id,
        "membership_id": g.membership_id,
        "permission": g.permission.as_str(),
        "scope": g.group_id.map(|group| json!({ "group_id": group })),
        "reason": crate::grants::reason_text(tr, &g.reason),
        "granted_by_name": Some(by).filter(|n| !n.is_empty()),
        "granted_at": g.granted_at.to_rfc3339(),
        "ends_at": g.ends_at.map(|d| d.to_rfc3339()),
        "revoked_at": g.revoked_at.map(|d| d.to_rfc3339()),
        "revoked_reason": g.revoked_reason,
        "state": g.state.as_str(),
    })
}

#[derive(Deserialize)]
struct Scope {
    group_id: Uuid,
}

/// openapi `GrantCreate`.
#[derive(Deserialize)]
struct CreateBody {
    membership_id: Uuid,
    permission: String,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    ends_at: Option<String>,
    #[serde(default)]
    scope: Option<Scope>,
}

/// openapi `Reason`.
#[derive(Deserialize)]
struct ReasonBody {
    #[serde(default)]
    reason: String,
}

fn problem_of(auth: &Auth, tr: i18n::Translator, refusal: GrantRefusal) -> Problem {
    let mut problem = match refusal {
        GrantRefusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        GrantRefusal::LastManager => auth.problem(ProblemCode::LastManager),
        GrantRefusal::NotFound => auth.problem(ProblemCode::NotFound),
        GrantRefusal::Field(..) | GrantRefusal::State(_) => auth.problem(ProblemCode::ValidationFailed),
    };
    problem.translator = tr;
    match refusal {
        GrantRefusal::Field(field, key) => {
            problem.errors.insert(field.to_string(), tr.t(key));
        }
        GrantRefusal::State(key) => {
            problem.errors.insert("grant".to_string(), tr.t(key));
        }
        _ => {}
    }
    problem
}

async fn list(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let reader = translator_for_actor(&req.actor);
    if !may(&req.actor, Action::ManageGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let rows = db::grants::list(&req.tx, &req.actor.school.timezone, 200).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "items": rows.iter().map(|g| grant_json(g, reader)).collect::<Vec<_>>() })))
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: CreateBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let reader = translator_for_actor(&req.actor);
    let tr = reader;
    let Some(permission) = Permission::parse(&request.permission) else {
        return Err(problem_of(&auth, tr, GrantRefusal::Field("permission", "validation-required")));
    };
    let ends_at = match request.ends_at.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
        None => None,
        Some(text) => match DateTime::parse_from_rfc3339(text) {
            Ok(at) => Some(at.with_timezone(&Utc)),
            Err(_) => return Err(problem_of(&auth, tr, GrantRefusal::Field("ends_at", "validation-date-invalid"))),
        },
    };
    let input = GrantInput {
        membership_id: request.membership_id,
        permission,
        group_id: request.scope.map(|s| s.group_id),
        ends_at,
        reason: request.reason,
    };
    match create_grant(&req, &input, (config.now_ms)()).await {
        Ok(grant) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &grant_json(&grant, reader)))
        }
        Err(GrantFailure::Refused(refusal)) => Err(problem_of(&auth, tr, refusal)),
        Err(GrantFailure::Db(e)) => Err(auth.internal(e)),
    }
}

async fn revoke(
    auth: Auth,
    headers: HeaderMap,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: ReasonBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let reader = translator_for_actor(&req.actor);
    let tr = reader;
    let grant_id = params
        .get("grantId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    match revoke_grant(&req, grant_id, &request.reason).await {
        Ok(grant) => match req.commit().await {
            Ok(()) => Ok(reply(StatusCode::OK, &grant_json(&grant, reader))),
            Err(e) if is_last_manager(&e) => Err(problem_of(&auth, tr, GrantRefusal::LastManager)),
            Err(e) => Err(auth.internal(e)),
        },
        Err(GrantFailure::Refused(refusal)) => Err(problem_of(&auth, tr, refusal)),
        Err(GrantFailure::Db(e)) => Err(auth.internal(e)),
    }
}

async fn print_list(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::admin::grants::document(req, &auth, &services, &form).await
}
