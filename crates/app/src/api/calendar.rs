//! JSON API of feature 003, calendar (T030; contracts/openapi.yaml `/m/{membershipId}/academic-years`,
//! `terms`, `programmes`, `rooms`, `calendar-exceptions`). The same rules and the same audit trail
//! as the web pages: both call `crate::calendar`.
//!
//! Dates are school-local `YYYY-MM-DD`; `ends_on` is the exclusive end. Reading needs
//! `Action::ViewCalendar` (office and teachers), writing the matching manage action (the office).
//! A calendar exception is only drafted and changed here; publishing and withdrawing are the changes
//! story's (US5), so `…/withdraw` is not served yet.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, patch, post};
use axum::{Extension, Router};
use db::calendar::{AcademicYear, CalendarException, Programme, Room, Term};
use db::context::Request;
use domain::Action;
use i18n::Translator;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::calendar::{self, ExceptionForm, ProgrammeForm, RangeInput, Refused, RoomForm};
use crate::http::{Db, Problem, ProblemCode, Surface, uuid_v7};
use crate::page::{may, translator_for_actor};

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/academic-years/print"), post(print_years))
        .route(&format!("{m}/calendar-exceptions/print"), post(print_exceptions))
        .route(&format!("{m}/programmes/print"), post(print_programmes))
        .route(&format!("{m}/rooms/print"), post(print_rooms))
        .route(&format!("{m}/academic-years"), get(years).post(create_year))
        .route(&format!("{m}/academic-years/{{yearId}}"), patch(update_year))
        .route(&format!("{m}/academic-years/{{yearId}}/terms"), post(create_term))
        .route(&format!("{m}/terms/{{termId}}"), patch(update_term))
        .route(&format!("{m}/programmes"), get(programmes).post(create_programme))
        .route(&format!("{m}/programmes/{{programmeId}}"), patch(update_programme))
        .route(&format!("{m}/rooms"), get(rooms).post(create_room))
        .route(&format!("{m}/rooms/{{roomId}}"), patch(update_room))
        .route(&format!("{m}/rooms/{{roomId}}/archive"), post(archive_room))
        .route(&format!("{m}/calendar-exceptions"), get(exceptions).post(draft_exception))
        .route(&format!("{m}/calendar-exceptions/{{exceptionId}}"), patch(update_exception))
}

// ---------------------------------------------------------------------------------------------
// Bodies and shapes

#[derive(Debug, Default, Deserialize)]
struct RangeBody {
    label: Option<String>,
    starts_on: Option<String>,
    ends_on: Option<String>,
}

impl RangeBody {
    fn input(&self) -> RangeInput {
        RangeInput {
            label: self.label.clone().unwrap_or_default(),
            starts_on: self.starts_on.clone().unwrap_or_default(),
            ends_on: self.ends_on.clone().unwrap_or_default(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct ProgrammeBody {
    name: Option<String>,
    teaching_days: Option<Vec<i16>>,
    enabled: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct RoomBody {
    name: Option<String>,
    campus_id: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize)]
struct ExceptionBody {
    kind: Option<String>,
    label: Option<String>,
    starts_on: Option<String>,
    ends_on: Option<String>,
    programme_id: Option<Uuid>,
}

fn term_json(t: &Term) -> Value {
    json!({
        "id": t.id, "academic_year_id": t.academic_year_id, "label": t.label,
        "starts_on": t.starts_on.to_string(), "ends_on": t.ends_on.to_string(),
    })
}

fn year_json(y: &AcademicYear, terms: &[Term]) -> Value {
    json!({
        "id": y.id, "label": y.label, "starts_on": y.starts_on.to_string(), "ends_on": y.ends_on.to_string(),
        "terms": terms.iter().filter(|t| t.academic_year_id == y.id).map(term_json).collect::<Vec<_>>(),
    })
}

fn programme_json(p: &Programme, weekend: &[i16]) -> Value {
    let order = domain::calendar::week_order(weekend, &[1, 2, 3, 4, 5, 6, 7]);
    let taught = p.effective_days(weekend);
    json!({
        "id": p.id, "name": p.name, "teaching_days": p.teaching_days,
        "effective_teaching_days": order.into_iter().filter(|d| taught.contains(d)).collect::<Vec<_>>(),
        "enabled": p.enabled,
    })
}

fn room_json(r: &Room) -> Value {
    json!({ "id": r.id, "name": r.name, "campus_id": r.campus_id, "archived": r.archived })
}

pub(crate) fn exception_json(e: &CalendarException) -> Value {
    json!({
        "id": e.id, "kind": e.kind, "label": e.label, "starts_on": e.starts_on.to_string(),
        "ends_on": e.ends_on.to_string(), "programme_id": e.programme_id, "status": e.status,
        "publication_id": e.publication_id,
    })
}

// ---------------------------------------------------------------------------------------------
// Plumbing

/// A refusal as the contract's problem: `validation_failed` with a message per field, or the code.
fn problem_of(refused: Refused, tr: Translator, auth: &Auth) -> Problem {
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

fn allow(auth: &Auth, req: &Request<'_>, action: Action) -> Result<(), Problem> {
    if may(&req.actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

fn id(params: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params.get(name).and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn flag(query: &HashMap<String, String>, name: &str) -> bool {
    query.get(name).is_some_and(|v| v == "true" || v == "1")
}

/// Opens the request and checks the action.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req, $action)?;
    };
}

/// Commits and answers a write.
macro_rules! done {
    ($auth:ident, $req:ident, $status:expr, $result:expr, $to_json:expr) => {{
        let tr = translator_for_actor(&$req.actor);
        match $result {
            Ok(row) => {
                let body = $to_json(&$req, &row);
                $req.commit().await.map_err(|e| $auth.internal(e))?;
                Ok(reply($status, &body))
            }
            Err(refused) => Err(problem_of(refused, tr, &$auth)),
        }
    }};
}

// ---------------------------------------------------------------------------------------------
// Years and terms

async fn years(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewCalendar);
    let years = db::calendar::years::list(&req.tx).await.map_err(|e| auth.internal(e))?;
    let terms = db::calendar::terms::list(&req.tx).await.map_err(|e| auth.internal(e))?;
    let body: Vec<Value> = years.iter().map(|y| year_json(y, &terms)).collect();
    Ok(reply(StatusCode::OK, &Value::Array(body)))
}

async fn create_year(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: RangeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let result = calendar::create_year(&req, uuid_v7((config.now_ms)()), &input.input()).await;
    done!(auth, req, StatusCode::CREATED, result, |_: &Request<'_>, y: &AcademicYear| year_json(y, &[]))
}

async fn update_year(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let year_id = id(&params, "yearId", &auth)?;
    let input: RangeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let result = calendar::update_year(&req, year_id, &input.input()).await;
    let terms = if result.is_ok() { db::calendar::terms::list(&req.tx).await.map_err(|e| auth.internal(e))? } else { Vec::new() };
    done!(auth, req, StatusCode::OK, result, |_: &Request<'_>, y: &AcademicYear| year_json(y, &terms))
}

async fn create_term(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let year_id = id(&params, "yearId", &auth)?;
    let input: RangeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let result = calendar::create_term(&req, uuid_v7((config.now_ms)()), year_id, &input.input()).await;
    done!(auth, req, StatusCode::CREATED, result, |_: &Request<'_>, t: &Term| term_json(t))
}

async fn update_term(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let term_id = id(&params, "termId", &auth)?;
    let input: RangeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendar);
    let result = calendar::update_term(&req, term_id, &input.input()).await;
    done!(auth, req, StatusCode::OK, result, |_: &Request<'_>, t: &Term| term_json(t))
}

// ---------------------------------------------------------------------------------------------
// Programmes

async fn programmes(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewCalendar);
    let list = db::calendar::programmes::list(&req.tx, flag(&query, "include_disabled")).await.map_err(|e| auth.internal(e))?;
    let weekend = &req.actor.school.weekend_days;
    Ok(reply(StatusCode::OK, &Value::Array(list.iter().map(|p| programme_json(p, weekend)).collect())))
}

fn programme_form(body: &ProgrammeBody) -> ProgrammeForm {
    ProgrammeForm { name: body.name.clone().unwrap_or_default(), teaching_days: body.teaching_days.clone(), enabled: body.enabled }
}

async fn create_programme(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: ProgrammeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let result = calendar::create_programme(&req, uuid_v7((config.now_ms)()), &programme_form(&input)).await;
    done!(auth, req, StatusCode::CREATED, result, |r: &Request<'_>, p: &Programme| programme_json(p, &r.actor.school.weekend_days))
}

async fn update_programme(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let programme_id = id(&params, "programmeId", &auth)?;
    let input: ProgrammeBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageProgrammes);
    let result = calendar::update_programme(&req, programme_id, &programme_form(&input)).await;
    done!(auth, req, StatusCode::OK, result, |r: &Request<'_>, p: &Programme| programme_json(p, &r.actor.school.weekend_days))
}

// ---------------------------------------------------------------------------------------------
// Rooms

async fn rooms(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewCalendar);
    let campus = match query.get("campus_id") {
        Some(c) => Some(Uuid::parse_str(c).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let list = db::calendar::rooms::list(&req.tx, campus, flag(&query, "include_archived")).await.map_err(|e| auth.internal(e))?;
    let future = db::calendar::rooms::future_sessions(&req.tx).await.map_err(|e| auth.internal(e))?;
    let items = list.iter().map(|r| {
        let mut room = room_json(r);
        room["future_sessions"] = json!(future.get(&r.id).copied().unwrap_or_default());
        room
    });
    Ok(reply(StatusCode::OK, &Value::Array(items.collect())))
}

fn room_form(body: &RoomBody) -> RoomForm {
    RoomForm { name: body.name.clone().unwrap_or_default(), campus_id: body.campus_id.map(|c| c.to_string()).unwrap_or_default() }
}

async fn create_room(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: RoomBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let result = calendar::create_room(&req, uuid_v7((config.now_ms)()), &room_form(&input)).await;
    done!(auth, req, StatusCode::CREATED, result, |_: &Request<'_>, r: &Room| room_json(r))
}

async fn update_room(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let room_id = id(&params, "roomId", &auth)?;
    let input: RoomBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let result = calendar::update_room(&req, room_id, &room_form(&input)).await;
    done!(auth, req, StatusCode::OK, result, |_: &Request<'_>, r: &Room| room_json(r))
}

async fn archive_room(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let room_id = id(&params, "roomId", &auth)?;
    begin!(auth, db, conn, req, Action::ManageRooms);
    let result = calendar::archive_room(&req, room_id).await;
    done!(auth, req, StatusCode::OK, result, |_: &Request<'_>, r: &Room| room_json(r))
}

// ---------------------------------------------------------------------------------------------
// Calendar exceptions (drafts)

async fn exceptions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewCalendar);
    let date = |name: &str| -> Result<Option<chrono::NaiveDate>, Problem> {
        match query.get(name) {
            None => Ok(None),
            Some(v) => domain::calendar::parse_date(v).map(Some).map_err(|_| auth.problem(ProblemCode::ValidationFailed)),
        }
    };
    let status = query.get("status").map(String::as_str);
    if status.is_some_and(|s| !["draft", "published", "withdrawn"].contains(&s)) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    // Drafts are the office's (FR-014): a teacher reads the published holidays and closures only, and asking for a
    // draft or a withdrawn one is refused.
    let office = crate::page::may(&req.actor, Action::ViewDraftTimetable);
    if !office && status.is_some_and(|s| s != "published") {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let status = if office { status } else { Some("published") };
    let list = db::calendar::exceptions::list(&req.tx, status, date("from")?, date("to")?).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(list.iter().map(exception_json).collect())))
}

fn exception_form(body: &ExceptionBody) -> ExceptionForm {
    ExceptionForm {
        kind: body.kind.clone().unwrap_or_default(),
        range: RangeInput {
            label: body.label.clone().unwrap_or_default(),
            starts_on: body.starts_on.clone().unwrap_or_default(),
            ends_on: body.ends_on.clone().unwrap_or_default(),
        },
        programme_id: body.programme_id.map(|p| p.to_string()).unwrap_or_default(),
    }
}

async fn draft_exception(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: axum::http::HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let input: ExceptionBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let result = calendar::draft_exception(&req, uuid_v7((config.now_ms)()), &exception_form(&input)).await;
    done!(auth, req, StatusCode::CREATED, result, |_: &Request<'_>, e: &CalendarException| exception_json(e))
}

async fn update_exception(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let exception_id = id(&params, "exceptionId", &auth)?;
    let input: ExceptionBody = read_json(&headers, &body)?;
    begin!(auth, db, conn, req, Action::ManageCalendarExceptions);
    let result = calendar::update_exception(&req, exception_id, &exception_form(&input)).await;
    done!(auth, req, StatusCode::OK, result, |_: &Request<'_>, e: &CalendarException| exception_json(e))
}

async fn print_years(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::calendar::document(req, &auth, &services, "years", &form).await
}

async fn print_exceptions(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::calendar::document(req, &auth, &services, "exceptions", &form).await
}

async fn print_programmes(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::calendar::document(req, &auth, &services, "programmes", &form).await
}

async fn print_rooms(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    crate::web::office::calendar::document(req, &auth, &services, "rooms", &form).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_programme_is_shown_with_its_effective_days_from_the_first_teaching_day() {
        let default = Programme { id: Uuid::nil(), name: "x".into(), teaching_days: None, enabled: true };
        // Sidr: Friday and Saturday off, the week starts on Sunday.
        assert_eq!(programme_json(&default, &[5, 6])["effective_teaching_days"], json!([7, 1, 2, 3, 4]));
        let arabic = Programme { teaching_days: Some(vec![1, 6]), ..default };
        let body = programme_json(&arabic, &[5, 6]);
        assert_eq!(body["effective_teaching_days"], json!([1, 6]));
        assert_eq!(body["teaching_days"], json!([1, 6]));
    }

    #[test]
    fn a_date_range_answer_keeps_the_exclusive_end() {
        let t = Term {
            id: Uuid::nil(),
            academic_year_id: Uuid::nil(),
            label: "x".into(),
            starts_on: chrono::NaiveDate::from_ymd_opt(2027, 3, 10).unwrap(),
            ends_on: chrono::NaiveDate::from_ymd_opt(2027, 3, 15).unwrap(),
        };
        assert_eq!(term_json(&t)["ends_on"], "2027-03-15");
    }
}
