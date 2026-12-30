//! 038 guardian presence requests: the JSON API of specs/038-guardian-presence-request/contracts/openapi.yaml
//! for both apps. Office endpoints answer request handlers only (FR-005); the detail and the answer
//! answer a linked recipient guardian (FR-033). Access is re-checked on every call.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use db::presence::{self, AnswerInput, HandoverInput, Refusal, SendInput, SlotInput};
use domain::Permission;
use domain::presence::{AnswerKind, CollectorKind, Reason, SlotPolicy, Source};
use i18n::Translator;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::api::{read_json, reply};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::page::translator_for_actor;
use crate::presence::{self as words, Viewer};
use crate::render::SchoolFormat;
use crate::{Config, inbox::delivery};

pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/students/{{studentId}}/presence-requests"), post(send))
        .route(&format!("{m}/students/{{studentId}}/presence-requests/recipients"), get(recipients))
        .route(&format!("{m}/sessions/{{sessionId}}/presence-group-preview"), get(group_preview))
        .route(&format!("{m}/presence-requests"), get(list))
        .route(&format!("{m}/presence-requests/print"), post(print_list))
        .route(&format!("{m}/presence-request-groups/{{groupId}}/rows"), get(group_rows))
        .route(&format!("{m}/presence-request-groups/{{groupId}}/rows/print"), post(print_group_rows))
        .route(&format!("{m}/presence-request-groups/{{groupId}}"), get(group))
        .route(&format!("{m}/presence-requests/{{requestId}}"), get(detail))
        .route(&format!("{m}/presence-requests/{{requestId}}/answers"), post(answer))
        .route(&format!("{m}/presence-requests/{{requestId}}/reminders"), post(remind))
        .route(&format!("{m}/presence-requests/{{requestId}}/handover"), post(handover))
        .route(&format!("{m}/presence-requests/{{requestId}}/cancel"), post(cancel))
        .route(&format!("{m}/presence-requests/{{requestId}}/close"), post(close))
}

/// The problem of a refusal (contract `Problem.code`).
pub fn problem(auth: &Auth, r: Refusal) -> Problem {
    match r {
        Refusal::NotHandler => auth.problem(ProblemCode::PresenceNotHandler),
        Refusal::Missing => auth.problem(ProblemCode::NotFound),
        Refusal::UrgentOpen(id) => {
            let mut p = auth.problem(ProblemCode::PresenceUrgentOpen);
            if !id.is_nil() {
                p.details.insert("requestId".into(), json!(id));
            }
            p
        }
        Refusal::Closed => auth.problem(ProblemCode::PresenceClosed),
        Refusal::NoRecipient => auth.problem(ProblemCode::PresenceNoRecipient),
        Refusal::Invalid("presence_reason_required") => auth.problem(ProblemCode::PresenceReasonRequired),
        Refusal::Invalid("presence_slots_invalid") => auth.problem(ProblemCode::PresenceSlotsInvalid),
        Refusal::Invalid("presence_answer_kind_invalid") => auth.problem(ProblemCode::PresenceAnswerKindInvalid),
        Refusal::Invalid(_) => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Db(e) => auth.internal(e),
    }
}

fn param(p: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    p.get(name).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn now(config: &Config) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(i64::try_from((config.now_ms)()).unwrap_or(i64::MAX)).unwrap_or_default()
}

/// RFC 3339 (`Option` so a bad value is `None`).
pub fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(&Utc))
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn key(headers: &HeaderMap, config: &Config) -> Uuid {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| Uuid::parse_str(v).ok())
        .unwrap_or_else(|| uuid_v7((config.now_ms)()))
}

/// The detail in the caller's projection: office for a request handler, guardian for a recipient
/// guardian, `Missing` for anyone else (FR-005, FR-033).
pub async fn detail_json(req: &db::context::Request<'_>, id: Uuid, viewer: Viewer, now: DateTime<Utc>) -> Result<Value, Refusal> {
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    if domain::presence::is_request_handler(req.actor.role) {
        let d = presence::office_detail(req, id).await?;
        let can_call = req.actor.has_permission(Permission::ContactVisibility);
        Ok(words::office_json(tr, &fmt, &d, viewer, can_call, now))
    } else {
        let d = presence::guardian_detail(req, id).await?;
        let me = words::gender(req.actor.form_of_address.as_deref());
        Ok(words::guardian_json(tr, &fmt, &d, me))
    }
}

/// openapi `GroupPreview`.
pub fn group_preview_json(
    tr: Translator,
    pupils: &[presence::GroupPupil],
    why: domain::presence::Reason,
) -> Value {
    let included: Vec<_> = pupils.iter().filter(|p| p.excluded.is_none()).collect();
    json!({
        "pupilCount": included.len(),
        "recipientCount": included.iter().map(|p| p.recipients).sum::<i64>(),
        "withoutAppCount": included.iter().map(|p| p.without_app).sum::<i64>(),
        "withoutRecipient": included.iter().filter(|p| p.recipients == 0).count(),
        "excluded": pupils.iter().filter_map(|p| p.excluded.map(|e| json!({
            "studentId": p.student_id, "name": p.name, "cause": e.json(), "causeLabel": tr.t(e.label_key()),
        }))).collect::<Vec<_>>(),
        "messagePreview": words::group_message(tr, why, None),
    })
}

/// openapi `GroupTracking`.
pub fn group_json(tr: Translator, fmt: &SchoolFormat, g: &presence::GroupView, now: DateTime<Utc>) -> Value {
    let counts = words::Counts::of(&g.rows);
    let escalated_to = None::<String>;
    json!({
        "groupId": g.id,
        "sessionLabel": format!("{} · {}", g.group_label, fmt.time_range(g.start_time, g.end_time)),
        "waitingPlace": words::waiting_place(tr, g.waiting_place.as_deref()),
        "counts": counts.json(),
        "repliesLabel": words::replies_label(tr, counts.answered, counts.total),
        "escalatedTo": escalated_to,
        "rows": g.rows.iter().map(|s| words::row_json(tr, fmt, s, now)).collect::<Vec<_>>(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SlotBody {
    starts_at: String,
    duration_min: i16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SendBody {
    urgency: String,
    reason: Option<String>,
    note: Option<String>,
    subject: Option<String>,
    message: Option<String>,
    slot_policy: Option<String>,
    #[serde(default)]
    slots: Vec<SlotBody>,
    reply_by: Option<String>,
    recipient_guardian_ids: Vec<Uuid>,
    #[serde(default)]
    confirm_no_recipient: bool,
}

/// The send input of a body (also MCP's); `None` when a code is unknown.
pub fn send_input(
    urgency: &str,
    reason: Option<&str>,
    note: Option<String>,
    subject: Option<String>,
    message: Option<String>,
    slot_policy: Option<&str>,
    slots: Vec<SlotInput>,
    reply_by: Option<NaiveDate>,
    guardians: Vec<Uuid>,
    confirm_no_recipient: bool,
) -> Option<SendInput> {
    let urgent = match urgency {
        "urgent" => true,
        "nonUrgent" | "non_urgent" => false,
        _ => return None,
    };
    let reason = match reason {
        Some(r) => Some(Reason::parse(r)?),
        None => None,
    };
    let slot_policy = match slot_policy {
        Some(p) => Some(SlotPolicy::parse(p)?),
        None => None,
    };
    Some(SendInput {
        urgent,
        reason,
        note,
        waiting_place: None,
        subject,
        message,
        slot_policy,
        slots,
        reply_by,
        guardians,
        confirm_no_recipient,
    })
}

async fn send(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = param(&p, "studentId", &auth)?;
    let b: SendBody = read_json(&headers, &body)?;
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let reply_by = b.reply_by.as_deref().map(|d| parse_date(d).ok_or(())).transpose().map_err(|()| invalid())?;
    let slots = b
        .slots
        .into_iter()
        .map(|s| Some(SlotInput { starts_at: parse_time(&s.starts_at)?, duration_min: s.duration_min }))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(invalid)?;
    let input = send_input(
        &b.urgency,
        b.reason.as_deref(),
        b.note,
        b.subject,
        b.message,
        b.slot_policy.as_deref(),
        slots,
        reply_by,
        b.recipient_guardian_ids,
        b.confirm_no_recipient,
    )
    .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = words::school_translator(&req.actor);
    let body_text = words::notice_body(tr, input.urgent, input.subject.as_deref());
    let urgent = input.urgent;
    let sent = presence::send(&req, student, input, &body_text, key(&headers, &config)).await.map_err(|r| problem(&auth, r))?;
    let delay = presence::escalation_minutes(&req.tx).await.map_err(|e| auth.internal(e))?;
    let out = detail_json(&req, sent.request_id, Viewer::Office, now(&config)).await.map_err(|r| problem(&auth, r))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let scheduled = if urgent { vec![(sent.request_id, sent.next_escalation_at)] } else { Vec::new() };
    words::after_send(queue.as_ref().map(|q| &q.0), school, sent.intents, &scheduled, delay).await;
    Ok(reply(StatusCode::CREATED, &out))
}

async fn recipients(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student = param(&p, "studentId", &auth)?;
    let urgent = match q.get("urgency").map(String::as_str) {
        Some("urgent") => true,
        Some("nonUrgent" | "non_urgent") => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let school = crate::page::display_name_for(tr.lang, Some(&req.actor.school.name_ar), req.actor.school.name_latin.as_deref());
    let r = presence::recipients(&req, student).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &recipients_json(tr, &r, urgent, &school)))
}

/// openapi `RecipientPreviewPage`.
pub fn recipients_json(tr: Translator, r: &presence::Recipients, urgent: bool, school: &str) -> Value {
    let first = r.guardians.iter().map(|g| g.priority).min().unwrap_or(1);
    json!({
        "studentName": r.student_name,
        "guardians": r.guardians.iter().map(|g| json!({
            "guardianId": g.guardian_id, "name": g.name, "relationship": words::relationship(tr, &g.relationship),
            "selected": g.default_selected(urgent, first), "receivesAttendance": g.receives_attendance,
            "numberVerified": g.number_verified, "appActive": g.app_active,
        })).collect::<Vec<_>>(),
        "unverifiedGuardians": r.unverified.iter().map(|(id, name)| json!({ "guardianId": id, "name": name })).collect::<Vec<_>>(),
        "escalationMinutes": r.escalation_minutes,
        "openUrgentRequestId": r.open_urgent,
        "pushPreview": tr.t_args(if urgent { "push-urgent-request" } else { "push-neutral" }, &i18n::Args::new().str("school", school)),
    })
}

async fn group_preview(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let session = param(&p, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let pupils = presence::group_preview(&req, session).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(
        StatusCode::OK,
        &group_preview_json(tr, &pupils, domain::presence::Reason::TeacherAbsent),
    ))
}

async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    if q.contains_key("view") {
        use crate::web::presence::lists;
        let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
        let req = auth.begin(&mut conn).await?;
        let tr = translator_for_actor(&req.actor);
        let fmt = SchoolFormat::new(&req.actor.school, tr);
        let state = crate::data_view::ListState::parse(lists::LIST, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let now = now(&config);
        let (items, rows) = lists::list_load(&req, tr, now).await.map_err(|r| problem(&auth, r))?;
        req.commit().await.map_err(|e| auth.internal(e))?;
        let body = crate::queue::answer(&state, &lists::list_spec(tr, String::new()), &items, &q, |id| rows.iter().find(|s| s.request.id == id).map(|s| words::row_json(tr, &fmt, s, now)));
        return Ok(reply(StatusCode::OK, &body));
    }
    let open = match q.get("state").map(String::as_str) {
        None | Some("open") => true,
        Some("closed") => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let rows = presence::list(&req, open).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let now = now(&config);
    Ok(reply(StatusCode::OK, &json!({"rows": rows.iter().map(|s| words::row_json(tr, &fmt, s, now)).collect::<Vec<_>>()})))
}

async fn group_rows(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    use crate::web::presence::lists;
    let id = param(&p, "groupId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let g = presence::group(&req, id).await.map_err(|r| problem(&auth, r))?;
    let state = crate::data_view::ListState::parse(lists::GROUP, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let now = now(&config);
    let items = lists::group_items(&req, tr, &g.rows, now, None);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let body = crate::queue::answer(&state, &lists::group_spec(tr, String::new()), &items, &q, |id| g.rows.iter().find(|s| s.request.id == id).map(|s| words::row_json(tr, &fmt, s, now)));
    Ok(reply(StatusCode::OK, &body))
}

async fn print_list(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: axum::body::Bytes) -> Result<Response, Problem> {
    crate::web::presence::print_list(auth, &config, &db, &services, &crate::queue::print_form(&body)).await
}

async fn print_group_rows(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(p): Path<HashMap<String, String>>, body: axum::body::Bytes) -> Result<Response, Problem> {
    crate::web::presence::print_group_rows(auth, &config, &db, &services, &p, &crate::queue::print_form(&body)).await
}

async fn group(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = param(&p, "groupId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let g = presence::group(&req, id).await.map_err(|r| problem(&auth, r))?;
    let mut body = group_json(tr, &fmt, &g, now(&config));
    body["canCall"] = json!(req.actor.has_permission(Permission::ContactVisibility));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn detail(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // A teacher or finance officer learns nothing: the request does not exist for them (FR-005).
    let out = detail_json(&req, id, Viewer::Office, now(&config)).await.map_err(|r| match r {
        Refusal::NotHandler => auth.problem(ProblemCode::NotFound),
        r => problem(&auth, r),
    })?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &out))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AnswerBody {
    kind: String,
    eta_min: Option<i16>,
    other_name: Option<String>,
    other_relationship: Option<String>,
    slot_id: Option<Uuid>,
    proposed_at: Option<String>,
    source: Option<String>,
}

/// An answer input from its parts (API, web and MCP-free).
pub fn answer_input(
    kind: &str,
    eta_min: Option<i16>,
    other_name: Option<String>,
    other_relationship: Option<String>,
    slot_id: Option<Uuid>,
    proposed_at: Option<DateTime<Utc>>,
    source: Source,
) -> Option<AnswerInput> {
    Some(AnswerInput { kind: AnswerKind::parse(kind)?, eta_min, other_name, other_relationship, slot_id, proposed_at, source })
}

async fn answer(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let b: AnswerBody = read_json(&headers, &body)?;
    let source = match b.source.as_deref() {
        None => Source::App,
        Some(s) => Source::parse(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?,
    };
    let proposed_at = b
        .proposed_at
        .as_deref()
        .map(|t| parse_time(t).ok_or(()))
        .transpose()
        .map_err(|()| auth.problem(ProblemCode::ValidationFailed))?;
    let input = answer_input(&b.kind, b.eta_min, b.other_name, b.other_relationship, b.slot_id, proposed_at, source)
        .ok_or_else(|| auth.problem(ProblemCode::PresenceAnswerKindInvalid))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let done = presence::answer(&req, id, input).await.map_err(|r| problem(&auth, r))?;
    let out = detail_json(&req, id, Viewer::Office, now(&config)).await.map_err(|r| problem(&auth, r))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, done.staff_alerts).await;
    Ok(reply(StatusCode::CREATED, &out))
}

async fn remind(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (intent, told) = presence::remind(&req, id).await.map_err(|r| problem(&auth, r))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
    Ok(reply(StatusCode::ACCEPTED, &json!({"reminded": told.reminded, "unreachable": told.unreachable})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HandoverBody {
    collector_kind: String,
    guardian_id: Option<Uuid>,
    collector_name: Option<String>,
    collector_relationship: Option<String>,
}

async fn handover(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let b: HandoverBody = read_json(&headers, &body)?;
    let kind = CollectorKind::parse(&b.collector_kind).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    presence::hand_over(
        &req,
        id,
        HandoverInput { kind, guardian_id: b.guardian_id, name: b.collector_name, relationship: b.collector_relationship },
    )
    .await
    .map_err(|r| problem(&auth, r))?;
    let out = detail_json(&req, id, Viewer::Office, now(&config)).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CancelBody {
    reason: String,
}

async fn cancel(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let b: CancelBody = read_json(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let intent = presence::cancel(&req, id, &b.reason).await.map_err(|r| problem(&auth, r))?;
    let out = detail_json(&req, id, Viewer::Office, now(&config)).await.map_err(|r| problem(&auth, r))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
    Ok(reply(StatusCode::CREATED, &out))
}

async fn close(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = param(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    presence::close(&req, id).await.map_err(|r| problem(&auth, r))?;
    let out = detail_json(&req, id, Viewer::Office, now(&config)).await.map_err(|r| problem(&auth, r))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::CREATED, &out))
}
