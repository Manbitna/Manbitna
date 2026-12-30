//! School administration pages (`/s/{slug}/{role}/admin/…`, web-routes.md "School administration").
//! Each task of the feature adds its submodule: `people` is feature 001 T044, `settings` and `campuses` T055.

use axum::Router;

use crate::Config;

pub mod audit;
mod audit_words;
pub mod grants;
pub mod home;
pub mod memberships;
pub mod support;
pub mod campuses;
pub mod people;
pub mod settings;

pub fn routes() -> Router<Config> {
    Router::new()
        .merge(home::routes())
        .merge(people::routes())
        .merge(memberships::routes())
        .merge(audit::routes())
        .merge(settings::routes())
        .merge(campuses::routes())
        .merge(grants::routes())
        .merge(support::routes())
}
