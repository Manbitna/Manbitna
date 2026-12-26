//! Past support grants, as the school reads them (feature 001 US7, removed by feature 053 FR-001).
//! Nothing creates or changes a grant any more; installed apps still list the old ones.
//!
//! The operators' addresses come from `app.support_operators()`: `platform_operators` and `accounts`
//! are global tables that `manbitna_app` cannot read.

use chrono::{DateTime, Utc};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// A platform operator a past grant names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportOperator {
    pub account_id: Uuid,
    pub email: String,
}

/// `app.support_operators`: for a member who manages the school (SQLSTATE 42501 for anyone else).
pub async fn operators(tx: &impl GenericClient) -> Result<Vec<SupportOperator>> {
    let rows = tx.query_typed("SELECT account_id, email FROM app.support_operators()", &[]).await?;
    rows.iter().map(|r| Ok(SupportOperator { account_id: r.try_get(0)?, email: r.try_get(1)? })).collect()
}

/// A past support grant.
#[derive(Clone, Debug)]
pub struct SupportGrantRow {
    pub id: Uuid,
    pub operator_account_id: Uuid,
    pub purpose: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// `revoked` or `expired`.
    pub status: String,
    /// How many requests the operator made under it (`support.access` events).
    pub accesses: i64,
    pub last_access: Option<DateTime<Utc>>,
}

/// The school's past grants, newest first.
pub async fn list(tx: &impl GenericClient, limit: i64) -> Result<Vec<SupportGrantRow>> {
    let rows = tx
        .query_typed(
            "SELECT g.id, g.operator_account_id, g.purpose, g.starts_at, g.ends_at, \
                    CASE WHEN g.revoked_at IS NOT NULL THEN 'revoked' ELSE 'expired' END, a.accesses, a.last_access \
               FROM support_grants g \
               LEFT JOIN LATERAL (SELECT count(*) AS accesses, max(e.occurred_at) AS last_access \
                                    FROM audit_events e \
                                   WHERE e.school_id = g.school_id AND e.action = 'support.access' \
                                     AND e.entity_type = 'support_grant' AND e.entity_id = g.id) a ON true \
              ORDER BY g.created_at DESC, g.id DESC LIMIT $1",
            &[(&limit, Type::INT8)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(SupportGrantRow {
                id: r.try_get(0)?,
                operator_account_id: r.try_get(1)?,
                purpose: r.try_get(2)?,
                starts_at: r.try_get(3)?,
                ends_at: r.try_get(4)?,
                status: r.try_get(5)?,
                accesses: r.try_get(6)?,
                last_access: r.try_get(7)?,
            })
        })
        .collect()
}
