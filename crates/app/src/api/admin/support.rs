//! Support grants, API (feature 001 T081; openapi `/m/{membershipId}/admin/support-grants`; FR-020,
//! FR-022, FR-025). The same rules and audit trail as the web pages: both call `crate::support`.
//!
//! - `GET …/admin/support-grants`: the school's support grants, newest first.
//! - `POST …/admin/support-grants`: `{operator_email, purpose, starts_at, ends_at}`; 201. At most 7 days.
//! - `POST …/admin/support-grants/{supportGrantId}/revoke`: `{reason}`; 200.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use db::support::SupportGrantRow;
use domain::Action;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::support::{
    SupportFailure, SupportInput, SupportRefusal, create_support_grant, operator_for_email, revoke_support_grant,
};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin/support-grants";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/print"), post(print_list))
        .route(&format!("{base}/{{supportGrantId}}/revoke"), post(revoke))
}

/// openapi `SupportGrant`. `operators` maps account ids to the address shown as `operator_name`.
pub fn support_json(g: &SupportGrantRow, operators: &HashMap<Uuid, String>) -> Value {
    json!({
        "support_grant_id": g.id,
        "operator_name": operators.get(&g.operator_account_id).cloned().unwrap_or_default(),
        "purpose": g.purpose,
        "starts_at": g.starts_at.to_rfc3339(),
        "ends_at": g.ends_at.to_rfc3339(),
        "status": g.state.as_str(),
        "accesses": g.accesses,
        "last_access_at": g.last_access.map(|d| d.to_rfc3339()),
    })
}

/// openapi `SupportGrantCreate`.
#[derive(Deserialize)]
struct CreateBody {
    operator_email: String,
    #[serde(default)]
    purpose: String,
    starts_at: String,
    ends_at: String,
}

/// openapi `Reason`.
#[derive(Deserialize)]
struct ReasonBody {
    #[serde(default)]
    reason: String,
}

fn problem_of(auth: &Auth, tr: i18n::Translator, refusal: SupportRefusal) -> Problem {
    let mut problem = match refusal {
        SupportRefusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        SupportRefusal::NotFound => auth.problem(ProblemCode::NotFound),
        SupportRefusal::Field(..) | SupportRefusal::State(_) => auth.problem(ProblemCode::ValidationFailed),
    };
    problem.translator = tr;
    match refusal {
        SupportRefusal::Field(field, key) => {
            problem.errors.insert(field.to_string(), tr.t(key));
        }
        SupportRefusal::State(key) => {
            problem.errors.insert("support_grant".to_string(), tr.t(key));
        }
        _ => {}
    }
    problem
}

async fn operator_names(req: &db::context::Request<'_>, auth: &Auth) -> Result<HashMap<Uuid, String>, Problem> {
    Ok(db::support::operators(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .map(|o| (o.account_id, o.email))
        .collect())
}

async fn list(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let rows = db::support::list(&req.tx, &req.actor.school.timezone, 200).await.map_err(|e| auth.internal(e))?;
    let names = operator_names(&req, &auth).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(|g| support_json(g, &names)).collect())))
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
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let Some(operator) = operator_for_email(&req, &request.operator_email).await.map_err(|e| auth.internal(e))? else {
        return Err(problem_of(&auth, tr, SupportRefusal::Field("operator_email", "support-error-operator")));
    };
    let moment = |text: &str, field: &'static str| {
        DateTime::parse_from_rfc3339(text.trim())
            .map(|at| at.with_timezone(&Utc))
            .map_err(|_| problem_of(&auth, tr, SupportRefusal::Field(field, "validation-date-invalid")))
    };
    let input = SupportInput {
        operator_account_id: operator,
        purpose: request.purpose.clone(),
        starts_at: moment(&request.starts_at, "starts_at")?,
        ends_at: moment(&request.ends_at, "ends_at")?,
    };
    match create_support_grant(&req, &input, (config.now_ms)()).await {
        Ok(grant) => {
            let names = operator_names(&req, &auth).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &support_json(&grant, &names)))
        }
        Err(SupportFailure::Refused(refusal)) => Err(problem_of(&auth, tr, refusal)),
        Err(SupportFailure::Db(e)) => Err(auth.internal(e)),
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
    let tr = translator_for_actor(&req.actor);
    let id = params
        .get("supportGrantId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    match revoke_support_grant(&req, id, &request.reason).await {
        Ok(grant) => {
            let names = operator_names(&req, &auth).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &support_json(&grant, &names)))
        }
        Err(SupportFailure::Refused(refusal)) => Err(problem_of(&auth, tr, refusal)),
        Err(SupportFailure::Db(e)) => Err(auth.internal(e)),
    }
}

async fn print_list(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::admin::support::document(req, &auth, &services, &form).await
}
