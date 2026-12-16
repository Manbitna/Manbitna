//! JSON API of feature 003, one-off changes and holidays (T101; contracts/openapi.yaml `/m/{membershipId}/session-changes`,
//! `/changes/publish-preview`, `/changes/publish` and `/calendar-exceptions/{id}/withdraw`). The same rules and the
//! same audit trail as the web pages: both call `crate::changes`.
//!
//! Everything here is the office's. A drafted change or a drafted exception is never visible to a teacher, a
//! student or a guardian (403 on every path). A change that no longer applies, or a booking that now clashes, makes
//! the **whole** publish fail with 409 `session_not_editable`, `session_has_marks` or `slot_clash`: nothing is half
//! published. A reason of fewer than 3 or more than 500 characters is `validation_failed`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::changes::drafts::ChangeRow;
use db::changes::publish::Applied;
use domain::Action;
use serde_json::{Map, Value, json};

use crate::Config;
use crate::api::reply;
use crate::api::staff::{allow, object, text};
use crate::api::timetable::{path_id, problem_of_failed, publication_json};
use crate::auth::Auth;
use crate::changes::{self, ChangeForm, SetForm};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::TimetableQueue;
use crate::page::translator_for_actor;

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/session-changes"), get(list).post(create))
        .route(
            &format!("{m}/session-changes/{{changeId}}/discard"),
            post(discard),
        )
        .route(
            &format!("{m}/changes/publish-preview"),
            post(publish_preview),
        )
        .route(&format!("{m}/changes/publish"), post(publish))
        .route(
            &format!("{m}/calendar-exceptions/{{exceptionId}}/withdraw"),
            post(withdraw),
        )
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, $action)?;
    };
}

/// openapi `SessionChange`.
fn change_json(c: &ChangeRow) -> Value {
    json!({
        "id": c.id,
        "kind": c.kind.as_str(),
        "status": c.status,
        "reason": c.reason,
        "session": c.session_id.map(|id| json!({ "id": id, "group": { "id": c.group_id, "label": c.group_label }, "session_date": c.date.map(|d| d.to_string()) })),
        "after": c.after,
        "publication_id": c.publication_id,
        "created_by_name": c.created_by_name,
        "created_at": c.created_at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    })
}

fn applied_json(a: &Applied) -> Value {
    json!({
        "publication": publication_json(&a.publication),
        "session_changes": a.changes.iter().map(change_json).collect::<Vec<_>>(),
        "calendar_exceptions": a.exceptions.iter().map(crate::api::calendar::exception_json).collect::<Vec<_>>(),
        "teachers": a.teachers.iter().map(|t| json!({ "id": t.id, "name": t.name })).collect::<Vec<_>>(),
        "groups": a.groups.iter().map(|g| json!({ "id": g.id, "label": g.name })).collect::<Vec<_>>(),
        "student_count": a.students,
        "guardian_count": a.guardians,
        "sessions": {
            "to_update": a.sessions.updated, "to_cancel": a.sessions.cancelled,
            "to_create": a.sessions.created, "to_withdraw": a.sessions.withdrawn,
        },
        "affected_from": a.affected_from.to_string(),
        "affected_to": a.affected_to.to_string(),
    })
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let status = query
        .get("status")
        .filter(|s| !s.is_empty())
        .map(String::as_str);
    if status.is_some_and(|s| !["draft", "published", "discarded"].contains(&s)) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    const PAGE: i64 = 30;
    let offset: i64 = query
        .get("cursor")
        .and_then(|c| c.parse().ok())
        .filter(|o| *o >= 0)
        .unwrap_or(0);
    let rows = db::changes::drafts::list(&req.tx, status, PAGE + 1, offset)
        .await
        .map_err(|e| auth.internal(e))?;
    let more = rows.len() as i64 > PAGE;
    let items: Vec<Value> = rows.iter().take(PAGE as usize).map(change_json).collect();
    let next = more.then(|| (offset + PAGE).to_string());
    Ok(reply(
        StatusCode::OK,
        &json!({ "items": items, "next_cursor": next }),
    ))
}

/// A body field that is absent (`None`), `null` or `""` (`Some("")`), or a string.
fn nullable(body: &Map<String, Value>, key: &str) -> Option<String> {
    match body.get(key)? {
        Value::Null => Some(String::new()),
        Value::String(s) => Some(s.clone()),
        _ => Some("x".to_string()),
    }
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    let form = ChangeForm {
        kind: text(&input, "kind").unwrap_or_default(),
        session_id: text(&input, "session_id").unwrap_or_default(),
        reason: text(&input, "reason").unwrap_or_default(),
        room_id: nullable(&input, "room_id"),
        start_time: text(&input, "start_time").unwrap_or_default(),
        end_time: text(&input, "end_time").unwrap_or_default(),
        teacher_id: nullable(&input, "teacher_id"),
        group_id: text(&input, "group_id").unwrap_or_default(),
        session_date: text(&input, "session_date").unwrap_or_default(),
    };
    match changes::draft(&req, uuid_v7((config.now_ms)()), &form).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &change_json(&row)))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn discard(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = path_id(&params, "changeId", &auth)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    match changes::discard(&req, id).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &change_json(&row)))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

fn set_of(input: &Map<String, Value>) -> SetForm {
    let ids = |key: &str| -> Vec<String> {
        input
            .get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|v| v.as_str().unwrap_or("x").to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    SetForm {
        session_change_ids: ids("session_change_ids"),
        calendar_exception_ids: ids("calendar_exception_ids"),
    }
}

async fn publish_preview(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::PublishChanges);
    let tr = translator_for_actor(&req.actor);
    // Nothing is written: the request is dropped, which rolls back everything, savepoint included.
    match changes::preview(&req, &set_of(&input)).await {
        Ok(applied) => Ok(reply(StatusCode::OK, &applied_json(&applied))),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn publish(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<TimetableQueue>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::PublishChanges);
    let tr = translator_for_actor(&req.actor);
    match changes::publish(
        req,
        queue.as_ref(),
        uuid_v7((config.now_ms)()),
        &set_of(&input),
    )
    .await
    {
        Ok(applied) => Ok(reply(
            StatusCode::OK,
            &publication_json(&applied.publication),
        )),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

/// Discards a draft exception or withdraws a published one, with a reason.
async fn withdraw(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<TimetableQueue>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "exceptionId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    allow(&auth, &req, Action::PublishChanges)?;
    let tr = translator_for_actor(&req.actor);
    let reason = text(&input, "reason").unwrap_or_default();
    let current = db::calendar::exceptions::get(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if current.status == "draft" {
        return match crate::calendar::discard_exception(&req, id, &reason).await {
            Ok(e) => {
                req.commit().await.map_err(|e| auth.internal(e))?;
                Ok(reply(
                    StatusCode::OK,
                    &crate::api::calendar::exception_json(&e),
                ))
            }
            Err(refused) => Err(crate::api::staff::problem_of(refused, tr, &auth)),
        };
    }
    match changes::withdraw_exception(req, queue.as_ref(), uuid_v7((config.now_ms)()), id, &reason)
        .await
    {
        Ok(done) => Ok(reply(
            StatusCode::OK,
            &crate::api::calendar::exception_json(&done.exception),
        )),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}
