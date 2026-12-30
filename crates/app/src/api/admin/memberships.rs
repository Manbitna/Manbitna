//! Ending a role and ending a person's sessions, API (feature 001 T071, T072; openapi
//! `/m/{membershipId}/admin/memberships/{targetMembershipId}/end` and `/end-sessions`; FR-010,
//! FR-018, FR-019, FR-020, FR-025). The same rules and the same audit trail as the web pages: both
//! call `db::memberships` and `crate::memberships`.
//!
//! A refusal to leave the school with nobody able to manage roles is 409 with the stable code
//! `last_manager` and the Arabic (or the person's language) explanation as its title.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Router};
use db::context::Actor;
use db::memberships::{end, end_sessions, is_last_manager};
use domain::Action;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::memberships::{EndRefusal, end_refusal, end_sessions_refusal, parse_day};
use crate::page::{may, translator_for_actor};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/admin/memberships/{targetMembershipId}";
    Router::new()
        .route(&format!("{base}/end"), post(end_role))
        .route(&format!("{base}/end-sessions"), post(end_all_sessions))
}

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

fn target(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("targetMembershipId")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
}

/// openapi `EndMembership`. `ends_on` is optional here: absent means today.
#[derive(Deserialize)]
struct EndBody {
    #[serde(default)]
    ends_on: Option<String>,
    #[serde(default)]
    reason: String,
}

/// openapi `Reason`.
#[derive(Deserialize)]
struct ReasonBody {
    #[serde(default)]
    reason: String,
}

/// The problem a refusal is answered with.
fn problem_of(auth: &Auth, tr: i18n::Translator, refusal: EndRefusal) -> Problem {
    let mut problem = match refusal {
        EndRefusal::LastManager => auth.problem(ProblemCode::LastManager),
        EndRefusal::NotFound => auth.problem(ProblemCode::NotFound),
        EndRefusal::Field(..) | EndRefusal::State(_) => auth.problem(ProblemCode::ValidationFailed),
    };
    problem.translator = tr;
    match refusal {
        EndRefusal::Field(field, key) => {
            problem.errors.insert(field.to_string(), tr.t(key));
        }
        EndRefusal::State(key) => {
            problem.errors.insert("membership".to_string(), tr.t(key));
        }
        EndRefusal::LastManager | EndRefusal::NotFound => {}
    }
    problem
}

/// openapi `PersonMembership` of the membership just ended.
async fn membership_json(req: &db::context::Request<'_>, person_id: Uuid, membership_id: Uuid) -> Option<Value> {
    let person = db::persons::get_person(&req.tx, person_id).await.ok()??;
    let m = person.memberships.iter().find(|m| m.membership_id == membership_id)?;
    Some(json!({
        "membership_id": m.membership_id,
        "role": m.role.as_str(),
        "status": m.status,
        "starts_on": m.starts_on.to_string(),
        "ends_on": m.ends_on.map(|d| d.to_string()),
        "applicable_permissions": super::people::applicable_permissions(m.role),
        "grants": m.grants.iter().map(|g| json!({
            "grant_id": g.grant_id,
            "membership_id": m.membership_id,
            "permission": g.permission.as_str(),
            "granted_at": g.granted_at.to_rfc3339(),
            "ends_at": g.ends_at.map(|d| d.to_rfc3339()),
            "revoked_at": null,
        })).collect::<Vec<_>>(),
    }))
}

async fn end_role(
    auth: Auth,
    headers: HeaderMap,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    services: Option<Extension<crate::services::Services>>,
    live: Option<Extension<crate::conversations::LiveHandle>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: EndBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageMemberships)?;
    let school_id = req.actor.school_id;
    let tr = translator_for_actor(&req.actor);
    let membership_id = target(&auth, &params)?;
    let ends_on = match parse_day(request.ends_on.as_deref().unwrap_or_default()) {
        Ok(day) => day,
        Err(_) => return Err(problem_of(&auth, tr, EndRefusal::Field("ends_on", "validation-end-date-invalid"))),
    };
    let ended = match end(&req, membership_id, ends_on, &request.reason).await {
        Ok(ended) => ended,
        Err(error) => {
            return Err(match end_refusal(&error) {
                Some(refusal) => problem_of(&auth, tr, refusal),
                None => auth.internal(error),
            });
        }
    };
    let body = membership_json(&req, ended.person_id, membership_id).await;
    match req.commit().await {
        Ok(()) => {
            if let Some(Extension(hub)) = live {
                let sec = services
                    .as_ref()
                    .map(|s| s.0.settings.otp_pepper.clone())
                    .unwrap_or_else(|| "dev-conversations-secret".to_string());
                hub.invalidate_membership_sessions(&sec, school_id, &[membership_id])
                    .await;
            }
            Ok(reply(StatusCode::OK, &body.unwrap_or_else(|| json!({ "membership_id": membership_id, "status": "ended" }))))
        }
        Err(e) if is_last_manager(&e) => Err(problem_of(&auth, tr, EndRefusal::LastManager)),
        Err(e) => Err(auth.internal(e)),
    }
}

async fn end_all_sessions(
    auth: Auth,
    headers: HeaderMap,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    services: Option<Extension<crate::services::Services>>,
    live: Option<Extension<crate::conversations::LiveHandle>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request: ReasonBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::EndSessions)?;
    let school_id = req.actor.school_id;
    let tr = translator_for_actor(&req.actor);
    let membership_id = target(&auth, &params)?;
    match end_sessions(&req, membership_id, &request.reason).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if let Some(Extension(hub)) = live {
                let sec = services
                    .as_ref()
                    .map(|s| s.0.settings.otp_pepper.clone())
                    .unwrap_or_else(|| "dev-conversations-secret".to_string());
                hub.invalidate_membership_sessions(&sec, school_id, &[membership_id])
                    .await;
            }
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        Err(error) => Err(match end_sessions_refusal(&error) {
            Some(refusal) => problem_of(&auth, tr, refusal),
            None => auth.internal(error),
        }),
    }
}
