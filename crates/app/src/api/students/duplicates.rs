//! Duplicate review, API (feature 002 T114; openapi `GET /m/{membershipId}/student-duplicates` and
//! `POST …/student-duplicates/resolve`; US5, FR-014, research R7).
//!
//! `GET` lists the pairs of students of one date of birth and a similar name that nobody has reviewed,
//! computed, `limit` at a time. `POST …/resolve` records the review: `distinct` stores the decision
//! and stops the flag; `duplicate_archived` archives the extra record through a status change with
//! the reason `duplicate` and stores the decision. There is no merge. `archive_student_id` (an
//! addition to the contract) names the extra record; without it the more recently created one is
//! archived. Director and administrator only.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use db::students::DuplicateSide;
use domain::Action;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::students::{coded, invalid, limit_of};
use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::lifecycle::{self, ResolveInput, ResolveOutcome};
use crate::page::{may, translator_for_actor};

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}/student-duplicates";
    Router::new().route(base, get(list)).route(&format!("{base}/resolve"), axum::routing::post(resolve))
}

/// openapi `StudentSummary` of one side of a pair (the office sees the date of birth).
fn side_json(s: &DuplicateSide) -> Value {
    json!({
        "student_id": s.student_id,
        "school_number": s.school_number,
        "name_ar": s.name_ar,
        "name_latin": s.name_latin,
        "status": s.status.as_str(),
        "date_of_birth": s.date_of_birth.to_string(),
        "guardians": s.guardians.iter().map(|(ar, latin, relationship)| json!({
            "name": crate::page::display_name(ar.as_deref(), latin.as_deref()),
            "relationship": relationship,
        })).collect::<Vec<_>>(),
    })
}

fn bad(auth: &Auth, tr: i18n::Translator, field: &str) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    p.translator = tr;
    p.errors.insert(field.to_string(), tr.t("validation-choice-invalid"));
    p
}

/// `GET /student-duplicates?cursor=&limit=`.
async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let cursor = match query.get("cursor").filter(|c| !c.is_empty()) {
        Some(c) => Some(lifecycle::parse_pair_cursor(c).ok_or_else(|| bad(&auth, tr, "cursor"))?),
        None => None,
    };
    let limit = limit_of(&query).ok_or_else(|| bad(&auth, tr, "limit"))?;
    let Some((page, _)) = lifecycle::duplicates(&req, cursor, limit).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let (total, cut) = lifecycle::duplicates(&req, None, Some(100)).await.map_err(|e| auth.internal(e))?.map_or((0, false), |(p, _)| (p.items.len(), p.next.is_some()));
    let body = json!({
        "total": total,
        "truncated": cut,
        "items": page.items.iter().map(|p| json!({
            "student_a": side_json(&p.a),
            "student_b": side_json(&p.b),
            "basis": p.basis,
        })).collect::<Vec<_>>(),
        "next_cursor": page.next.map(lifecycle::pair_cursor),
    });
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Debug, Default, Deserialize)]
struct ApiResolve {
    student_a_id: Option<Uuid>,
    student_b_id: Option<Uuid>,
    resolution: Option<String>,
    archive_student_id: Option<Uuid>,
    reason: Option<String>,
}

/// `POST /student-duplicates/resolve`: 204 when recorded.
async fn resolve(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ReviewDuplicates) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let b: ApiResolve = read_json(&headers, &body)?;
    let input = ResolveInput {
        student_a_id: b.student_a_id,
        student_b_id: b.student_b_id,
        resolution: b.resolution.unwrap_or_default(),
        archive_student_id: b.archive_student_id,
        reason: b.reason.unwrap_or_default(),
    };
    match lifecycle::resolve_duplicate(&req, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        ResolveOutcome::Resolved => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        ResolveOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        ResolveOutcome::Invalid(errors) => Err(invalid(&auth, tr, &errors)),
        ResolveOutcome::Problem(code) => Ok(coded(tr, code)),
    }
}
