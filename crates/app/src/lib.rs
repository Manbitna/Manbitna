//! Manbitna web application crate (feature 009 T007, feature 001 T028-T029).
//!
//! [`router`] builds the axum `Router` that both `devserver` (tokio) and the Workers adapter
//! (`crates/worker`) serve. This crate has no Workers or tokio dependency, so it builds for
//! `wasm32-unknown-unknown` unchanged. Static files are not served here: `devserver` adds a
//! `ServeDir` fallback for `static/`, and in production Workers Static Assets serves the same
//! directory at the site root, so every static URL in a template is root-relative (`/css/…`).
//!
//! - [`http`]: the `Db` handle handlers receive as `Extension<Db>`, security headers with a
//!   per-request CSP nonce, the same-origin check and problem details.
//! - [`auth`]: session cookie and bearer extractors and the request context of
//!   `/s/{slug}/{role}` and `/api/v1/m/{membershipId}`.
//! - [`mail`]: the `Mailer` port, its adapters and the queue-backed invitation sender.
//! - [`jobs`]: invitation delivery and the daily system jobs, called by the Worker's queue and
//!   cron entry points.
//! - [`services`]: the ports for storage, rate limiting and secrets, handed to handlers as
//!   `Extension<Services>`.
//! - [`web`] and [`api`]: the pages and the JSON API of each feature (feature 002 adds
//!   `students` to both).
//!
//! ## Where a feature's relationships and ports are chosen
//!
//! Handlers decide with `domain::can_with(actor, action, resource, &provider, today)`. The two
//! type aliases below are the one place that says which implementation the application uses:
//! [`Relationships`] is the family side of `domain::RelationshipProvider` (feature 002; features
//! 003 adds the teacher side to the same type, 004 the cover side), and [`Enrolments`] is the port
//! to group enrolments (feature 003's `db::groups`).

use axum::Router;
use axum::middleware::from_fn_with_state;

pub mod account;
pub mod api;
pub mod assets;
pub mod auth;
pub mod browser_telemetry;
pub mod business_metrics;
pub mod calendar;
pub mod changes;
pub mod check_in;
pub mod code;
pub mod conversations;
pub mod columns;
pub mod data_view;
pub mod queue;
#[cfg(feature = "demo")]
pub mod demo;
pub mod design;
pub mod design_forms;
pub mod family;
pub mod family_changes;
pub mod forms;
pub mod grants;
pub mod groups;
pub mod homes;
pub mod setup;
pub mod http;
pub mod imports;
mod invalid_log;
pub mod inbox;
pub mod notification_center;
pub mod operator_notices;
pub mod jobs;
pub mod pdf;
pub mod paper;
pub mod layout;
pub mod lifecycle;
pub mod links;
pub mod mail;
pub mod mcp;
pub mod memberships;
pub mod multipart;
pub mod nav;
pub mod obs;
pub mod ops;
pub mod page;
pub mod places;
pub mod people;
mod profile_photos;
pub mod realtimekit;
pub mod release;
pub mod render;
pub mod schedule;
pub mod school;
pub mod school_host;
pub mod search;
pub mod spotlight;
pub mod services;
pub mod staff;
pub mod students;
mod support_bar;
pub mod timetable;
pub mod timetable_changes;
pub mod tuition;
pub mod ui;
pub mod ui_forms;
#[cfg(feature = "demo")]
pub(crate) mod voice_alerts;
pub mod web;
// 039 exceptional session
pub mod extra_sessions;
// 038 guardian presence request
pub mod presence;
pub mod pupil_absences;
pub mod session_cancel;
// 040 behaviour notes
pub mod behaviour;

/// The relationship facts of the application, read inside the request's transaction:
/// `Relationships::new(&request.tx)`.
pub type Relationships<'a, C> = db::relationships::Family<'a, C>;

/// The port to group enrolments (`domain::ports::EnrolmentPort`), over the request's transaction:
/// `Enrolments::new(&request)`. Feature 002 never writes `group_enrolments`: its withdrawal calls
/// `end_enrolments_for_student` and its record reads `list_for_student` through this port, and 003's
/// `db::groups` is the only writer.
pub type Enrolments<'r, 'c> = db::groups::Enrolments<'r, 'c>;

/// Runtime configuration of the router.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The voice provider is configured. Which schools may use it is `releases` (055).
    pub voice_live: bool,
    pub releases: &'static release::Releases,
    /// Serve the `/design` developer reference. True on the devserver and on staging only;
    /// production never serves it (research R9).
    pub design_reference: bool,
    /// Source of the CSP nonce a page puts on its inline `<style>` and speculation-rules
    /// `<script>`. The default is [`http::request_nonce`]: the nonce of the request being handled,
    /// the one the `Content-Security-Policy` header names, from the platform's secure random
    /// generator. Replace it only in tests.
    pub nonce: fn() -> String,
    /// Milliseconds since the Unix epoch, for request ids (UUIDv7). The default reads the system
    /// clock on native targets; `std::time` has no clock on `wasm32-unknown-unknown`, where the
    /// default is zero and the Worker adapter must supply the platform's clock.
    pub now_ms: fn() -> u64,
}

fn system_now_ms() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
    }
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            design_reference: false,
            voice_live: false,
            releases: &release::NONE,
            nonce: http::request_nonce,
            now_ms: system_now_ms,
        }
    }
}

async fn not_found(
    uri: axum::http::Uri,
    headers: axum::http::HeaderMap,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    http::Problem::for_request(http::ProblemCode::NotFound, uri.path(), &headers).into_response()
}

/// Builds the application router, wrapped in [`http::secure`] (request id, nonce, same-origin
/// check, security headers). Serve it with `Extension<http::Db>` layered on top when routes need
/// the database.
pub fn router(config: Config) -> Router {
    build_router(config, None)
}

pub fn router_for_origin(config: Config, origin: &school_host::WebOrigin) -> Router {
    build_router(config, origin.zone())
}

fn build_router(config: Config, school_zone: Option<(&str, bool)>) -> Router {
    let mut app = Router::new();
    if config.design_reference {
        app = app.merge(design::routes());
    }
    // A path no route knows gets the not-found page (or problem document under /api), never an empty
    // body (012 T043). The Worker serves static files before the app; the devserver puts its static
    // files in front of this fallback.
    app = app
        .merge(web::routes())
        .merge(paper::web::routes())
        .merge(api::routes())
        .merge(mcp::routes())
        .fallback(not_found)
        // 039 exceptional session: the office home's «يحتاج انتباهك» card types (FR-045).
        .layer(axum::middleware::from_fn(extra_sessions::attention::layer))
        .layer(axum::middleware::from_fn(http::route_template));
    // The demo school (feature 010): its routes and the closing of sign-in and invitation acceptance,
    // compiled only with the `demo` feature. Inside `secure`, so even a redirect carries the headers.
    #[cfg(feature = "demo")]
    {
        app = app
            .merge(demo::routes())
            .layer(axum::middleware::from_fn(demo::intercept));
    }
    if let Some((zone, enabled)) = school_zone {
        // A Router's own layers run after it matches the path. Dispatch school addresses
        // before the inner router matches role routes and extracts their slug.
        app = Router::new()
            .fallback_service(app.with_state(config))
            .layer(from_fn_with_state(
                (zone.to_owned(), enabled),
                school_host::route,
            ));
    }
    app.layer(axum::middleware::from_fn(invalid_log::layer))
        .layer(axum::middleware::from_fn(http::keep_page_filters))
        .layer(from_fn_with_state(config, http::secure))
        .with_state(config)
}
