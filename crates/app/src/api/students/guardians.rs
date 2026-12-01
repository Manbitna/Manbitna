//! Guardian search, API (feature 002 T063; openapi `GET /m/{membershipId}/guardians`): guardians by
//! name and, with `contact_visibility`, by the last digits of their number. Director and
//! administrator only (403 otherwise). `phone_display` and `phone_verified` are present only for a
//! holder of `contact_visibility`: the keys are absent, never `null`, without it.

use std::collections::HashMap;

use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use serde_json::{Value, json};

use super::students::limit_of;
use crate::Config;
use crate::api::reply;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::translator_for_actor;
use crate::students::{GuardianPage, guardian_directory};

pub fn routes() -> Router<Config> {
    Router::new().route("/api/v1/m/{membershipId}/guardians", get(list))
}

/// openapi `GuardianSummary`.
pub fn hit_json(hit: &db::search::GuardianHit, contact: bool, region: &str) -> Value {
    let mut out = json!({
        "guardian_id": hit.guardian_id,
        "person_id": hit.person_id,
        "name_ar": hit.name_ar,
        "name_latin": hit.name_latin,
        "children_count": hit.children,
        "identity_verified": hit.identity_verified,
    });
    if let (true, Some(n)) = (contact, &hit.number) {
        out["phone_display"] = json!(domain::phone::display(&n.number_e164, region));
        out["phone_verified"] = json!(n.verified_at.is_some());
    }
    out
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let bad = |field: &str| {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.translator = tr;
        p.errors.insert(field.to_string(), tr.t("validation-choice-invalid"));
        p
    };
    let cursor = match query.get("cursor").filter(|c| !c.is_empty()) {
        Some(c) => Some(db::search::Cursor::decode(c).ok_or_else(|| bad("cursor"))?),
        None => None,
    };
    let limit = limit_of(&query).ok_or_else(|| bad("limit"))?;
    let q = query.get("q").map(|q| q.trim().to_string()).unwrap_or_default();
    let Some(GuardianPage { hits, next, contact }) = guardian_directory(&req, &q, cursor.as_ref(), limit).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let region = req.actor.school.phone_region.as_str();
    let body = json!({
        "items": hits.iter().map(|h| hit_json(h, contact, region)).collect::<Vec<_>>(),
        "next_cursor": next.map(|n| n.encode()),
    });
    Ok(reply(StatusCode::OK, &body))
}
