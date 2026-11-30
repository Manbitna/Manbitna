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

use axum::Router;
use axum::middleware::from_fn_with_state;

pub mod assets;
pub mod auth;
pub mod design;
pub mod design_forms;
pub mod http;
pub mod jobs;
pub mod layout;
pub mod mail;
pub mod services;
pub mod ui;
pub mod ui_forms;

/// Runtime configuration of the router.
#[derive(Clone, Copy, Debug)]
pub struct Config {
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
            nonce: http::request_nonce,
            now_ms: system_now_ms,
        }
    }
}

/// Builds the application router, wrapped in [`http::secure`] (request id, nonce, same-origin
/// check, security headers). Serve it with `Extension<http::Db>` layered on top when routes need
/// the database.
pub fn router(config: Config) -> Router {
    let mut app = Router::new();
    if config.design_reference {
        app = app.merge(design::routes());
    }
    app.layer(from_fn_with_state(config, http::secure))
        .with_state(config)
}
