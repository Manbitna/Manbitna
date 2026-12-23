//! JSON API of feature 003, groups (T060; contracts/openapi.yaml `/m/{membershipId}/groups` and its
//! `archive`, `teachers`, `enrolments` and `roster`, `/teaching-assignments/{id}/end`,
//! `/group-enrolments/{id}/end`, `/group-enrolments/transfer` and `/students/{id}/enrolments`). The same
//! rules and the same audit trail as the web pages: both call `crate::groups`.
//!
//! Dates are school-local `YYYY-MM-DD`; `ends_on` is the exclusive end, and an end or a transfer sends
//! `effective_on`, the first day the change applies (today or later: `effective_date_in_past`). The
//! office lists and manages every group; a teacher lists the groups they teach today and reads a
//! roster only while an assignment covers the date asked, **names only** (never a number). Adding a
//! student to a full group answers 409 `capacity_exceeded` with `can_override: true`; the same call
//! with `capacity_override_reason` goes through. A student's history is the office's, or a teacher who
//! reaches the student today, and the override reason is the office's alone.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::groups::{EnrolmentRow, GroupQuery, GroupRow, TeacherRef};
use db::staff::directory::Assignment;
use domain::{Action, Role};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::staff::{allow, object, problem_of, text};
use crate::api::reply;
use crate::auth::Auth;
use crate::data_view::ListState;
use crate::api::read_json;
use crate::services::Services;
use crate::web::teacher::groups as web;
use crate::groups::{self, AssignForm, EndForm, EnrolForm, Failed, GroupForm, GroupUpdateForm, LoadError, TransferForm};
use crate::http::{Db, Problem, ProblemCode, Surface, uuid_v7};
use crate::page::translator_for_actor;

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/groups"), get(list).post(create))
        .route(&format!("{m}/groups/print"), post(print_list))
        .route(&format!("{m}/groups/{{groupId}}/roster/print"), post(print_roster))
        .route(&format!("{m}/groups/{{groupId}}"), get(one).patch(change))
        .route(&format!("{m}/groups/{{groupId}}/archive"), post(archive))
        .route(&format!("{m}/groups/{{groupId}}/teachers"), get(teachers).post(assign))
        .route(&format!("{m}/teaching-assignments/{{assignmentId}}/end"), post(end_assignment))
        .route(&format!("{m}/groups/{{groupId}}/enrolments"), get(enrolments).post(add))
        .route(&format!("{m}/group-enrolments/transfer"), post(transfer))
        .route(&format!("{m}/group-enrolments/{{enrolmentId}}/end"), post(end_enrolment))
        .route(&format!("{m}/groups/{{groupId}}/roster"), get(roster))
        .route(&format!("{m}/students/{{studentId}}/enrolments"), get(student_enrolments))
}

// ---------------------------------------------------------------------------------------------
// Shapes

fn opt_date(d: Option<chrono::NaiveDate>) -> Value {
    d.map_or(Value::Null, |d| json!(d.to_string()))
}

/// openapi `Group`: the roster size is today's, the teachers are those assigned today.
fn group_json(g: &GroupRow, teachers: &[TeacherRef]) -> Value {
    json!({
        "id": g.id, "programme_id": g.programme_id, "programme_name": g.programme_name,
        "term_id": g.term_id, "term_label": g.term_label, "label": g.label, "capacity": g.capacity,
        "academic_year_id": g.academic_year_id, "academic_year_label": g.academic_year_label,
        "active_from": g.active_from.to_string(), "active_until": g.active_until.to_string(),
        "student_count": g.student_count, "archived": g.archived,
        "teachers": teachers.iter().map(|t| json!({ "id": t.staff_id, "name": t.name })).collect::<Vec<_>>(),
    })
}

fn assignment_json(a: &Assignment) -> Value {
    json!({
        "id": a.id, "group_id": a.group_id, "group_label": a.group_label, "staff_id": a.staff_id,
        "staff_name": a.staff_name, "starts_on": a.starts_on.to_string(), "ends_on": opt_date(a.ends_on),
        "ended_reason": a.ended_reason,
    })
}

/// openapi `Enrolment`. The capacity override reason is the office's: a teacher never reads it.
fn enrolment_json(e: &EnrolmentRow, office: bool) -> Value {
    let mut body = json!({
        "id": e.id, "group_id": e.group_id, "group_label": e.group_label, "programme_name": e.programme_name,
        "student_id": e.student_id, "student_name": e.student_name, "starts_on": e.starts_on.to_string(),
        "ends_on": opt_date(e.ends_on), "ended_reason": e.ended_reason, "transferred_from_id": e.transferred_from_id,
    });
    if let (true, Value::Object(map)) = (office, &mut body) {
        map.insert("capacity_override_reason".into(), json!(e.capacity_override_reason));
    }
    body
}

// ---------------------------------------------------------------------------------------------
// Plumbing

/// A refusal as the contract's problem. A capacity refusal carries `can_override`.
fn problem_of_failed(failed: Failed, req: &Request<'_>, auth: &Auth) -> Problem {
    let tr = translator_for_actor(&req.actor);
    match failed {
        Failed::Refused(r) => problem_of(r, tr, auth),
        Failed::CapacityExceeded(_) => {
            let mut p = Problem::new(ProblemCode::CapacityExceeded, Surface::Api, tr);
            p.can_override = true;
            p
        }
    }
}

fn load_problem(e: LoadError, auth: &Auth) -> Problem {
    match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    }
}

fn path_id(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(key).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, $action)?;
    };
}

/// The office or a teacher (a group list and a group page are theirs, narrowed to what they teach).
fn office_or_teacher(auth: &Auth, req: &Request<'_>) -> Result<(), Problem> {
    if groups::office(&req.actor) || req.actor.role == Role::Teacher { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

fn date_param(query: &HashMap<String, String>, key: &str, req: &Request<'_>, auth: &Auth) -> Result<Option<chrono::NaiveDate>, Problem> {
    match query.get(key).filter(|d| !d.is_empty()) {
        None => Ok(None),
        Some(d) => domain::calendar::parse_date(d).map(Some).map_err(|k| {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert(key.to_string(), translator_for_actor(&req.actor).t(k));
            p
        }),
    }
}

/// The group after a write, in the same transaction.
async fn group_after(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<Value, Problem> {
    let today = db::groups::today(req).await.map_err(|e| auth.internal(e))?;
    let group = db::groups::get(&req.tx, id, today).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let teachers = db::groups::teachers_on(&req.tx, &[id], today).await.map_err(|e| auth.internal(e))?.remove(&id).unwrap_or_default();
    Ok(group_json(&group, &teachers))
}

// ---------------------------------------------------------------------------------------------
// Groups

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office_or_teacher(&auth, &req)?;
    let offset: i64 = query.get("cursor").and_then(|c| c.parse().ok()).filter(|o| *o >= 0).unwrap_or(0);
    let uuid = |key: &str| -> Result<Option<Uuid>, Problem> {
        match query.get(key).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) => Uuid::parse_str(v).map(Some).map_err(|_| {
                let mut p = auth.problem(ProblemCode::ValidationFailed);
                p.errors.insert(key.to_string(), translator_for_actor(&req.actor).t("validation-choice-invalid"));
                p
            }),
        }
    };
    let q = GroupQuery {
        term_id: uuid("term_id")?,
        academic_year_id: uuid("academic_year_id")?,
        programme_id: uuid("programme_id")?,
        q: query.get("q").cloned().filter(|q| !q.trim().is_empty()),
        include_archived: query.get("include_archived").is_some_and(|v| v == "true" || v == "1") && groups::office(&req.actor),
        taught_by_person: None,
        limit: groups::PAGE_SIZE + 1,
        offset,
    };
    let rows = groups::list(&req, q).await.map_err(|e| auth.internal(e))?;
    let more = rows.len() as i64 > groups::PAGE_SIZE;
    let items: Vec<Value> = rows.iter().take(groups::PAGE_SIZE as usize).map(|(g, t)| group_json(g, t)).collect();
    let next = more.then(|| (offset + groups::PAGE_SIZE).to_string());
    Ok(reply(StatusCode::OK, &json!({ "items": items, "next_cursor": next })))
}

async fn one(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office_or_teacher(&auth, &req)?;
    let detail = groups::load(&req, id, None).await.map_err(|e| load_problem(e, &auth))?;
    Ok(reply(StatusCode::OK, &group_json(&detail.group, &detail.teachers_on)))
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let capacity = match input.get("capacity") {
        None | Some(Value::Null) => String::new(),
        Some(Value::Number(n)) => n.to_string(),
        Some(_) => "x".to_string(),
    };
    let form = GroupForm {
        programme_id: text(&input, "programme_id").unwrap_or_default(),
        term_id: text(&input, "term_id").unwrap_or_default(),
        academic_year_id: text(&input, "academic_year_id").unwrap_or_default(),
        active_from: text(&input, "active_from").unwrap_or_default(),
        active_until: text(&input, "active_until").unwrap_or_default(),
        label: text(&input, "label").unwrap_or_default(),
        capacity,
    };
    let id = uuid_v7((config.now_ms)());
    match groups::create_group(&req, id, &form).await {
        Ok(_) => {
            let body = group_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &body))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

async fn change(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = GroupUpdateForm {
        label: input.get("label").map(|v| v.as_str().unwrap_or_default().to_string()),
        // `null` clears the capacity; a number sets it.
        capacity: input.get("capacity").map(|v| match v {
            Value::Null => String::new(),
            Value::Number(n) => n.to_string(),
            _ => "x".to_string(),
        }),
    };
    match groups::update_group(&req, id, &form).await {
        Ok(_) => {
            let body = group_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

async fn archive(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    match groups::archive_group(&req, id, &text(&input, "reason").unwrap_or_default()).await {
        Ok(_) => {
            let body = group_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Teaching assignments

async fn teachers(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let today = db::groups::today(&req).await.map_err(|e| auth.internal(e))?;
    if db::groups::get(&req.tx, id, today).await.map_err(|e| auth.internal(e))?.is_none() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let rows = db::groups::assignments_of_group(&req.tx, id).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(assignment_json).collect())))
}

async fn assign(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let group_id = path_id(&params, "groupId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = AssignForm { staff_id: text(&input, "staff_id").unwrap_or_default(), starts_on: text(&input, "starts_on").unwrap_or_default() };
    match groups::assign_teacher(&req, uuid_v7((config.now_ms)()), group_id, &form).await {
        Ok(assignment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &assignment_json(&assignment)))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

fn end_form(input: &serde_json::Map<String, Value>) -> EndForm {
    EndForm { effective_on: text(input, "effective_on").unwrap_or_default(), reason: text(input, "reason").unwrap_or_default() }
}

async fn end_assignment(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "assignmentId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    match groups::end_assignment(&req, id, &end_form(&input)).await {
        Ok(assignment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &assignment_json(&assignment)))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Memberships

async fn enrolments(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewGroups);
    let today = db::groups::today(&req).await.map_err(|e| auth.internal(e))?;
    if db::groups::get(&req.tx, id, today).await.map_err(|e| auth.internal(e))?.is_none() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let include_ended = query.get("include_ended").is_some_and(|v| v == "true" || v == "1");
    let rows = db::groups::enrolments_of_group(&req.tx, id, include_ended, today).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(|e| enrolment_json(e, true)).collect())))
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let group_id = path_id(&params, "groupId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let form = EnrolForm {
        student_id: text(&input, "student_id").unwrap_or_default(),
        starts_on: text(&input, "starts_on").unwrap_or_default(),
        capacity_override_reason: text(&input, "capacity_override_reason").unwrap_or_default(),
    };
    match groups::add_student(&req, uuid_v7((config.now_ms)()), group_id, &form).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &enrolment_json(&enrolment, true)))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

async fn end_enrolment(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "enrolmentId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    match groups::end_enrolment(&req, id, &end_form(&input)).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &enrolment_json(&enrolment, true)))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

async fn transfer(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageEnrolments);
    let form = TransferForm {
        student_id: text(&input, "student_id").unwrap_or_default(),
        from_group_id: text(&input, "from_group_id").unwrap_or_default(),
        to_group_id: text(&input, "to_group_id").unwrap_or_default(),
        effective_on: text(&input, "effective_on").unwrap_or_default(),
        reason: text(&input, "reason").unwrap_or_default(),
        capacity_override_reason: text(&input, "capacity_override_reason").unwrap_or_default(),
    };
    match groups::transfer(&req, uuid_v7((config.now_ms)()), &form).await {
        Ok(enrolment) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &enrolment_json(&enrolment, true)))
        }
        Err(failed) => Err(problem_of_failed(failed, &req, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Rosters and a student's history

async fn roster(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // 046: the class roster as a list, for the teacher of the group today. Asked for by `view` only,
    // so installed apps, which refuse keys they do not know, keep the names-only answer.
    if query.contains_key("view") {
        if req.actor.role != Role::Teacher {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        let detail = groups::load(&req, id, None).await.map_err(|e| load_problem(e, &auth))?;
        let state = ListState::parse(web::ROSTER, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let (list, counts) = web::roster_list(&req, &auth, id, &state, None).await?;
        let entries: Vec<Value> = list
            .rows
            .iter()
            .map(|r| {
                json!({ "student_id": r.id, "name": r.name,
                    "absence": r.cells[1].text, "memorization": r.cells[2].text, "repetition": r.cells[3].text })
            })
            .collect();
        let views: Vec<Value> = counts.iter().map(|(key, count)| json!({ "key": key, "count": count })).collect();
        return Ok(reply(StatusCode::OK, &json!({ "group_id": id, "on": detail.on.to_string(), "entries": entries, "views": views, "total": list.rows.len() })));
    }
    let on = date_param(&query, "on", &req, &auth)?;
    // The policy decides, on the date asked, from the database: the office always, a teacher only
    // while an assignment covers that date, nobody else.
    let detail = groups::load(&req, id, on).await.map_err(|e| load_problem(e, &auth))?;
    let entries: Vec<Value> = detail.roster.iter().map(|r| json!({ "student_id": r.student_id, "name": r.name })).collect();
    Ok(reply(StatusCode::OK, &json!({ "group_id": id, "on": detail.on.to_string(), "entries": entries })))
}

async fn print_list(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    web::groups_document(auth, &db, &services, &form).await
}

async fn print_roster(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "groupId", &auth)?;
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    web::roster_document(auth, &db, &services, id, &form).await
}

async fn student_enrolments(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "studentId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let office = groups::office(&req.actor);
    let (_, rows) = groups::student_history(&req, id).await.map_err(|e| load_problem(e, &auth))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(|e| enrolment_json(e, office)).collect())))
}
