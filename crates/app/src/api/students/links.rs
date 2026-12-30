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
use serde::Deserialize;
use serde_json::{Value, json};

use super::students::{ApiAttach, attach_input, coded, conflict_response, detail_json, invalid, link_json, student_id_of};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::links::{ChangeInput, ChangeOutcome, EndOutcome, ReorderOutcome};
use crate::students::{AddOutcome, Code, LoadError};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{base}/students/{{studentId}}/guardians"), get(list).post(add))
        .route(&format!("{base}/students/{{studentId}}/guardians/reorder"), axum::routing::post(reorder))
        .route(&format!("{base}/students/{{studentId}}/guardians/{{guardianId}}/change"), axum::routing::post(change))
        .route(&format!("{base}/students/{{studentId}}/guardians/{{guardianId}}/end"), axum::routing::post(end))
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
    let mut body: Vec<Value> = loaded.guardians.iter().map(|g| link_json(g, &loaded.perms, region, &loaded.scheduled)).collect();
    crate::web::invite::add_accounts(&req, &mut body).await.map_err(|e| auth.internal(e))?;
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
                "children_count": p.children,
                "children_names": p.children_names,
            });
            if let Some(g) = p.guardian_id {
                v["guardian_id"] = json!(g);
            }
            v
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

// ---------------------------------------------------------------------------------------------
// Change, end and reorder (user story 4; T100)

#[derive(Debug, Default, Deserialize)]
struct ApiLinkChange {
    effective_on: Option<String>,
    reason: Option<String>,
    relationship: Option<String>,
    priority: Option<i16>,
    receives_attendance: Option<bool>,
    can_see_charges: Option<bool>,
    is_payer: Option<bool>,
    new_payer_id: Option<uuid::Uuid>,
    confirmations: Option<ApiEndConfirmations>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiLinkEnd {
    ends_on: Option<String>,
    reason: Option<String>,
    new_payer_id: Option<uuid::Uuid>,
    confirmations: Option<ApiEndConfirmations>,
}

#[derive(Debug, Default, Deserialize)]
struct ApiEndConfirmations {
    leave_without_guardian: Option<bool>,
    leave_without_payer: Option<bool>,
}

/// What lifts `no_payer_left` (002 FR-028): the new payer, or the confirmation that there is none.
fn no_payer_left(tr: i18n::Translator) -> Response {
    super::students::needs_response(tr, Code::NoPayerLeft, &["new_payer_id", "leave_without_payer"])
}

#[derive(Debug, Default, Deserialize)]
struct ApiReorder {
    guardian_ids: Option<Vec<uuid::Uuid>>,
}

fn guardian_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<uuid::Uuid, Problem> {
    params.get("guardianId").and_then(|p| uuid::Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The student after a write, as `StudentDetail`, and the commit.
async fn detail_and_commit(auth: &Auth, req: db::context::Request<'_>, student_id: uuid::Uuid) -> Result<Response, Problem> {
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(auth, e))?;
    let detail = detail_json(&req, &loaded, &[]).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &detail))
}

/// `POST /students/{studentId}/guardians/{guardianId}/change`: relationship, priority or a flag from
/// a date (FR-007). A past date answers `effective_date_in_past`.
async fn change(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiLinkChange = read_json(&headers, &body)?;
    let input = ChangeInput {
        relationship: b.relationship.unwrap_or_default(),
        priority: b.priority,
        receives_attendance: b.receives_attendance,
        can_see_charges: b.can_see_charges,
        is_payer: b.is_payer,
        effective_on: b.effective_on.unwrap_or_default(),
        reason: b.reason.unwrap_or_default(),
        payer: crate::links::payer_choice(b.new_payer_id, b.confirmations.and_then(|c| c.leave_without_payer).unwrap_or(false)),
    };
    match crate::links::change_link(&req, student_id, guardian_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        ChangeOutcome::Changed { .. } => detail_and_commit(&auth, req, student_id).await,
        ChangeOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        ChangeOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        ChangeOutcome::Problem(Code::NoPayerLeft) => Ok(no_payer_left(tr)),
        ChangeOutcome::Problem(code) => Ok(coded(tr, code)),
    }
}

/// `POST /students/{studentId}/guardians/{guardianId}/end`: the guardian loses access to the child on
/// `ends_on`. Ending the last current guardian of an enrolled minor answers `409 last_guardian` until
/// `confirmations.leave_without_guardian`.
async fn end(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let guardian_id = guardian_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::WriteStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiLinkEnd = read_json(&headers, &body)?;
    let confirmations = b.confirmations.unwrap_or_default();
    let confirmed = confirmations.leave_without_guardian.unwrap_or(false);
    let payer = crate::links::payer_choice(b.new_payer_id, confirmations.leave_without_payer.unwrap_or(false));
    let outcome = crate::links::end_link(&req, student_id, guardian_id, &b.ends_on.unwrap_or_default(), &b.reason.unwrap_or_default(), confirmed, payer, (config.now_ms)())
        .await
        .map_err(|e| auth.internal(e))?;
    match outcome {
        EndOutcome::Ended(_) => detail_and_commit(&auth, req, student_id).await,
        EndOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        EndOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        EndOutcome::Problem(Code::NoPayerLeft) => Ok(no_payer_left(tr)),
        EndOutcome::Problem(code) => Ok(coded(tr, code)),
        EndOutcome::LastGuardian => Ok(super::students::needs_response(tr, Code::LastGuardian, &["leave_without_guardian"])),
    }
}

/// `POST /students/{studentId}/guardians/reorder`: `guardian_ids` lists every current guardian, the
/// first to be called first.
async fn reorder(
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
    let b: ApiReorder = read_json(&headers, &body)?;
    let Some(ids) = b.guardian_ids else {
        return Err(invalid(&auth, tr, &vec![("guardian_ids".to_string(), "validation-required")]));
    };
    match crate::links::reorder_links(&req, student_id, &ids, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        ReorderOutcome::Reordered { .. } => detail_and_commit(&auth, req, student_id).await,
        ReorderOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        ReorderOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
    }
}
