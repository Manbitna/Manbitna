//! JSON API of feature 003, schedules (T116; contracts/openapi.yaml `/m/{membershipId}/sessions`,
//! `/sessions/{id}`, `/my/sessions`, `/students/{id}/sessions` and `/today`). The same reads as the web pages
//! (`db::timetable::reads`).
//!
//! Windows are half-open `[from, to)` and at most 31 days. The teacher reads their own sessions through
//! `app.session_teacher_of_record` (cover appears with no change once feature 004 replaces it). A student or a
//! guardian reads published sessions only: no draft, no holiday-cancelled session (a `closure` is in the office's
//! `/today`), no teacher phone number; the reach of a child is re-checked on every read, inside the one query. Every
//! session carries what differs from the usual timetable (`changes`) for the "changed" marks of FR-019.

use std::collections::HashMap;

use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::timetable::reads::{Filter, Reach, SessionView};
use domain::{Action, Role};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::api::staff::allow;
use crate::api::timetable::path_id;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::page::translator_for_actor;
use crate::schedule::session_json;

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/sessions"), get(sessions))
        .route(&format!("{m}/sessions/{{sessionId}}"), get(session))
        .route(&format!("{m}/my/sessions"), get(my_sessions))
        .route(&format!("{m}/students/{{studentId}}/sessions"), get(student_sessions))
        .route(&format!("{m}/today"), get(today))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
    };
}

/// `from` and `to` of a request: both required, ISO dates, `to` after `from`, at most 31 days.
fn window(query: &HashMap<String, String>, auth: &Auth, tr: i18n::Translator) -> Result<(NaiveDate, NaiveDate), Problem> {
    let mut errors: Vec<(&str, String)> = Vec::new();
    let mut date = |name: &'static str| -> Option<NaiveDate> {
        domain::calendar::parse_date(query.get(name).map_or("", String::as_str)).map_err(|key| errors.push((name, tr.t(key)))).ok()
    };
    let (from, to) = (date("from"), date("to"));
    let (Some(from), Some(to)) = (from, to) else { return Err(crate::api::validation(&axum::http::HeaderMap::new(), &errors)) };
    if to <= from || (to - from).num_days() > 31 {
        let mut p = auth.problem(ProblemCode::ValidationFailed);
        p.errors.insert("to".into(), tr.t("schedule-error-window"));
        return Err(p);
    }
    Ok((from, to))
}

fn uuid_query(query: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Option<Uuid>, Problem> {
    match query.get(key).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => Uuid::parse_str(v).map(Some).map_err(|_| auth.problem(ProblemCode::ValidationFailed)),
    }
}

fn list_json(views: &[SessionView]) -> Value {
    Value::Array(views.iter().map(session_json).collect())
}

async fn sessions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    allow(&auth, &req, Action::ViewSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let status = query.get("status").filter(|s| !s.is_empty()).cloned();
    if status.as_deref().is_some_and(|s| !["scheduled", "changed", "cancelled", "taught"].contains(&s)) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let filter = Filter {
        group_id: uuid_query(&query, "group_id", &auth)?,
        teacher_id: uuid_query(&query, "teacher_id", &auth)?,
        room_id: uuid_query(&query, "room_id", &auth)?,
        status,
    };
    let views = db::timetable::reads::office_sessions(&req.tx, from, to, &filter).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &list_json(&views)))
}

async fn my_sessions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    allow(&auth, &req, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let views = db::timetable::reads::teacher_sessions(&req.tx, req.actor.person_id, from, to).await.map_err(|e| auth.internal(e))?;
    let shown: Vec<SessionView> = views.into_iter().filter(|v| !v.is_holiday()).collect();
    Ok(reply(StatusCode::OK, &list_json(&shown)))
}

/// How the signed-in person reaches a child's schedule, from the access policy's role rule: the office reads any
/// child of the school, a guardian needs a current link and a student the record that is their own (both
/// re-checked in the one query of the read). Anyone else has no right to it.
fn reach_of(role: Role) -> Option<Reach> {
    match role {
        Role::Director | Role::Administrator => Some(Reach::Office),
        Role::Guardian => Some(Reach::Guardian),
        Role::Student => Some(Reach::Student),
        Role::Teacher | Role::FinanceOfficer => None,
    }
}

async fn student_sessions(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student = path_id(&params, "studentId", &auth)?;
    begin!(auth, db, conn, req);
    let Some(reach) = reach_of(req.actor.role) else { return Err(auth.problem(ProblemCode::Forbidden)) };
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let week = db::timetable::reads::family_week(&req.tx, req.actor.person_id, reach, student, today, from, to).await.map_err(|e| auth.internal(e))?;
    match week {
        Some(w) => Ok(reply(StatusCode::OK, &list_json(&w.sessions))),
        None => Err(auth.problem(ProblemCode::Forbidden)),
    }
}

async fn session(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "sessionId", &auth)?;
    begin!(auth, db, conn, req);
    let internal = |e: db::Error| auth.internal(e);
    let view = db::timetable::reads::office_session(&req.tx, id).await.map_err(internal)?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let person = req.actor.person_id;
    let next = view.date.succ_opt().unwrap_or(view.date);
    let allowed = match req.actor.role {
        Role::Director | Role::Administrator => true,
        // A teacher reads the sessions they teach: the teacher of record, so cover too once 004 exists.
        Role::Teacher => db::timetable::reads::teacher_sessions(&req.tx, person, view.date, next).await.map_err(internal)?.iter().any(|v| v.id == id),
        Role::Student => match db::relationships::student_of_person(&req.tx, person).await.map_err(internal)? {
            Some(student) => {
                let today = db::timetable::today(&req).await.map_err(internal)?;
                db::timetable::reads::family_week(&req.tx, person, Reach::Student, student, today, view.date, next)
                    .await
                    .map_err(internal)?
                    .is_some_and(|w| w.sessions.iter().any(|v| v.id == id))
            }
            None => false,
        },
        Role::Guardian => {
            let today = db::timetable::today(&req).await.map_err(internal)?;
            let children = crate::family::children(&req, today).await.map_err(internal)?;
            let mut found = false;
            for child in children {
                let week = db::timetable::reads::family_week(&req.tx, person, Reach::Guardian, child.student_id, today, view.date, next).await.map_err(internal)?;
                if week.is_some_and(|w| w.sessions.iter().any(|v| v.id == id)) {
                    found = true;
                    break;
                }
            }
            found
        }
        Role::FinanceOfficer => false,
    };
    if !allowed || (req.actor.role != Role::Director && req.actor.role != Role::Administrator && view.is_holiday()) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    Ok(reply(StatusCode::OK, &session_json(&view)))
}

async fn today(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    allow(&auth, &req, Action::ViewSchedule)?;
    let internal = |e: db::Error| auth.internal(e);
    let local = db::timetable::today(&req).await.map_err(internal)?;
    let date = match query.get("date").filter(|d| !d.is_empty()) {
        None => local,
        Some(d) => domain::calendar::parse_date(d).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
    };
    let views = db::timetable::reads::office_today(&req.tx, date).await.map_err(internal)?;
    let data = crate::schedule::today_of(&views);
    let closure = db::calendar::exceptions::list(&req.tx, Some("published"), Some(date), Some(date.succ_opt().unwrap_or(date)))
        .await
        .map_err(internal)?
        .into_iter()
        .next();
    use chrono::Datelike;
    let is_teaching_day = !req.actor.school.weekend_days.contains(&(date.weekday().number_from_monday() as i16)) && closure.is_none();
    let body = json!({
        "date": date.to_string(),
        "is_teaching_day": is_teaching_day,
        "closure": closure.as_ref().map(crate::api::calendar::exception_json),
        "groups": data.groups.iter().map(|(id, label, views)| json!({
            "group": { "id": id, "label": label },
            "sessions": views.iter().map(session_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "needs_teacher": data.needs_teacher.iter().map(session_json).collect::<Vec<_>>(),
        "counts": { "scheduled": data.scheduled, "changed": data.changed, "cancelled": data.cancelled },
    });
    Ok(reply(StatusCode::OK, &body))
}
