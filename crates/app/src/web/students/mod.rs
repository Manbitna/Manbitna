//! Web pages of the student and family records (feature 002; contracts/web-routes.md):
//! the directory, the enrolment form, the student record and its tabs, the call sheet, guardians,
//! duplicates and the import wizard. Templates are in `crates/app/templates/students/` and are
//! composed from the 009 component macros.
//!
//! The pages are added by the tasks of the user stories: user story 1 has the enrolment form, the
//! student record with its edit page, and the add-guardian page.

use axum::Router;

use crate::Config;

pub mod common;
pub mod enrol;
pub mod links;
pub mod record;

/// The routes of the student pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().merge(enrol::routes()).merge(record::routes()).merge(links::routes())
}
