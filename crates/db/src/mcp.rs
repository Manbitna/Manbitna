//! Scoped director personal access tokens for the MCP server (feature 026).

use chrono::{DateTime, Utc};
use tokio_postgres::Client;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpTokenInfo {
    pub id: Uuid,
    pub membership_id: Uuid,
    pub school_id: Uuid,
    pub school_slug: String,
    pub school_name_ar: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedMcpToken {
    pub session_id: Uuid,
    pub membership_id: Uuid,
    pub school_id: Uuid,
    pub school_slug: String,
}

/// Creates a scoped director MCP token for an active interactive session.
/// Returns `Ok(None)` when the session is invalid or the membership is not an active director
/// membership owned by the caller.
pub async fn create_token(
    client: &Client,
    session_token_hash: &[u8],
    membership_id: Uuid,
    new_token_hash: &[u8],
    label: &str,
    expires_at: DateTime<Utc>,
    request_id: Uuid,
) -> Result<Option<Uuid>> {
    let row = client
        .query_typed_one(
            "SELECT app.create_mcp_token($1, $2, $3, $4, $5, $6)",
            &[
                (&session_token_hash, Type::BYTEA),
                (&membership_id, Type::UUID),
                (&new_token_hash, Type::BYTEA),
                (&label, Type::TEXT),
                (&expires_at, Type::TIMESTAMPTZ),
                (&request_id, Type::UUID),
            ],
        )
        .await?;
    Ok(row.try_get(0)?)
}

/// Lists active (unrevoked, unexpired) MCP tokens for the caller's interactive session.
pub async fn list_tokens(client: &Client, session_token_hash: &[u8]) -> Result<Vec<McpTokenInfo>> {
    let rows = client
        .query_typed(
            "SELECT id, membership_id, school_id, school_slug, school_name_ar, label, \
                    created_at, last_seen_at, expires_at \
               FROM app.list_mcp_tokens($1)",
            &[(&session_token_hash, Type::BYTEA)],
        )
        .await?;
    rows.into_iter()
        .map(|row| {
            Ok(McpTokenInfo {
                id: row.try_get("id")?,
                membership_id: row.try_get("membership_id")?,
                school_id: row.try_get("school_id")?,
                school_slug: row.try_get("school_slug")?,
                school_name_ar: row.try_get("school_name_ar")?,
                label: row.try_get("label")?,
                created_at: row.try_get("created_at")?,
                last_seen_at: row.try_get("last_seen_at")?,
                expires_at: row.try_get("expires_at")?,
            })
        })
        .collect()
}

/// Revokes an MCP token owned by the caller's interactive session.
pub async fn revoke_token(
    client: &Client,
    session_token_hash: &[u8],
    token_id: Uuid,
    reason: &str,
    request_id: Uuid,
) -> Result<bool> {
    let row = client
        .query_typed_one(
            "SELECT app.revoke_mcp_token($1, $2, $3, $4)",
            &[
                (&session_token_hash, Type::BYTEA),
                (&token_id, Type::UUID),
                (&reason, Type::TEXT),
                (&request_id, Type::UUID),
            ],
        )
        .await?;
    Ok(row.try_get(0)?)
}

/// Resolves an incoming `POST /mcp` Bearer token hash to its bound director membership and school.
pub async fn resolve_token(
    client: &Client,
    token_hash: &[u8],
) -> Result<Option<ResolvedMcpToken>> {
    let row = client
        .query_typed_opt(
            "SELECT session_id, membership_id, school_id, school_slug \
               FROM app.resolve_mcp_token($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    row.map(|row| {
        Ok(ResolvedMcpToken {
            session_id: row.try_get("session_id")?,
            membership_id: row.try_get("membership_id")?,
            school_id: row.try_get("school_id")?,
            school_slug: row.try_get("school_slug")?,
        })
    })
    .transpose()
}
