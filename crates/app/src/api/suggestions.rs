//! Suggestion box JSON API (030; contracts/openapi.yaml of 030). The reads and writes are the web
//! pages' (`db::suggestions`): this module checks access, reads the body and shapes JSON.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use db::context::Request;
use db::suggestions::{self, Refusal, Suggestion};
use domain::Action;
use domain::suggestions::{self as rules, Invalid, State as Stage};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::{may, translator_for_actor};
use crate::web::suggestions::PAGE;

pub fn routes() -> Router<Config> {
    const S: &str = "/api/v1/m/{membershipId}/suggestions";
    Router::new()
        .route(S, get(list).post(send))
        .route(&format!("{S}/access"), get(access))
        .route(&format!("{S}/print"), post(print))
        .route(&format!("{S}/participation"), put(participation))
        .route(&format!("{S}/{{suggestionId}}"), get(show))
        .route(&format!("{S}/{{suggestionId}}/events"), post(act))
}

/// Opens the request. Without access the box does not exist for this person.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        if !may(&$req.actor, Action::ViewSuggestionBox) || !$req.actor.suggestion_box {
            return Err($auth.problem(ProblemCode::NotFound));
        }
    };
}

fn director(req: &Request<'_>) -> bool {
    may(&req.actor, Action::ReviewSuggestions)
}

async fn access_json(req: &Request<'_>, auth: &Auth) -> Result<Value, Problem> {
    let a = suggestions::access(&req.tx, &req.actor).await.map_err(|e| auth.internal(e))?;
    let (staff, guardians) = suggestions::participation(&req.tx).await.map_err(|e| auth.internal(e))?;
    Ok(json!({
        "visible": a.visible, "canSend": a.can_send, "canReview": director(req),
        "staffEnabled": staff, "guardiansEnabled": guardians,
    }))
}

/// Answers for everyone, so the apps know whether to offer the entry.
async fn access(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let body = access_json(&req, &auth).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// The entries as JSON, each with its dated actions. The author's name is the director's only.
async fn items(req: &Request<'_>, auth: &Auth, list: &[Suggestion]) -> Result<Vec<Value>, Problem> {
    let ids: Vec<Uuid> = list.iter().map(|s| s.id).collect();
    let events = suggestions::events(&req.tx, &ids).await.map_err(|e| auth.internal(e))?;
    let director = director(req);
    Ok(list
        .iter()
        .map(|s| {
            let events: Vec<Value> = events
                .iter()
                .filter(|(id, _)| *id == s.id)
                .map(|(_, e)| json!({ "state": e.state.as_str(), "at": e.at.to_rfc3339(), "explanation": e.explanation, "correctionReason": e.correction_reason }))
                .collect();
            let mut item = json!({
                "id": s.id, "text": s.body, "sentAt": s.sent_at.to_rfc3339(), "state": s.state.as_str(), "version": s.version,
                "unseen": !director && s.unseen, "events": events,
            });
            if let Some(title) = &s.title {
                item["title"] = json!(title);
            }
            if director {
                item["authorName"] = json!(s.author_name);
                item["authorRole"] = json!(s.author_role);
            }
            item
        })
        .collect())
}

async fn one(req: &Request<'_>, auth: &Auth, s: Suggestion) -> Result<Value, Problem> {
    items(req, auth, &[s]).await?.pop().ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn find(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<Suggestion, Problem> {
    suggestions::get(req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    if q.contains_key("view") {
        let body = view_answer(&req, &auth, &q).await?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(reply(StatusCode::OK, &body));
    }
    let offset = q.get("cursor").and_then(|c| c.parse::<i64>().ok()).filter(|o| *o > 0).unwrap_or(0);
    let list = match director(&req) {
        true => suggestions::queue(&req.tx, q.get("state").is_some_and(|s| s == "answered"), PAGE + 1, offset).await,
        false => suggestions::mine(&req, PAGE + 1, offset).await,
    };
    let mut list = list.map_err(|e| auth.internal(e))?;
    let next = (list.len() as i64 > PAGE).then(|| (offset + PAGE).to_string());
    list.truncate(PAGE as usize);
    let items = items(&req, &auth, &list).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "items": items, "nextCursor": next })))
}

/// The same entries as the data view (046 T020): one page of them, with the count of every view.
async fn view_answer(req: &Request<'_>, auth: &Auth, q: &HashMap<String, String>) -> Result<Value, Problem> {
    use crate::web::suggestions as list;
    let tr = crate::page::translator_for_actor(&req.actor);
    let (rows, all) = list::load(req, tr).await.map_err(|e| auth.internal(e))?;
    let state = crate::data_view::ListState::parse(list::def(director(req)), q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let spec = list::spec(tr, director(req), String::new());
    // The ids of the page first, so the events are read once for them alone.
    let mut answer = crate::queue::answer(&state, &spec, &rows, q, |id| Some(json!(id)));
    let ids: Vec<Uuid> = answer["items"].as_array().into_iter().flatten().filter_map(|v| v.as_str()?.parse().ok()).collect();
    let page: Vec<Suggestion> = ids.iter().filter_map(|id| all.iter().find(|s| s.id == *id).cloned()).collect();
    answer["items"] = json!(items(req, auth, &page).await?);
    answer["nextCursor"] = answer["next_cursor"].clone();
    Ok(answer)
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: axum::body::Bytes) -> Result<Response, Problem> {
    crate::web::suggestions::print_list(auth, &db, &services, &crate::queue::print_form(&body)).await
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let found = find(&req, &auth, id).await?;
    if !director(&req) {
        suggestions::mark_seen(&req, id).await.map_err(|e| auth.internal(e))?;
    }
    let body = one(&req, &auth, found).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// 422 with the message under its field.
fn invalid(auth: &Auth, req: &Request<'_>, field: &str, key: &str) -> Problem {
    let mut p = auth.problem(ProblemCode::ValidationFailed);
    p.errors.insert(field.to_string(), translator_for_actor(&req.actor).t(key));
    p
}

fn refused(auth: &Auth, req: &Request<'_>, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::NotAllowed => auth.problem(ProblemCode::Forbidden),
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Stale => auth.problem(ProblemCode::StaleRevision),
        Refusal::Invalid(Invalid::Explanation) => invalid(auth, req, "explanation", "suggestions-error-explanation"),
        Refusal::Invalid(Invalid::Reason) => invalid(auth, req, "correctionReason", "suggestions-error-reason"),
        Refusal::Invalid(Invalid::Transition) => auth.problem(ProblemCode::StaleRevision),
        Refusal::Db(e) => auth.internal(e),
    }
}

#[derive(Deserialize)]
struct Sent {
    id: Uuid,
    #[serde(default)]
    title: Option<String>,
    text: String,
}

async fn send(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let sent: Sent = read_json(&headers, &body)?;
    let Some(text) = rules::text(&sent.text) else {
        return Err(invalid(&auth, &req, "text", "suggestions-error-text"));
    };
    let Ok(title) = domain::inbox::title(sent.title.as_deref()) else {
        return Err(invalid(&auth, &req, "title", "item-title-hint"));
    };
    let s = match suggestions::send(&req, sent.id, &text, title.as_deref()).await {
        Ok(s) => s,
        Err(r) => return Err(refused(&auth, &req, r)),
    };
    let body = one(&req, &auth, s).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &body))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Acted {
    version: i32,
    state: String,
    explanation: Option<String>,
    correction_reason: Option<String>,
}

async fn act(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    if !director(&req) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let acted: Acted = read_json(&headers, &body)?;
    let Some(to) = Stage::parse(&acted.state).filter(|s| *s != Stage::Received) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    let explanation = acted.explanation.unwrap_or_default();
    let reason = acted.correction_reason.unwrap_or_default();
    if let Err(r) = suggestions::act(&req, id, acted.version, to, &explanation, &reason).await {
        return Err(refused(&auth, &req, r));
    }
    let body = one(&req, &auth, find(&req, &auth, id).await?).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

#[derive(Deserialize)]
struct Choice {
    staff: bool,
    guardians: bool,
    reason: String,
}

async fn participation(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    if !director(&req) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let choice: Choice = read_json(&headers, &body)?;
    if let Err(r) = suggestions::set_participation(&req, choice.staff, choice.guardians, &choice.reason).await {
        return Err(match r {
            Refusal::Invalid(_) => invalid(&auth, &req, "reason", "suggestions-error-reason"),
            r => refused(&auth, &req, r),
        });
    }
    let body = access_json(&req, &auth).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}
