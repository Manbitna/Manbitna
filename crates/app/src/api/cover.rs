//! The cover-desk operations of feature 004's JSON API (contracts/openapi.yaml): `getCoverDesk`,
//! `getCoverOptions`, `decideCover` and `getCoverHistory`, under `/api/v1/m/{membershipId}/…`. A skeleton
//! for now: User Story 2 adds the operations over `db::cover`.

use axum::Router;

use crate::Config;

/// The routes of the cover-desk operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
