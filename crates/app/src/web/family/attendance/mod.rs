//! The family's attendance pages of feature 004 (contracts/web-routes.md "Family and student"): a child's
//! released attendance for a guardian, and a student's own. Only marks of a released register of a session
//! that counts reach a family, through the view `student_attendance_effective`. A skeleton for now: User
//! Story 5 adds the routes and templates (`crates/app/templates/attendance/`) here.

use axum::Router;

use crate::Config;

/// The routes of the family's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
