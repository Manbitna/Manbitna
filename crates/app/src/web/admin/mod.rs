//! School administration pages (`/s/{slug}/{role}/admin/…`, web-routes.md "School administration").
//! Each task of the feature adds its submodule: `people` is feature 001 T044.

use axum::Router;

use crate::Config;

pub mod audit;
pub mod memberships;
pub mod people;

pub fn routes() -> Router<Config> {
    Router::new()
        .merge(people::routes())
        .merge(memberships::routes())
        .merge(audit::routes())
}
