//! The absence operations of feature 004's JSON API (T054; contracts/openapi.yaml):
//! `listAbsences`, `reportAbsence`, `getAbsence`, `updateAbsence`, `confirmAbsence`,
//! `withdrawAbsence`, `amendAbsence`, under `/api/v1/m/{membershipId}/absences…`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use db::absences::{self, AbsenceRow, AffectedSession, AmendAbsence, DecisionSummary, ListFilter, NewAbsence, Refusal};
use domain::absence::{AbsenceError, AbsenceStatus};
use domain::{Action, Resource};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
pub use crate::web::attendance_ui::{allow_action, now_utc, school_today};

/// The routes of the absence operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/absences"), get(list).post(report))
        .route(&format!("{m}/absences/print"), post(print_absences))
        .route(&format!("{m}/absences/mine/print"), post(print_mine))
        .route(&format!("{m}/absences/{{absenceId}}"), get(get_one).patch(update))
        .route(&format!("{m}/absences/{{absenceId}}/confirm"), post(confirm))
        .route(&format!("{m}/absences/{{absenceId}}/withdraw"), post(withdraw))
        .route(&format!("{m}/absences/{{absenceId}}/amend"), post(amend))
        .route(&format!("{m}/absences/{{absenceId}}/sessions"), get(view_affected))
        .route(&format!("{m}/absences/{{absenceId}}/sessions/print"), post(print_affected))
}

pub fn decision_json(d: &DecisionSummary) -> Value {
    let substitute = d.substitute_staff_id.map(|sid| {
        json!({
            "staff_id": sid,
            "name": d.substitute_name.clone().unwrap_or_default(),
            "override_flags": d.override_flags.iter().map(|f| f.as_str()).collect::<Vec<_>>(),
            "override_reason": d.override_reason,
            "invited": d.invited,
        })
    });
    json!({
        "id": d.id,
        "session_id": d.session_id,
        "absence_id": d.absence_id,
        "kind": d.kind.as_str(),
        "note": d.note,
        "change_reason": d.change_reason,
        "late": d.late,
        "decided_by": d.decided_by_name,
        "decided_at": d.decided_at.to_rfc3339(),
        "substitute": substitute,
        "superseded_at": d.superseded_at.map(|t| t.to_rfc3339()),
        "end_cause": d.end_cause.map(|c| c.as_str()),
    })
}

pub fn desk_item_json(s: &AffectedSession) -> Value {
    let room = s.room_id.map(|id| json!({ "id": id, "name": s.room_name.clone().unwrap_or_default() }));
    json!({
        "session": {
            "id": s.session_id,
            "group": { "id": s.group_id, "label": s.group_label },
            "session_date": s.session_date.to_string(),
            "start_time": s.start_time.format("%H:%M").to_string(),
            "end_time": s.end_time.format("%H:%M").to_string(),
            "room": room,
            "status": s.session_status,
        },
        "absence_id": s.absence_id,
        "absence_status": s.absence_status.as_str(),
        "absent_teacher": { "id": s.absent_staff_id, "name": s.absent_staff_name },
        "state": s.state.as_str(),
        "decision": s.decision.as_ref().map(decision_json),
    })
}

pub fn absence_json(a: &AbsenceRow, include_sessions: bool) -> Value {
    let mut obj = json!({
        "id": a.id,
        "staff": { "id": a.staff_id, "name": a.staff_name },
        "starts_at": a.starts_at.to_rfc3339(),
        "ends_at": a.ends_at.to_rfc3339(),
        "reason": a.reason,
        "status": a.status.as_str(),
        "reported_by": a.reported_by_name,
        "reported_at": a.reported_at.to_rfc3339(),
        "on_behalf": a.on_behalf,
        "entered_after_start": a.entered_after_start,
        "late_reason": a.late_reason,
        "confirmed_by": a.confirmed_by_name,
        "confirmed_at": a.confirmed_at.map(|t| t.to_rfc3339()),
        "withdrawn_reason": a.withdrawn_reason,
        "replaces_absence_id": a.replaces_absence_id,
    });
    if include_sessions && let Value::Object(map) = &mut obj {
        map.insert(
            "affected_sessions".into(),
            Value::Array(a.affected_sessions.iter().map(desk_item_json).collect()),
        );
    }
    obj
}

fn parse_dt(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|dt| dt.with_timezone(&Utc))
}

fn parse_uuid(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

pub fn map_refusal(r: Refusal, auth: &Auth) -> Problem {
    match r {
        Refusal::Invalid(AbsenceError::LateReasonRequired) => auth.problem(ProblemCode::LateReasonRequired),
        Refusal::Invalid(AbsenceError::ReasonRequired) => auth.problem(ProblemCode::ReasonRequired),
        Refusal::Invalid(_) => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Overlaps(existing) => {
            let mut p = auth.problem(ProblemCode::AbsenceOverlaps);
            p.details.insert("existing_absence_id".into(), json!(existing));
            p
        }
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::StatusInvalid => auth.problem(ProblemCode::AbsenceStatusInvalid),
        Refusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        Refusal::Db(e) => auth.internal(e),
    }
}

async fn has_cover_desk(req: &db::context::Request<'_>, today: NaiveDate) -> bool {
    allow_action(req, Action::CoverDesk, &Resource::School(req.actor.school_id), today).await
}

async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    let is_desk = has_cover_desk(&req, today).await;
    let can_report = allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), today).await;
    if !is_desk && !can_report {
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    // The data view of the desk's list: its counts, filters and total (046).
    if query.contains_key("view") {
        use crate::web::office::attendance::absences as list;
        if !is_desk {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        let tr = crate::page::translator_for_actor(&req.actor);
        let pairs = query.iter().map(|(k, v)| (if k == "staff_id" { "teacher" } else { k.as_str() }, v.as_str()));
        let state = crate::data_view::ListState::parse(list::DEF, pairs);
        let (items, raw) = list::load(&req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
        let body = crate::queue::answer(&state, &list::spec(tr, String::new()), &items, &query, |id| raw.iter().find(|a| a.id == id).map(|a| absence_json(a, false)));
        return Ok(reply(StatusCode::OK, &body));
    }

    let status = match query.get("status").filter(|s| !s.is_empty()) {
        Some(s) => Some(AbsenceStatus::parse(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let from = match query.get("from").filter(|s| !s.is_empty()) {
        Some(s) => Some(NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let to = match query.get("to").filter(|s| !s.is_empty()) {
        Some(s) => Some(NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let staff_id = if is_desk {
        match query.get("staff_id").filter(|s| !s.is_empty()) {
            Some(s) => Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
            None => None,
        }
    } else {
        // Teacher without cover-desk access sees only her own absences.
        let own = absences::staff_id_for_person(&req.tx, req.actor.person_id, today)
            .await
            .map_err(|e| auth.internal(e))?;
        let Some(own_id) = own else {
            return Ok(reply(StatusCode::OK, &json!({ "items": [], "next_cursor": null })));
        };
        if let Some(req_staff) = query.get("staff_id").filter(|s| !s.is_empty())
            && Uuid::parse_str(req_staff).ok() != Some(own_id)
        {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        Some(own_id)
    };
    let limit = query.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(100).clamp(1, 200);
    let offset = query.get("cursor").and_then(|s| s.parse::<i64>().ok()).filter(|n| *n >= 0).unwrap_or(0);

    let (items, more) = absences::list(&req.tx, &ListFilter { status, staff_id, from, to, limit, offset })
        .await
        .map_err(|e| auth.internal(e))?;
    let next = more.then(|| (offset + limit).to_string());
    let json_items: Vec<Value> = items.iter().map(|a| absence_json(a, false)).collect();
    Ok(reply(StatusCode::OK, &json!({ "items": json_items, "next_cursor": next })))
}

async fn report(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::ReportAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    let starts_at = input
        .get("starts_at")
        .and_then(Value::as_str)
        .and_then(parse_dt)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let ends_at = input
        .get("ends_at")
        .and_then(Value::as_str)
        .and_then(parse_dt)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let reason = input.get("reason").and_then(Value::as_str);
    let late_reason = input.get("late_reason").and_then(Value::as_str);

    let own_staff = absences::staff_id_for_person(&req.tx, req.actor.person_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let requested_staff = match input.get("staff_id") {
        Some(Value::String(s)) if !s.is_empty() => {
            Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?)
        }
        Some(Value::Null) | None => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };

    let (staff_id, on_behalf) = match requested_staff {
        Some(sid) if Some(sid) != own_staff => {
            if !has_cover_desk(&req, today).await {
                return Err(auth.problem(ProblemCode::Forbidden));
            }
            (sid, true)
        }
        Some(sid) => (sid, false),
        None => {
            let sid = own_staff.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
            (sid, false)
        }
    };

    let id = uuid_v7((config.now_ms)());
    let outbox_id = uuid_v7((config.now_ms)());
    let row = absences::report(
        &req,
        &NewAbsence {
            id,
            outbox_id,
            staff_id,
            starts_at,
            ends_at,
            reason,
            on_behalf,
            late_reason,
            reported_at: now,
            // Whoever holds the cover desk may confirm (FR-041).
            confirm: on_behalf.then(|| uuid_v7((config.now_ms)())),
        },
    )
    .await
    .map_err(|r| map_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &absence_json(&row, true)))
}

/// The sessions an absence hits as a data view: to decide, decided (046). The desk's people only.
async fn view_affected(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    use crate::web::office::attendance::absences as list;
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !has_cover_desk(&req, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = crate::data_view::ListState::parse(list::AFFECTED, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let items = list::affected_items(&req, tr, &row);
    let body = crate::queue::answer(&state, &list::affected_spec(tr, String::new()), &items, &query, |id| row.affected_sessions.iter().find(|s| s.session_id == id).map(desk_item_json));
    Ok(reply(StatusCode::OK, &body))
}

async fn print_affected(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    crate::web::office::attendance::absences::print_affected(auth, &config, &db, &services, id, &crate::queue::print_form(&body)).await
}

async fn print_absences(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    crate::web::office::attendance::absences::print_list(auth, &config, &db, &services, &crate::queue::print_form(&body)).await
}

async fn get_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    let is_desk = has_cover_desk(&req, today).await;
    let Some(row) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if !is_desk && row.staff_person_id != req.actor.person_id {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    Ok(reply(StatusCode::OK, &absence_json(&row, true)))
}

async fn update(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    let is_desk = has_cover_desk(&req, today).await;
    let Some(existing) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if !is_desk && existing.reported_by != req.actor.membership_id && existing.staff_person_id != req.actor.person_id {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let starts_at = match input.get("starts_at") {
        Some(Value::String(s)) => Some(parse_dt(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let ends_at = match input.get("ends_at") {
        Some(Value::String(s)) => Some(parse_dt(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let reason = match input.get("reason") {
        Some(Value::String(s)) => Some(Some(s.as_str())),
        Some(Value::Null) => Some(None),
        None => None,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let row = absences::update(&req, id, starts_at, ends_at, reason)
        .await
        .map_err(|r| map_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &absence_json(&row, true)))
}

async fn confirm(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ConfirmAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let row = absences::confirm(&req, id, uuid_v7((config.now_ms)()))
        .await
        .map_err(|r| map_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &absence_json(&row, true)))
}

async fn withdraw(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let input = object(&headers, &body)?;
    let reason = input.get("reason").and_then(Value::as_str).unwrap_or("");
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    let is_desk = has_cover_desk(&req, today).await;
    let Some(existing) = absences::get(&req.tx, id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let is_owner = existing.reported_by == req.actor.membership_id || existing.staff_person_id == req.actor.person_id;
    let allowed = is_desk || (is_owner && existing.status == AbsenceStatus::Reported);
    if !allowed {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let row = absences::withdraw(&req, id, uuid_v7((config.now_ms)()), reason)
        .await
        .map_err(|r| map_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &absence_json(&row, true)))
}

async fn amend(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = parse_uuid(&params, "absenceId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::AmendAbsence, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let starts_at = input
        .get("starts_at")
        .and_then(Value::as_str)
        .and_then(parse_dt)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let ends_at = input
        .get("ends_at")
        .and_then(Value::as_str)
        .and_then(parse_dt)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let reason = input.get("reason").and_then(Value::as_str);
    let change_reason = input.get("change_reason").and_then(Value::as_str).unwrap_or("");
    let row = absences::amend(
        &req,
        &AmendAbsence {
            original_id: id,
            replacement_id: uuid_v7((config.now_ms)()),
            withdrawn_outbox_id: uuid_v7((config.now_ms)()),
            confirmed_outbox_id: uuid_v7((config.now_ms)()),
            starts_at,
            ends_at,
            reason,
            change_reason,
        },
    )
    .await
    .map_err(|r| map_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &absence_json(&row, true)))
}

async fn print_mine(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::teacher::attendance::absences::print_mine(auth, &config, &db, &services, &form).await
}
