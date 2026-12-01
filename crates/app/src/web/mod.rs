//! Server-rendered web pages (`/s/{slug}/{role}/…`, contracts/web-routes.md of each feature).
//!
//! Each feature owns a submodule and a `routes()`; [`routes`] merges them for [`crate::router`].
//! - [`students`]: the student and family records of feature 002.

use axum::Router;

use crate::Config;

pub mod students;

/// The web routes of every feature.
pub fn routes() -> Router<Config> {
    Router::new().merge(students::routes())
}
