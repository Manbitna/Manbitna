//! 038 cancelling a session from anywhere, for both apps and MCP (contracts/openapi.yaml, tag
//! `session-cancel`). Who may act is decided on every call by `domain::session_cancel` (FR-048, FR-049).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use domain::extra_sessions::Channel;
use domain::session_cancel::{self as rules, Reason};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::{read_json, reply, validation};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::jobs::EventsQueue;
use crate::mcp::dispatch::McpCall;
use crate::page::translator_for_actor;
use crate::session_cancel::{self as sc, Failure, Input, Preview, Sent};

pub fn routes() -> Router<Config> {
    let s = "/api/v1/m/{membershipId}/sessions/{sessionId}";
    Router::new()
        .route(&format!("{s}/cancellation"), get(preview).post(cancel))
        .route(&format!("{s}/cancellation/seen"), post(seen))
        .route(&format!("{s}/restoration"), post(restore))
        .route(&format!("{s}/presence-group"), post(call_guardians))
}

type Params = Path<HashMap<String, String>>;
type Queue = Option<Extension<EventsQueue>>;
type Mcp = Option<Extension<McpCall>>;

fn session_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("sessionId").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn failed(auth: &Auth, e: Failure) -> Problem {
    match e.code() {
        Ok(code) => auth.problem(code),
        Err(cause) => auth.internal(cause),
    }
}

fn channel(auth: &Auth, headers: &HeaderMap, mcp: &Mcp) -> Channel {
    if mcp.is_some() {
        return Channel::Mcp;
    }
    crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()))
}

const fn reason_code(r: Reason) -> &'static str {
    match r {
        Reason::TeacherAbsence => "teacherAbsence",
        Reason::SchoolCircumstance => "schoolCircumstance",
        Reason::TooFewPupils => "tooFewPupils",
        Reason::Other => "other",
    }
}

/// openapi `SessionCancelPreview`.
fn preview_json(tr: i18n::Translator, id: Uuid, p: &Preview) -> Value {
    let open = p.refusal.is_none();
    let why = if open { domain::presence::Reason::SessionCancelled } else { sc::call_reason(&p.view) };
    let mut body = json!({
        "sessionId": id,
        "revision": p.view.revision,
        "sessionLabel": p.label,
        "teacherName": p.view.teacher_name,
        "status": if p.view.facts.cancelled { "cancelled" } else { "scheduled" },
        "canCancel": open,
        "refusal": p.refusal.map(|r| tr.t(r.key())),
        "canRestore": p.can_restore,
        "canCallGuardians": p.can_call_after && p.pupils.is_some(),
        "reasonRequired": !p.view.facts.extra,
        "noticeOffered": open && p.offer.notice,
        "noticeTicked": open && p.offer.notice,
        "guardianCount": p.view.guardians,
        "noticePreview": p.notice,
        "callOffered": open && p.offer.call,
        "callTicked": open && p.offer.call_ticked,
        "officeWillBeAlerted": open && p.offer.alert_office,
        // The request still open although the session takes place again (FR-059).
        "openPresenceGroupId": p.view.open_group.filter(|_| p.view.facts.office && !p.view.facts.cancelled),
    });
    if let Some(r) = p.view.suggested() {
        body["suggestedReason"] = json!(reason_code(r));
    }
    if let Some(pupils) = &p.pupils {
        body["call"] = crate::api::presence::group_preview_json(tr, pupils, why);
    }
    body
}

async fn preview(auth: Auth, Path(params): Params, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = session_id(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let p = sc::preview(&req, tr, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    // Nothing of a session is read back to someone the action is never for.
    if p.refusal == Some(rules::Refusal::Forbidden) {
        return Err(auth.problem(ProblemCode::SessionCancelForbidden));
    }
    Ok(reply(StatusCode::OK, &preview_json(tr, id, &p)))
}

/// openapi `SessionCancelInput`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Body {
    cancellation_id: Uuid,
    revision: String,
    #[serde(default)]
    reason: Option<ReasonInput>,
    #[serde(default)]
    reason_text: Option<String>,
    notify_families: bool,
    call_guardians: bool,
    #[serde(default)]
    waiting_place: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ReasonInput {
    TeacherAbsence,
    SchoolCircumstance,
    TooFewPupils,
    Other,
}

impl From<ReasonInput> for Reason {
    fn from(r: ReasonInput) -> Self {
        match r {
            ReasonInput::TeacherAbsence => Self::TeacherAbsence,
            ReasonInput::SchoolCircumstance => Self::SchoolCircumstance,
            ReasonInput::TooFewPupils => Self::TooFewPupils,
            ReasonInput::Other => Self::Other,
        }
    }
}

fn place(headers: &HeaderMap, tr: i18n::Translator, place: Option<&str>) -> Result<Option<String>, Problem> {
    let place = place.map(str::trim).filter(|p| !p.is_empty());
    match place {
        Some(p) if p.chars().count() > 80 => Err(validation(headers, &[("waitingPlace", tr.t("problem-validation-failed"))])),
        p => Ok(p.map(str::to_string)),
    }
}

#[allow(clippy::too_many_arguments)] // axum extractors
async fn cancel(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    mcp: Mcp,
    Path(params): Params,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = session_id(&auth, &params)?;
    let input: Body = read_json(&headers, &body)?;
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let view = db::session_cancel::view(&req, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    if rules::may_cancel(view.facts) == Err(rules::Refusal::Forbidden) {
        return Err(auth.problem(ProblemCode::SessionCancelForbidden));
    }
    let reason = rules::reason(!view.facts.extra, input.reason.map(|r| Reason::from(r).code()), input.reason_text.as_deref())
        .map_err(|_| auth.problem(ProblemCode::SessionCancelReasonRequired))?;
    let place = place(&headers, tr, input.waiting_place.as_deref())?;
    let sent = sc::cancel(
        &req,
        id,
        Input {
            id: input.cancellation_id,
            revision: &input.revision,
            channel: channel(&auth, &headers, &mcp),
            reason,
            notify_families: input.notify_families,
            call_guardians: input.call_guardians,
            waiting_place: place.as_deref(),
            now_ms,
        },
    )
    .await
    .map_err(|e| failed(&auth, e))?;
    done(&auth, &db, queue, req, sent, id, "cancelled", now_ms).await
}

/// Commits, then answers `SessionCancellation`; the messages leave after the commit (FR-062).
#[allow(clippy::too_many_arguments)]
async fn done(auth: &Auth, db: &Db, queue: Queue, req: db::context::Request<'_>, sent: Sent, id: Uuid, status: &str, now_ms: u64) -> Result<Response, Problem> {
    // A repeat of a confirm already saved answers with the request that confirm sent (FR-061).
    let group = match &sent.group {
        Some(g) => Some(g.group_id),
        None if status == "cancelled" && req.actor.role.is_office() => {
            db::session_cancel::view(&req, id).await.map_err(|e| auth.internal(e))?.and_then(|v| v.open_group)
        }
        None => None,
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    sc::announce(db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
    let at = DateTime::<Utc>::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(i64::MAX)).unwrap_or_default();
    Ok(reply(StatusCode::CREATED, &json!({ "sessionId": id, "status": status, "at": at.to_rfc3339(), "presenceGroupId": group })))
}

async fn restore(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    mcp: Mcp,
    Path(params): Params,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let id = session_id(&auth, &params)?;
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let sent = sc::restore(&req, id, channel(&auth, &headers, &mcp)).await.map_err(|e| failed(&auth, e))?;
    done(&auth, &db, queue, req, sent, id, "scheduled", now_ms).await
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CallBody {
    #[serde(default)]
    waiting_place: Option<String>,
}

async fn call_guardians(
    auth: Auth,
    State(config): State<Config>,
    queue: Queue,
    Path(params): Params,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = session_id(&auth, &params)?;
    let input: CallBody = if body.iter().all(u8::is_ascii_whitespace) { CallBody::default() } else { read_json(&headers, &body)? };
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let place = place(&headers, translator_for_actor(&req.actor), input.waiting_place.as_deref())?;
    let sent = sc::call_guardians(&req, id, place.as_deref(), now_ms).await.map_err(|e| failed(&auth, e))?;
    // Nobody can be asked: nothing was sent, and the caller is told so.
    let Some(group) = sent.group.as_ref().map(|g| g.group_id) else {
        return Err(auth.problem(ProblemCode::PresenceNoRecipient));
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    sc::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
    Ok(reply(StatusCode::CREATED, &json!({ "presenceGroupId": group })))
}

/// The direction opened the cancelled session: its card leaves the home (FR-058).
async fn seen(auth: Auth, Path(params): Params, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let id = session_id(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::SessionCancelForbidden));
    }
    db::session_cancel::mark_seen(&req, id).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
