//! The follow-up, family and settings operations of feature 004's JSON API (contracts/openapi.yaml):
//! outstanding registers, the release queue, the absent-pupils list, contact attempts, a child's released
//! attendance and the attendance settings with the cover coordinator, under `/api/v1/m/{membershipId}/…`.
//! A skeleton for now: the user stories add the operations over `db::registers`, `db::contact` and
//! `db::attendance_settings`.

use axum::Router;

use crate::Config;

/// The routes of these operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
