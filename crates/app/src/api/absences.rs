//! The absence operations of feature 004's JSON API (contracts/openapi.yaml): report, list, get, update,
//! confirm, withdraw and amend, under `/api/v1/m/{membershipId}/…`. A skeleton for now: User Story 1 adds
//! the operations over `db::absences`.

use axum::Router;

use crate::Config;

/// The routes of the absence operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
