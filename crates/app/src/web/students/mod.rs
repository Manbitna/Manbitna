//! Web pages of the student and family records (feature 002; contracts/web-routes.md):
//! the directory, the enrolment form, the student record and its tabs, the call sheet, guardians,
//! duplicates and the import wizard. Templates are in `crates/app/templates/students/` and are
//! composed from the 009 component macros.
//!
//! The pages are added by the tasks of the user stories; until then the module has no routes.

use axum::Router;

use crate::Config;

/// The routes of the student pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
