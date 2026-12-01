//! The register operations of feature 004's JSON API (contracts/openapi.yaml): `listMyRegisters`,
//! `getRegister`, `syncRegister` (batches, idempotent, with the receipt) and `correctRegister`, under
//! `/api/v1/m/{membershipId}/…`. The web island's sync endpoint is the same handler. A skeleton for now:
//! User Story 3 adds the operations over `db::registers`.

use axum::Router;

use crate::Config;

/// The routes of the register operations, merged by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
}
