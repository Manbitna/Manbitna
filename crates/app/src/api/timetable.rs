//! JSON API of feature 003, timetable (contracts/openapi.yaml). Routes are added by the tasks of the user
//! stories; until then the module has none.

use axum::Router;

use crate::Config;

/// The routes of this group, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
