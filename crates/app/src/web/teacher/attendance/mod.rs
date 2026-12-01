//! The teacher's attendance pages of feature 004 (contracts/web-routes.md "Teacher and substitute"), under
//! `/s/{slug}/teacher/…`.

use axum::Router;

use crate::Config;

pub mod absences;
pub mod registers;

/// The routes of the teacher's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(absences::routes())
        .merge(registers::routes())
}
