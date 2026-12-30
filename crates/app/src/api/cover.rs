//! The cover-desk operations of feature 004's JSON API (T075; contracts/openapi.yaml):
//! `getCoverDesk`, `getCoverOptions`, `decideCover` and `getCoverHistory`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::cover::{self, CandidateRow, CoverOptions, DecideInput, Refusal};
use domain::cover::{CoverError, DecisionKind};
use domain::{Action, Resource};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::absences::{allow_action, decision_json, desk_item_json, now_utc, school_today};
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::{Auth, Token};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};

/// The routes of the cover-desk operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/cover/desk"), get(get_desk))
        .route(&format!("{m}/cover/desk/print"), post(print_desk))
        .route(&format!("{m}/sessions/{{sessionId}}/cover-options"), get(get_options))
        .route(&format!("{m}/sessions/{{sessionId}}/cover"), get(get_history).put(decide))
        .route(&format!("{m}/sessions/{{sessionId}}/cover/print"), post(print_history))
}

fn parse_uuid(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn candidate_json(c: &CandidateRow) -> Value {
    json!({
        "staff_id": c.staff_id,
        "name": c.name,
        "kind": c.kind,
        "has_account": c.has_account,
        "teaching": c.teaching,
        "override_flags": c.override_flags.iter().map(|f| f.as_str()).collect::<Vec<_>>(),
        "blocked_reasons": c.blocked_reasons.iter().map(|b| b.as_str()).collect::<Vec<_>>(),
    })
}

fn options_json(o: &CoverOptions, can_cancel: bool) -> Value {
    let s = &o.session;
    let room = s.room_id.map(|id| json!({ "id": id, "name": s.room_name.clone().unwrap_or_default() }));
    json!({
        "session": {
            "id": s.id,
            "group": { "id": s.group_id, "label": s.group_label },
            "session_date": s.session_date.to_string(),
            "start_time": s.start_time.format("%H:%M").to_string(),
            "end_time": s.end_time.format("%H:%M").to_string(),
            "room": room,
            "status": s.status,
        },
        "absence": s.absence_id.zip(s.absence_status).map(|(id, status)| json!({ "id": id, "status": status.as_str() })),
        "current_decision": o.current_decision.as_ref().map(decision_json),
        "late": o.late,
        "change_reason_required": o.change_reason_required(),
        "can_cancel": can_cancel,
        "free": o.free.iter().map(candidate_json).collect::<Vec<_>>(),
        "override": o.override_list.iter().map(candidate_json).collect::<Vec<_>>(),
        "blocked": o.blocked.iter().map(candidate_json).collect::<Vec<_>>(),
    })
}

pub fn map_cover_refusal(r: Refusal, auth: &Auth) -> Problem {
    match r {
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Forbidden => auth.problem(ProblemCode::SessionCancelForbidden),
        Refusal::AbsenceStatusInvalid => auth.problem(ProblemCode::AbsenceStatusInvalid),
        Refusal::CoverConflict(current) => {
            let mut p = auth.problem(ProblemCode::CoverConflict);
            if let Some(d) = current {
                p.details.insert("current_decision".into(), decision_json(&d));
            }
            p
        }
        Refusal::SessionHasMarks => auth.problem(ProblemCode::SessionHasMarks),
        Refusal::SessionNotEditable => auth.problem(ProblemCode::SessionNotEditable),
        Refusal::Invalid(CoverError::OverrideReasonRequired) => auth.problem(ProblemCode::OverrideReasonRequired),
        Refusal::Invalid(CoverError::ReasonRequired | CoverError::NoteRequired) => auth.problem(ProblemCode::ReasonRequired),
        Refusal::Invalid(CoverError::SubstituteUnavailable) => auth.problem(ProblemCode::SubstituteUnavailable),
        Refusal::Invalid(_) | Refusal::InviteError(_) | Refusal::GrantError(_) => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Db(e) => auth.internal(e),
    }
}

async fn get_desk(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // The data view of the desk: its counts, filters and total (046).
    if query.contains_key("view") {
        use crate::web::office::attendance::cover as list;
        let tr = crate::page::translator_for_actor(&req.actor);
        let state = crate::data_view::ListState::parse(list::DESK, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let (items, raw) = list::desk_load(&req, tr, &state, today).await.map_err(|e| auth.internal(e))?;
        let mut body = crate::queue::answer(&state, &list::desk_spec(tr, String::new()), &items, &query, |id| raw.iter().find(|s| s.session_id == id).map(desk_item_json));
        body["date"] = json!(NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").unwrap_or(today).to_string());
        return Ok(reply(StatusCode::OK, &body));
    }
    let date = match query.get("date").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => today,
    };
    let items = cover::desk(&req.tx, date).await.map_err(|e| auth.internal(e))?;
    let json_items: Vec<Value> = items.iter().map(desk_item_json).collect();
    Ok(reply(StatusCode::OK, &json!({ "date": date.to_string(), "items": json_items })))
}

async fn print_desk(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    crate::web::office::attendance::cover::print_desk(auth, &config, &db, &services, &crate::queue::print_form(&body)).await
}

async fn get_options(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(opts) = cover::options(&req.tx, session_id, now_utc(&config)).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    Ok(reply(StatusCode::OK, &options_json(&opts, req.actor.role.is_office())))
}

async fn decide(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<crate::jobs::EventsQueue>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::DecideCover, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    let absence_id = input
        .get("absence_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let expected_decision_id = match input.get("expected_decision_id") {
        Some(Value::Null) | None => None,
        Some(Value::String(s)) if !s.is_empty() => {
            Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?)
        }
        Some(Value::String(_)) => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let kind = input
        .get("kind")
        .and_then(Value::as_str)
        .and_then(DecisionKind::parse)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let substitute_staff_id = match input.get("substitute_staff_id") {
        Some(Value::String(s)) if !s.is_empty() => {
            Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?)
        }
        Some(Value::Null) | None => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let override_reason = input.get("override_reason").and_then(Value::as_str);
    let note = input.get("note").and_then(Value::as_str);
    let change_reason = input.get("change_reason").and_then(Value::as_str);
    let invite_email = input.get("invite_email").and_then(Value::as_str);
    let allow_announcements = input
        .get("allow_announcements")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let tok = Token::generate();
    let res = cover::decide_at_desk(
        &req,
        &DecideInput {
            decision_id: uuid_v7((config.now_ms)()),
            assignment_id: uuid_v7((config.now_ms)()),
            outbox_id: uuid_v7((config.now_ms)()),
            invitation_id: uuid_v7((config.now_ms)()),
            membership_id: uuid_v7((config.now_ms)()),
            grant_id: uuid_v7((config.now_ms)()),
            token_hash: tok.hash(),
            session_id,
            absence_id,
            expected_decision_id,
            kind,
            substitute_staff_id,
            override_reason,
            note,
            change_reason,
            invite_email,
            allow_announcements,
            now,
        },
    )
    .await
    .map_err(|r| map_cover_refusal(r, &auth))?;
    // 038 FR-009 to FR-011: the group request, in the same transaction, for request handlers only.
    let presence = input.get("presence").filter(|_| kind == DecisionKind::Cancelled);
    let ask = presence.and_then(|p| p.get("ask_guardians")).and_then(Value::as_bool).unwrap_or(presence.is_some());
    let mut group = None;
    if ask && domain::presence::is_request_handler(req.actor.role) {
        let place = presence.and_then(|p| p.get("waiting_place")).and_then(Value::as_str);
        let why = domain::presence::Reason::TeacherAbsent;
        let body = crate::session_cancel::group_body(crate::presence::school_translator(&req.actor), why, place);
        group = db::presence::group_send(&req, session_id, why, place, &body, uuid_v7((config.now_ms)()))
            .await
            .map_err(|r| crate::api::presence::problem(&auth, r))?;
    }
    let delay = db::presence::escalation_minutes(&req.tx).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let mut out = decision_json(&res);
    if let Some(g) = group {
        out["presence_group_id"] = json!(g.group_id);
        crate::presence::after_send(queue.as_ref().map(|q| &q.0), school, g.intents, &g.requests, delay).await;
    } else if out.is_object() {
        out["presence_group_id"] = Value::Null;
    }
    Ok(reply(StatusCode::OK, &out))
}

async fn get_history(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let items = cover::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    let arr: Vec<Value> = items.iter().map(decision_json).collect();
    Ok(reply(StatusCode::OK, &Value::Array(arr)))
}

async fn print_history(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(params): Path<HashMap<String, String>>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::office::attendance::cover::print_history(auth, &config, &db, &services, &params, &form).await
}
