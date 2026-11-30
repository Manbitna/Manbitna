//! Wrappers of the authentication functions that need no request context (feature 001 T090).
//!
//! Both are `SECURITY DEFINER` functions of migration 0008. Neither needs a school: signing out is
//! proven by the session token itself, and the purge touches only transient credentials.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::Result;

/// `app.sign_out`: ends the one session with this token hash (FR-010 single sign-out; the API
/// `/auth/sign-out`), with `revoked_reason` "sign out". Returns whether a live session was ended;
/// an unknown or already revoked token returns false and changes nothing.
pub async fn sign_out(client: &impl GenericClient, session_token_hash: &[u8]) -> Result<bool> {
    let rows = client
        .query_typed(
            "SELECT app.sign_out($1)",
            &[(&session_token_hash, Type::BYTEA)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// `app.purge_sign_in_codes`: removes sign-in codes older than 24 hours (the daily job). Returns
/// how many were removed.
pub async fn purge_sign_in_codes(client: &impl GenericClient) -> Result<u64> {
    let rows = client
        .query_typed("SELECT app.purge_sign_in_codes()", &[])
        .await?;
    let removed: i64 = rows[0].try_get(0)?;
    Ok(u64::try_from(removed).unwrap_or(0))
}
