//! The office's attendance pages of feature 004 (contracts/web-routes.md "Office"), under
//! `/s/{slug}/{role}/…` for the director and the administrator (the cover pages also for the cover
//! coordinator).

use axum::Router;

use crate::Config;

pub(crate) mod absences;
pub(crate) mod contact;
pub(crate) mod cover;
pub mod outstanding;
pub mod registers;
pub(crate) mod release;
pub mod settings;

/// The routes of the office's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .merge(settings::routes())
        .merge(absences::routes())
        .merge(cover::routes())
        .merge(outstanding::routes())
        .merge(registers::routes())
        .merge(release::routes())
        .merge(contact::routes())
}
