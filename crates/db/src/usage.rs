//! Free-tier usage per day (research R14; feature 001 T090, used by T084).
//!
//! `usage_daily` is platform data: `manbitna_app` has no grant on it. These two functions are the
//! only way in, and they work only inside an operator or system transaction (`begin_operator_request`
//! or `begin_job`); in a member's request, or with no context, they fail with SQLSTATE 42501.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::{Error, Result};

/// Metrics the table accepts (a CHECK constraint enforces the same list).
pub const METRICS: [&str; 4] = [
    "worker_requests",
    "hyperdrive_queries",
    "emails_sent",
    "queue_ops",
];

/// One day's figure for one metric.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub day: NaiveDate,
    pub metric: String,
    pub value: i64,
}

/// `app.record_usage`: stores the day's absolute figure; a second call for the same day and metric
/// replaces it.
pub async fn record_usage(
    client: &impl GenericClient,
    day: NaiveDate,
    metric: &str,
    value: i64,
) -> Result<()> {
    if !METRICS.contains(&metric) {
        return Err(Error::Data(format!("unknown usage metric `{metric}`")));
    }
    client
        .query_typed(
            "SELECT app.record_usage($1, $2, $3)",
            &[
                (&day, Type::DATE),
                (&metric, Type::TEXT),
                (&value, Type::INT8),
            ],
        )
        .await?;
    Ok(())
}

/// `app.usage_summary`: the figures of the half-open range `[from, to)`, oldest day first.
pub async fn usage_summary(
    client: &impl GenericClient,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<Usage>> {
    let rows = client
        .query_typed(
            "SELECT day, metric, value FROM app.usage_summary($1, $2)",
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Usage {
                day: r.try_get("day")?,
                metric: r.try_get("metric")?,
                value: r.try_get("value")?,
            })
        })
        .collect()
}
