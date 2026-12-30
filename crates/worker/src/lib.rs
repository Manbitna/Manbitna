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
mod live;
mod obs;
mod pdf;
#[cfg(not(feature = "demo"))]
mod push;
mod queue;
mod runtime;
pub mod schedule;
pub mod usage;
#[cfg(not(feature = "demo"))]
mod flagship;
#[cfg(not(feature = "demo"))]
mod voice_lessons;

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
    let log = runtime::logger(&env);
    let facts = app::obs::RequestFacts::default();
    let browser = runtime::browser_telemetry(&env)
        .map(|config| app::browser_telemetry::BrowserRequest::new(config, id.0, facts.clone()));
    let counters = app::obs::Counters::default();
    let trace = db_trace::DbTrace::default();
    let (socket, abort) = oneshot::channel();
    let work = app::obs::WithCounters::new(
        counters.clone(),
        fetch_inner(
            req,
            env,
            ctx,
            id,
            trace.clone(),
            facts.clone(),
            log.clone(),
            abort,
        ),
    );
    let response = before_deadline(work, worker::Delay::from(Duration::from_secs(5))).await;
    let elapsed = runtime::now_ms().saturating_sub(started);
    // Close the socket without waiting for a stalled query, rollback, or commit.
    drop(socket);
    let (result, timed_out) = match response {
        None => {
            log.emit(&trace.wait_entry(id, "deadline", elapsed));
            (
                Ok(
                    interrupted_response(ProblemCode::RequestTimeout, id, &method, &path, &headers, browser)
                        .await,
                ),
                true,
            )
        }
        Some(Ok(response)) if response.status().is_server_error() && trace.transport_failed() => {
            log.emit(&trace.wait_entry(id, "connection_failure", elapsed));
            (
                Ok(interrupted_response(
                    ProblemCode::DatabaseUnavailable,
                    id,
                    &method,
                    &path,
                    &headers,
                    browser,
                )
                .await),
                false,
            )
        }
        Some(Ok(response)) if response.status().is_server_error() && trace.operation_failed() => {
            log.emit(&trace.wait_entry(id, "database_error", elapsed));
            (Ok(response), false)
        }
        Some(result) => (result, false),
    };
    // Business steps of the request, only when debug is on (FR-029 to FR-031).
    if log.enabled(app::obs::Level::Debug) {
        for step in counters.access_steps() {
            log.emit(&app::obs::Entry::step(id.0, "access").access(&step));
        }
        for write in trace.writes() {
            log.emit(&app::obs::Entry::step(id.0, "write").write(write.op, write.table, write.statements, write.rows));
        }
    }
    let summary = app::obs::request_summary_denied(
        id.0,
        &facts,
        trace.statements(),
        counters.subrequests(),
        method.as_str(),
        &path,
        result.as_ref().ok(),
        elapsed,
        timed_out,
        counters.denied(),
    );
    // A 5xx carries the database's own answer, when there was one (FR-025).
    let failed = result
        .as_ref()
        .is_ok_and(|response| response.status().is_server_error());
    // Emit real-time domain events only on successful (2xx/3xx) responses (feature 062 FR-002).
    if result.as_ref().is_ok_and(|response| {
        response.status().is_success() || response.status().is_redirection()
    }) {
        for entry in app::obs::biz_entries(id.0, &facts, &path, &counters.biz_events()) {
            log.emit(&entry);
        }
    }
    log.emit(&summary.db_failure(if failed { trace.failure() } else { None }));
    result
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

#[allow(clippy::too_many_arguments)]
async fn fetch_inner(
    req: HttpRequest,
    env: Env,
    ctx: Context,
    id: RequestId,
    trace: db_trace::DbTrace,
    facts: app::obs::RequestFacts,
    log: app::obs::Logger,
    abort: oneshot::Receiver<()>,
) -> worker::Result<axum::http::Response<axum::body::Body>> {
    use app::obs::{Entry, ErrorClass};
    let missing = |what: &'static str| {
        log.emit(
            &Entry::error(ErrorClass::BindingMissing)
                .req(id.0)
                .what(what),
        )
    };
    let ctx = std::sync::Arc::new(ctx);
    let (parts, body) = req.into_parts();
    let mut req = axum::http::Request::from_parts(parts, axum::body::Body::new(body));
    // Pages that need neither the database nor a service still work without them; the others
    // fail with a 500 (a missing extension) and the log says which binding is missing.
    req.extensions_mut().insert(id);
    req.extensions_mut().insert(facts);
    req.extensions_mut().insert(log.clone());
    if let Some(config) = runtime::browser_telemetry(&env) {
        req.extensions_mut().insert(config);
    }
    match runtime::http_db(&env, ctx.clone(), trace.clone(), abort) {
        Ok(db) => {
            req.extensions_mut().insert(db);
        }
        Err(_) => missing("database"),
    }
    match runtime::timetable_queue(&env) {
        Ok(queue) => {
            req.extensions_mut().insert(queue);
        }
        Err(_) => missing("timetable_queue"),
    }
    match runtime::events_queue(&env) {
        Ok(queue) => {
            req.extensions_mut().insert(queue);
        }
        Err(_) => missing("events_queue"),
    }
    #[cfg(not(feature = "demo"))]
    if let Ok(key) = runtime::setting(&env, "INBOX_VAPID_PUBLIC_KEY")
        && key.len() == 87
        && runtime::setting(&env, "INBOX_VAPID_JWK").is_ok_and(|value| !value.trim().is_empty())
        && runtime::setting(&env, "INBOX_VAPID_SUBJECT").is_ok_and(|value| !value.trim().is_empty())
    {
        req.extensions_mut()
            .insert(app::inbox::delivery::WebPushPublicKey(key));
    }
    match runtime::services(&env, ctx) {
        Ok(services) => {
            req.extensions_mut().insert(services);
        }
        Err(_) => missing("services"),
    }
    req.extensions_mut().insert(runtime::asset_links(&env));
    req.extensions_mut().insert(runtime::apple_app_ids(&env));
    // 036: never in the demo build.
    #[cfg(not(feature = "demo"))]
    if let Some(review) = runtime::review_sign_in(&env) {
        req.extensions_mut().insert(review);
    }
    req.extensions_mut()
        .insert(live::WorkerLiveNotifier::handle(&env));
    // The demo's limits, and its startup guard once per isolate (feature 010 research R1, R8).
    #[cfg(feature = "demo")]
    {
        req.extensions_mut().insert(runtime::demo_settings(&env));
        if let Some(db) = req.extensions().get::<app::http::Db>().cloned()
            && runtime::demo_guard(&db).await.is_err()
        {
            log.emit(
                &Entry::error(ErrorClass::Internal)
                    .req(id.0)
                    .what("demo_guard"),
            );
            return Ok(axum::http::Response::builder()
                .status(503)
                .body(axum::body::Body::from("demo unavailable"))
                .expect("a static response"));
        }
    }
    let mut router = runtime::router(&env)?;
    match router.call(req).await {
        Ok(response) => {
            if let Some(timing) = response
                .extensions()
                .get::<app::web::office::staff::StaffSaveTiming>()
            {
                for (phase, ms) in &timing.0 {
                    log.emit(
                        &Entry::job("staff_save")
                            .level(app::obs::Level::Debug)
                            .req(id.0)
                            .what(phase)
                            .ms(*ms),
                    );
                }
            }
            // Use typed provider errors. A database's free-form cause can quote request data.
            if let Some(failure) = response
                .extensions()
                .get::<app::web::voice_lessons::VoiceProviderFailure>()
            {
                use app::realtimekit::Error;
                let entry = match failure.error {
                    Error::Transport => Entry::error(ErrorClass::Transport),
                    Error::Response => Entry::error(ErrorClass::Unreadable),
                    Error::UnsafePreset => Entry::error(ErrorClass::ProviderRefused)
                        .problem_code("provider_preset"),
                    Error::Status(status) => Entry::error(ErrorClass::ProviderRefused)
                        .provider_status(status),
                };
                log.emit(
                    &entry
                        .what(failure.operation)
                        .req(id.0)
                        .status(response.status().as_u16()),
                );
            } else if (response.status().is_server_error()
                || response
                    .extensions()
                    .get::<app::http::InternalCause>()
                    .is_some())
                && !trace.operation_failed()
                && !trace.transport_failed()
            {
                log.emit(
                    &Entry::error(ErrorClass::Internal)
                        .req(id.0)
                        .status(response.status().as_u16()),
                );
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
        let _ = batch;
        runtime::logger(&env).emit(
            &app::obs::Entry::error(app::obs::ErrorClass::BindingMissing).what("email_queue_demo"),
        );
        Ok(())
    }
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    let scheduled_ms = event.schedule() as u64;
    let log = runtime::logger(&env);
    #[cfg(not(feature = "demo"))]
    if let Some(provider) = runtime::realtimekit(&env) {
        if let Ok(db) = runtime::db(&env) {
            if voice_lessons::sweep(&db, &provider, runtime::releases(&env), scheduled_ms).await.is_err() {
                log.emit(&app::obs::Entry::error(app::obs::ErrorClass::Database).what("voice_cleanup"));
            }
        }
    }
    let timetable = match runtime::timetable_queue(&env) {
        Ok(queue) => queue,
        Err(_) => {
            log.emit(
                &app::obs::Entry::error(app::obs::ErrorClass::BindingMissing)
                    .what("timetable_queue"),
            );
            return;
        }
    };
    // A missing events binding must not stop the other jobs: the sweep then reports the failure itself and the
    // rows stay in the outbox.
    let events = runtime::events_queue(&env).unwrap_or_else(|_| {
        log.emit(
            &app::obs::Entry::error(app::obs::ErrorClass::BindingMissing).what("events_queue"),
        );
        std::sync::Arc::new(app::jobs::UnavailableEvents)
    });
    let usage = runtime::usage_source(&env);
    let notices = runtime::notice_sender(&env).ok();
    let metrics = runtime::metrics_exporter(&env);
    let environment = runtime::setting(&env, "ENVIRONMENT")
        .map(|v| app::obs::Environment::parse(&v).as_str())
        .unwrap_or("dev");
    let revision = runtime::setting(&env, "GIT_REVISION").unwrap_or_default();
    for job in schedule::due(&schedule::JOBS, scheduled_ms) {
        // Fresh lazy Hyperdrive handle per job so a closed socket in one job cannot poison the rest.
        let db = match runtime::db(&env) {
            Ok(db) => db,
            Err(_) => {
                log.emit(
                    &app::obs::Entry::error(app::obs::ErrorClass::BindingMissing).what("database"),
                );
                return;
            }
        };
        let ctx = schedule::JobContext {
            db,
            now_ms: scheduled_ms,
            timetable: timetable.clone(),
            events: events.clone(),
            usage: usage.clone(),
            notices: notices.clone(),
            metrics: metrics.clone(),
            environment,
            revision: revision.clone(),
        };
        let started = runtime::now_ms();
        match (job.run)(&ctx).await {
            Ok(_) => obs::job(
                &log,
                job.name,
                None,
                1,
                started,
                app::obs::JobOutcome::Done,
                None,
            ),
            Err(_) => obs::job(
                &log,
                job.name,
                None,
                1,
                started,
                app::obs::JobOutcome::Failed,
                Some(app::obs::ErrorClass::Internal),
            ),
        }
    }
}
