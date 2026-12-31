//! JSON API of feature 003, the weekly timetable (T086; contracts/openapi.yaml `/m/{membershipId}/timetables`
//! and its `discard`, `withdraw`, `slots`, `check`, `publish-preview` and `publish`, `/timetable-slots/{id}` and
//! its `remove`, `/staff/free`, and `/publications`). The same rules and the same audit trail as the web
//! pages: both call `crate::timetable`.
//!
//! Dates are school-local `YYYY-MM-DD`; `effective_to` is the **exclusive** end (a special timetable that covers
//! until 14 March sends 15 March). Times are `HH:MM`, school-local, never converted. Everything here is the
//! office's: a draft is never visible to a teacher, a student or a guardian (they get 403 on every path of this
//! module, and read the published timetable through the schedule endpoints). A refused slot answers 409
//! `slot_clash` with `clashes` naming what is booked; a draft that cannot be published answers 422
//! `publication_blocked` with the blocking items in `clashes` (each with a `code`).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Extension, Router};
use db::timetable::preview::{Named, Plan, SlotChangeRow};
use db::timetable::publish::PublicationRow;
use db::timetable::slots::SlotRow;
use db::timetable::versions::TimetableRow;
use domain::Action;
use domain::timetable::{Blocking, Clash, Warning, WarningCode};
use i18n::{Args, Translator};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use db::timetable::slots::HourChange;

use crate::Config;
use crate::api::staff::{allow, object, problem_of, text};
use crate::api::{read_json, reply, validation};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, Surface, uuid_v7};
use crate::jobs::TimetableQueue;
use crate::page::translator_for_actor;
use crate::timetable::{self, CreateForm, Failed, LoadError, PublishForm, SlotChangeForm, SlotForm, UpdateForm};

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/timetables"), get(list).post(create))
        .route(&format!("{m}/timetables/print"), post(print_versions))
        .route(&format!("{m}/timetables/{{timetableId}}"), get(one).patch(change))
        .route(&format!("{m}/timetables/{{timetableId}}/discard"), post(discard))
        .route(&format!("{m}/timetables/{{timetableId}}/withdraw"), post(withdraw))
        .route(&format!("{m}/timetables/{{timetableId}}/slots"), post(add_slot))
        .route(&format!("{m}/timetable-slots/{{slotId}}"), patch(change_slot))
        .route(&format!("{m}/timetable-slots/{{slotId}}/remove"), post(remove_slot))
        .route(&format!("{m}/timetables/{{timetableId}}/hours"), post(change_hours))
        .route(&format!("{m}/timetables/{{timetableId}}/check"), get(check))
        .route(&format!("{m}/timetables/{{timetableId}}/projection"), get(projection))
        .route(&format!("{m}/timetables/{{timetableId}}/publish-preview"), post(publish_preview))
        .route(&format!("{m}/timetables/{{timetableId}}/publish"), post(publish))
        .route(&format!("{m}/staff/free"), get(free))
        .route(&format!("{m}/publications"), get(publications))
        .route(&format!("{m}/publications/print"), post(print_publications))
        .route(&format!("{m}/publications/{{publicationId}}"), get(publication))
}

// ---------------------------------------------------------------------------------------------
// Shapes

fn opt_date(d: Option<chrono::NaiveDate>) -> Value {
    d.map_or(Value::Null, |d| json!(d.to_string()))
}

fn hhmm(t: chrono::NaiveTime) -> String {
    domain::timetable::format_time(t)
}

/// openapi `Timetable`.
pub(crate) fn timetable_json(t: &TimetableRow) -> Value {
    json!({
        "id": t.id, "kind": t.kind, "label": t.label, "status": t.status,
        "effective_from": t.effective_from.to_string(), "effective_to": opt_date(t.effective_to),
        "based_on_id": t.based_on_id, "slot_count": t.slot_count,
        "published_at": t.published_at.map(|at| at.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "publication_id": t.publication_id,
    })
}

/// openapi `Slot`.
pub(crate) fn slot_json(s: &SlotRow) -> Value {
    json!({
        "id": s.id, "slot_key": s.slot_key, "timetable_id": s.timetable_id, "group_id": s.group_id, "group_label": s.group_label,
        "weekday": s.weekday, "start_time": hhmm(s.start_time), "end_time": hhmm(s.end_time),
        "teacher_id": s.teacher_id, "teacher_name": s.teacher_name, "room_id": s.room_id, "room_name": s.room_name,
        "revision": s.revision,
    })
}

/// The localised text of a warning (a count, never a person: the slots are in `slot_ids`).
pub(crate) fn warning_text(w: &Warning, tr: Translator) -> String {
    let count = match (w.code, w.student_count) {
        (WarningCode::StudentOverlap, Some(n)) => n,
        _ => w.slot_ids.len() as i64,
    };
    tr.t_args(w.code.message_key(), &Args::new().num("count", count))
}

/// openapi `Warning`.
pub(crate) fn warning_json(w: &Warning, tr: Translator) -> Value {
    let mut body = json!({ "code": w.code.as_str(), "message": warning_text(w, tr), "slot_ids": w.slot_ids });
    if let (Some(n), Value::Object(map)) = (w.student_count, &mut body) {
        map.insert("student_count".into(), json!(n));
    }
    body
}

/// openapi `Clash`.
pub(crate) fn clash_json(c: &Clash) -> Value {
    json!({
        "resource": c.resource.as_str(), "resource_id": c.resource_id, "resource_name": c.resource_name,
        "slot_id": c.slot_id, "session_id": c.session_id, "group_label": c.group_label, "weekday": c.weekday,
        "date": opt_date(c.date), "start_time": hhmm(c.start), "end_time": hhmm(c.end),
    })
}

/// A blocking item as a `Clash` object with its `code` (a clash, a teacher with no assignment, a teacher who has left).
pub(crate) fn blocking_json(b: &Blocking) -> Value {
    let mut body = match &b.clash {
        Some(c) => clash_json(c),
        None => json!({
            "resource": "teacher", "resource_name": b.teacher_name, "slot_id": b.slot_id, "group_label": b.group_label,
            "weekday": b.weekday, "date": Value::Null, "start_time": hhmm(b.start), "end_time": hhmm(b.end),
        }),
    };
    if let Value::Object(map) = &mut body {
        map.insert("code".into(), json!(b.code.as_str()));
        map.insert("slot_id".into(), json!(b.slot_id));
    }
    body
}

fn named_json(n: &Named) -> Value {
    json!({ "id": n.id, "name": n.name })
}

fn change_json(c: &SlotChangeRow) -> Value {
    json!({
        "kind": c.kind.as_str(), "slot_key": c.slot_key, "group_id": c.group_id, "group_label": c.group_label,
        "before": c.before.as_ref().map(slot_json), "after": c.after.as_ref().map(slot_json),
    })
}

/// openapi `PublishPreview`.
pub(crate) fn preview_json(plan: &Plan, tr: Translator) -> Value {
    json!({
        "timetable_id": plan.timetable.id,
        "replaces_id": plan.replaces.as_ref().map(|p| p.id),
        "effective_from": plan.timetable.effective_from.to_string(),
        "effective_to": opt_date(plan.timetable.effective_to),
        "slot_changes": plan.changes.iter().map(change_json).collect::<Vec<_>>(),
        "teachers": plan.teachers.iter().map(named_json).collect::<Vec<_>>(),
        "groups": plan.groups.iter().map(|g| json!({ "id": g.id, "label": g.name })).collect::<Vec<_>>(),
        "student_count": plan.students,
        "guardian_count": plan.guardians,
        "sessions": {
            "to_create": plan.dry.counts.created, "to_update": plan.dry.counts.updated,
            "to_withdraw": plan.dry.counts.withdrawn, "to_cancel": plan.dry.counts.cancelled,
            "kept_one_offs": plan.dry.kept_one_offs, "orphaned_one_offs": plan.dry.orphaned_one_offs,
        },
        "blocking": plan.check.blocking.iter().map(blocking_json).collect::<Vec<_>>(),
        "warnings": plan.check.warnings.iter().map(|w| warning_json(w, tr)).collect::<Vec<_>>(),
    })
}

/// openapi `Publication`.
pub(crate) fn publication_json(p: &PublicationRow) -> Value {
    json!({
        "id": p.id, "kind": p.kind, "timetable_id": p.timetable_id,
        "published_at": p.published_at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        "published_by_name": p.published_by_name,
        "affected_from": p.affected_from.to_string(), "affected_to": p.affected_to.to_string(),
        "summary": {
            "teachers": p.count("teachers"), "groups": p.count("groups"), "students": p.count("students"), "guardians": p.count("guardians"),
            "sessions_created": p.sessions("created"), "sessions_updated": p.sessions("updated"),
            "sessions_withdrawn": p.sessions("withdrawn"), "sessions_cancelled": p.sessions("cancelled"),
        },
        "materialisation": { "state": if p.done() { "done" } else { "pending" }, "until": opt_date(p.materialised_until) },
    })
}

// ---------------------------------------------------------------------------------------------
// Plumbing

/// A refusal as the contract's problem.
pub(crate) fn problem_of_failed(failed: Failed, tr: Translator, auth: &Auth) -> Problem {
    match failed {
        Failed::Refused(r) => problem_of(r, tr, auth),
        Failed::Clash(rows) => {
            let mut p = Problem::new(ProblemCode::SlotClash, Surface::Api, tr);
            p.clashes = rows.iter().map(clash_json).collect();
            p
        }
        Failed::Blocked(items) => {
            let mut p = Problem::new(ProblemCode::PublicationBlocked, Surface::Api, tr);
            p.clashes = items.iter().map(blocking_json).collect();
            p
        }
        Failed::HoursOverlap(a, b) => {
            let hm = domain::timetable::format_time;
            let span = |(s, e): (chrono::NaiveTime, chrono::NaiveTime)| format!("{}–{}", hm(s), hm(e));
            let mut p = Problem::new(ProblemCode::ValidationFailed, Surface::Api, tr);
            p.errors.insert("hours".into(), tr.t_args("tt-hours-overlap", &Args::new().str("first", span(a)).str("second", span(b))));
            p
        }
        Failed::Orphans(n) => {
            let mut p = Problem::new(ProblemCode::PublicationBlocked, Surface::Api, tr);
            p.errors.insert("confirm_withdrawn_one_offs".into(), tr.t_args("timetable-error-confirm-one-offs", &Args::new().num("count", n)));
            p
        }
    }
}

pub(crate) fn path_id(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(key).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, $action)?;
    };
}

/// A body field that is a number or a numeric string, as text.
fn number_text(body: &Map<String, Value>, key: &str) -> Option<String> {
    match body.get(key)? {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// A nullable string field: absent is `None`, `null` is `Some("")` (clear), a string is itself.
fn nullable(body: &Map<String, Value>, key: &str) -> Option<String> {
    match body.get(key)? {
        Value::Null => Some(String::new()),
        Value::String(s) => Some(s.clone()),
        _ => Some("x".to_string()),
    }
}

fn load_problem(e: LoadError, auth: &Auth) -> Problem {
    match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Db(e) => auth.internal(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Versions

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = translator_for_actor(&req.actor);
    let one_of = |key: &str, allowed: &[&str]| -> Result<Option<String>, Problem> {
        match query.get(key).filter(|v| !v.is_empty()) {
            None => Ok(None),
            Some(v) if allowed.contains(&v.as_str()) => Ok(Some(v.clone())),
            Some(_) => {
                let mut p = auth.problem(ProblemCode::ValidationFailed);
                p.errors.insert(key.to_string(), tr.t("validation-choice-invalid"));
                Err(p)
            }
        }
    };
    let kind = one_of("kind", &["regular", "special"])?;
    let status = one_of("status", &["draft", "published", "superseded", "discarded", "withdrawn"])?;
    let rows = db::timetable::versions::list(&req.tx, kind.as_deref(), status.as_deref()).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(rows.iter().map(timetable_json).collect())))
}

async fn create(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    let form = CreateForm {
        kind: text(&input, "kind").unwrap_or_default(),
        label: text(&input, "label").unwrap_or_default(),
        effective_from: text(&input, "effective_from").unwrap_or_default(),
        effective_to: text(&input, "effective_to").unwrap_or_default(),
        clone_from_id: text(&input, "clone_from_id").unwrap_or_default(),
    };
    let id = uuid_v7((config.now_ms)());
    match timetable::create(&req, id, &form).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &timetable_json(&row)))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn one(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let editor = timetable::load_editor(&req, id).await.map_err(|e| load_problem(e, &auth))?;
    let mut body = timetable_json(&editor.row);
    if let Value::Object(map) = &mut body {
        map.insert("slots".into(), Value::Array(editor.slots.iter().map(slot_json).collect()));
        map.insert("week_order".into(), json!(editor.week_order));
    }
    Ok(reply(StatusCode::OK, &body))
}

/// `GET /timetables/{timetableId}/projection?from&to&{subject}` (019 US2): an open draft read as the timetable
/// of its dates, for one subject: on the draft's own dates its slots, elsewhere the timetable in force. The
/// office only; an id that is not an open draft of the school is not found.
async fn projection(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    use db::timetable::reads::Subject;
    use crate::timetable::{Narrow, project_window, window_versions};
    let id = path_id(&params, "timetableId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let internal = |e: db::Error| auth.internal(e);
    let rows = db::timetable::versions::list(&req.tx, None, None).await.map_err(internal)?;
    if !rows.iter().any(|t| t.id == id && t.status == "draft") {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr = translator_for_actor(&req.actor);
    let (from, to) = crate::api::schedule::window(&query, &auth, tr)?;
    let subject = crate::api::schedule::subject_query(&query, &auth)?;
    let (_, heading) = db::timetable::reads::subject_heading(&req.tx, subject, &req.actor.school.timezone).await.map_err(internal)?;
    if heading.is_none() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let calendar = db::timetable::reads::week_calendar(&req, db::timetable::reads::CalendarViewer::Subject(subject), from, to, None).await.map_err(internal)?;
    let slots = db::timetable::slots::list_many(&req.tx, &window_versions(&rows, Some(id), from, to)).await.map_err(internal)?;
    let enrolments = match subject {
        Subject::Student(student) => db::groups::enrolments_for_student(&req.tx, student).await.map_err(internal)?,
        _ => Vec::new(),
    };
    let narrow = match subject {
        Subject::Group(g) => Narrow::Group(g),
        Subject::Teacher(t) => Narrow::Teacher(t),
        Subject::Room(r) => Narrow::Room(r),
        Subject::Student(_) => Narrow::Student(&enrolments),
    };
    let items: Vec<Value> = project_window(&rows, Some(id), &slots, &calendar, from, to, Some(&narrow))
        .into_iter()
        .map(|(date, s)| {
            json!({
                "date": date.to_string(),
                "start": s.start_time.format("%H:%M").to_string(),
                "end": s.end_time.format("%H:%M").to_string(),
                "group_id": s.group_id,
                "group_label": s.group_label,
                "teacher_id": s.teacher_id,
                "teacher_name": s.teacher_name,
                "room_id": s.room_id,
                "room_name": s.room_name,
            })
        })
        .collect();
    Ok(reply(StatusCode::OK, &Value::Array(items)))
}

async fn change(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    let form = UpdateForm {
        label: text(&input, "label"),
        effective_from: text(&input, "effective_from"),
        effective_to: nullable(&input, "effective_to"),
    };
    match timetable::update(&req, id, &form).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &timetable_json(&row)))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn discard(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    match timetable::discard(&req, id, None).await {
        Ok(row) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &timetable_json(&row)))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn withdraw(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<TimetableQueue>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let tr = translator_for_actor(&req.actor);
    let publication_id = uuid_v7((config.now_ms)());
    match timetable::withdraw(req, queue.as_ref(), publication_id, id, &text(&input, "reason").unwrap_or_default()).await {
        Ok(done) => Ok(reply(StatusCode::OK, &timetable_json(&done.timetable))),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Slots

async fn add_slot(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    let form = SlotForm {
        group_id: text(&input, "group_id").unwrap_or_default(),
        weekday: number_text(&input, "weekday").unwrap_or_default(),
        start_time: text(&input, "start_time").unwrap_or_default(),
        end_time: text(&input, "end_time").unwrap_or_default(),
        teacher_id: text(&input, "teacher_id").unwrap_or_default(),
        room_id: text(&input, "room_id").unwrap_or_default(),
        assign_first: false,
    };
    match timetable::add_slot(&req, (config.now_ms)(), id, &form).await {
        Ok(saved) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &json!({ "slot": slot_json(&saved.slot), "warnings": saved.warnings.iter().map(|w| warning_json(w, tr)).collect::<Vec<_>>() })))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn change_slot(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "slotId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    let form = SlotChangeForm {
        revision: number_text(&input, "revision").unwrap_or_default(),
        group_id: text(&input, "group_id"),
        weekday: number_text(&input, "weekday"),
        start_time: text(&input, "start_time"),
        end_time: text(&input, "end_time"),
        teacher_id: nullable(&input, "teacher_id"),
        room_id: nullable(&input, "room_id"),
    };
    match timetable::change_slot(&req, (config.now_ms)(), id, &form).await {
        Ok(saved) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &json!({ "slot": slot_json(&saved.slot), "warnings": saved.warnings.iter().map(|w| warning_json(w, tr)).collect::<Vec<_>>() })))
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

/// The lesson hours of a draft changed once (066 FR-039): `{"hours":[{"wasStart","wasEnd","start","end"}]}`.
async fn change_hours(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    let time = |hour: &Value, key: &str| hour.get(key)?.as_str().and_then(|v| chrono::NaiveTime::parse_from_str(v, "%H:%M").ok());
    let hours: Option<Vec<HourChange>> = input.get("hours").and_then(Value::as_array).and_then(|all| {
        all.iter().map(|h| Some(HourChange { was: (time(h, "wasStart")?, time(h, "wasEnd")?), now: (time(h, "start")?, time(h, "end")?) })).collect()
    });
    let Some(hours) = hours else {
        let mut problem = Problem::new(ProblemCode::ValidationFailed, Surface::Api, tr);
        problem.errors.insert("hours".into(), tr.t("validation-required"));
        return Err(problem);
    };
    match timetable::change_hours(&req, id, &hours).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn remove_slot(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "slotId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageTimetable);
    let tr = translator_for_actor(&req.actor);
    match timetable::remove_slot(&req, id, &number_text(&input, "revision").unwrap_or_default()).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Check, preview and publish

async fn check(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = translator_for_actor(&req.actor);
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let result = db::timetable::check::check(&req.tx, id, today).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "blocking": result.blocking.iter().map(blocking_json).collect::<Vec<_>>(),
            "warnings": result.warnings.iter().map(|w| warning_json(w, tr)).collect::<Vec<_>>(),
        }),
    ))
}

fn publish_form(input: &Map<String, Value>) -> PublishForm {
    PublishForm {
        replaces_id: nullable(input, "replaces_id"),
        confirm_withdrawn_one_offs: input.get("confirm_withdrawn_one_offs").and_then(Value::as_bool).unwrap_or(false),
    }
}

async fn publish_preview(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = if body.is_empty() { Map::new() } else { object(&headers, &body)? };
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let tr = translator_for_actor(&req.actor);
    // Nothing is written: the request is dropped, which rolls back the savepoint's work and the rest.
    match timetable::preview(&req, id, &publish_form(&input)).await {
        Ok(plan) => Ok(reply(StatusCode::OK, &preview_json(&plan, tr))),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

async fn publish(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<TimetableQueue>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "timetableId", &auth)?;
    let input = if body.is_empty() { Map::new() } else { object(&headers, &body)? };
    begin!(auth, db, conn, req, Action::PublishTimetable);
    let tr = translator_for_actor(&req.actor);
    let publication_id = uuid_v7((config.now_ms)());
    match timetable::publish(req, queue.as_ref(), publication_id, id, &publish_form(&input)).await {
        Ok(done) => Ok(reply(StatusCode::OK, &publication_json(&done.publication))),
        Err(failed) => Err(problem_of_failed(failed, tr, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Free teachers and publications

async fn free(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let tr = translator_for_actor(&req.actor);
    let mut errors: Vec<(&str, String)> = Vec::new();
    let date = domain::calendar::parse_date(query.get("date").map_or("", String::as_str)).map_err(|key| errors.push(("date", tr.t(key)))).ok();
    let times = domain::timetable::slot_times(query.get("start_time").map_or("", String::as_str), query.get("end_time").map_or("", String::as_str))
        .map_err(|(field, key)| errors.push((field, tr.t(key))))
        .ok();
    let (Some(date), Some((start, end))) = (date, times) else {
        return Err(validation(&axum::http::HeaderMap::new(), &errors));
    };
    let rows = db::timetable::free::free_teachers(&req.tx, date, start, end).await.map_err(|e| auth.internal(e))?;
    // A directory row: no phone number and no pay field, by design (FR-005, FR-007).
    Ok(reply(
        StatusCode::OK,
        &Value::Array(
            rows.iter()
                .map(|t| json!({ "id": t.staff_id, "person_id": t.person_id, "name": t.name, "kind": t.kind, "title": t.title, "teaching": t.teaching }))
                .collect(),
        ),
    ))
}

async fn publications(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    const PAGE: i64 = 30;
    let offset: i64 = query.get("cursor").and_then(|c| c.parse().ok()).filter(|o| *o >= 0).unwrap_or(0);
    let rows = db::timetable::publish::list_publications(&req.tx, PAGE + 1, offset).await.map_err(|e| auth.internal(e))?;
    let more = rows.len() as i64 > PAGE;
    let items: Vec<Value> = rows.iter().take(PAGE as usize).map(publication_json).collect();
    let next = more.then(|| (offset + PAGE).to_string());
    Ok(reply(StatusCode::OK, &json!({ "items": items, "next_cursor": next })))
}

async fn publication(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "publicationId", &auth)?;
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let row = db::timetable::publish::get_publication(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok(reply(StatusCode::OK, &publication_json(&row)))
}

async fn print_versions(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::timetable::document(req, &auth, &services, None, &form).await
}

async fn print_publications(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    begin!(auth, db, conn, req, Action::ViewSchedule);
    crate::web::office::timetable::publications_document(req, &auth, &services, &form).await
}
