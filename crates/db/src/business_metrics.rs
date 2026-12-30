//! Anonymous aggregate business metrics for Grafana Cloud (feature 062; constitution 2.2.0).
//!
//! These three functions run only inside an operator console or system job transaction
//! (`app.require_platform_actor`). Member requests and bare connections fail with SQLSTATE 42501.
//! Every call uses `query_typed` with no prepared statement round trips.

use tokio_postgres::GenericClient;
use uuid::Uuid;

use crate::Result;

/// Non-personal school metadata used to label Grafana Cloud views (`manbitna_school_info`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchoolInfoRow {
    pub school_id: Uuid,
    pub slug: String,
    pub status: String,
    pub currency: String,
}

/// One aggregate metric row returned by the hourly or daily snapshot SQL function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetricRow {
    pub metric: String,
    pub school_id: Option<Uuid>,
    pub dimension: Option<String>,
    pub value: i64,
}

pub async fn schools(client: &impl GenericClient) -> Result<Vec<SchoolInfoRow>> {
    let rows = client
        .query_typed(
            "SELECT school_id, slug, status, currency FROM app.business_metrics_schools()",
            &[],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(SchoolInfoRow {
                school_id: r.try_get("school_id")?,
                slug: r.try_get("slug")?,
                status: r.try_get("status")?,
                currency: r.try_get("currency")?,
            })
        })
        .collect()
}

pub async fn hourly(client: &impl GenericClient) -> Result<Vec<MetricRow>> {
    read_metrics(
        client,
        "SELECT metric, school_id, dimension, value FROM app.business_metrics_hourly()",
    )
    .await
}

pub async fn daily(client: &impl GenericClient) -> Result<Vec<MetricRow>> {
    read_metrics(
        client,
        "SELECT metric, school_id, dimension, value FROM app.business_metrics_daily()",
    )
    .await
}

async fn read_metrics(client: &impl GenericClient, sql: &str) -> Result<Vec<MetricRow>> {
    let rows = client.query_typed(sql, &[]).await?;
    rows.iter()
        .map(|r| {
            let dimension: String = r.try_get("dimension")?;
            Ok(MetricRow {
                metric: r.try_get("metric")?,
                school_id: r.try_get("school_id")?,
                dimension: (!dimension.is_empty()).then_some(dimension),
                value: r.try_get("value")?,
            })
        })
        .collect()
}
