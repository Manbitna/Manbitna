//! Web pages of the student and family records (feature 002; contracts/web-routes.md):
//! the directory, the enrolment form, the student record and its tabs, the call sheet, guardians,
//! duplicates and the import pages (`import`: user story 3). Templates are in `crates/app/templates/students/` and are
//! composed from the 009 component macros.
//!
//! The pages are added by the tasks of the user stories: user story 1 has the enrolment form, the
//! student record with its edit page, and the add-guardian page; user story 2 has the directory,
//! the guardian search page and the call sheet.

use axum::Router;

use crate::Config;

pub mod call;
pub mod common;
pub mod directory;
pub mod duplicates;
pub mod enrol;
pub mod guardians;
pub mod import;
pub mod links;
pub mod record;

/// The routes of the student pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(directory::routes())
        .merge(duplicates::routes())
        .merge(guardians::routes())
        .merge(enrol::routes())
        .merge(record::routes())
        .merge(links::routes())
        .merge(import::routes())
}
