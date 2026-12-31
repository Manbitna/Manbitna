//! Teachers on paper for the apps (061, contracts/openapi.yaml): director and administrator only;
//! an unknown, foreign or forbidden sheet answers 404. The rules are those of [`crate::paper`].

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::{Datelike, NaiveDate};
use db::context::Request;
use db::paper::{self, Filter};
use domain::attendance::Mark;
use domain::paper::{Kind, State as Sheet};
use domain::{Action, Resource};
use i18n::Translator;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::registers::map_register_refusal;
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::paper::print::Forms;
use crate::paper::{Column, Refused, Standing};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::web::attendance_ui::{allow_action, now_utc};

mod extras;
mod memorisation;

pub fn routes() -> Router<Config> {
    let base = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{base}/paper/sheets"), get(list))
        .route(&format!("{base}/paper/sheets/resolve"), post(resolve))
        .route(&format!("{base}/paper/check-in"), post(check_in))
        .route(&format!("{base}/paper/print/preview"), post(preview))
        .route(&format!("{base}/paper/print"), post(print))
        .route(&format!("{base}/paper/choices"), get(choices_get).put(choices_set))
        .route(&format!("{base}/paper/sheets/{{id}}"), get(sheet).put(save))
        .route(&format!("{base}/paper/sheets/{{id}}/attendance"), post(attendance))
        .route(&format!("{base}/paper/sheets/{{id}}/undo-return"), post(undo_return))
        .route(&format!("{base}/staff/{{id}}/work"), put(work))
}

async fn open<'a>(auth: &Auth, conn: &'a mut db::tokio_postgres::Client) -> Result<Request<'a>, Problem> {
    let req = auth.begin(conn).await?;
    let today = req.actor.school.today;
    if !allow_action(&req, Action::ManagePaper, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    Ok(req)
}

fn words(req: &Request<'_>) -> (Translator, SchoolFormat) {
    let tr = crate::page::translator_for_actor(&req.actor);
    (tr, SchoolFormat::new(&req.actor.school, tr))
}

fn summary(req: &Request<'_>, s: &Standing) -> Value {
    let (tr, fmt) = words(req);
    let mut out = json!({
        "id": s.sheet.id,
        "number": s.sheet.number,
        "kind": s.sheet.kind.as_str(),
        "title": tr.t(&format!("paper-sheet-{}", s.sheet.kind.as_str())),
        "teacher": s.sheet.teacher,
        "group": s.sheet.group_label,
        "period": format!("{} – {}", fmt.date(s.sheet.starts_on), fmt.date(s.sheet.ends_on)),
        "state": s.state.as_str(),
        "state_label": crate::paper::web::state_label(tr, s.state),
        "layout": s.sheet.layout,
        "pages": s.pages,
    });
    let today = req.actor.school.today;
    let kind = tr.t(&format!("paper-kind-{}", s.sheet.kind.as_str()));
    out["name"] = json!(if s.sheet.group_label.is_empty() { kind } else { format!("{kind} · {}", s.sheet.group_label) });
    out["when"] = json!(match s.sheet.starts_on == crate::paper::week_of(today).0 {
        true => tr.t("paper-this-week"),
        false => format!("{} – {}", fmt.date(s.sheet.starts_on), fmt.date(s.sheet.ends_on)),
    });
    // The day a partly entered sheet still waits for, else the one a scan opens on.
    let day = |d: NaiveDate| tr.t(&format!("weekday-{}", d.weekday().number_from_monday()));
    let left = s.sessions.iter().find(|x| x.held && !x.submitted && x.date <= today);
    let partly = left.filter(|_| s.sessions.iter().any(|x| x.submitted));
    if let Some(x) = left {
        out["day"] = json!(day(x.date));
    }
    let (chip, label) = match (s.state, partly) {
        (Sheet::WithTeacher | Sheet::Returned, Some(x)) => ("waiting", tr.t_args("paper-chip-left", &i18n::Args::new().str("day", day(x.date)))),
        (Sheet::Returned, None) => ("waiting", tr.t("paper-chip-to-enter")),
        (Sheet::NotReturned, _) => ("missing", tr.t("paper-state-not-returned")),
        (Sheet::Entered, _) => ("done", tr.t("paper-state-entered")),
        (state, _) => ("with_teacher", crate::paper::web::state_label(tr, state)),
    };
    out["chip"] = json!({ "kind": chip, "label": label });
    out
}

async fn recent(req: &Request<'_>, config: &Config, from: NaiveDate) -> db::Result<Vec<Standing>> {
    crate::paper::standings(req, Filter { from: Some(from), ..Filter::default() }, now_utc(config)).await
}

fn since(today: NaiveDate) -> NaiveDate {
    crate::paper::week_of(today).0 - chrono::Days::new(56)
}

async fn list(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let today = req.actor.school.today;
    let view = query.get("view").map_or("waiting", String::as_str);
    let in_view = |view: &str, state: Sheet| match view {
        "not_returned" => state == Sheet::NotReturned,
        "unprinted" => state == Sheet::Unprinted,
        "entered" => state == Sheet::Entered,
        // What waits, and this week's sheets still out.
        _ => state.waiting() || state == Sheet::WithTeacher,
    };
    let found = recent(&req, &config, since(today)).await.map_err(|e| auth.internal(e))?;
    let counts: serde_json::Map<String, Value> = ["waiting", "not_returned", "unprinted", "entered"]
        .into_iter()
        .map(|v| (v.to_string(), json!(found.iter().filter(|s| in_view(v, s.state)).count())))
        .collect();
    let teachers = paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?;
    let body = json!({
        "items": found.iter().filter(|s| in_view(view, s.state)).map(|s| summary(&req, s)).collect::<Vec<_>>(),
        "counts": counts,
        "teachers": teachers.iter().map(|t| json!({ "staff_id": t.staff_id, "name": t.name, "on_paper": t.on_paper })).collect::<Vec<_>>(),
    });
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn found(req: &Request<'_>, auth: &Auth, config: &Config, id: Uuid) -> Result<Standing, Problem> {
    crate::paper::standing(req, id, now_utc(config)).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The rows and columns of a sheet, as its entry screen shows them.
pub(crate) async fn sheet_entry(req: &Request<'_>, auth: &Auth, found: &Standing) -> Result<Value, Problem> {
    let page_size = domain::paper::rows_per_page(found.sheet.kind);
    let printed_students = crate::paper::students_of(&found.sheet);
    if matches!(found.sheet.kind, Kind::Recitation | Kind::Start) {
        let mut body = memorisation::entry(req, auth, found).await?;
        body["page_size"] = json!(page_size);
        body["printed_students"] = json!(printed_students);
        return Ok(body);
    }
    if matches!(found.sheet.kind, Kind::Exercises | Kind::Term | Kind::Availability) {
        let mut body = extras::entry(req, auth, found).await?;
        body["page_size"] = json!(page_size);
        body["printed_students"] = json!(printed_students);
        return Ok(body);
    }
    let (_, fmt) = words(req);
    let today = req.actor.school.today;
    let groups: Vec<Uuid> = found.sheet.group_id.into_iter().collect();
    let enrolments = paper::enrolments(&req.tx, &groups, found.sheet.starts_on, found.sheet.ends_on).await.map_err(|e| auth.internal(e))?;
    let landing = crate::paper::landing_session(found, today);
    let sessions: Vec<Value> = found
        .sessions
        .iter()
        .map(|s| {
            let state = if !s.held || s.staff_id != found.sheet.staff_id {
                "cancelled"
            } else if s.submitted {
                "sent"
            } else if s.date > today {
                "upcoming"
            } else {
                "open"
            };
            json!({
                "id": s.id,
                "label": format!("{} · {}", fmt.date(s.date), fmt.digits(&s.start.format("%H:%M").to_string())),
                "day": ({
                    let day = words(req).0.t(&format!("weekday-{}", s.date.weekday().number_from_monday()));
                    // Two sessions on one day are told apart by their time.
                    match found.sessions.iter().filter(|o| o.date == s.date).count() {
                        1 => day,
                        _ => format!("{day} {}", fmt.digits(&s.start.format("%H:%M").to_string())),
                    }
                }),
                "state": state,
                "alerts": s.date == today,
                "landing": landing == Some(s.id),
                "students": enrolments.iter().filter(|e| e.group_id == s.group_id && e.on(s.date)).map(|e| e.student_id).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    let students: Vec<Value> = enrolments.iter().filter(|e| seen.insert(e.student_id)).map(|e| json!({ "id": e.student_id, "name": e.name, "open": true })).collect();
    Ok(json!({
        "sheet": summary(req, found),
        "page_size": page_size,
        "printed_students": printed_students,
        "students": students,
        "sessions": sessions,
    }))
}

/// The rows and columns of an attendance sheet, as its entry screen shows them.
async fn sheet(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let found = found(&req, &auth, &config, id).await?;
    let body = sheet_entry(&req, &auth, &found).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

pub(crate) async fn resolve_json(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    services: &Services,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Value, Problem> {
    let input = object(headers, body)?;
    let include_entry = input.get("include_entry").and_then(Value::as_bool).unwrap_or(false);
    let typed = typed(auth, headers, body)?;
    let resolved = crate::paper::resolve_any(req, &services.settings.check_in_secret, &typed, now_utc(config))
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    match resolved {
        crate::paper::ResolvedTarget::Sheet(found, page) => {
            let (tr, _) = words(req);
            let today = req.actor.school.today;
            let mut out = json!({
                "sheet": summary(req, &found),
                "warnings": crate::paper::warnings(&found, today).into_iter().map(|k| tr.t(k)).collect::<Vec<_>>(),
            });
            if let Some(page) = page {
                out["page"] = json!(page);
            }
            if let Some(session) = crate::paper::landing_session(&found, today) {
                out["session_id"] = json!(session);
            }
            if include_entry {
                out["entry"] = sheet_entry(req, auth, &found).await?;
            }
            Ok(out)
        }
        crate::paper::ResolvedTarget::Form { form, staff_id, teacher } => {
            let mut info = json!({ "kind": if form == 1 { "behaviour_slip" } else { "request" } });
            if let Some(id) = staff_id {
                info["staff_id"] = json!(id);
            }
            if let Some(name) = teacher {
                info["teacher"] = json!(name);
            }
            Ok(json!({ "form": info }))
        }
    }
}

pub(crate) async fn check_in_json(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    services: &Services,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Value, Problem> {
    let typed = typed(auth, headers, body)?;
    let now = now_utc(config);
    let (found_now, page) = crate::paper::resolve(req, &services.settings.check_in_secret, &typed, now)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    crate::paper::check_in(req, &found_now, page, || uuid_v7((config.now_ms)())).await.map_err(|e| auth.internal(e))?;
    let today = req.actor.school.today;
    let pile = recent(req, config, since(today)).await.map_err(|e| auth.internal(e))?;
    let after = found(req, auth, config, found_now.sheet.id).await?;
    let (tr, _) = words(req);
    let (returned, expected) = crate::paper::pile(&pile);
    let missing = match domain::paper::returned_pages(&after.sheet.events).is_empty() {
        true => Vec::new(),
        false => domain::paper::missing_pages(&after.sheet.events, after.pages),
    };
    Ok(json!({
        "sheet": summary(req, &after),
        "missing_pages": missing,
        "warnings": crate::paper::warnings(&after, today).into_iter().map(|k| tr.t(k)).collect::<Vec<_>>(),
        "returned": returned.len(),
        "expected": returned.len() + expected.len(),
        "still_expected": expected.iter().map(|s| summary(req, s)).collect::<Vec<_>>(),
    }))
}

pub(crate) async fn attendance_json(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    id: Uuid,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(Value, bool), Problem> {
    let input = object(headers, body)?;
    let column = column(auth, &input)?;
    let found = found(req, auth, config, id).await?;
    if found.sheet.kind != Kind::Attendance {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let preview = input.get("preview").and_then(Value::as_bool).unwrap_or(false);
    let done = match preview {
        true => crate::paper::review(req, &found, &column).await.map(|(review, _)| review),
        false => crate::paper::send(req, &found, &column, now_utc(config), || uuid_v7((config.now_ms)())).await,
    }
    .map_err(|e| refused(auth, e))?;
    let (tr, _) = words(req);
    let source_label = tr.t(if column.from_photo { "paper-photo-method-read" } else { "paper-photo-method-manual" });
    let out = json!({
        "present": done.present,
        "exceptions": done.exceptions.len(),
        "alerts": done.alerts,
        "sent": !preview,
        "from_photo": column.from_photo,
        "source_label": source_label,
    });
    Ok((out, !preview))
}

pub(crate) async fn save_json(
    req: &Request<'_>,
    auth: &Auth,
    config: &Config,
    id: Uuid,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(StatusCode, Value), Problem> {
    let input = object(headers, body)?;
    let found = found(req, auth, config, id).await?;
    let outcome = if matches!(found.sheet.kind, Kind::Recitation | Kind::Start) {
        memorisation::save(req, auth, &found, &input, || uuid_v7((config.now_ms)())).await?
    } else if matches!(found.sheet.kind, Kind::Exercises | Kind::Term | Kind::Availability) {
        extras::save(req, auth, &found, &input, || uuid_v7((config.now_ms)())).await?
    } else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    match outcome {
        Some(refused) => Ok((StatusCode::UNPROCESSABLE_ENTITY, refused)),
        None => {
            let after = self::found(req, auth, config, id).await?;
            Ok((StatusCode::OK, summary(req, &after)))
        }
    }
}

async fn save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path((_, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let (status, out) = save_json(&req, &auth, &config, id, &headers, &body).await?;
    if status == StatusCode::OK {
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(reply(status, &out))
}

/// What a scanned link or a typed number names.
fn typed(auth: &Auth, headers: &HeaderMap, body: &[u8]) -> Result<String, Problem> {
    let input = object(headers, body)?;
    match (input.get("code").and_then(Value::as_str), input.get("number").and_then(Value::as_u64)) {
        (Some(code), None) if code.len() <= 200 && crate::paper::code::payload_of(code).is_some() => Ok(code.to_string()),
        (None, Some(number)) => Ok(number.to_string()),
        _ => Err(auth.problem(ProblemCode::ValidationFailed)),
    }
}

async fn resolve(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let out = resolve_json(&req, &auth, &config, &services, &headers, &body).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &out))
}

async fn check_in(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let out = check_in_json(&req, &auth, &config, &services, &headers, &body).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &out))
}

async fn undo_return(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, id)): Path<(Uuid, Uuid)>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let before = found(&req, &auth, &config, id).await?;
    crate::paper::undo_return(&req, &before, || uuid_v7((config.now_ms)())).await.map_err(|e| auth.internal(e))?;
    let after = found(&req, &auth, &config, id).await?;
    let out = summary(&req, &after);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &out))
}

fn column(auth: &Auth, input: &serde_json::Map<String, Value>) -> Result<Column, Problem> {
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let id = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid);
    let exceptions = input
        .get("exceptions")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 200)
        .ok_or_else(invalid)?
        .iter()
        .map(|e| {
            let mark = match e.get("mark").and_then(Value::as_str) {
                Some("absent") => Mark::Absent,
                Some("late") => Mark::Late,
                Some("excused") => Mark::Excused,
                _ => return Err(invalid()),
            };
            Ok((id(e.get("student_id"))?, mark))
        })
        .collect::<Result<Vec<_>, Problem>>()?;
    Ok(Column {
        session_id: id(input.get("session_id"))?,
        batch_id: id(input.get("batch_id"))?,
        taken: input.get("taken").and_then(Value::as_bool).ok_or_else(invalid)?,
        from_photo: input.get("from_photo").and_then(Value::as_bool).unwrap_or(false),
        exceptions,
    })
}

fn refused(auth: &Auth, refused: Refused) -> Problem {
    match refused {
        Refused::NotAllowed => auth.problem(ProblemCode::Forbidden),
        Refused::Cancelled => auth.problem(ProblemCode::SessionCancelled),
        Refused::Upcoming => auth.problem(ProblemCode::SessionInFuture),
        // Already recorded: 409, as a second submission from a phone is.
        Refused::AlreadySent => auth.problem(ProblemCode::BatchIdReused),
        Refused::NotTaken | Refused::NotOnRoster => auth.problem(ProblemCode::RosterIncomplete),
        Refused::Register(r) => map_register_refusal(r, auth),
        Refused::Db(e) => auth.internal(e),
    }
}

async fn attendance(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path((_, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let (out, commit) = attendance_json(&req, &auth, &config, id, &headers, &body).await?;
    if commit {
        req.commit().await.map_err(|e| auth.internal(e))?;
    }
    Ok(reply(StatusCode::OK, &out))
}

/// `week`, the teachers named and which optional sheets are wanted.
fn print_request(auth: &Auth, headers: &HeaderMap, body: &[u8]) -> Result<(NaiveDate, Vec<Uuid>, bool, bool, bool, bool, bool, bool), Problem> {
    let input = object(headers, body)?;
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let week = input.get("week").and_then(Value::as_str).and_then(|s| s.parse().ok()).ok_or_else(invalid)?;
    let staff = input
        .get("staff_ids")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid))
        .collect::<Result<_, _>>()?;
    let part = |name: &str| input.get("parts").and_then(Value::as_array).is_some_and(|parts| parts.iter().any(|p| p == name));
    Ok((week, staff, part("recitation"), part("exercises"), part("term"), part("availability"), part("slips"), part("request")))
}

async fn preview(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, headers: HeaderMap, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let (week, staff, memorise, want_ex, want_term, want_av, slips, requests) = print_request(&auth, &headers, &body)?;
    let classes = memorisation::classes(&req, &auth, memorise, &staff).await?;
    let exercises = extras::active_classes(&req, &auth, want_ex, &staff).await?;
    let term = extras::active_classes(&req, &auth, want_term, &staff).await?;
    let forms = Forms { slips, requests, exercises, term, availability: want_av };
    let pages = crate::paper::print::count(&req, &config, week, &staff, &classes, &forms).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "pages": pages, "batches": usize::from(pages > 0) })))
}

async fn print(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let (week, staff, memorise, want_ex, want_term, want_av, slips, requests) = print_request(&auth, &headers, &body)?;
    let classes = memorisation::classes(&req, &auth, memorise, &staff).await?;
    let exercises = extras::active_classes(&req, &auth, want_ex, &staff).await?;
    let term = extras::active_classes(&req, &auth, want_term, &staff).await?;
    let forms = Forms { slips, requests, exercises, term, availability: want_av };
    let bytes = crate::paper::print::week(&auth, req, &config, &services, week, &staff, &classes, forms).await?;
    Ok(crate::pdf::file(bytes, "sheets"))
}

async fn choices_get(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let labels = paper::choices(&req.tx).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "labels": labels })))
}

async fn choices_set(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let input = object(&headers, &body)?;
    let raw: Vec<String> = input
        .get("labels")
        .and_then(Value::as_array)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?
        .iter()
        .map(|v| v.as_str().map(|s| s.trim().to_string()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed)))
        .collect::<Result<_, _>>()?;
    if !domain::paper::valid_choices(&raw) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let labels: [String; 9] = raw.try_into().map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    paper::set_choices(&req, uuid_v7((config.now_ms)()), &labels).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn work(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path((_, staff)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let on = object(&headers, &body)?.get("on_paper").and_then(Value::as_bool).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let teachers = paper::teachers(&req.tx, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
    let teacher = teachers.iter().find(|t| t.staff_id == staff).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    paper::set_work(&req, uuid_v7((config.now_ms)()), teacher.person_id, on).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
