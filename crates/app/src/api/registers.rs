//! Register operations of feature 004's JSON API (T100, T117, T129; contracts/openapi.yaml):
//! `listMyRegisters`, `getRegister`, `syncRegister`, `correctRegister`, `getRegisterHistory`,
//! `releaseRegister`, `remindRegisterTeacher`, `listOutstandingRegisters`, `listAwaitingRelease`.

use crate::web::listing::ApiPrint;
use crate::web::office::attendance::registers as office_register;
use crate::services::Services;
use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use db::registers::{
    self, AwaitingReleaseItem, CorrectionBatchInput, CorrectionHistoryItem, CorrectionOpInput,
    CorrectionResult, MarkOpInput, MyRegisterItem, OutstandingItem, Refusal, RegisterSummary,
    RegisterView, RosterEntry, SessionRefRow, SubmitInput, SyncBatchInput, SyncResult,
};
use domain::attendance::Mark;
use domain::{Action, Resource};
use i18n::Translator;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::absences::{allow_action, now_utc, school_today};
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::translator_for_actor;
use crate::web::attendance_ui::mark_label;

/// The routes of the register operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/registers/mine"), get(list_mine))
        .route(&format!("{m}/registers/outstanding"), get(list_outstanding))
        .route(&format!("{m}/registers/outstanding/print"), post(print_outstanding))
        .route(&format!("{m}/registers/mine/print"), post(print_mine))
        .route(&format!("{m}/registers/outstanding/remind"), post(remind_outstanding))
        .route(&format!("{m}/registers/awaiting-release"), get(list_awaiting_release))
        .route(&format!("{m}/registers/awaiting-release/view"), get(view_awaiting_release))
        .route(&format!("{m}/registers/awaiting-release/print"), post(print_awaiting_release))
        .route(&format!("{m}/sessions/{{sessionId}}/register"), get(get_one))
        .route(&format!("{m}/sessions/{{sessionId}}/register/print"), post(print_one))
        .route(&format!("{m}/sessions/{{sessionId}}/register/sync"), post(sync_one))
        .route(&format!("{m}/sessions/{{sessionId}}/register/corrections"), post(correct_one))
        .route(&format!("{m}/sessions/{{sessionId}}/register/history"), get(get_history))
        .route(&format!("{m}/sessions/{{sessionId}}/register/release"), post(release_one))
        .route(&format!("{m}/sessions/{{sessionId}}/register/remind"), post(remind_one))
}

fn parse_uuid(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn parse_dt(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

pub fn session_ref_json(s: &SessionRefRow) -> Value {
    let room = s.room_id.map(|id| json!({ "id": id, "name": s.room_name.clone().unwrap_or_default() }));
    json!({
        "id": s.id,
        "group": { "id": s.group_id, "label": s.group_label },
        "session_date": s.session_date.to_string(),
        "start_time": s.start_time.format("%H:%M").to_string(),
        "end_time": s.end_time.format("%H:%M").to_string(),
        "room": room,
        "status": s.status,
        // 039 R13: filled by `fill_extra_sessions` for the session refs a handler returns.
        "extra_session": null,
    })
}

// 039 exceptional session
/// Fills `extra_session` (`{type, note}` or null) of every session ref in `body`, in one query.
pub async fn fill_extra_sessions(tx: &impl db::tokio_postgres::GenericClient, tr: Translator, body: &mut Value) -> db::Result<()> {
    fn visit(v: &mut Value, f: &mut dyn FnMut(&mut serde_json::Map<String, Value>)) {
        match v {
            Value::Object(m) => {
                if m.contains_key("extra_session") {
                    f(m);
                }
                m.values_mut().for_each(|c| visit(c, f));
            }
            Value::Array(a) => a.iter_mut().for_each(|c| visit(c, f)),
            _ => {}
        }
    }
    let mut ids = Vec::new();
    visit(body, &mut |m| ids.extend(m.get("id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok())));
    let infos = db::extra_sessions::list::infos(tx, &ids).await?;
    visit(body, &mut |m| {
        let info = m.get("id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).and_then(|id| infos.get(&id));
        if let Some(x) = info {
            m.insert("extra_session".into(), json!({ "type": crate::extra_sessions::type_label(tr, x.type_key.as_deref(), x.type_label.as_deref()), "note": x.note }));
        }
    });
    Ok(())
}

pub fn roster_entry_json(e: &RosterEntry) -> Value {
    json!({
        "student_id": e.student_id,
        "name": e.name,
        "mark": e.mark,
        "submitted_mark": e.submitted_mark,
        "corrected": e.corrected,
        "marked_at": e.marked_at.map(|t| t.to_rfc3339()),
        "source": e.source,
        "activity": e.activity,
        "announced": e.announced,
    })
}

pub fn summary_json(s: &RegisterSummary) -> Value {
    json!({
        "session_id": s.session_id,
        "status": s.status,
        "revision": s.revision,
        "submitted_at": s.submitted_at.map(|t| t.to_rfc3339()),
        "released_at": s.released_at.map(|t| t.to_rfc3339()),
    })
}

pub fn labels_json(tr: &Translator, labels: &domain::attendance::MarkLabels) -> Value {
    json!({
        "present": mark_label(tr, labels, Mark::Present),
        "absent": mark_label(tr, labels, Mark::Absent),
        "late": mark_label(tr, labels, Mark::Late),
        "excused": mark_label(tr, labels, Mark::Excused),
    })
}

fn register_view_json(v: &RegisterView, tr: &Translator) -> Value {
    json!({
        "session": session_ref_json(&v.session),
        "scope": v.scope.as_str(),
        "status": v.status.as_str(),
        "revision": v.revision,
        "due_at": v.due_at.to_rfc3339(),
        "overdue": v.overdue,
        "teacher_of_record": {
            "staff_id": v.teacher_of_record_id,
            "name": v.teacher_of_record_name,
            "source": v.teacher_of_record_source,
        },
        "labels": labels_json(tr, &v.labels),
        "roster": v.roster.iter().map(roster_entry_json).collect::<Vec<_>>(),
        "submitted_at": v.submitted_at.map(|t| t.to_rfc3339()),
        "released_at": v.released_at.map(|t| t.to_rfc3339()),
        "correction_window_ends_at": v.correction_window_ends_at.to_rfc3339(),
        "arrival_alert_until": v.arrival_alert_until.to_rfc3339(),
        "can": {
            "write": v.can.write,
            "submit": v.can.submit,
            "correct": v.can.correct,
            "release": v.can.release,
            "submit_late": v.can.submit_late,
            "excuse": v.can.excuse,
        },
        "server_time": v.server_time.to_rfc3339(),
    })
}

pub fn sync_result_json(r: &SyncResult) -> Value {
    let mut obj = json!({
        "register": summary_json(&r.register),
        "applied": r.applied,
        "rejected": r.rejected.iter().map(|x| json!({"op_id": x.op_id, "student_id": x.student_id, "reason": x.reason})).collect::<Vec<_>>(),
        "conflicts": r.conflicts.iter().map(|c| json!({
            "student_id": c.student_id,
            "server_mark": c.server_mark,
            "set_by_name": c.set_by_name,
            "set_at": c.set_at.to_rfc3339(),
        })).collect::<Vec<_>>(),
        "received_at": r.received_at.to_rfc3339(),
        "replayed": r.replayed,
    });
    if let (Some(roster), Value::Object(map)) = (&r.roster, &mut obj) {
        map.insert("roster".into(), Value::Array(roster.iter().map(roster_entry_json).collect()));
    }
    obj
}

pub fn correction_result_json(r: &CorrectionResult) -> Value {
    json!({
        "register": summary_json(&r.register),
        "applied": r.applied.iter().map(|a| json!({
            "op_id": a.op_id,
            "correction_id": a.correction_id,
            "effective_mark": a.effective_mark,
        })).collect::<Vec<_>>(),
        "rejected": r.rejected.iter().map(|x| json!({
            "op_id": x.op_id,
            "reason": x.reason,
            "current_mark": x.current_mark,
        })).collect::<Vec<_>>(),
        "received_at": r.received_at.to_rfc3339(),
        "replayed": r.replayed,
    })
}

pub fn correction_item_json(c: &CorrectionHistoryItem) -> Value {
    json!({
        "correction_id": c.correction_id,
        "student": { "id": c.student_id, "name": c.student_name },
        "submitted_mark": c.submitted_mark,
        "from_mark": c.from_mark,
        "to_mark": c.to_mark,
        "reason": c.reason,
        "corrected_by": c.corrected_by,
        "corrected_at": c.corrected_at.to_rfc3339(),
    })
}

fn my_item_json(i: &MyRegisterItem) -> Value {
    json!({
        "session": session_ref_json(&i.session),
        "scope": i.scope.as_str(),
        "status": i.status.as_str(),
        "due_at": i.due_at.to_rfc3339(),
        "cover": i.cover,
        "roster_size": i.roster_size,
        "can_write": i.can_write,
        "view": i.view().as_str(),
    })
}

pub fn outstanding_item_json(i: &OutstandingItem) -> Value {
    json!({
        "session": session_ref_json(&i.session),
        "scope": i.scope.as_str(),
        "status": i.status.as_str(),
        "due_at": i.due_at.to_rfc3339(),
        "overdue": i.overdue,
        "teacher": { "id": i.teacher_id, "name": i.teacher_name },
        "cover": i.cover,
        "last_reminded_at": i.last_reminded_at.map(|t| t.to_rfc3339()),
    })
}

fn awaiting_item_json(i: &AwaitingReleaseItem) -> Value {
    json!({
        "session": session_ref_json(&i.session),
        "scope": i.scope.as_str(),
        "submitted_at": i.submitted_at.to_rfc3339(),
        "counts": {
            "present": i.present,
            "absent": i.absent,
            "late": i.late,
            "excused": i.excused,
        },
    })
}

pub fn map_register_refusal(r: Refusal, auth: &Auth) -> Problem {
    match r {
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Forbidden | Refusal::PaperTeacher => auth.problem(ProblemCode::Forbidden),
        Refusal::CoverAccessEnded => auth.problem(ProblemCode::CoverAccessEnded),
        Refusal::SessionCancelled => auth.problem(ProblemCode::SessionCancelled),
        Refusal::SessionInFuture => auth.problem(ProblemCode::SessionInFuture),
        Refusal::NoRegisterForSession(anchor) => {
            let mut p = auth.problem(ProblemCode::NoRegisterForSession);
            p.details.insert("anchor_session_id".into(), json!(anchor));
            p
        }
        Refusal::RegisterSubmitted(summary) => {
            let mut p = auth.problem(ProblemCode::RegisterSubmitted);
            p.details.insert("register".into(), summary_json(&summary));
            p
        }
        Refusal::RegisterNotSubmitted => auth.problem(ProblemCode::RegisterNotSubmitted),
        Refusal::RosterIncomplete { missing, roster } => {
            let mut p = auth.problem(ProblemCode::RosterIncomplete);
            p.details.insert("missing".into(), json!(missing));
            p.details.insert("roster".into(), Value::Array(roster.iter().map(roster_entry_json).collect()));
            p
        }
        Refusal::BatchIdReused => auth.problem(ProblemCode::BatchIdReused),
        Refusal::CorrectionWindowClosed => auth.problem(ProblemCode::CorrectionWindowClosed),
        Refusal::ReasonRequired => auth.problem(ProblemCode::ReasonRequired),
        Refusal::ValidationFailed => auth.problem(ProblemCode::ValidationFailed),
        Refusal::RateLimited(first) => {
            let mut p = auth.problem(ProblemCode::RateLimited);
            p.details.insert("first_reminded_at".into(), json!(first.to_rfc3339()));
            p
        }
        Refusal::Db(e) => auth.internal(e),
    }
}

/// A mark that may be `null` or left out, which mean the same: unmarked.
fn optional_mark(obj: &serde_json::Map<String, Value>, key: &str, auth: &Auth) -> Result<Option<Mark>, Problem> {
    match obj.get(key) {
        Some(Value::Null) | None => Ok(None),
        Some(Value::String(s)) => Mark::parse(s).map(Some).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed)),
        _ => Err(auth.problem(ProblemCode::ValidationFailed)),
    }
}

/// Parses a `SyncRequest` JSON object into [`SyncBatchInput`]. Shared with the web island endpoint.
pub fn parse_sync_request(
    session_id: Uuid,
    input: &serde_json::Map<String, Value>,
    config: &Config,
    now: DateTime<Utc>,
    auth: &Auth,
) -> Result<SyncBatchInput, Problem> {
    let batch_id = input
        .get("batch_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let ops_arr = input
        .get("ops")
        .and_then(Value::as_array)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut ops = Vec::with_capacity(ops_arr.len());
    for item in ops_arr {
        let obj = item.as_object().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let op_id = obj.get("op_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let student_id = obj.get("student_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let mark = optional_mark(obj, "mark", auth)?;
        let from_mark = optional_mark(obj, "from_mark", auth)?;
        let marked_at = obj.get("marked_at").and_then(Value::as_str).and_then(parse_dt).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        ops.push(MarkOpInput { op_id, student_id, mark, from_mark, marked_at });
    }
    let submit = match input.get("submit") {
        None | Some(Value::Null) => None,
        Some(Value::Object(sub)) => {
            let submitted_at = sub.get("submitted_at").and_then(Value::as_str).and_then(parse_dt).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
            let ids_arr = sub.get("student_ids").and_then(Value::as_array).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
            let mut student_ids = Vec::with_capacity(ids_arr.len());
            for v in ids_arr {
                student_ids.push(v.as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?);
            }
            let late_reason = sub.get("late_reason").and_then(Value::as_str).map(str::to_string);
            Some(SubmitInput { submitted_at, student_ids, late_reason })
        }
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    Ok(SyncBatchInput {
        session_id,
        batch_id,
        new_register_id: uuid_v7((config.now_ms)()),
        ops,
        submit,
        now,
            sheet: None,
        })
}

/// Parses a `CorrectionRequest` JSON object into [`CorrectionBatchInput`]. Shared with web island.
pub fn parse_correction_request(
    session_id: Uuid,
    input: &serde_json::Map<String, Value>,
    now: DateTime<Utc>,
    auth: &Auth,
) -> Result<CorrectionBatchInput, Problem> {
    let batch_id = input
        .get("batch_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let arr = input
        .get("corrections")
        .and_then(Value::as_array)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut corrections = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let op_id = obj.get("op_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let student_id = obj.get("student_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let from_mark = optional_mark(obj, "from_mark", auth)?;
        let to_mark = obj.get("to_mark").and_then(Value::as_str).and_then(Mark::parse).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let reason = obj.get("reason").and_then(Value::as_str).unwrap_or("").to_string();
        let marked_at = obj.get("marked_at").and_then(Value::as_str).and_then(parse_dt).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        corrections.push(CorrectionOpInput { op_id, student_id, from_mark, to_mark, reason, marked_at });
    }
    Ok(CorrectionBatchInput { session_id, batch_id, corrections, now })
}

async fn list_mine(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != domain::Role::Teacher && !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    // 046: with a `view`, the answer is the web's data view of the list; without one, as before.
    if query.contains_key("view") {
        return outstanding_view(&auth, &req, &query, now).await;
    }
    let day = |key: &str| query.get(key).filter(|s| !s.is_empty()).map(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))).transpose();
    let (from, to) = match (day("from")?, day("to")?) {
        // FR-028: without a range, the one of the web's list, Home and badge.
        (None, None) => registers::mine_range(&req.tx, today, now).await.map_err(|e| auth.internal(e))?,
        (from, to) => {
            let from = from.unwrap_or(today);
            let to = to.unwrap_or(from + Duration::days(3));
            if to <= from || (to - from).num_days() > registers::OVERDUE_LOOKBACK_DAYS + 3 {
                return Err(auth.problem(ProblemCode::ValidationFailed));
            }
            (from, to)
        }
    };
    let items = registers::list_mine(&req.tx, req.actor.person_id, from, to, now)
        .await
        .map_err(|e| auth.internal(e))?;
    let json_items: Vec<Value> = items.iter().map(my_item_json).collect();
    let mut body = json!({ "from": from.to_string(), "to": to.to_string(), "items": json_items });
    fill_extra_sessions(&req.tx, translator_for_actor(&req.actor), &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn get_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    services: Option<Extension<Services>>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let tr = translator_for_actor(&req.actor);
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    let mut body = register_view_json(&view, &tr);
    body["can_scan_cards"] = json!(view.can_scan_cards
        && services.as_ref().is_some_and(|s| !s.settings.check_in_secret.is_empty()));
    fill_extra_sessions(&req.tx, tr, &mut body).await.map_err(|e| auth.internal(e))?;
    narrow(&view.roster, &query, &mut body);
    Ok(reply(StatusCode::OK, &body))
}

/// The office's list of a sent register (046): `view` and `q` narrow the roster and each view is
/// counted. Without `view` the answer is unchanged.
fn narrow(roster: &[RosterEntry], query: &HashMap<String, String>, body: &mut Value) {
    let Some(view) = query.get("view") else { return };
    let needle = query.get("q").map_or_else(String::new, |q| arabic::normalise(q));
    let marked = |e: &RosterEntry, view: &str| view == "all" || e.mark.as_deref() == Some(view);
    let kept: Vec<Value> =
        roster.iter().filter(|e| marked(e, view) && (needle.is_empty() || arabic::normalise(&e.name).contains(&needle))).map(roster_entry_json).collect();
    body["total"] = json!(kept.len());
    body["roster"] = json!(kept);
    body["views"] = ["all", "absent", "late"].iter().map(|v| json!({ "key": v, "count": roster.iter().filter(|e| marked(e, v)).count() })).collect();
}

async fn print_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let asked: ApiPrint = serde_json::from_slice(&body).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    office_register::print_register(req, &auth, &services, session_id, now_utc(&config), &asked.form(&[])).await
}

async fn sync_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let batch = parse_sync_request(session_id, &input, &config, now, &auth)?;
    let res = registers::sync_batch(&req, &batch)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let event = if res.register.status == "submitted" {
        crate::obs::BizEvent::RegisterSubmitted
    } else {
        crate::obs::BizEvent::RegisterSynced
    };
    crate::obs::biz(event, None, 1);
    Ok(reply(StatusCode::OK, &sync_result_json(&res)))
}

async fn correct_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let batch = parse_correction_request(session_id, &input, now, &auth)?;
    let res = registers::correct_batch(&req, &batch)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &correction_result_json(&res)))
}

async fn get_history(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let _ = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    let items = registers::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &Value::Array(items.iter().map(correction_item_json).collect())))
}

async fn release_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::ReleaseRegister, &Resource::Session { school_id: req.actor.school_id, session_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let summary = registers::release(&req, session_id, uuid_v7((config.now_ms)()), now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &summary_json(&summary)))
}

async fn remind_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = parse_uuid(&params, "sessionId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::RemindTeacher, &Resource::Session { school_id: req.actor.school_id, session_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let at = registers::remind(&req, session_id, uuid_v7((config.now_ms)()), now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::ACCEPTED, &json!({ "reminded_at": at.to_rfc3339() })))
}

async fn list_outstanding(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    // 046: with a `view`, the answer is the web's data view of the list; without one, as before.
    if query.contains_key("view") {
        return outstanding_view(&auth, &req, &query, now).await;
    }
    let from = match query.get("from").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => today,
    };
    let to = match query.get("to").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => from + Duration::days(1),
    };
    if to <= from || (to - from).num_days() > 92 {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let group_id = match query.get("group_id").filter(|s| !s.is_empty()) {
        Some(s) => Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let staff_id = match query.get("staff_id").filter(|s| !s.is_empty()) {
        Some(s) => Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let limit = query.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(100);
    let offset = query.get("cursor").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let page = registers::outstanding(&req.tx, from, to, group_id, staff_id, now, limit, offset)
        .await
        .map_err(|e| auth.internal(e))?;
    let next = page.has_more.then(|| (offset + limit.clamp(1, 200)).to_string());
    let mut body = json!({
        "items": page.items.iter().map(outstanding_item_json).collect::<Vec<_>>(),
        "totals": {
            "expected": page.expected_total,
            "submitted_on_time": page.submitted_on_time_total,
        },
        "next_cursor": next,
    });
    fill_extra_sessions(&req.tx, translator_for_actor(&req.actor), &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

/// The overdue registers of a view, searched, filtered and ordered as on the web, with the counts of
/// every view and `total`.
async fn outstanding_view(auth: &Auth, req: &db::context::Request<'_>, query: &HashMap<String, String>, now: DateTime<Utc>) -> Result<Response, Problem> {
    use crate::web::office::attendance::outstanding as list;
    let tr = translator_for_actor(&req.actor);
    let pairs = query.iter().map(|(k, v)| (match k.as_str() { "staff_id" => "teacher", "group_id" => "group", other => other }, v.as_str()));
    let state = crate::data_view::ListState::parse(list::DEF, pairs);
    let (items, overdue) = list::load(req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    let spec = list::spec(tr, &fmt, String::new());
    let mut body = crate::queue::answer(&state, &spec, &items, query, |id| overdue.iter().find(|o| o.session.id == id).map(outstanding_item_json));
    fill_extra_sessions(&req.tx, tr, &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn print_outstanding(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    crate::web::office::attendance::outstanding::print_list(auth, &config, &db, &services, &crate::queue::print_form(&body)).await
}

async fn remind_outstanding(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let form = crate::queue::print_form(&body);
    let sent = crate::web::office::attendance::outstanding::remind_chosen(&req, &auth, &config, &form).await?;
    let Some(sent) = sent else {
        let mut problem = auth.problem(ProblemCode::ValidationFailed);
        problem.errors.insert("ids".to_string(), auth.translator.t("dv-nothing-selected"));
        return Err(problem);
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &json!({ "reminded": sent })))
}

/// 046: the release queue as a data view (the released apps keep the plain list).
async fn view_awaiting_release(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    use crate::web::office::attendance::release as list;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let state = crate::data_view::ListState::parse(list::DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, raw) = list::load(&req, tr).await.map_err(|e| auth.internal(e))?;
    let mut body = crate::queue::answer(&state, &list::spec(tr, String::new()), &items, &query, |id| raw.iter().find(|i| i.session.id == id).map(awaiting_item_json));
    fill_extra_sessions(&req.tx, tr, &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn print_awaiting_release(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    crate::web::office::attendance::release::print_list(auth, &db, &services, &crate::queue::print_form(&body)).await
}

async fn list_awaiting_release(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let from = match query.get("from").filter(|s| !s.is_empty()) {
        Some(s) => Some(NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let to = match query.get("to").filter(|s| !s.is_empty()) {
        Some(s) => Some(NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let items = registers::awaiting_release(&req.tx, from, to)
        .await
        .map_err(|e| auth.internal(e))?;
    let mut body = Value::Array(items.iter().map(awaiting_item_json).collect());
    fill_extra_sessions(&req.tx, translator_for_actor(&req.actor), &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn print_mine(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::teacher::attendance::registers::print_registers(auth, &config, &db, &services, &form).await
}
