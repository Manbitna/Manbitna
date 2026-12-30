//! JSON API of feature 039, the exceptional extra session (T028, T038, T055, T063;
//! specs/039-exceptional-session/contracts/openapi.yaml). The same rules and audit trail as the web pages:
//! every write is `db::extra_sessions::*`, every word is `crate::extra_sessions`.
//!
//! A teacher reaches only the groups assigned to her on the date and only the sessions she added; the
//! direction (director, administrator) reaches every one. Any other role is 403. A refusal of the 039 rules
//! is an RFC 9457 problem with a 039 `code` (`extra_teacher_busy`, `extra_not_editable`, …); a hard block
//! carries the check, redacted for a teacher (FR-013). The channel of the history comes from the request
//! (MCP marker, else the app's User-Agent), never from the body.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Extension, Router};
use db::context::Request;
use db::extra_sessions::add::{self, Added};
use db::extra_sessions::check::{self, Input};
use db::extra_sessions::edit::{self, Change};
use db::extra_sessions::list::{self, Filter};
use db::extra_sessions::{Refusal, events, seen, types};
use domain::Role;
use domain::extra_sessions::Channel;
use domain::extra_sessions::check::Viewer;
use i18n::Translator;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::read_json;
use crate::api::reply;
use crate::api::staff::object;
use crate::api::timetable::path_id;
use crate::auth::Auth;
use crate::extra_sessions::{self as extra, Errors, Form, Period};
use crate::http::{Db, LoggedCode, Problem, ProblemCode, Surface};
use crate::jobs::EventsQueue;
use crate::mcp::dispatch::McpCall;
use crate::page::translator_for_actor;
use crate::render::SchoolFormat;

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/extra-sessions"), get(list).post(add))
        .route(&format!("{m}/extra-sessions/check"), post(check))
        .route(&format!("{m}/extra-sessions/print"), post(print))
        .route(&format!("{m}/extra-sessions/seen-all"), post(seen_all))
        .route(&format!("{m}/extra-sessions/{{sessionId}}"), get(detail).patch(edit))
        .route(&format!("{m}/extra-sessions/{{sessionId}}/cancel"), post(cancel))
        .route(&format!("{m}/extra-sessions/{{sessionId}}/seen"), post(seen))
        .route(&format!("{m}/extra-session-types/print"), post(print_types))
        .route(&format!("{m}/extra-session-types"), get(types_list).post(type_add))
        .route(&format!("{m}/extra-session-types/{{typeId}}"), patch(type_change))
}

/// Opens the request; only a teacher or the direction passes. `$office`: the actor is the direction.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $office:ident, $tr:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        let $office = $req.actor.role.is_office();
        if !$office && $req.actor.role != Role::Teacher {
            return Err($auth.problem(ProblemCode::Forbidden).refused("extra_sessions_role"));
        }
        let $tr = translator_for_actor(&$req.actor);
    };
}

fn office_only(auth: &Auth, office: bool) -> Result<(), Problem> {
    if office { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden).refused("extra_sessions_direction_only")) }
}

fn viewer(office: bool) -> Viewer {
    if office { Viewer::Office } else { Viewer::Teacher }
}

fn channel(auth: &Auth, headers: &HeaderMap, mcp: Option<Extension<McpCall>>) -> Channel {
    if mcp.is_some() {
        return Channel::Mcp;
    }
    extra::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()))
}

/// A refusal of the 039 rules as an RFC 9457 problem with its 039 code (and the check of a block).
fn refused(r: Refusal, office: bool, tr: Translator, auth: &Auth) -> Result<Response, Problem> {
    let f = extra::failure(r, viewer(office), tr).map_err(|e| auth.internal(e))?;
    let mut body = json!({ "type": "about:blank", "title": f.title, "status": f.status, "code": f.code });
    if !f.fields.is_empty() {
        body["errors"] = Value::Object(f.fields.iter().map(|(k, v)| (k.to_string(), Value::String(tr.t(v)))).collect());
    }
    if let Some(cv) = &f.check {
        body["check"] = extra::check_json(cv, tr);
    }
    let status = StatusCode::from_u16(f.status).unwrap_or(StatusCode::CONFLICT);
    let mut response = (status, body.to_string()).into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.extensions_mut().insert(LoggedCode(f.code));
    Ok(response)
}

/// Field errors as `validation_failed` (422).
fn invalid(errors: Errors, tr: Translator) -> Problem {
    let mut p = Problem::new(ProblemCode::ValidationFailed, Surface::Api, tr);
    for (field, key) in errors {
        p.errors.insert(field.to_string(), tr.t(key));
    }
    p
}

fn no_content() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A body field: absent (`None`), `null` (`Some("")`), a string, or anything else (`Some("\u{0}")`, which
/// no parser takes, so the field is refused).
fn field(body: &Map<String, Value>, key: &str) -> Option<String> {
    match body.get(key)? {
        Value::Null => Some(String::new()),
        Value::String(s) => Some(s.clone()),
        _ => Some("\u{0}".to_string()),
    }
}

/// openapi `ExtraSessionInput` as the shared form.
fn form_of(body: &Map<String, Value>) -> Form {
    let f = |k| field(body, k).unwrap_or_default();
    Form {
        teacher_auto: String::new(),
        group_id: f("group_id"),
        date: f("date"),
        start: f("start"),
        end: f("end"),
        teacher_id: f("teacher_id"),
        room_id: f("room_id"),
        type_id: f("type_id"),
        note: f("note"),
        reason: f("reason"),
        draft: body.get("draft").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// The session as openapi `ExtraSession`, read in the request's transaction.
async fn session_json(req: &Request<'_>, auth: &Auth, office: bool, tr: Translator, id: Uuid) -> Result<Value, Problem> {
    let row = list::get_for(req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    Ok(extra::item_json(&extra::item(row, tr, &fmt, office, req.actor.membership_id), office))
}

/// Commits a write; returns the school and what the write queued, for [`announce`].
async fn commit(req: Request<'_>, auth: &Auth) -> Result<(Uuid, extra::Pending), Problem> {
    let pending = extra::pending(&req.tx).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok((school, pending))
}

/// After the commit, with the connection given back (a Worker's `Db::single` has one): the families'
/// notice and the staff pushes (R8).
async fn announce(db: &Db, queue: Option<Extension<EventsQueue>>, config: &Config, (school, pending): (Uuid, extra::Pending)) {
    extra::announce(db, queue.as_ref().map(|q| &q.0), school, pending, (config.now_ms)()).await;
}

// ---------------------------------------------------------------------------------------------
// Check and add (T028, T063)

async fn check(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, office, tr);
    let new = extra::parse(&form_of(&input)).map_err(|e| invalid(e, tr))?;
    // The session being edited, when it is one the actor may read: its own booking is not a clash.
    let ignore = match field(&input, "session_id").and_then(|s| Uuid::parse_str(&s).ok()) {
        Some(id) => list::get_for(&req, id).await.map_err(|e| auth.internal(e))?.map(|r| r.session_id),
        None => None,
    };
    let asked = Input { group_id: new.group_id, date: new.date, start: new.start, end: new.end, teacher_id: new.teacher_id, room_id: new.room_id, ignore };
    let checked = match add::check_for(&req, asked).await {
        Ok(c) => c,
        Err(r) => return refused(r, office, tr, &auth),
    };
    let mut cv = extra::check_view(&checked, viewer(office), tr);
    if office {
        cv.teachers = check::teacher_choices(&req.tx, Some(new.group_id), new.date, new.start, new.end, ignore).await.map_err(|e| auth.internal(e))?;
    }
    // Nothing is written: the transaction is dropped.
    Ok(reply(StatusCode::OK, &extra::check_json(&cv, tr)))
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    mcp: Option<Extension<McpCall>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    let channel = channel(&auth, &headers, mcp);
    begin!(auth, db, conn, req, office, tr);
    let new = extra::parse(&form_of(&input)).map_err(|e| invalid(e, tr))?;
    if new.draft {
        office_only(&auth, office)?;
    }
    match add::add(&req, channel, &new).await {
        Ok(Added::Live { session_id, .. }) => {
            let body = session_json(&req, &auth, office, tr, session_id).await?;
            let done = commit(req, &auth).await?;
            drop(conn);
            announce(&db, queue, &config, done).await;
            Ok(reply(StatusCode::CREATED, &body))
        }
        Ok(Added::Draft { change_id }) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::ACCEPTED, &json!({ "change_id": change_id })))
        }
        Err(r) => refused(r, office, tr, &auth),
    }
}

// ---------------------------------------------------------------------------------------------
// List, detail and seen (T038)

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, office, tr);
    let q = |k: &str| query.get(k).map(String::as_str).filter(|v| !v.is_empty());
    // The direction's data view (046 T030), only when asked: installed apps refuse keys they do not know.
    if office && query.contains_key("view") {
        use crate::web::office::extra_sessions as list_page;
        let state = crate::data_view::ListState::parse(
            list_page::DEF,
            query.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        );
        let (items, shown) = list_page::items(&req, tr, &state)
            .await
            .map_err(|e| auth.internal(e))?;
        let raw = |id: Uuid| {
            let item = items.iter().find(|i| i.id == id)?;
            let extra_item = shown.iter().find(|i| i.row.session_id == id)?;
            let mut json = extra::item_json(extra_item, true);
            let chip = item.row.cells.last();
            json["title"] = json!(extra_item.row.group_label);
            json["second"] = json!(item.row.second);
            json["state_kind"] = json!(chip.map(|c| c.chip_kind.as_str()));
            json["state_label"] = json!(chip.map(|c| c.chip_label.as_str()));
            Some(json)
        };
        let mut body = crate::queue::answer(
            &state,
            &list_page::spec(tr, String::new()),
            &items,
            &query,
            raw,
        );
        let summary = extra::summary(&shown.iter().map(|i| i.row.clone()).collect::<Vec<_>>());
        body["summary"] = json!({ "count": summary.count, "by_teachers": summary.by_teachers, "minutes": summary.minutes });
        return Ok(reply(StatusCode::OK, &body));
    }
    let mut errors = Errors::new();
    let period = q("period").map_or(Some(Period::Week), |p| ["week", "month", "all"].contains(&p).then(|| Period::parse(p)));
    if period.is_none() {
        errors.insert("period", "validation-choice-invalid");
    }
    let filter = match q("filter") {
        Some(f) => Filter::parse(f).ok_or_else(|| errors.insert("filter", "validation-choice-invalid")).ok(),
        None => None,
    };
    let from = match q("from") {
        Some(d) => domain::calendar::parse_date(d).map_err(|key| errors.insert("from", key)).ok(),
        None => None,
    };
    if !errors.is_empty() {
        return Err(invalid(errors, tr));
    }
    let anchor = match from {
        Some(d) => d,
        None => db::timetable::today(&req).await.map_err(|e| auth.internal(e))?,
    };
    let (from, to) = period.unwrap_or(Period::Week).range(anchor, domain::calendar::week_start(&req.actor.school.weekend_days));
    let all = list::Query { from, to, ..list::Query::default() };
    let rows = list::list_for(&req, &list::Query { filter, ..all }).await.map_err(|e| auth.internal(e))?;
    // The summary is the period's (FR-019), whatever the filter.
    let summary = match filter {
        Some(_) => extra::summary(&list::list_for(&req, &all).await.map_err(|e| auth.internal(e))?),
        None => extra::summary(&rows),
    };
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let me = req.actor.membership_id;
    let items: Vec<Value> = rows.into_iter().map(|r| extra::item_json(&extra::item(r, tr, &fmt, office, me), office)).collect();
    Ok(reply(
        StatusCode::OK,
        &json!({ "items": items, "summary": { "count": summary.count, "by_teachers": summary.by_teachers, "minutes": summary.minutes } }),
    ))
}

async fn detail(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = path_id(&params, "sessionId", &auth)?;
    begin!(auth, db, conn, req, office, tr);
    let row = list::get_for(&req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let asked = Input { group_id: row.group_id, date: row.date, start: row.start, end: row.end, teacher_id: row.teacher_id, room_id: row.room_id, ignore: Some(id) };
    let checked = check::run(&req.tx, &asked).await.map_err(|e| auth.internal(e))?;
    let cv = extra::check_view(&checked, viewer(office), tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let history = extra::history(events::history(&req.tx, id).await.map_err(|e| auth.internal(e))?, tr, &fmt);
    let item = extra::item(row, tr, &fmt, office, req.actor.membership_id);
    Ok(reply(StatusCode::OK, &extra::detail_json(&item, office, &cv, &history, tr)))
}

async fn seen(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, mcp: Option<Extension<McpCall>>, headers: HeaderMap) -> Result<Response, Problem> {
    let id = path_id(&params, "sessionId", &auth)?;
    let channel = channel(&auth, &headers, mcp);
    begin!(auth, db, conn, req, office, tr);
    office_only(&auth, office)?;
    if let Err(r) = seen::mark(&req, channel, id).await {
        return refused(r, office, tr, &auth);
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_content())
}

async fn seen_all(auth: Auth, Extension(db): Extension<Db>, mcp: Option<Extension<McpCall>>, headers: HeaderMap) -> Result<Response, Problem> {
    let channel = channel(&auth, &headers, mcp);
    begin!(auth, db, conn, req, office, tr);
    office_only(&auth, office)?;
    if let Err(r) = seen::mark_all(&req, channel).await {
        return refused(r, office, tr, &auth);
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_content())
}

// ---------------------------------------------------------------------------------------------
// Edit and cancel (T055)

#[allow(clippy::too_many_arguments)] // axum extractors
async fn edit(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    mcp: Option<Extension<McpCall>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "sessionId", &auth)?;
    let input = object(&headers, &body)?;
    let channel = channel(&auth, &headers, mcp);
    begin!(auth, db, conn, req, office, tr);
    let cur = list::get_for(&req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let ch = change_of(&input, &cur).map_err(|e| invalid(e, tr))?;
    if let Err(r) = edit::edit(&req, channel, id, &ch).await {
        return refused(r, office, tr, &auth);
    }
    let body = session_json(&req, &auth, office, tr, id).await?;
    let done = commit(req, &auth).await?;
    drop(conn);
    announce(&db, queue, &config, done).await;
    Ok(reply(StatusCode::OK, &body))
}

/// The PATCH body as an edit: absent keeps a field, `null` clears `room_id`, `note` and `reason`.
fn change_of(body: &Map<String, Value>, cur: &list::Row) -> Result<Change, Errors> {
    let mut errors = Errors::new();
    let mut id = |key: &'static str| -> Option<Uuid> {
        let text = field(body, key)?;
        Uuid::parse_str(&text).map_err(|_| errors.insert(key, "validation-choice-invalid")).ok()
    };
    let teacher_id = id("teacher_id");
    let type_id = id("type_id");
    let room_id = field(body, "room_id").and_then(|t| match t.as_str() {
        "" => Some(None),
        t => Uuid::parse_str(t).map(Some).map_err(|_| errors.insert("room_id", "validation-choice-invalid")).ok(),
    });
    let date = field(body, "date").and_then(|d| domain::calendar::parse_date(&d).map_err(|key| errors.insert("date", key)).ok());
    let (start, end) = match (field(body, "start"), field(body, "end")) {
        (None, None) => (None, None),
        (s, e) => {
            let s = s.unwrap_or_else(|| domain::timetable::format_time(cur.start));
            let e = e.unwrap_or_else(|| domain::timetable::format_time(cur.end));
            match domain::timetable::slot_times(s.trim(), e.trim()) {
                Ok((s, e)) => (Some(s), Some(e)),
                Err((f, key)) => {
                    errors.insert(if f == "end_time" { "end" } else { "start" }, key);
                    (None, None)
                }
            }
        }
    };
    let note = field(body, "note").and_then(|n| domain::extra_sessions::note(Some(&n)).map_err(|key| errors.insert("note", key)).ok());
    let reason = field(body, "reason").and_then(|r| domain::extra_sessions::reason(Some(&r)).map_err(|key| errors.insert("reason", key)).ok()).flatten();
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Change { date, start, end, room_id, teacher_id, type_id, note, reason })
}

#[allow(clippy::too_many_arguments)] // axum extractors
async fn cancel(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    mcp: Option<Extension<McpCall>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&params, "sessionId", &auth)?;
    // The body is optional.
    let input = if body.iter().all(u8::is_ascii_whitespace) { Map::new() } else { object(&headers, &body)? };
    let channel = channel(&auth, &headers, mcp);
    begin!(auth, db, conn, req, office, tr);
    let reason = match field(&input, "reason") {
        Some(r) => domain::extra_sessions::reason(Some(&r)).map_err(|key| invalid(Errors::from([("reason", key)]), tr))?,
        None => None,
    };
    if list::get_for(&req, id).await.map_err(|e| auth.internal(e))?.is_none() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    if let Err(r) = edit::cancel(&req, channel, id, reason.as_deref()).await {
        return refused(r, office, tr, &auth);
    }
    let body = session_json(&req, &auth, office, tr, id).await?;
    let done = commit(req, &auth).await?;
    drop(conn);
    announce(&db, queue, &config, done).await;
    Ok(reply(StatusCode::OK, &body))
}

// ---------------------------------------------------------------------------------------------
// Types (T028, T063)

async fn types_list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, office, tr);
    let all = query.get("all").is_some_and(|v| v == "true");
    if all {
        office_only(&auth, office)?;
    }
    let rows = types::list(&req.tx, all).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!(rows.iter().map(|t| extra::type_json(t, tr)).collect::<Vec<_>>())))
}

fn label_of(body: &Map<String, Value>) -> Result<Option<String>, Errors> {
    field(body, "label").map(|l| domain::extra_sessions::types::label(&l).map_err(|key| Errors::from([("label", key)]))).transpose()
}

async fn type_add(auth: Auth, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, office, tr);
    office_only(&auth, office)?;
    let label = label_of(&input).map_err(|e| invalid(e, tr))?.ok_or_else(|| invalid(Errors::from([("label", "validation-required")]), tr))?;
    match types::add(&req, &label).await {
        Ok(t) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::CREATED, &extra::type_json(&t, tr)))
        }
        Err(r) => refused(r, office, tr, &auth),
    }
}

async fn type_change(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let id = path_id(&params, "typeId", &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, office, tr);
    office_only(&auth, office)?;
    let label = label_of(&input).map_err(|e| invalid(e, tr))?;
    let active = match input.get("active") {
        None => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => return Err(invalid(Errors::from([("active", "validation-choice-invalid")]), tr)),
    };
    let mut done = None;
    if let Some(label) = &label {
        match types::rename(&req, id, label).await {
            Ok(t) => done = Some(t),
            Err(r) => return refused(r, office, tr, &auth),
        }
    }
    if let Some(active) = active {
        match types::set_active(&req, id, active).await {
            Ok(t) => done = Some(t),
            Err(r) => return refused(r, office, tr, &auth),
        }
    }
    let t = match done {
        Some(t) => t,
        None => types::get(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &extra::type_json(&t, tr)))
}

async fn print_types(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::extra_sessions::types_document(req, &auth, &services, &form).await
}

async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    crate::web::office::extra_sessions::print_list(
        auth,
        &db,
        &services,
        &crate::queue::print_form(&body),
    )
    .await
}
