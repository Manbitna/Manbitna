//! Manbitna on Cloudflare Workers (feature 001 T030).
//!
//! Three entry points share the `app` crate and the `db` crate, which know nothing of Workers:
//!
//! - **fetch**: serves the `app` router. A Hyperdrive connection opens per request, on first use,
//!   and reaches handlers as `Extension<Db>`; the platform services (mail, queue, R2, rate limit,
//!   secrets) as `Extension<Services>` (research R1, R2).
//! - **queue**: the `EMAIL_QUEUE` consumer ([`consumer`]), invitations within the daily email
//!   quota (research R5), and the `TIMETABLE_QUEUE` consumer ([`queue`]), session generation in
//!   14-day windows (feature 003, research R4); the batch's queue name says which.
//! - **scheduled**: the one `*/10 * * * *` cron, dispatching jobs from the table in [`schedule`]
//!   (research R16).
//!
//! Feature 004 adds the producer of `EVENTS_QUEUE` ([`events`]) and the every-tick job `outbox_sweep`; it has no
//! consumer (feature 005 adds it) and no cron trigger of its own.
//!
//! Build with `cargo build -p worker@0.1.0 --target wasm32-unknown-unknown --release`, or bundle
//! with `worker-build --release` from this directory (`wrangler.dev.jsonc` runs `worker-build
//! --dev`). The package is `worker`, like the SDK it depends on, so `-p worker` alone is ambiguous
//! to Cargo: name the version.
//!
//! Secrets and variables come from the Worker's `env` (`.dev.vars` locally): `OTP_PEPPER`,
//! `EMAIL_API_KEY` (`dev` prints emails to the console), `APP_ORIGIN`, and `ENVIRONMENT`.

use app::http::{ProblemCode, RequestId, interrupted_response, uuid_v7};
use app::mail::QueuedInvitation;
use std::time::Duration;
use tokio::sync::oneshot;
use tower_service::Service;
use worker::{Context, Env, HttpRequest, MessageBatch, ScheduleContext, ScheduledEvent, event};

mod adapters;
#[cfg(not(feature = "demo"))]
mod consumer;
mod db_trace;
mod events;
mod limits;
#[cfg(not(feature = "demo"))]
mod push;
mod queue;
mod runtime;
pub mod schedule;
pub mod usage;

#[event(start)]
fn start() {
    console_error_panic_hook::set_once();
}

#[event(fetch)]
async fn fetch(
    req: HttpRequest,
    env: Env,
    ctx: Context,
) -> worker::Result<axum::http::Response<axum::body::Body>> {
    let started = runtime::now_ms();
    let id = RequestId(uuid_v7(started));
    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    let headers = req.headers().clone();
    let trace = db_trace::DbTrace::default();
    let (socket, abort) = oneshot::channel();
    let response = before_deadline(
        fetch_inner(req, env, ctx, id, trace.clone(), abort),
        worker::Delay::from(Duration::from_secs(5)),
    )
    .await;
    let elapsed = runtime::now_ms().saturating_sub(started);
    // Close the socket without waiting for a stalled query, rollback, or commit.
    drop(socket);
    match response {
        None => {
            trace.log(id, "deadline", elapsed);
            Ok(
                interrupted_response(ProblemCode::RequestTimeout, id, &method, &path, &headers)
                    .await,
            )
        }
        Some(Ok(response)) if response.status().is_server_error() && trace.transport_failed() => {
            trace.log(id, "connection_failure", elapsed);
            Ok(interrupted_response(
                ProblemCode::DatabaseUnavailable,
                id,
                &method,
                &path,
                &headers,
            )
            .await)
        }
        Some(Ok(response)) if response.status().is_server_error() && trace.operation_failed() => {
            trace.log(id, "database_error", elapsed);
            Ok(response)
        }
        Some(result) => result,
    }
}

async fn before_deadline<T>(
    work: impl Future<Output = T>,
    timer: impl Future<Output = ()>,
) -> Option<T> {
    tokio::select! {
        biased;
        _ = timer => None,
        result = work => Some(result),
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::before_deadline;
    use std::future::{pending, ready};

    #[tokio::test]
    async fn a_ready_deadline_stops_pending_work_and_fast_results_pass_through() {
        assert_eq!(before_deadline(pending::<()>(), ready(())).await, None);
        assert_eq!(before_deadline(ready(7), pending()).await, Some(7));
    }
}

async fn fetch_inner(
    req: HttpRequest,
    env: Env,
    ctx: Context,
    id: RequestId,
    trace: db_trace::DbTrace,
    abort: oneshot::Receiver<()>,
) -> worker::Result<axum::http::Response<axum::body::Body>> {
    let ctx = std::sync::Arc::new(ctx);
    let (parts, body) = req.into_parts();
    let mut req = axum::http::Request::from_parts(parts, axum::body::Body::new(body));
    // Pages that need neither the database nor a service still work without them; the others
    // fail with a 500 (a missing extension) and the log says which binding is missing.
    req.extensions_mut().insert(id);
    match runtime::http_db(&env, ctx.clone(), trace.clone(), abort) {
        Ok(db) => {
            req.extensions_mut().insert(db);
        }
        Err(e) => worker::console_error!("database unavailable: {e}"),
    }
    match runtime::timetable_queue(&env) {
        Ok(queue) => {
            req.extensions_mut().insert(queue);
        }
        Err(e) => worker::console_error!("timetable queue unavailable: {e}"),
    }
    match runtime::events_queue(&env) {
        Ok(queue) => {
            req.extensions_mut().insert(queue);
        }
        Err(e) => worker::console_error!("events queue unavailable: {e}"),
    }
    #[cfg(not(feature = "demo"))]
    if let Ok(key) = runtime::setting(&env, "INBOX_VAPID_PUBLIC_KEY")
        && key.len() == 87
    {
        req.extensions_mut()
            .insert(app::inbox::delivery::WebPushPublicKey(key));
    }
    match runtime::services(&env, ctx) {
        Ok(services) => {
            req.extensions_mut().insert(services);
        }
        Err(e) => worker::console_error!("services unavailable: {e}"),
    }
    req.extensions_mut().insert(runtime::asset_links(&env));
    req.extensions_mut().insert(runtime::apple_app_ids(&env));
    // The demo's limits, and its startup guard once per isolate (feature 010 research R1, R8).
    #[cfg(feature = "demo")]
    {
        req.extensions_mut().insert(runtime::demo_settings(&env));
        if let Some(db) = req.extensions().get::<app::http::Db>().cloned()
            && let Err(e) = runtime::demo_guard(&db).await
        {
            worker::console_error!("demo startup guard: {e}");
            return Ok(axum::http::Response::builder()
                .status(503)
                .body(axum::body::Body::from("demo unavailable"))
                .expect("a static response"));
        }
    }
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let mut router = runtime::router(&env)?;
    match router.call(req).await {
        Ok(response) => {
            if let Some(timing) = response
                .extensions()
                .get::<app::web::office::staff::StaffSaveTiming>()
            {
                let req_id = response
                    .headers()
                    .get("x-request-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("-");
                worker::console_log!(
                    "staff save (request {req_id}, status {}): phase_ms={:?}",
                    response.status().as_u16(),
                    timing.0
                );
            }
            if (response.status().is_server_error()
                || response
                    .extensions()
                    .get::<app::http::InternalCause>()
                    .is_some())
                && !trace.operation_failed()
                && !trace.transport_failed()
            {
                let req_id = response
                    .headers()
                    .get("x-request-id")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("-");
                match response.extensions().get::<app::http::InternalCause>() {
                    Some(cause) => worker::console_error!(
                        "{method} {path} -> {} (request {req_id}): {}",
                        response.status().as_u16(),
                        cause.0
                    ),
                    None => worker::console_error!(
                        "{method} {path} -> {} (request {req_id})",
                        response.status().as_u16()
                    ),
                }
            }
            Ok(response)
        }
        Err(never) => match never {},
    }
}

#[event(queue)]
async fn queue(
    batch: MessageBatch<QueuedInvitation>,
    env: Env,
    _ctx: Context,
) -> worker::Result<()> {
    if batch.queue().ends_with(queue::QUEUE_SUFFIX) {
        return queue::handle(batch, env).await;
    }
    if batch.queue().ends_with(events::QUEUE_SUFFIX) {
        return events::handle(batch, env).await;
    }
    #[cfg(not(feature = "demo"))]
    {
        consumer::handle(batch, env).await
    }
    // A demo deployment has no email queue (feature 010 FR-012): nothing to consume.
    #[cfg(feature = "demo")]
    {
        let _ = env;
        worker::console_error!(
            "a demo deployment has no email queue; ignoring a batch of {} message(s)",
            batch.messages().map_or(0, |m| m.len())
        );
        Ok(())
    }
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    let scheduled_ms = event.schedule() as u64;
    let timetable = match runtime::timetable_queue(&env) {
        Ok(queue) => queue,
        Err(e) => {
            worker::console_error!("scheduled: no timetable queue binding: {e}");
            return;
        }
    };
    // A missing events binding must not stop the other jobs: the sweep then reports the failure itself and the
    // rows stay in the outbox.
    let events = runtime::events_queue(&env).unwrap_or_else(|e| {
        worker::console_error!("scheduled: no events queue binding: {e}");
        std::sync::Arc::new(app::jobs::UnavailableEvents)
    });
    let usage = runtime::usage_source(&env);
    for job in schedule::due(&schedule::JOBS, scheduled_ms) {
        // Fresh lazy Hyperdrive handle per job so a closed socket in one job cannot poison the rest.
        let db = match runtime::db(&env) {
            Ok(db) => db,
            Err(e) => {
                worker::console_error!("scheduled: no database binding: {e}");
                return;
            }
        };
        let ctx = schedule::JobContext {
            db,
            now_ms: scheduled_ms,
            timetable: timetable.clone(),
            events: events.clone(),
            usage: usage.clone(),
        };
        match (job.run)(&ctx).await {
            Ok(summary) => worker::console_log!("job {}: {summary}", job.name),
            Err(e) => worker::console_error!("job {} failed: {e}", job.name),
        }
    }
}
