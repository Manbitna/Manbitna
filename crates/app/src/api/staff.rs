//! JSON API of feature 003, staff (T045; contracts/openapi.yaml `/m/{membershipId}/staff`,
//! `/staff/{staffId}` and its `end`, `availability` and `contact`, and `/my/staff`). The same rules and
//! the same audit trail as the web pages: both call `crate::staff`.
//!
//! Dates are school-local `YYYY-MM-DD`; `ends_on` is the exclusive end. The directory and every write
//! are the office's (`ViewStaffDirectory`, `ManageStaff`); one record is the office's or the person's
//! own (`ViewStaffRecord`); a teacher never reads a colleague's record. **The phone number is a
//! `contact` object that is present only when the policy and the database both allow it** (a holder of
//! `contact_visibility`, or the person themselves); otherwise the key is absent, never null. No list
//! response carries a number and no response carries a pay field (FR-005, FR-007).
//!
//! `GET /staff/free` (staff free at a time) belongs to the timetable story (T080, T086): it reads the
//! schedule, so it is served with it.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::staff::directory::StaffRow;
use domain::Action;
use domain::staff::Window;
use i18n::Translator;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use domain::directories::STAFF_VIEWS;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::calendar::Refused;
use crate::http::{Db, Problem, ProblemCode, Surface, uuid_v7};
use crate::page::{may, translator_for_actor};
use crate::staff::{self, Detail, EndForm, LoadError, StaffForm, UpdateForm, WindowInput};

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/staff"), get(list).post(create))
        .route(&format!("{m}/staff/print"), get(print).post(print_selection))
        .route(&format!("{m}/staff/insurance"), post(mark_insurance))
        .route(&format!("{m}/staff/person-candidates"), get(person_candidates))
        .route(&format!("{m}/my/staff"), get(mine))
        .route(&format!("{m}/staff/{{staffId}}"), get(one).patch(change))
        .route(&format!("{m}/staff/{{staffId}}/end"), post(end))
        .route(&format!("{m}/staff/{{staffId}}/availability"), put(replace_availability))
        .route(&format!("{m}/staff/{{staffId}}/contact"), put(set_contact))
}

// ---------------------------------------------------------------------------------------------
// Shapes

fn date(d: chrono::NaiveDate) -> Value {
    json!(d.to_string())
}

fn opt_date(d: Option<chrono::NaiveDate>) -> Value {
    d.map_or(Value::Null, date)
}

/// A directory row: no phone number and no pay field, by design (FR-005, FR-007).
fn summary_json(row: &StaffRow, groups: Option<&[db::staff::GroupRef]>) -> Value {
    let mut body = json!({
        "id": row.id, "person_id": row.person_id, "name": row.name(), "kind": row.kind, "title": row.title,
        "starts_on": date(row.starts_on), "ends_on": opt_date(row.ends_on),
        "has_account": row.has_account, "roles": row.roles,
    });
    if let (Some(groups), Value::Object(map)) = (groups, &mut body) {
        map.insert("current_groups".into(), Value::Array(groups.iter().map(|g| json!({ "id": g.id, "label": g.label })).collect()));
    }
    body
}

fn window_json(w: &Window) -> Value {
    json!({ "weekday": w.weekday, "start_time": w.start.format("%H:%M").to_string(), "end_time": w.end.format("%H:%M").to_string() })
}

fn detail_json(detail: &Detail, actor: &Actor) -> Value {
    let row = &detail.row;
    let mut sorted = detail.availability.clone();
    sorted.sort_by_key(|w| (w.weekday, w.start));
    let mut body = json!({
        "id": row.id, "person_id": row.person_id, "name": row.name(), "kind": row.kind, "title": row.title,
        "starts_on": date(row.starts_on), "ends_on": opt_date(row.ends_on), "ended_reason": row.ended_reason,
        "has_account": row.has_account, "roles": row.roles,
        "assignments": detail.assignments.iter().map(|a| json!({
            "id": a.id, "group_id": a.group_id, "group_label": a.group_label, "staff_id": a.staff_id,
            "staff_name": a.staff_name, "starts_on": date(a.starts_on), "ends_on": opt_date(a.ends_on),
            "ended_reason": a.ended_reason,
        })).collect::<Vec<_>>(),
        "availability": sorted.iter().map(window_json).collect::<Vec<_>>(),
    });
    // The key is absent, never null, when the caller may not see it or the person has no number.
    if let (Some(c), Value::Object(map)) = (&detail.contact, &mut body) {
        map.insert("contact".into(), contact_json(&c.number_e164, c.verified, actor));
    }
    body
}

fn contact_json(e164: &str, verified: bool, actor: &Actor) -> Value {
    json!({
        "phone_e164": e164,
        "phone_display": domain::phone::display(e164, &actor.school.phone_region),
        "phone_verified": verified,
    })
}

// ---------------------------------------------------------------------------------------------
// Plumbing

/// A refusal as the contract's problem: `validation_failed` with a message per field, or the code.
pub(crate) fn problem_of(refused: Refused, tr: Translator, auth: &Auth) -> Problem {
    match refused {
        Refused::NotFound => Problem::new(ProblemCode::NotFound, Surface::Api, tr),
        Refused::Internal(cause) => auth.internal(cause),
        Refused::Invalid(errors) => {
            let mut p = Problem::new(ProblemCode::ValidationFailed, Surface::Api, tr);
            for (field, key) in errors {
                p.errors.insert(field.to_string(), tr.t(key));
            }
            p
        }
        Refused::Code { code, field } => {
            let mut p = Problem::new(code, Surface::Api, tr);
            if let Some(field) = field {
                p.errors.insert(field.to_string(), tr.t(code.title_key()));
            }
            p
        }
    }
}

pub(crate) fn allow(auth: &Auth, req: &Request<'_>, action: Action) -> Result<(), Problem> {
    if may(&req.actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

fn staff_id(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params.get("staffId").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn load_problem(e: LoadError, auth: &Auth) -> Problem {
    match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    }
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, $action)?;
    };
}

/// The detail of a record after a write, in the same transaction.
async fn detail_after(req: &Request<'_>, auth: &Auth, id: Uuid) -> Result<Value, Problem> {
    let detail = staff::load_detail(req, id).await.map_err(|e| load_problem(e, auth))?;
    detail_with_photo(req, auth, &detail).await
}

async fn detail_with_photo(req: &Request<'_>, auth: &Auth, detail: &Detail) -> Result<Value, Problem> {
    let mut body = detail_json(detail, &req.actor);
    if let Some(revision) = db::profile_photos::current(req, detail.row.person_id).await.map_err(|e| auth.internal(e))? {
        body["photo_revision"] = json!(revision);
    }
    crate::api::students::students::add_insured(req, detail.row.person_id, &mut body).await.map_err(|e| auth.internal(e))?;
    crate::web::invite::add_accounts(req, std::slice::from_mut(&mut body)).await.map_err(|e| auth.internal(e))?;
    Ok(body)
}

/// A body field that is a string, or absent.
pub(crate) fn text(body: &Map<String, Value>, key: &str) -> Option<String> {
    body.get(key).and_then(Value::as_str).map(str::to_string)
}

pub(crate) fn object(headers: &axum::http::HeaderMap, body: &[u8]) -> Result<Map<String, Value>, Problem> {
    match read_json::<Value>(headers, body)? {
        Value::Object(map) => Ok(map),
        _ => Err(crate::api::problem(ProblemCode::ValidationFailed, headers)),
    }
}

// ---------------------------------------------------------------------------------------------
// Reading

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewStaffDirectory);
    let offset: i64 = query.get("cursor").and_then(|c| c.parse().ok()).filter(|o| *o >= 0).unwrap_or(0);
    let kind = query.get("kind").cloned().filter(|k| !k.is_empty());
    if let Some(kind) = &kind
        && domain::staff::StaffKind::parse(kind).is_none()
    {
        return Err(crate::api::validation(&axum::http::HeaderMap::new(), &[("kind", translator_for_actor(&req.actor).t("validation-choice-invalid"))]));
    }
    let directory = query.get("directory").map(|raw| {
        db::staff::Directory::parse(raw).ok_or_else(|| crate::api::validation(
            &axum::http::HeaderMap::new(),
            &[("directory", translator_for_actor(&req.actor).t("validation-choice-invalid"))],
        ))
    }).transpose()?;
    let active_on = match query.get("active_on").filter(|d| !d.is_empty()) {
        None => None,
        Some(d) => Some(domain::calendar::parse_date(d).map_err(|key| {
            let mut p = auth.problem(ProblemCode::ValidationFailed);
            p.errors.insert("active_on".into(), translator_for_actor(&req.actor).t(key));
            p
        })?),
    };
    // The same records, views and order as the web list (046). Without `view` every stint is listed, as before.
    let mut pairs = Vec::new();
    for name in ["q", "kind", "sort", "insurance"] {
        if let Some(value) = query.get(name) {
            pairs.push((name, value.as_str()));
        }
    }
    let on = active_on.map(|d| d.to_string());
    if let Some(on) = &on {
        pairs.push(("on", on.as_str()));
    }
    let state = crate::web::office::staff::state_of(pairs);
    let teachers = directory.unwrap_or(db::staff::Directory::Teachers);
    let all = match directory {
        Some(_) => crate::web::office::staff::records(&req, teachers, &state).await,
        // Both directories: the released apps' and the MCP tool's unfiltered list.
        None => both(&req, &state).await,
    }
    .map_err(|e| auth.internal(e))?;
    let today = req.actor.school.today;
    let view_of = |row: &db::staff::StaffRow| crate::web::office::staff::view_of(row, &state, today);
    let view = query.get("view").filter(|v| STAFF_VIEWS.contains(&v.as_str()));
    let shown: Vec<_> = all.iter().filter(|(row, _)| view.is_none_or(|v| view_of(row) == v)).collect();
    let size = staff::PAGE_SIZE as usize;
    let skip = usize::try_from(offset).unwrap_or_default();
    let ids: Vec<Uuid> = shown.iter().skip(skip).take(size).map(|(row, _)| row.id).collect();
    let insured = if may(&req.actor, Action::ManageInsurance) { db::insurance::statuses(&req.tx, db::insurance::Rows::Staff, &ids).await.map_err(|e| auth.internal(e))? } else { HashMap::new() };
    let mut items: Vec<Value> = shown.iter().skip(skip).take(size).map(|(row, groups)| {
        let mut item = summary_json(row, Some(groups));
        if let Some(status) = insured.get(&row.id) {
            item["insured"] = json!(status.insured);
        }
        item
    }).collect();
    crate::web::invite::add_accounts(&req, &mut items).await.map_err(|e| auth.internal(e))?;
    let next = (skip + size < shown.len()).then(|| (skip + size).to_string());
    let views: Vec<Value> = STAFF_VIEWS.iter().map(|key| json!({ "key": key, "count": all.iter().filter(|(row, _)| view_of(row) == *key).count() })).collect();
    Ok(reply(StatusCode::OK, &json!({ "items": items, "next_cursor": next, "views": views, "total": shown.len() })))
}

async fn both(req: &Request<'_>, state: &crate::data_view::ListState) -> db::Result<Vec<(db::staff::StaffRow, Vec<db::staff::GroupRef>)>> {
    let mut all = crate::web::office::staff::records(req, db::staff::Directory::Teachers, state).await?;
    all.extend(crate::web::office::staff::records(req, db::staff::Directory::Employees, state).await?);
    all.sort_by(|a, b| a.0.name().cmp(&b.0.name()));
    if state.desc {
        all.reverse();
    }
    Ok(all)
}

/// `POST /staff/print?directory=` (046 FR-023): the selected records, or every result of the state.
async fn print_selection(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    Query(query): Query<HashMap<String, String>>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let directory = query.get("directory").map_or(Some(db::staff::Directory::Teachers), |v| db::staff::Directory::parse(v))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let body: crate::web::listing::ApiPrint = read_json(&headers, &body)?;
    crate::web::office::staff::print_directory(auth, &db, &services, directory, &axum::http::HeaderMap::new(), &body.form(&["kind", "on", "insurance"]), false).await
}

/// `POST /staff/insurance?directory=` (049): marks the selected records, or every result of the state.
async fn mark_insurance(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let directory = query.get("directory").map_or(Some(db::staff::Directory::Teachers), |v| db::staff::Directory::parse(v))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let input: crate::web::listing::ApiMark = read_json(&headers, &body)?;
    let form = input.list.form(&["kind", "on", "insurance"]);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (_, changed) = crate::web::office::staff::mark(req, &auth, directory, &form, input.insured).await?;
    Ok(reply(StatusCode::OK, &json!({ "changed": changed })))
}

async fn one(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>) -> Result<Response, Problem> {
    let id = staff_id(&params, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // The office reads any record, anyone else only their own (decided per record, research R8).
    let detail = staff::load_detail(&req, id).await.map_err(|e| load_problem(e, &auth))?;
    let body = detail_with_inline_photo(&req, &auth, &services, &detail).await?;
    Ok(reply(StatusCode::OK, &body))
}

async fn mine(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let detail = staff::load_own(&req).await.map_err(|e| load_problem(e, &auth))?;
    Ok(reply(StatusCode::OK, &detail_with_inline_photo(&req, &auth, &services, &detail).await?))
}

async fn detail_with_inline_photo(req: &Request<'_>, auth: &Auth, services: &crate::services::Services, detail: &Detail) -> Result<Value, Problem> {
    let mut body = detail_json(detail, &req.actor);
    if let Some(photo) = crate::profile_photos::inline_photo(req, services, detail.row.person_id)
        .await.map_err(|e| auth.internal(e))? {
        body["photo"] = json!(photo);
    }
    crate::api::students::students::add_insured(req, detail.row.person_id, &mut body).await.map_err(|e| auth.internal(e))?;
    crate::web::invite::add_accounts(req, std::slice::from_mut(&mut body)).await.map_err(|e| auth.internal(e))?;
    Ok(body)
}

// ---------------------------------------------------------------------------------------------
// Writing

async fn person_candidates(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ManageStaff);
    let q = query.get("q").map_or("", |value| value.trim());
    if q.chars().count() < 2 {
        return Ok(reply(StatusCode::OK, &json!({ "items": [] })));
    }
    let people = db::persons::search_names(&req.tx, q, 8).await.map_err(|e| auth.internal(e))?;
    let items = people.iter().map(|person| json!({
        "person_id": person.person_id,
        "name": crate::page::display_name(person.name_ar.as_deref(), person.name_latin.as_deref()),
    })).collect::<Vec<_>>();
    Ok(reply(StatusCode::OK, &json!({ "items": items })))
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let photo = match input.get("photo") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) => crate::profile_photos::decode_json(Some(value), &auth)?,
        _ => return Err(crate::profile_photos::invalid(&auth)),
    };
    let teaching = input.get("teaching").map(|value| {
        value.as_bool().ok_or_else(|| crate::api::validation(
            &headers, &[("teaching", translator_for_actor(&req.actor).t("validation-choice-invalid"))],
        ))
    }).transpose()?.unwrap_or(false);
    let person = input.get("person").and_then(Value::as_object);
    let from_person = |key: &str| person.and_then(|p| p.get(key)).and_then(Value::as_str).unwrap_or_default().to_string();
    let form = StaffForm {
        teaching,
        person_id: text(&input, "person_id").unwrap_or_default(),
        name_ar: from_person("name_ar"),
        name_latin: from_person("name_latin"),
        email: from_person("email"),
        kind: text(&input, "kind").unwrap_or_default(),
        title: text(&input, "title").unwrap_or_default(),
        starts_on: text(&input, "starts_on").unwrap_or_default(),
        ends_on: text(&input, "ends_on").unwrap_or_default(),
        // 012 FR-019: optional `person.form_of_address` (`f` or `m`).
        form_of_address: from_person("form_of_address"),
    };
    let tr = translator_for_actor(&req.actor);
    let send_invitation = input.get("send_invitation").map(|value| {
        value.as_bool().ok_or_else(|| crate::api::validation(
            &headers, &[("send_invitation", tr.t("validation-choice-invalid"))],
        ))
    }).transpose()?.unwrap_or(false);
    if send_invitation {
        allow(&auth, &req, Action::ManageInvitations)?;
    }
    let role = staff::creation_invitation_role(teaching, send_invitation,
        &text(&input, "access_role").unwrap_or_default()).map_err(|refused| problem_of(refused, tr, &auth))?;
    let now_ms = (config.now_ms)();
    let submission = text(&input, "submission_id").map(|value| Uuid::parse_str(&value)
        .map_err(|_| crate::api::validation(&headers, &[("submission_id", tr.t("validation-choice-invalid"))]))).transpose()?;
    if send_invitation && submission.is_none() {
        return Err(crate::api::validation(&headers, &[("submission_id", tr.t("validation-required"))]));
    }
    let id = if let Some(submission) = submission {
        let id = crate::people::scoped_submission_id(&req.actor, b"staff-submission", submission);
        if db::staff::stints::lock_submission(&req, id).await.map_err(|e| auth.internal(e))? {
            let mut body = detail_after(&req, &auth, id).await?;
            if send_invitation {
                body["invitation_status"] = json!("replayed");
            }
            return Ok(reply(StatusCode::CREATED, &body));
        }
        id
    } else {
        uuid_v7(now_ms)
    };
    match staff::create(&req, now_ms, id, &form).await {
        Ok(row) => {
            let mut sent = Vec::new();
            if let Some(role) = role {
                let input = crate::people::InviteInput {
                    person_id: row.person_id, role, grants: Vec::new(), starts_on: None, ends_on: None,
                };
                let invitation = crate::people::invite(&req, &input, &services.settings.app_origin, now_ms)
                    .await.map_err(|error| {
                        if let Some((field, key)) = crate::people::invite_error_message(&error) {
                            let field = if field == "person_id" && !form.person_id.is_empty() {
                                "person_id"
                            } else if field == "person_id" {
                                "email"
                            } else {
                                "access_role"
                            };
                            crate::api::validation(&headers, &[(field, tr.t(key))])
                        } else {
                            auth.internal(error)
                        }
                    })?;
                sent.push(invitation);
            }
            if let Some(photo) = photo {
                crate::profile_photos::set(&req, &auth, &services, row.person_id, photo,
                    db::profile_photos::Change::StaffCreation, now_ms).await?;
            }
            let mut body = detail_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            if let Some(status) = crate::people::dispatch_created(&db, &services.invitations, sent, now_ms).await {
                body["invitation_status"] = json!(status);
            }
            Ok(reply(StatusCode::CREATED, &body))
        }
        Err(refused) => Err(problem_of(refused, tr, &auth)),
    }
}

async fn change(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = staff_id(&params, &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let form = UpdateForm {
        title: input.get("title").map(|v| v.as_str().unwrap_or_default().to_string()),
        kind: text(&input, "kind"),
        starts_on: text(&input, "starts_on"),
        // `null` makes the stint open; a date is the exclusive end.
        ends_on: input.get("ends_on").map(|v| v.as_str().unwrap_or_default().to_string()),
    };
    let tr = translator_for_actor(&req.actor);
    match staff::update(&req, id, &form).await {
        Ok(_) => {
            let body = detail_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(refused) => Err(problem_of(refused, tr, &auth)),
    }
}

async fn end(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = staff_id(&params, &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let form = EndForm { ends_on: text(&input, "effective_on").unwrap_or_default(), reason: text(&input, "reason").unwrap_or_default() };
    let tr = translator_for_actor(&req.actor);
    match staff::end(&req, id, &form).await {
        Ok(ended) => {
            let staff = detail_after(&req, &auth, id).await?;
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(
                StatusCode::OK,
                &json!({
                    "staff": staff,
                    "assignments_ended": ended.assignments_ended,
                    "future_sessions_needing_teacher": ended.future_sessions_needing_teacher,
                }),
            ))
        }
        Err(refused) => Err(problem_of(refused, tr, &auth)),
    }
}

async fn replace_availability(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = staff_id(&params, &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let rows: Vec<WindowInput> = input
        .get("windows")
        .and_then(Value::as_array)
        .ok_or_else(|| crate::api::problem(ProblemCode::ValidationFailed, &headers))?
        .iter()
        .map(|w| WindowInput {
            weekday: w.get("weekday").map(|d| d.to_string()).unwrap_or_default(),
            start: w.get("start_time").and_then(Value::as_str).unwrap_or_default().to_string(),
            end: w.get("end_time").and_then(Value::as_str).unwrap_or_default().to_string(),
        })
        .collect();
    let tr = translator_for_actor(&req.actor);
    match staff::replace_availability(&req, id, &rows).await {
        Ok(windows) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &Value::Array(windows.iter().map(window_json).collect())))
        }
        Err(refused) => Err(problem_of(refused, tr, &auth)),
    }
}

/// `phone_invalid` of feature 002: the same code and title as the guardian numbers.
fn phone_invalid(tr: Translator) -> Response {
    let body = json!({
        "type": "about:blank", "title": tr.t("problem-phone-invalid"),
        "status": StatusCode::UNPROCESSABLE_ENTITY.as_u16(), "code": "phone_invalid",
    });
    let mut response = (StatusCode::UNPROCESSABLE_ENTITY, body.to_string()).into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
    response
}

async fn set_contact(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = staff_id(&params, &auth)?;
    let input = object(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    // Someone who cannot see numbers must not type them (`contact_visibility`).
    allow(&auth, &req, Action::ChangeContactNumber)?;
    let tr = translator_for_actor(&req.actor);
    let Some(e164) = staff::phone_e164(&req.actor, &text(&input, "phone").unwrap_or_default()) else {
        return Ok(phone_invalid(tr));
    };
    let reason = text(&input, "reason").unwrap_or_default();
    match staff::set_contact(&req, id, &e164, &reason, uuid_v7((config.now_ms)())).await {
        Ok(contact) => {
            let body = contact_json(&contact.number_e164, contact.verified, &req.actor);
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(reply(StatusCode::OK, &body))
        }
        Err(refused) => Err(problem_of(refused, tr, &auth)),
    }
}

// ---------------------------------------------------------------------------------------------
// Printable directories (018 FR-004 to FR-006)

/// `GET /staff/print?directory=teachers|employees&q&kind&on&cursor`: the same audited print document
/// as the web `POST …/print`, as a PDF (045). The staff directory's own access check applies.
pub async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, uri: axum::http::Uri) -> Result<Response, Problem> {
    let query = uri.query().unwrap_or("");
    let directory = form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == "directory")
        .map_or(Some(db::staff::Directory::Teachers), |(_, v)| db::staff::Directory::parse(&v))
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    crate::web::office::staff::print_directory(auth, &db, &services, directory, &axum::http::HeaderMap::new(), &crate::forms::Form::parse(query.as_bytes()), true).await
}
