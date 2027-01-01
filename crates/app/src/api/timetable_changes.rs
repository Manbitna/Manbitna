//! JSON API of 066 (contracts/openapi.yaml, the office operations), for both apps and MCP. Every operation is
//! the office's: the same action as the dated changes of 003.

use std::collections::{BTreeMap, HashMap};

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderMap};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{NaiveDate, NaiveTime};
use db::context::Request;
use db::timetable_changes::apply::{self, Confirm};
use db::timetable_changes::preview::{self, ChangeRequest};
use db::timetable_changes::undo::{self, Undo};
use db::timetable_changes::{add, Action, Refusal, Scope, list, options};
use domain::Action as May;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::staff::{allow, object, text};
use crate::api::{reply, validation};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::mcp::dispatch::McpCall;
use crate::page::translator_for_actor;
use crate::render::SchoolFormat;
use crate::timetable_changes::{self as words, Subject};

const PAGE: i64 = 20;

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}/timetable";
    Router::new()
        .route(&format!("{m}/week"), get(week))
        .route(&format!("{m}/lessons/{{sessionId}}/options"), get(lesson_options))
        .route(&format!("{m}/changes/preview"), post(preview_change))
        .route(&format!("{m}/changes"), get(changes).post(apply_change))
        .route(&format!("{m}/changes/{{changeId}}/undo"), post(undo_change))
}

type Params = Path<HashMap<String, String>>;
type Search = Query<HashMap<String, String>>;

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, May::ManageSessionChanges)?;
    };
}

fn path(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn invalid(headers: &HeaderMap, req: &Request<'_>, field: &str, key: &str) -> Problem {
    validation(headers, &[(field, translator_for_actor(&req.actor).t(key))])
}

fn date_of(headers: &HeaderMap, req: &Request<'_>, field: &str, value: Option<String>) -> Result<Option<NaiveDate>, Problem> {
    match value.filter(|v| !v.is_empty()) {
        Some(v) => NaiveDate::parse_from_str(&v, "%Y-%m-%d").map(Some).map_err(|_| invalid(headers, req, field, "validation-choice-invalid")),
        None => Ok(None),
    }
}

/// A refusal as its problem: `lesson` and `week` say what is there now (openapi `ChangeProblem`).
fn refused(auth: &Auth, req: &Request<'_>, headers: &HeaderMap, e: Refusal) -> Problem {
    match e {
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Invalid(field, key) => invalid(headers, req, field, key),
        Refusal::LessonChanged(lesson) => {
            let mut p = auth.problem(ProblemCode::LessonChanged);
            if let Some(lesson) = lesson {
                p.details.insert("lesson".into(), words::lesson_json(translator_for_actor(&req.actor), &lesson));
            }
            p
        }
        Refusal::PlaceTaken(week) => {
            let mut p = auth.problem(ProblemCode::PlaceTaken);
            if let Some(week) = week {
                p.details.insert("week".into(), json!(week.to_string()));
            }
            p
        }
        Refusal::LessonStarted => auth.problem(ProblemCode::LessonStarted),
        Refusal::RegisterMarked => auth.problem(ProblemCode::RegisterMarked),
        Refusal::AlreadyUndone => auth.problem(ProblemCode::AlreadyUndone),
        Refusal::Db(e) => auth.internal(e),
    }
}

async fn week(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, Query(query): Search) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let regular = match query.get("regular").map(String::as_str) {
        None | Some("") | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err(invalid(&headers, &req, "regular", "validation-choice-invalid")),
    };
    let week = if regular { None } else { date_of(&headers, &req, "week", query.get("week").cloned())? };
    let subject = match query.get("subject").map_or("school", String::as_str) {
        "school" => Subject::School,
        kind => {
            let id = query.get("subjectId").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| invalid(&headers, &req, "subjectId", "validation-required"))?;
            match kind {
                "group" => Subject::Group(id),
                "teacher" => Subject::Teacher(id),
                "room" => Subject::Room(id),
                _ => return Err(invalid(&headers, &req, "subject", "validation-choice-invalid")),
            }
        }
    };
    let body = words::week_with_mode(&req, translator_for_actor(&req.actor), week, subject, regular).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body.ok_or_else(|| auth.problem(ProblemCode::NotFound))?))
}

fn regular_of(headers: &HeaderMap, req: &Request<'_>, body: &Map<String, Value>) -> Result<bool, Problem> {
    match body.get("regular") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(invalid(headers, req, "regular", "validation-choice-invalid")),
    }
}

async fn check_regular_target(
    auth: &Auth,
    headers: &HeaderMap,
    req: &Request<'_>,
    change: &ChangeRequest,
    added: Option<&add::AddRequest>,
) -> Result<(), Problem> {
    let mut wanted = Vec::new();
    if added.is_none() {
        if let Some(id) = change.session_id {
            wanted.push(id);
        }
        if change.action == Action::Swap
            && let Some(id) = change.with_session_id
        {
            wanted.push(id);
        }
    }
    let mut tt_ids = Vec::new();
    if !wanted.is_empty() {
        let unique: std::collections::HashSet<Uuid> = wanted.iter().copied().collect();
        let rows = req
            .tx
            .query_typed(
                "SELECT sl.timetable_id FROM sessions s \
                 LEFT JOIN timetable_slots sl ON sl.school_id = s.school_id AND sl.id = s.timetable_slot_id \
                 WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY ($1) AND s.status <> 'withdrawn'",
                &[(&wanted, db::tokio_postgres::types::Type::UUID_ARRAY)],
            )
            .await
            .map_err(|e| auth.internal(db::Error::Postgres(e)))?;
        if rows.len() != unique.len() {
            return Err(auth.problem(ProblemCode::NotFound));
        }
        for row in rows {
            tt_ids.push(row.try_get::<_, Option<Uuid>>(0).map_err(|e| auth.internal(db::Error::Postgres(e)))?);
        }
    }
    let near = added.map(|a| a.date).or(change.date).unwrap_or(req.actor.school.today);
    let week_start = domain::calendar::week_start(&req.actor.school.weekend_days);
    let ctx = db::timetable_changes::facts::context(req, db::timetable_changes::facts::week_of(near, week_start), &[])
        .await
        .map_err(|e| auth.internal(e))?;
    let regular_tt = words::governing_regular(&ctx, ctx.today).ok_or_else(|| invalid(headers, req, "regular", "validation-choice-invalid"))?;
    if let Some(added) = added {
        let gov = ctx.governing(added.date).ok_or_else(|| invalid(headers, req, "date", "validation-choice-invalid"))?;
        if gov.id != regular_tt.id {
            return Err(invalid(headers, req, "date", "validation-choice-invalid"));
        }
        return Ok(());
    }
    for tt_id in tt_ids {
        if tt_id != Some(regular_tt.id) {
            return Err(invalid(headers, req, "sessionId", "validation-choice-invalid"));
        }
    }
    Ok(())
}

async fn lesson_options(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, Path(params): Params, Query(query): Search) -> Result<Response, Problem> {
    let session = path(&auth, &params, "sessionId")?;
    begin!(auth, db, conn, req);
    let week = date_of(&headers, &req, "week", query.get("week").cloned())?;
    let found = options::options(&req, session, week).await.map_err(|e| refused(&auth, &req, &headers, e))?;
    Ok(reply(StatusCode::OK, &words::options_json(translator_for_actor(&req.actor), &found)))
}

/// openapi `ChangeRequest`.
fn change_of(headers: &HeaderMap, req: &Request<'_>, body: &Map<String, Value>) -> Result<ChangeRequest, Problem> {
    let bad = |field: &str| invalid(headers, req, field, "validation-choice-invalid");
    let id = |field: &str| text(body, field).map(|v| Uuid::parse_str(&v).map_err(|_| bad(field))).transpose();
    let time = |field: &str| text(body, field).map(|v| NaiveTime::parse_from_str(&v, "%H:%M").map_err(|_| bad(field))).transpose();
    let action = text(body, "action").and_then(|a| Action::parse(&a)).filter(|a| *a != Action::Undo).ok_or_else(|| bad("action"))?;
    let room_id = match body.get("roomId") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(_) => Some(Some(id("roomId")?.ok_or_else(|| bad("roomId"))?)),
    };
    Ok(ChangeRequest {
        action,
        session_id: id("sessionId")?,
        with_session_id: id("withSessionId")?,
        date: date_of(headers, req, "date", text(body, "date"))?,
        start: time("start")?,
        end: time("end")?,
        teacher_id: id("teacherId")?,
        room_id,
    })
}

/// `add` has no lesson to start from: `groupId`, `date`, `start` and `end` instead.
fn add_of(headers: &HeaderMap, req: &Request<'_>, change: &ChangeRequest, body: &Map<String, Value>) -> Result<Option<add::AddRequest>, Problem> {
    if change.action != Action::Add {
        return Ok(None);
    }
    let required = |field: &str| invalid(headers, req, field, "validation-required");
    Ok(Some(add::AddRequest {
        group_id: text(body, "groupId").and_then(|v| Uuid::parse_str(&v).ok()).ok_or_else(|| required("groupId"))?,
        date: change.date.ok_or_else(|| required("date"))?,
        start: change.start.ok_or_else(|| required("start"))?,
        end: change.end.ok_or_else(|| required("end"))?,
        teacher_id: change.teacher_id,
        room_id: change.room_id.flatten(),
    }))
}

async fn preview_change(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let body = object(&headers, &body)?;
    begin!(auth, db, conn, req);
    let regular = regular_of(&headers, &req, &body)?;
    let change = change_of(&headers, &req, &body)?;
    let added = add_of(&headers, &req, &change, &body)?;
    if regular {
        check_regular_target(&auth, &headers, &req, &change, added.as_ref()).await?;
    }
    let shown = match added {
        Some(added) => add::preview(&req, &added).await,
        None => preview::preview(&req, &change).await,
    }
    .map_err(|e| refused(&auth, &req, &headers, e))?;
    let mut json = words::preview_json(translator_for_actor(&req.actor), &shown);
    if regular {
        json["once"]["allowed"] = json!(false);
    }
    Ok(reply(StatusCode::OK, &json))
}

async fn changes(auth: Auth, Extension(db): Extension<Db>, Query(query): Search) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let offset: i64 = query.get("cursor").and_then(|c| c.parse().ok()).filter(|o| *o >= 0).unwrap_or(0);
    let mut found = list::recent(&req, PAGE + 1, offset).await.map_err(|e| auth.internal(e))?;
    let more = found.len() as i64 > PAGE;
    found.truncate(PAGE as usize);
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut body = json!({ "items": found.iter().map(|c| words::change_json(tr, &fmt, c)).collect::<Vec<_>>() });
    if more {
        body["nextCursor"] = json!((offset + PAGE).to_string());
    }
    Ok(reply(StatusCode::OK, &body))
}

/// The change as the list says it, read before the commit.
async fn said(auth: &Auth, req: &Request<'_>, id: Uuid) -> Result<Value, Problem> {
    let change = list::get(req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let tr = translator_for_actor(&req.actor);
    Ok(words::change_json(tr, &SchoolFormat::new(&req.actor.school, tr), &change))
}

fn channel(auth: &Auth, headers: &HeaderMap, mcp: bool) -> domain::extra_sessions::Channel {
    if mcp {
        return domain::extra_sessions::Channel::Mcp;
    }
    crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()))
}

async fn apply_change(
    auth: Auth,
    State(config): State<Config>,
    queue: Option<Extension<EventsQueue>>,
    mcp: Option<Extension<McpCall>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let body = object(&headers, &body)?;
    let now_ms = (config.now_ms)();
    begin!(auth, db, conn, req);
    let regular = regular_of(&headers, &req, &body)?;
    let change = change_of(&headers, &req, &body)?;
    let required = |field: &str| invalid(&headers, &req, field, "validation-required");
    let client_id = text(&body, "clientId").and_then(|v| Uuid::parse_str(&v).ok()).ok_or_else(|| required("clientId"))?;
    let scope = text(&body, "scope").and_then(|v| Scope::parse(&v)).ok_or_else(|| required("scope"))?;
    let fingerprints: BTreeMap<String, String> = body
        .get("fingerprints")
        .and_then(Value::as_object)
        .ok_or_else(|| required("fingerprints"))?
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect();
    let added = add_of(&headers, &req, &change, &body)?;
    if regular {
        check_regular_target(&auth, &headers, &req, &change, added.as_ref()).await?;
        if scope != Scope::Weekly {
            return Err(invalid(&headers, &req, "scope", "validation-choice-invalid"));
        }
    }
    let confirm = Confirm {
        client_id,
        scope,
        notify_families: body.get("notifyFamilies").and_then(Value::as_bool).unwrap_or(true),
        replace: text(&body, "singleChanges").is_some_and(|v| v == "replace"),
        fingerprints,
        channel: channel(&auth, &headers, mcp.is_some()).as_str(),
        change_id: uuid_v7(now_ms),
        publication_id: uuid_v7(now_ms),
        assignment_id: uuid_v7(now_ms),
    };
    let done = match added {
        Some(added) => add::apply(&req, &added, &confirm).await,
        None => apply::apply(&req, &change, &confirm).await,
    }
    .map_err(|e| refused(&auth, &req, &headers, e))?;
    let answer = said(&auth, &req, done.id).await?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::timetable_changes::announce(queue.as_ref().map(|q| &q.0), school, done.intents.into_iter().flatten(), done.delay).await;
    Ok(reply(if done.replayed { StatusCode::OK } else { StatusCode::CREATED }, &answer))
}

#[allow(clippy::too_many_arguments)] // axum extractors
async fn undo_change(
    auth: Auth,
    State(config): State<Config>,
    queue: Option<Extension<EventsQueue>>,
    mcp: Option<Extension<McpCall>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    Path(params): Params,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path(&auth, &params, "changeId")?;
    let body = object(&headers, &body)?;
    let now_ms = (config.now_ms)();
    begin!(auth, db, conn, req);
    let client_id = text(&body, "clientId").and_then(|v| Uuid::parse_str(&v).ok()).ok_or_else(|| invalid(&headers, &req, "clientId", "validation-required"))?;
    let reason = translator_for_actor(&req.actor).t("change-undo-reason");
    let input = Undo { client_id, change_id: uuid_v7(now_ms), publication_id: uuid_v7(now_ms), channel: channel(&auth, &headers, mcp.is_some()), reason: &reason };
    let mut done = undo::undo(&req, id, &input).await.map_err(|e| refused(&auth, &req, &headers, e))?;
    // The change that was taken back, now marked undone.
    let answer = said(&auth, &req, id).await?;
    // A restored cancellation tells whoever was told of it (038 FR-062).
    let sent = match done.restored.take() {
        Some(restored) => crate::session_cancel::finish(&req, restored, None).await.map_err(|e| match e.code() {
            Ok(code) => auth.problem(code),
            Err(cause) => auth.internal(cause),
        })?,
        None => Default::default(),
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::session_cancel::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
    crate::timetable_changes::announce(queue.as_ref().map(|q| &q.0), school, done.intents, db::timetable_changes::apply::NOTICE_DELAY).await;
    Ok(reply(if done.replayed { StatusCode::OK } else { StatusCode::CREATED }, &answer))
}
