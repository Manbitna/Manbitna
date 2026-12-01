//! Guardian and student homes, API (feature 001 T061; openapi `/m/{membershipId}/children` and the
//! `children` section of `/home`; FR-015).
//!
//! The same functions as the web pages (`crate::family`) decide what is listed: a child appears only
//! through a guardian link current today, so an unlinked sibling never does. The student's home has
//! no items in 001 (features 003 to 005 fill classes, notices and attendance), so its payload is the
//! plain `Home` of its role.

use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use db::relationships::LinkedChild;
use domain::Role;
use serde_json::{Value, json};

use crate::Config;
use crate::api::reply;
use crate::api::context::home_json as plain_home_json;

use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::display_name;

pub fn routes() -> Router<Config> {
    Router::new().route("/api/v1/m/{membershipId}/children", get(children))
}

/// openapi `ChildSummary`.
pub fn child_json(child: &LinkedChild) -> Value {
    json!({
        "student_id": child.student_id,
        "name": display_name(child.name_ar.as_deref(), child.name_latin.as_deref()),
        "is_payer": child.is_payer,
        "status": child.status,
    })
}

/// openapi `Home` of the request's membership: the plain home of its role, and for a guardian the
/// `children` section filled with the linked children.
pub async fn home_json(req: &Request<'_>) -> db::Result<Value> {
    let mut body = plain_home_json(&req.actor);
    if req.actor.role == Role::Guardian {
        let today = crate::students::today(req).await?;
        let linked = crate::family::children(req, today).await?;
        if let Some(sections) = body.get_mut("sections").and_then(Value::as_array_mut) {
            for section in sections.iter_mut().filter(|s| s["id"] == "children") {
                section["items"] = linked.iter().map(child_json).collect();
                if !linked.is_empty() {
                    section.as_object_mut().map(|o| o.remove("empty_state"));
                }
            }
        }
    }
    Ok(body)
}

async fn children(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = crate::students::today(&req).await.map_err(|e| auth.internal(e))?;
    let linked = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    let body = Value::Array(linked.iter().map(child_json).collect());
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}
