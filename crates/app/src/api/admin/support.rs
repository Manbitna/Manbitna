//! Support grants, API (feature 001 T081; removed by feature 053 FR-001). Installed apps keep their
//! history; nothing creates or ends a grant any more.
//!
//! - `GET …/admin/support-grants`: the school's past grants, newest first.
//! - `POST …/admin/support-grants` and `…/{supportGrantId}/revoke`: `410 support_grants_removed`.
//! - `POST …/admin/support-grants/print`: the school's operator accesses on paper.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::operator_access;
use db::support::SupportGrantRow;
use domain::Action;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::may;
use crate::services::Services;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin/support-grants";
    let accesses = "/api/v1/m/{membershipId}/admin/operator-accesses";
    Router::new()
        .route(base, get(list).post(removed))
        .route(&format!("{base}/print"), post(print_list))
        .route(&format!("{base}/{{supportGrantId}}/revoke"), post(removed))
        .route(accesses, get(accesses_list))
        .route(&format!("{accesses}/{{accessId}}/end"), post(end_access))
}

/// openapi `SupportGrant`. `operators` maps account ids to the address shown as `operator_name`.
pub fn support_json(g: &SupportGrantRow, operators: &HashMap<Uuid, String>) -> Value {
    json!({
        "support_grant_id": g.id,
        "operator_name": operators.get(&g.operator_account_id).cloned().unwrap_or_default(),
        "purpose": g.purpose,
        "starts_at": g.starts_at.to_rfc3339(),
        "ends_at": g.ends_at.to_rfc3339(),
        "status": g.status,
        "accesses": g.accesses,
        "last_access_at": g.last_access.map(|d| d.to_rfc3339()),
    })
}

async fn list(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let rows = db::support::list(&req.tx, 200).await.map_err(|e| auth.internal(e))?;
    let names: HashMap<Uuid, String> = db::support::operators(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .map(|o| (o.account_id, o.email))
        .collect();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(|g| support_json(g, &names)).collect())))
}

/// 053 FR-017: the operators who opened the school, open accesses first.
async fn accesses_list(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let rows = operator_access::of_school(&req.tx).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let time = |t: chrono::NaiveDateTime| t.format("%Y-%m-%dT%H:%M:%S").to_string();
    let body = rows
        .iter()
        .map(|a| {
            json!({
                "access_id": a.id,
                "operator_email": a.operator_email,
                "level": a.level.as_str(),
                "reason": a.reason,
                // The school's own clock.
                "opened_at": time(a.opened_at),
                "ended_at": a.ended_at.map(time),
                "impersonated": a.impersonated,
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

async fn end_access(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = params
        .get("accessId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // Only an access of this school.
    if !operator_access::of_school(&req.tx).await.map_err(|e| auth.internal(e))?.iter().any(|a| a.id == id) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    operator_access::end(&req.tx, id, None).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::operator_notices::send_soon(db, &services, school, (config.now_ms)()).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn removed(auth: Auth) -> Problem {
    auth.problem(ProblemCode::SupportGrantsRemoved)
}

async fn print_list(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::admin::support::document(req, &auth, &services, &form).await
}
