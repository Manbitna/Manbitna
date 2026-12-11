//! `checkIn` of feature 020 (contracts/self-check-in.md): a student's scan of a session's code.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use db::check_in::{self as scans, Refusal, Scan};
use domain::Role;
use domain::attendance::check_in::{grace_ends_at, parse_code};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::absences::now_utc;
use crate::api::reply;
use crate::api::staff::object;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::{EventsQueue, enqueue_events};
use crate::services::Services;

/// The routes of self check-in, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().route("/api/v1/m/{membershipId}/check-ins", post(check_in))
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
    let input = object(&headers, &body)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // Students only; anyone else sees no such thing.
    if req.actor.role != Role::Student {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let scan_id = text("scan_id").and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(invalid)?;
    let code_text = text("code").filter(|c| c.len() <= 256).ok_or_else(invalid)?;
    let scanned_at: DateTime<Utc> =
        text("scanned_at").and_then(|s| DateTime::parse_from_rfc3339(s).ok()).ok_or_else(invalid)?.with_timezone(&Utc);

    let secret = &services.settings.check_in_secret;
    let school = req.actor.school_id;
    let code = parse_code(code_text).filter(|c| crate::check_in::is_authentic(secret, school, c));
    let timezone: chrono_tz::Tz = req.actor.school.timezone.parse().unwrap_or(chrono_tz::UTC);
    let grace = move |date| grace_ends_at(date, timezone);
    let now_ms = (config.now_ms)();
    let receipt = scans::scan(
        &req,
        &Scan {
            scan_id,
            code_text,
            scanned_at,
            now: now_utc(&config),
            code,
            available: !secret.is_empty(),
            grace_ends_at: &grace,
            register_id: uuid_v7(now_ms),
            mark_id: uuid_v7(now_ms),
            attempt_id: uuid_v7(now_ms),
            outbox_id: uuid_v7(now_ms),
        },
    )
    .await
    .map_err(|r| match r {
        Refusal::ScanIdReused => auth.problem(ProblemCode::ScanIdReused),
        Refusal::NotAStudent => auth.problem(ProblemCode::NotFound),
        Refusal::Db(e) => auth.internal(e),
    })?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    if let (Some(Extension(queue)), Some(id)) = (queue, receipt.outbox_id) {
        // A failed send leaves the committed row for the sweep (004 research R12).
        let _ = enqueue_events(&db, queue.as_ref(), school, &[id], now_ms).await;
    }
    let mut out = HashMap::from([("outcome", json!(receipt.outcome))]);
    if let Some((group_label, starts_at)) = receipt.session {
        out.insert("session", json!({ "group_label": group_label, "starts_at": starts_at.to_rfc3339() }));
    }
    Ok(reply(StatusCode::OK, &json!(out)))
}
