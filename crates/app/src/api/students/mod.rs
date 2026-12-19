//! API of the student and family records (feature 002; contracts/openapi.yaml): the 31 operations
//! that mirror the web functions one to one.
//!
//! The operations are added by the tasks of the user stories: user story 3 adds the nine operations of
//! `student-imports` (`imports`); user story 1 has `POST /students`,
//! `GET`/`PATCH /students/{studentId}`, the links of a student and `GET /guardian-candidates`; user
//! story 2 adds `GET /students` (search) and `GET /guardians`; the family views are in `api::family`.

use axum::Router;

use crate::Config;

pub mod duplicates;
pub mod guardians;
pub mod imports;
pub mod links;
// 029 FR-031: progress, read only.
pub mod progress;
// The contract names the file `api/students/students.rs` (T042).
#[allow(clippy::module_inception)]
pub mod students;

/// The routes of the student API, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new().merge(students::routes()).merge(guardians::routes()).merge(links::routes()).merge(imports::routes()).merge(duplicates::routes()).merge(progress::routes())
}
