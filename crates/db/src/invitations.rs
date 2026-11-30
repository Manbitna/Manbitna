//! Delivery bookkeeping of invitations (feature 001 T029, research R5).
//!
//! Creating, revoking and accepting invitations belong to the invitation functions of the
//! feature's later tasks. These helpers only cover sending: whether an invitation may still be
//! emailed, the `queued_until` hold when the daily email quota is used, `sent_at`, and the daily
//! release of stale holds. All run inside a school transaction (a member's request or a system
//! job); row-level security limits them to that school. `manbitna_app` may update exactly the
//! columns they touch (migration 0004).

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// Whether the invitation is still to be emailed: pending, not yet sent, not expired.
pub async fn is_deliverable(client: &impl GenericClient, invitation_id: Uuid) -> Result<bool> {
    let rows = client
        .query_typed(
            "SELECT 1 FROM invitations \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL AND expires_at > now()",
            &[(&invitation_id, Type::UUID)],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Records that the daily quota holds the invitation back until `until_unix_ms` (shown to the
/// office as "queued, sends tomorrow"). Returns whether a pending, unsent invitation was marked.
pub async fn set_queued_until(
    client: &impl GenericClient,
    invitation_id: Uuid,
    until_unix_ms: u64,
) -> Result<bool> {
    let seconds = until_unix_ms as f64 / 1000.0;
    let changed = client
        .execute_typed(
            "UPDATE invitations SET queued_until = to_timestamp($2) \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL",
            &[(&invitation_id, Type::UUID), (&seconds, Type::FLOAT8)],
        )
        .await?;
    Ok(changed == 1)
}

/// Records that the email went out: `sent_at = now()` and the hold cleared. Returns whether a
/// pending, unsent invitation was marked.
pub async fn mark_sent(client: &impl GenericClient, invitation_id: Uuid) -> Result<bool> {
    let changed = client
        .execute_typed(
            "UPDATE invitations SET sent_at = now(), queued_until = NULL \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL",
            &[(&invitation_id, Type::UUID)],
        )
        .await?;
    Ok(changed == 1)
}

/// The daily "quota release" reconciliation: clears `queued_until` on invitations that no longer
/// wait for an email (sent, revoked, accepted or expired), so the office never sees a stale
/// "queued" label. Returns how many were cleared.
pub async fn release_stale_holds(client: &impl GenericClient) -> Result<u64> {
    let changed = client
        .execute_typed(
            "UPDATE invitations SET queued_until = NULL \
              WHERE queued_until IS NOT NULL \
                AND (sent_at IS NOT NULL OR status <> 'pending' OR expires_at <= now())",
            &[],
        )
        .await?;
    Ok(changed)
}
