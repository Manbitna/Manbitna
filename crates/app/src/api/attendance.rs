//! The settings, follow-up, family and contact operations of feature 004's JSON API
//! (T051, T055, T117, T129, T139; contracts/openapi.yaml).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate, NaiveTime};
use db::absences;
use db::attendance_settings::{self, Coordinator, NewDesignation, Refusal as SettingsRefusal, Stored};
use db::contact::{self, ContactAttemptRow, Refusal as ContactRefusal, StartAttemptInput};
use db::registers::{self, FamilyAttendanceView};
use domain::attendance::{MarkLabels, ReleasePolicy};
use domain::{Action, Resource, Role};
use i18n::Translator;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::absences::{allow_action, desk_item_json, now_utc, school_today};
use crate::api::registers::{correction_item_json, labels_json, session_ref_json};
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::page::translator_for_actor;

/// The routes of these operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    let m = "/api/v1/m/{membershipId}";
    Router::new()
        .route(&format!("{m}/admin/attendance-settings"), get(get_settings).put(update_settings))
        .route(&format!("{m}/attendance/today"), get(today))
        .route(&format!("{m}/attendance/absent-pupils"), get(list_absent_pupils))
        .route(&format!("{m}/attendance/absent-pupils/print"), axum::routing::post(print_absent_pupils))
        .route(&format!("{m}/students/{{studentId}}/attendance"), get(get_student_attendance))
        .route(&format!("{m}/students/{{studentId}}/contact-attempts"), get(list_contact_attempts).post(start_contact_attempt))
        .route(&format!("{m}/contact-attempts/{{attemptId}}/outcome"), post(record_contact_outcome))
        .route(&format!("{m}/children/{{studentId}}/attendance"), get(get_child_attendance))
        .route(&format!("{m}/me/attendance"), get(get_my_attendance))
        .route(&format!("{m}/me/attendance/print"), post(print_my_attendance))
        .route(&format!("{m}/children/{{studentId}}/attendance/print"), post(print_child_attendance))
}

fn coordinator_json(c: &Coordinator) -> Value {
    let name = c
        .name_ar
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| c.name_latin.as_deref().filter(|s| !s.trim().is_empty()))
        .unwrap_or_default();
    json!({
        "membership_id": c.membership_id,
        "person_name": name,
        "starts_on": c.starts_on.to_string(),
    })
}

fn settings_json(mode: &str, stored: &Stored, coord: Option<&Coordinator>) -> Value {
    let custom = stored.settings.mark_labels.custom();
    let labels = if custom.is_empty() {
        Value::Null
    } else {
        let mut map = Map::new();
        for (m, t) in custom {
            map.insert(m.as_str().to_string(), json!(t));
        }
        Value::Object(map)
    };
    json!({
        "attendance_mode": mode,
        "release_policy": stored.settings.release_policy.as_str(),
        "correction_window_teaching_days": stored.settings.correction_window_teaching_days,
        "daily_cutoff_time": stored.settings.daily_cutoff_time.format("%H:%M").to_string(),
        "session_grace_minutes": stored.settings.session_grace_minutes,
        "self_check_in": stored.settings.self_check_in,
        "arrival_notifications": stored.settings.arrival_notifications,
        "check_in_lead_minutes": stored.settings.check_in_lead_minutes,
        "excuse_conversion_roles": stored.settings.excuse_conversion_roles.iter().map(|r| r.as_str()).collect::<Vec<_>>(),
        "mark_labels": labels,
        "cover_coordinator": coord.map(coordinator_json),
    })
}

fn map_settings_refusal(r: SettingsRefusal, auth: &Auth) -> Problem {
    match r {
        SettingsRefusal::ReasonRequired => auth.problem(ProblemCode::ReasonRequired),
        SettingsRefusal::Forbidden | SettingsRefusal::NotOffice => auth.problem(ProblemCode::Forbidden),
        SettingsRefusal::NotFound => auth.problem(ProblemCode::NotFound),
        SettingsRefusal::Invalid(_)
        | SettingsRefusal::NotStaff
        | SettingsRefusal::AlreadyCoordinator
        | SettingsRefusal::NoCoordinator
        | SettingsRefusal::Dates => auth.problem(ProblemCode::ValidationFailed),
        SettingsRefusal::Db(e) => auth.internal(e),
    }
}

async fn get_settings(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ManageAttendanceSettings, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let stored = attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let coord = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &settings_json(&req.actor.school.attendance_mode, &stored, coord.as_ref())))
}

async fn update_settings(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::ManageAttendanceSettings, &Resource::School(req.actor.school_id), today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }

    let current = attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let mut next = current.settings.clone();

    if let Some(v) = input.get("release_policy") {
        let s = v.as_str().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        next.release_policy = ReleasePolicy::parse(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    }
    if let Some(v) = input.get("correction_window_teaching_days") {
        let n = v.as_u64().and_then(|x| u8::try_from(x).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        next.correction_window_teaching_days = n;
    }
    if let Some(v) = input.get("daily_cutoff_time") {
        let s = v.as_str().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        next.daily_cutoff_time = NaiveTime::parse_from_str(s, "%H:%M")
            .or_else(|_| NaiveTime::parse_from_str(s, "%H:%M:%S"))
            .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    }
    if let Some(v) = input.get("session_grace_minutes") {
        let n = v.as_u64().and_then(|x| u16::try_from(x).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        next.session_grace_minutes = n;
    }
    if let Some(v) = input.get("self_check_in") {
        next.self_check_in = v.as_bool().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    }
    if let Some(v) = input.get("arrival_notifications") {
        next.arrival_notifications = v.as_bool().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    }
    if let Some(v) = input.get("check_in_lead_minutes") {
        next.check_in_lead_minutes =
            v.as_u64().and_then(|x| u8::try_from(x).ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    }
    if let Some(v) = input.get("excuse_conversion_roles") {
        let arr = v.as_array().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        let mut roles = Vec::with_capacity(arr.len());
        for item in arr {
            let s = item.as_str().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
            roles.push(Role::parse(s).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?);
        }
        next.excuse_conversion_roles = roles;
    }
    if let Some(v) = input.get("mark_labels") {
        next.mark_labels = match v {
            Value::Null => MarkLabels::standard(),
            Value::Object(map) => {
                let mut pairs = Vec::new();
                for (k, val) in map {
                    let s = val.as_str().ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
                    if !s.trim().is_empty() {
                        pairs.push((k.as_str(), s));
                    }
                }
                MarkLabels::from_pairs(pairs).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?
            }
            _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
        };
    }

    attendance_settings::update(&req, &next)
        .await
        .map_err(|r| map_settings_refusal(r, &auth))?;

    if let Some(coord_val) = input.get("cover_coordinator_membership_id") {
        let reason = input.get("coordinator_change_reason").and_then(Value::as_str);
        let existing_coord = attendance_settings::current_coordinator(&req.tx, today)
            .await
            .map_err(|e| auth.internal(e))?;
        match coord_val {
            Value::Null => {
                if existing_coord.is_some() {
                    let r = reason.unwrap_or("");
                    attendance_settings::end_coordinator(&req, today, r)
                        .await
                        .map_err(|e| map_settings_refusal(e, &auth))?;
                }
            }
            Value::String(s) => {
                let mid = Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
                if existing_coord.as_ref().map(|c| c.membership_id) != Some(mid) {
                    attendance_settings::designate_coordinator(
                        &req,
                        &NewDesignation {
                            id: uuid_v7((config.now_ms)()),
                            membership_id: mid,
                            starts_on: today,
                            replace_reason: reason,
                        },
                    )
                    .await
                    .map_err(|e| map_settings_refusal(e, &auth))?;
                }
            }
            _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
        }
    }

    let stored = attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let coord = attendance_settings::current_coordinator(&req.tx, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let mode = req.actor.school.attendance_mode.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &settings_json(&mode, &stored, coord.as_ref())))
}

async fn today(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let date = school_today(&req.actor, now);
    if !allow_action(&req, Action::CoverDesk, &Resource::School(req.actor.school_id), date).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let summary = absences::today_summary(&req.tx, date, now)
        .await
        .map_err(|e| auth.internal(e))?;
    let preview: Vec<Value> = summary.desk_preview.iter().map(desk_item_json).collect();
    Ok(reply(
        StatusCode::OK,
        &json!({
            "date": summary.date.to_string(),
            "pending_confirmation": summary.pending_confirmation,
            "pending": summary.pending,
            "uncovered_decided": summary.uncovered_decided,
            "registers_expected": summary.registers_expected,
            "registers_submitted": summary.registers_submitted,
            "registers_outstanding": summary.registers_outstanding,
            "desk_preview": preview,
            "outstanding_preview": [],
        }),
    ))
}

fn parse_uuid(params: &HashMap<String, String>, key: &str, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get(key)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn date_window(query: &HashMap<String, String>, today: NaiveDate, default_days: i64, auth: &Auth) -> Result<(NaiveDate, NaiveDate), Problem> {
    let from = match query.get("from").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => today - Duration::days(default_days),
    };
    let to = match query.get("to").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => today + Duration::days(1),
    };
    if to <= from || (to - from).num_days() > 92 {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    Ok((from, to))
}

fn attempt_json(a: &ContactAttemptRow) -> Value {
    json!({
        "id": a.id,
        "student_id": a.student_id,
        "guardian_id": a.guardian_id,
        "attendance_mark_id": a.attendance_mark_id,
        "purpose": a.purpose,
        "started_by": a.started_by,
        "started_at": a.started_at.to_rfc3339(),
        "outcome": a.outcome,
        "outcome_at": a.outcome_at.map(|t| t.to_rfc3339()),
        "note": a.note,
    })
}

fn family_attendance_json(v: &FamilyAttendanceView, tr: &Translator) -> Value {
    json!({
        "student": { "id": v.student_id, "name": v.student_name },
        "labels": labels_json(tr, &v.labels),
        "entries": v.entries.iter().map(|e| json!({
            "register_date": e.register_date.to_string(),
            "scope": e.scope.as_str(),
            "group_label": e.group_label,
            "start_time": e.start_time.map(|t| t.format("%H:%M").to_string()),
            "end_time": e.end_time.map(|t| t.format("%H:%M").to_string()),
            "mark": e.mark.as_str(),
            "corrected": e.corrected,
        })).collect::<Vec<_>>(),
    })
}

pub fn map_contact_refusal(r: ContactRefusal, auth: &Auth) -> Problem {
    match r {
        ContactRefusal::NotFound => auth.problem(ProblemCode::NotFound),
        ContactRefusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        ContactRefusal::GuardianLinkEnded => auth.problem(ProblemCode::GuardianLinkEnded),
        ContactRefusal::OutcomeAlreadyRecorded => auth.problem(ProblemCode::OutcomeAlreadyRecorded),
        ContactRefusal::NoContactNumber | ContactRefusal::ValidationFailed => auth.problem(ProblemCode::ValidationFailed),
        ContactRefusal::Db(e) => auth.internal(e),
    }
}

async fn get_student_attendance(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let student_id = parse_uuid(&params, "studentId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !req.actor.role.is_office() && req.actor.role != Role::Teacher {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if !allow_action(&req, Action::ViewChildAttendance, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (from, to) = date_window(&query, today, 30, &auth)?;
    let Some(view) = registers::student_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let entries: Vec<Value> = view
        .entries
        .iter()
        .map(|e| {
            json!({
                "register_date": e.register_date.to_string(),
                "scope": e.scope.as_str(),
                "session": session_ref_json(&e.session),
                "group": { "id": e.session.group_id, "label": e.session.group_label },
                "mark": e.mark,
                "submitted_mark": e.submitted_mark,
                "corrected": e.corrected,
                "released_at": e.released_at.map(|t| t.to_rfc3339()),
                "corrections": e.corrections.iter().map(correction_item_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut body = json!({
        "student": { "id": view.student_id, "name": view.student_name },
        "entries": entries,
    });
    // 039 exceptional session
    crate::api::registers::fill_extra_sessions(&req.tx, translator_for_actor(&req.actor), &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn get_child_attendance(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let student_id = parse_uuid(&params, "studentId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if req.actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if !allow_action(&req, Action::ViewChildAttendance, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (from, to) = date_window(&query, today, 30, &auth)?;
    let tr = translator_for_actor(&req.actor);
    let Some(view) = registers::family_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    Ok(reply(StatusCode::OK, &family_attendance_json(&view, &tr)))
}

async fn get_my_attendance(
    auth: Auth,
    State(config): State<Config>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if req.actor.role != Role::Student {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let Some(student_id) = registers::student_id_for_person(&req.tx, req.actor.person_id)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let (from, to) = date_window(&query, today, 30, &auth)?;
    let tr = translator_for_actor(&req.actor);
    let Some(view) = registers::family_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    Ok(reply(StatusCode::OK, &family_attendance_json(&view, &tr)))
}

fn absent_item_json(i: &contact::AbsentPupilItem) -> Value {
    json!({
        "student": { "id": i.student_id, "name": i.student_name },
        "group": { "id": i.group_id, "label": i.group_label },
        "session": session_ref_json(&i.session),
        "mark": i.mark,
        "mark_id": i.mark_id,
        "contact": {
            "attempts": i.attempts,
            "last_attempt_at": i.last_attempt_at.map(|t| t.to_rfc3339()),
            "last_outcome": i.last_outcome,
            "concluded": i.concluded,
        },
        "announced": i.announced,
    })
}

/// openapi `AnnouncedPupilItem`. No reason (059 FR-013).
fn announced_item_json(i: &db::pupil_absences::AnnouncedPupil) -> Value {
    let mut out = json!({
        "id": i.notice_id, "version": i.version,
        "student": { "id": i.student_id, "name": i.student_name },
        "group": { "id": i.session.group_id, "label": i.session.group_label },
        "session": session_ref_json(&i.session),
        "first_day": i.span.first.to_string(), "last_day": i.span.last.to_string(),
        "contact": {
            "attempts": i.attempts,
            "last_attempt_at": i.last_attempt_at.map(|t| t.to_rfc3339()),
            "last_outcome": i.last_outcome,
            "concluded": i.concluded,
        },
    });
    if let (Some(mark), Some(id)) = (&i.mark, i.mark_id) {
        out["mark"] = json!(mark);
        out["mark_id"] = json!(id);
    }
    out
}

/// The absent pupils of a view, as on the web, with the counts of every view and `total`.
async fn absent_view(auth: &Auth, req: &db::context::Request<'_>, query: &HashMap<String, String>, today: NaiveDate) -> Result<Response, Problem> {
    use crate::web::office::attendance::contact as list;
    let tr = translator_for_actor(&req.actor);
    let pairs = query.iter().map(|(k, v)| (if k == "group_id" { "group" } else { k.as_str() }, v.as_str()));
    let state = crate::data_view::ListState::parse(list::ABSENT, pairs);
    let (items, rows) = list::absent_load(req, tr, &state, today).await.map_err(|e| auth.internal(e))?;
    let spec = list::absent_spec(tr, String::new());
    let mut body = crate::queue::answer(&state, &spec, &items, query, |id| {
        let mark = rows.marks.iter().find(|i| i.mark_id == id).map(absent_item_json);
        mark.or_else(|| rows.announced.iter().find(|i| i.notice_id == id).map(announced_item_json))
    });
    // Rows without a mark have their own field: an installed app requires one in `items` (059 plan).
    if state.view == "announced" {
        body["announced"] = body["items"].take();
        body["items"] = json!([]);
    }
    body["date"] = json!(state.filter("date"));
    crate::api::registers::fill_extra_sessions(&req.tx, tr, &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn print_absent_pupils(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: axum::body::Bytes) -> Result<Response, Problem> {
    crate::web::office::attendance::contact::print_absent(auth, &config, &db, &services, &crate::queue::print_form(&body)).await
}

async fn list_absent_pupils(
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
    let today = school_today(&req.actor, now_utc(&config));
    let date = match query.get("date").filter(|s| !s.is_empty()) {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        None => today,
    };
    // 046: with a `view`, the answer is the web's data view of the list; without one, as before.
    if query.contains_key("view") {
        return absent_view(&auth, &req, &query, today).await;
    }
    let group_id = match query.get("group_id").filter(|s| !s.is_empty()) {
        Some(s) => Some(Uuid::parse_str(s).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?),
        None => None,
    };
    let limit = query.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(100);
    let offset = query.get("cursor").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let (items, more) = contact::absent_pupils(&req.tx, date, group_id, limit, offset)
        .await
        .map_err(|e| auth.internal(e))?;
    let next = more.then(|| (offset + limit.clamp(1, 200)).to_string());
    let json_items: Vec<Value> = items.iter().map(absent_item_json).collect();
    let mut body = json!({ "date": date.to_string(), "items": json_items, "next_cursor": next });
    // 039 exceptional session
    crate::api::registers::fill_extra_sessions(&req.tx, translator_for_actor(&req.actor), &mut body).await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &body))
}

async fn list_contact_attempts(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let student_id = parse_uuid(&params, "studentId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let opts = contact::contact_options(&req.tx, student_id, today)
        .await
        .map_err(|r| map_contact_refusal(r, &auth))?;
    Ok(reply(
        StatusCode::OK,
        &json!({
            "guardians": opts.guardians.iter().map(|g| json!({
                "guardian_id": g.guardian_id,
                "guardian_name": g.guardian_name,
                "relationship": g.relationship,
                "priority": g.priority,
                "number_verified": g.number_verified,
            })).collect::<Vec<_>>(),
            "attempts": opts.attempts.iter().map(attempt_json).collect::<Vec<_>>(),
        }),
    ))
}

async fn start_contact_attempt(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = parse_uuid(&params, "studentId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let client_id = input
        .get("client_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let guardian_id = input
        .get("guardian_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let purpose = input.get("purpose").and_then(Value::as_str).unwrap_or("absence_follow_up");
    let attendance_mark_id = input
        .get("attendance_mark_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    let outcome = input.get("outcome").and_then(Value::as_str);
    let note = input.get("note").and_then(Value::as_str);

    let started = contact::start_attempt(
        &req,
        &StartAttemptInput {
            client_id,
            student_id,
            guardian_id,
            attendance_mark_id,
            purpose,
            presence_request_id: input.get("presence_request_id").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok()),
            outcome,
            note,
            on: today,
            now,
        },
    )
    .await
    .map_err(|r| map_contact_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let status = if started.already_existed { StatusCode::OK } else { StatusCode::CREATED };
    Ok(reply(status, &json!({ "attempt": attempt_json(&started.attempt), "tel": started.tel })))
}

async fn record_contact_outcome(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: axum::http::HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let attempt_id = parse_uuid(&params, "attemptId", &auth)?;
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id: Uuid::nil() }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let outcome = input
        .get("outcome")
        .and_then(Value::as_str)
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let note = input.get("note").and_then(Value::as_str);
    let updated = contact::record_outcome(&req, attempt_id, outcome, note, now)
        .await
        .map_err(|r| map_contact_refusal(r, &auth))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(reply(StatusCode::OK, &attempt_json(&updated)))
}

async fn print_my_attendance(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::family::attendance::print_attendance(auth, &config, &db, &services, None, &form).await
}

async fn print_child_attendance(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    let child = parse_uuid(&params, "studentId", &auth)?;
    crate::web::family::attendance::print_attendance(auth, &config, &db, &services, Some(child), &form).await
}
