//! Guardian links and candidates, API (feature 002 T042; openapi
//! `/m/{membershipId}/students/{studentId}/guardians` and `/m/{membershipId}/guardian-candidates`):
//! the current links of a student in contact-priority order, linking a guardian (existing, a person
//! such as a teacher, or new), and the people the office could pick from.
//!
//! The same rules as the web pages: both call `crate::students`. Names and roles only for the
//! candidates: no email and no number.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use serde_json::{Value, json};

use super::students::{ApiAttach, attach_input, coded, conflict_response, detail_json, invalid, link_json, student_id_of};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::students::{AddOutcome, LoadError};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{base}/students/{{studentId}}/guardians"), get(list).post(add))
        .route(&format!("{base}/guardian-candidates"), get(candidates))
}

fn refusal(auth: &Auth, e: LoadError) -> Problem {
    auth.problem(match e {
        LoadError::NotFound => ProblemCode::NotFound,
        LoadError::Forbidden => ProblemCode::Forbidden,
    })
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    if !loaded.perms.guardian_names {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let region = req.actor.school.phone_region.as_str();
    let body: Vec<Value> = loaded.guardians.iter().map(|g| link_json(g, &loaded.perms, region)).collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiAttach = read_json(&headers, &body)?;
    let input = attach_input(&b);
    // The contract's `confirmations` is a field of the enrolment; a link carries the shared-phone one.
    let shared_phone = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v.pointer("/confirmations/shared_phone").and_then(Value::as_bool))
        .unwrap_or(false);
    match crate::students::add_guardian(&req, student_id, &input, shared_phone, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        AddOutcome::Added(added) => {
            let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
            let detail = detail_json(&req, &loaded, &added.warnings).await.map_err(|e| auth.internal(e))?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &detail))
        }
        AddOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        AddOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        AddOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        AddOutcome::Problem(code) => Ok(coded(tr, code)),
        AddOutcome::Conflict(findings) => Ok(conflict_response(tr, &findings, &req.actor)),
    }
}

async fn candidates(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::SearchGuardians) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
    let q = query.get("q").map_or("", String::as_str);
    let people = db::guardians::candidates(&req.tx, q, today, 25).await.map_err(|e| auth.internal(e))?;
    let body: Vec<Value> = people
        .iter()
        .map(|p| {
            let mut v = json!({
                "person_id": p.person_id,
                "name_ar": p.name_ar,
                "name_latin": p.name_latin,
                "roles": p.roles,
                "already_guardian": p.guardian_id.is_some(),
            });
            if let Some(g) = p.guardian_id {
                v["guardian_id"] = json!(g);
            }
            v
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}
