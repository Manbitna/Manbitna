//! Free-tier usage per day (research R14; feature 001 T090, used by T084).
//!
//! `usage_daily` is platform data: `manbitna_app` has no grant on it. These two functions are the
//! only way in, and they work only inside an operator or system transaction (`begin_operator_console`
//! or `begin_job`); in a member's request, or with no context, they fail with SQLSTATE 42501.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::{Error, Result};

/// Metrics the table accepts (a CHECK constraint enforces the same list).
pub const METRICS: [&str; 7] = [
    "worker_requests",
    "hyperdrive_queries",
    "emails_sent",
    "emails_skipped",
    "queue_ops",
    "browser_ms",
    "pdf_refused",
];

/// One day's figure for one metric.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub day: NaiveDate,
    pub metric: String,
    pub value: i64,
}

/// `app.record_usage`: stores the day's absolute figure; a second call for the same day and metric
/// replaces it. `emails_skipped` is counted here rather than read from analytics, so it adds.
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

/// `app.record_pdf_usage` (045 FR-009): counts one document of the current school request.
pub async fn record_pdf_usage(client: &impl GenericClient, browser_ms: i64, refused: bool) -> Result<()> {
    client
        .query_typed("SELECT app.record_pdf_usage($1, $2)", &[(&browser_ms, Type::INT8), (&refused, Type::BOOL)])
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

#[derive(Clone, Copy)]
pub enum MailKind {
    Invitation,
    Inbox,
}

impl MailKind {
    fn code(self) -> &'static str {
        match self {
            Self::Invitation => "invitation",
            Self::Inbox => "inbox",
        }
    }
}

pub async fn non_otp_mail_used(client: &impl GenericClient, day: NaiveDate) -> Result<u32> {
    let rows = client
        .query_typed("SELECT app.non_otp_mail_used($1)", &[(&day, Type::DATE)])
        .await?;
    let count: i64 = rows[0].get(0);
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

pub async fn reserve_mail(
    client: &impl GenericClient,
    day: NaiveDate,
    kind: MailKind,
    id: uuid::Uuid,
    capacity: u32,
) -> Result<bool> {
    let capacity = i32::try_from(capacity).unwrap_or(i32::MAX);
    let kind_code = kind.code();
    let rows = client
        .query_typed(
            "SELECT app.reserve_non_otp_mail($1, $2, $3, $4)",
            &[
                (&day, Type::DATE),
                (&kind_code, Type::TEXT),
                (&id, Type::UUID),
                (&capacity, Type::INT4),
            ],
        )
        .await?;
    Ok(rows[0].get(0))
}

pub async fn confirm_mail(
    client: &impl GenericClient,
    day: NaiveDate,
    kind: MailKind,
    id: uuid::Uuid,
) -> Result<()> {
    let kind_code = kind.code();
    client
        .query_typed(
            "SELECT app.confirm_non_otp_mail($1, $2, $3)",
            &[(&day, Type::DATE), (&kind_code, Type::TEXT), (&id, Type::UUID)],
        )
        .await?;
    Ok(())
}

pub async fn prune_mail(client: &impl GenericClient, day: NaiveDate) -> Result<()> {
    client
        .query_typed("SELECT app.prune_non_otp_mail($1)", &[(&day, Type::DATE)])
        .await?;
    Ok(())
}
