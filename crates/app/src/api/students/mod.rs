//! API of the student and family records (feature 002; contracts/openapi.yaml): the 31 operations
//! that mirror the web functions one to one.
//!
//! The operations are added by the tasks of the user stories; until then the module has no routes.

use axum::Router;

use crate::Config;

/// The routes of the student API, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
