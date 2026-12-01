//! School administration API (`/api/v1/m/{membershipId}/admin/…`; FR-025: the same functions as the
//! web). Each task adds its submodule: `people` is feature 001 T044.

use axum::Router;

use crate::Config;

pub mod people;

pub fn routes() -> Router<Config> {
    Router::new().merge(people::routes())
}
