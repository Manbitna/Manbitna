//! Manbitna web application crate (feature 009 T007).
//!
//! [`router`] builds the axum `Router` that both `devserver` (tokio) and the Workers adapter
//! (feature 001) serve. This crate has no Workers, tokio or database dependency, so it builds for
//! `wasm32-unknown-unknown` unchanged. Static files are not served here: `devserver` adds a
//! `ServeDir` fallback for `static/`, and in production Workers Static Assets serves the same
//! directory at the site root, so every static URL in a template is root-relative (`/css/…`).

use axum::Router;

pub mod assets;
pub mod design;
pub mod design_forms;
pub mod layout;
pub mod ui;
pub mod ui_forms;

/// Runtime configuration of the router.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Serve the `/design` developer reference. True on the devserver and on staging only;
    /// production never serves it (research R9).
    pub design_reference: bool,
    /// Source of the per-request CSP nonce used by the base layout (`<script nonce>`).
    /// The default is only unique within a process; the Workers adapter (feature 001) supplies
    /// one backed by the platform's secure random generator.
    pub nonce: fn() -> String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            design_reference: false,
            nonce: layout::process_unique_nonce,
        }
    }
}

/// Builds the application router.
pub fn router(config: Config) -> Router {
    let mut app = Router::new();
    if config.design_reference {
        app = app.merge(design::routes());
    }
    app.with_state(config)
}
