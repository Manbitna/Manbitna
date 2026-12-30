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

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::timetable::reads::{self, CalendarViewer, Filter, Reach, SessionView, Subject};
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
use crate::web::subject_week::{LinkSet, may_view};

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/sessions"), get(sessions))
        .route(&format!("{m}/sessions/{{sessionId}}"), get(session))
        .route(&format!("{m}/my/sessions"), get(my_sessions))
        .route(&format!("{m}/students/{{studentId}}/sessions"), get(student_sessions))
        .route(&format!("{m}/groups/{{groupId}}/sessions"), get(group_sessions))
        .route(&format!("{m}/calendar/week"), get(calendar_week))
        .route(&format!("{m}/today"), get(today))
        .route(
            &format!("{m}/today/print"),
            axum::routing::post(print_today),
        )
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
    };
}

/// `from` and `to` of a request: both required, ISO dates, `to` after `from`, at most 31 days.
pub(crate) fn window(query: &HashMap<String, String>, auth: &Auth, tr: i18n::Translator) -> Result<(NaiveDate, NaiveDate), Problem> {
    let mut errors: Vec<(&str, String)> = Vec::new();
    let mut date = |name: &'static str| -> Option<NaiveDate> {
        domain::calendar::parse_date(query.get(name).map_or("", String::as_str)).map_err(|key| errors.push((name, tr.t(key)))).ok()
    };
    let (from, to) = (date("from"), date("to"));
    let (Some(from), Some(to)) = (from, to) else {
        return Err(crate::api::validation(&axum::http::HeaderMap::new(), &errors));
    };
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

fn list_json(views: &[SessionView], tr: i18n::Translator) -> Value {
    Value::Array(views.iter().map(|v| session_json(v, tr)).collect())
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
    Ok(reply(StatusCode::OK, &list_json(&views, crate::page::translator_for_actor(&req.actor))))
}

async fn my_sessions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    allow(&auth, &req, Action::ViewOwnSchedule)?;
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let views = db::timetable::reads::teacher_sessions(&req.tx, req.actor.person_id, from, to).await.map_err(|e| auth.internal(e))?;
    let shown: Vec<SessionView> = views.into_iter().filter(|v| !v.is_holiday()).collect();
    Ok(reply(StatusCode::OK, &list_json(&shown, crate::page::translator_for_actor(&req.actor))))
}

/// How the signed-in person reaches a child's schedule, from the access policy's role rule: the office reads any
/// child of the school, a teacher a pupil of a group they teach today (019 FR-010), a guardian needs a current
/// link and a student the record that is their own (all re-checked in the one query of the read). Anyone else
/// has no right to it.
fn reach_of(role: Role) -> Option<Reach> {
    match role {
        Role::Director | Role::Administrator => Some(Reach::Office),
        Role::Teacher => Some(Reach::Teacher),
        Role::Guardian => Some(Reach::Guardian),
        Role::Student => Some(Reach::Student),
        Role::FinanceOfficer => None,
    }
}

/// Exactly one subject among the query's `group_id`, `teacher_id`, `room_id` and `student_id` (019 contracts
/// "JSON API"); none or several is a validation error.
pub(crate) fn subject_query(query: &HashMap<String, String>, auth: &Auth) -> Result<Subject, Problem> {
    let mut found = Vec::new();
    for (key, make) in [("group_id", Subject::Group as fn(Uuid) -> Subject), ("teacher_id", Subject::Teacher), ("room_id", Subject::Room), ("student_id", Subject::Student)] {
        if let Some(id) = uuid_query(query, key, auth)? {
            found.push(make(id));
        }
    }
    match found.as_slice() {
        [one] => Ok(*one),
        _ => Err(auth.problem(ProblemCode::ValidationFailed)),
    }
}

/// Whether the actor may read `subject`'s week today (019 FR-009 to FR-012): the subject must exist in this
/// school and the policy must allow it, a pupil's reach being checked by its read. A refusal and an unknown
/// subject both answer `403 forbidden`, like the rest of 003's API. Returns today in the school.
async fn reach_subject(req: &db::context::Request<'_>, auth: &Auth, subject: Subject, from: NaiveDate, to: NaiveDate) -> Result<NaiveDate, Problem> {
    let internal = |e: db::Error| auth.internal(e);
    let (today, heading) = reads::subject_heading(&req.tx, subject, &req.actor.school.timezone).await.map_err(internal)?;
    let links = LinkSet::load(req, today).await.map_err(internal)?;
    if heading.is_none() || !may_view(&req.actor, subject, &links) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if let Subject::Student(id) = subject {
        let reach = reach_of(req.actor.role).ok_or_else(|| auth.problem(ProblemCode::Forbidden))?;
        if reads::family_week(&req.tx, req.actor.person_id, reach, id, today, from, to).await.map_err(internal)?.is_none() {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
    }
    Ok(today)
}

/// `GET /groups/{groupId}/sessions?from&to` (019): a group's week, for the office and for a teacher of the
/// group today. Holiday rows are left out, as on the other family and teacher reads.
async fn group_sessions(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let group = path_id(&params, "groupId", &auth)?;
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    reach_subject(&req, &auth, Subject::Group(group), from, to).await?;
    let filter = Filter { group_id: Some(group), ..Filter::default() };
    let views = reads::office_sessions(&req.tx, from, to, &filter).await.map_err(|e| auth.internal(e))?;
    let mut shown: Vec<SessionView> = views.into_iter().filter(|v| !v.is_holiday()).collect();
    if !req.actor.role.is_office() {
        // 038 FR-050: the reason stays with the direction and the session's own teacher.
        shown.iter_mut().for_each(|s| s.cancel_note = None);
    }
    Ok(reply(StatusCode::OK, &list_json(&shown, crate::page::translator_for_actor(&req.actor))))
}

/// `GET /calendar/week?from&to&{subject}` (019 research R3): the days of a subject's week, shaded by the
/// programmes the subject meets in. The subject's access is decided first, then the calendar is read.
async fn calendar_week(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let subject = subject_query(&query, &auth)?;
    // 019 FR-010: a teacher's own week. Their other subjects, a colleague included, go through the policy.
    let own = match subject {
        Subject::Teacher(id) if req.actor.role == Role::Teacher => {
            let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
            LinkSet::load(&req, today).await.map_err(|e| auth.internal(e))?.is_own(id)
        }
        _ => false,
    };
    if !own {
        reach_subject(&req, &auth, subject, from, to).await?;
    }
    let viewer = match (subject, req.actor.role) {
        (Subject::Teacher(_), Role::Teacher) => CalendarViewer::Teacher,
        (Subject::Student(student), Role::Guardian) => CalendarViewer::Family { reach: Reach::Guardian, student },
        (Subject::Student(student), Role::Student) => CalendarViewer::Family { reach: Reach::Student, student },
        _ => CalendarViewer::Subject(subject),
    };
    let days = reads::week_calendar(&req, viewer, from, to, None).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(days.iter().map(calendar_day_json).collect())))
}

async fn today_list(
    req: &db::context::Request<'_>,
    config: &Config,
    query: &HashMap<String, String>,
) -> db::Result<Value> {
    use crate::web::office::{session_list, today};
    let tr = translator_for_actor(&req.actor);
    let state = crate::data_view::ListState::parse(
        today::DEF,
        query.iter().map(|(k, v)| (k.as_str(), v.as_str())),
    );
    let (_, _, items, views, registers) = today::items(req, config, tr, &state).await?;
    let raw = |id: Uuid| {
        let item = items.iter().find(|i| i.id == id)?;
        let view = views.iter().find(|v| v.id == id)?;
        Some(session_list::json(item, view, tr, registers.of(view)))
    };
    Ok(crate::queue::answer(
        &state,
        &session_list::today_spec(tr, String::new()),
        &items,
        query,
        raw,
    ))
}

async fn print_today(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    crate::web::office::today::print_list(
        auth,
        &config,
        &db,
        &services,
        &crate::queue::print_form(&body),
    )
    .await
}

pub(crate) fn calendar_day_json(d: &reads::CalendarDay) -> Value {
    json!({
        "date": d.date.to_string(),
        "rest": d.rest,
        "teaching": d.teaching,
        "exceptions": d.exceptions.iter().map(|e| json!({ "kind": e.kind, "name": e.name, "programme_id": e.programme_id })).collect::<Vec<_>>(),
    })
}

async fn student_sessions(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student = path_id(&params, "studentId", &auth)?;
    begin!(auth, db, conn, req);
    let Some(reach) = reach_of(req.actor.role) else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let tr = translator_for_actor(&req.actor);
    let (from, to) = window(&query, &auth, tr)?;
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let week = db::timetable::reads::family_week(&req.tx, req.actor.person_id, reach, student, today, from, to).await.map_err(|e| auth.internal(e))?;
    match week {
        Some(w) => Ok(reply(StatusCode::OK, &list_json(&w.sessions, crate::page::translator_for_actor(&req.actor)))),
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
    Ok(reply(StatusCode::OK, &session_json(&view, crate::page::translator_for_actor(&req.actor))))
}

/// `GET /today`: the classes of the day. With `view` the data view's rows, counts and choices come too
/// (046 T030); only then, because installed apps refuse keys they do not know.
async fn today(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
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
    // Register progress per class (028 R7), for those who may read every register: the office.
    let progress = if req.actor.role.is_office() {
        let ids: Vec<uuid::Uuid> = views.iter().map(|v| v.id).collect();
        db::registers::progress_of(&req.tx, &ids).await.map_err(internal)?
    } else {
        HashMap::new()
    };
    let with_progress = |v: &SessionView| {
        let mut json = session_json(v, crate::page::translator_for_actor(&req.actor));
        if let Some((marked, total)) = progress.get(&v.id) {
            json["marked"] = serde_json::json!(marked);
            json["total"] = serde_json::json!(total);
        }
        json
    };
    let closure = db::calendar::exceptions::list(&req.tx, Some("published"), Some(date), Some(date.succ_opt().unwrap_or(date)))
        .await
        .map_err(internal)?
        .into_iter()
        .next();
    use chrono::Datelike;
    let is_teaching_day = !req
        .actor
        .school
        .weekend_days
        .contains(&(date.weekday().number_from_monday() as i16))
        && closure.is_none();
    let mut body = json!({
        "date": date.to_string(),
        "is_teaching_day": is_teaching_day,
        "closure": closure.as_ref().map(crate::api::calendar::exception_json),
        "groups": data.groups.iter().map(|(id, label, views)| json!({
            "group": { "id": id, "label": label },
            "sessions": views.iter().map(with_progress).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "needs_teacher": data.needs_teacher.iter().map(|v| session_json(v, crate::page::translator_for_actor(&req.actor))).collect::<Vec<_>>(),
        "counts": { "scheduled": data.scheduled, "changed": data.changed, "cancelled": data.cancelled },
    });
    if query.contains_key("view")
        && let (Some(body), Value::Object(list)) = (
            body.as_object_mut(),
            today_list(&req, &config, &query).await.map_err(internal)?,
        )
    {
        body.extend(list);
    }
    Ok(reply(StatusCode::OK, &body))
}
