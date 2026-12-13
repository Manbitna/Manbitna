//! Record an authenticated operator's scan of a student card for one register (020).

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::check_in::{self as scans, Refusal, Scan};
use domain::Role;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::absences::now_utc;
use crate::api::registers::map_register_refusal;
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::{EventsQueue, enqueue_events};
use crate::services::Services;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/api/v1/m/{membershipId}/check-ins", post(check_in))
        .route("/api/v1/m/{membershipId}/me/attendance-card", get(own_card))
}

async fn own_card(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let secret = &services.settings.check_in_secret;
    let unavailable = || auth.problem(ProblemCode::NotFound);
    if req.actor.role != Role::Student || secret.is_empty() {
        return Err(unavailable());
    }
    let (student, name_ar, name_latin) = scans::own_card(&req)
        .await.map_err(|e| auth.internal(e))?.ok_or_else(unavailable)?;
    let code = crate::check_in::card_code(secret, req.actor.school_id, student);
    let qr = crate::check_in::card_qr(&code).map_err(|e| auth.internal(e))?;
    let qr_rows: Vec<String> = (0..qr.size()).map(|y| {
        (0..qr.size()).map(|x| if qr.get_module(x, y) { '1' } else { '0' }).collect()
    }).collect();
    let mut body = json!({
        "school_name": crate::page::display_name(Some(&req.actor.school.name_ar), req.actor.school.name_latin.as_deref()),
        "student_name": crate::page::display_name(name_ar.as_deref(), name_latin.as_deref()),
        "qr_rows": qr_rows,
    });
    if let Ok(Some(photo)) = crate::profile_photos::own_card_photo(&req, &services).await {
        body["photo"] = json!(photo);
    }
    Ok(reply(StatusCode::OK, &body))
}

async fn check_in(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    queue: Option<Extension<EventsQueue>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != Role::Teacher && !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let input = object(&headers, &body)?;
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let id = |key| text(key).and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid);
    let code_text = text("code").filter(|c| c.len() <= 256).ok_or_else(invalid)?;
    let school = req.actor.school_id;
    let secret = &services.settings.check_in_secret;
    let now_ms = (config.now_ms)();
    let receipt = scans::scan(&req, &Scan {
        scan_id: id("scan_id")?,
        session_id: id("session_id")?,
        code_text,
        student: crate::check_in::card_student(secret, school, code_text),
        available: !secret.is_empty(),
        now: now_utc(&config),
        register_id: uuid_v7(now_ms),
        mark_id: uuid_v7(now_ms),
        attempt_id: uuid_v7(now_ms),
        outbox_id: uuid_v7(now_ms),
    }).await.map_err(|r| match r {
        Refusal::ScanIdReused => auth.problem(ProblemCode::ScanIdReused),
        Refusal::Register(r) => map_register_refusal(r, &auth),
    })?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    if let (Some(Extension(queue)), Some(id)) = (queue, receipt.outbox_id) {
        let _ = enqueue_events(&db, queue.as_ref(), school, &[id], now_ms).await;
    }
    let mut response = json!({ "outcome": receipt.outcome });
    if let Some(name) = receipt.student_name {
        response["student_name"] = json!(name);
    }
    Ok(reply(StatusCode::OK, &response))
}
