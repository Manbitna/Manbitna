//! The operator console's logic that needs no page (feature 001 T084 operator page; research R14):
//! the free-tier limits and the alert at 70% of any of them.
//!
//! `usage_daily` holds one absolute figure per day and metric (`db::usage`). The console reads the last
//! days through `app.usage_summary` in its own operator transaction and shows, per metric, the latest
//! figure against the limit; at 70% or more the metric is in alert, which is the trigger for the
//! recorded decision to upgrade (research R14).

use chrono::NaiveDate;
use db::usage::{METRICS, Usage};

/// The alert threshold, in percent of a free limit (research R14).
pub const ALERT_PERCENT: i64 = 70;

/// How many days of figures the console reads.
pub const WINDOW_DAYS: i64 = 14;

/// The free limit of a metric, per day: Workers Free 100k requests, Hyperdrive Free 100k queries,
/// the email provider's 100 a day (`mail::daily_limit`) and 10k Queues operations (plan.md).
pub fn free_limit(metric: &str) -> Option<i64> {
    match metric {
        "worker_requests" | "hyperdrive_queries" => Some(100_000),
        "emails_sent" => Some(i64::from(crate::mail::daily_limit())),
        // 050 FR-016: one notification email dropped for lack of quota is already the signal to pay.
        "emails_skipped" => Some(1),
        "queue_ops" => Some(10_000),
        // Browser Run Free: 10 minutes a day. A refusal means a person was turned away, so a
        // handful in a day is already the signal to pay (045).
        "browser_ms" => Some(600_000),
        "pdf_refused" => Some(10),
        _ => None,
    }
}

/// The Fluent message of a metric's name.
pub fn metric_key(metric: &str) -> &'static str {
    match metric {
        "worker_requests" => "ops-metric-worker-requests",
        "hyperdrive_queries" => "ops-metric-hyperdrive-queries",
        "emails_sent" => "ops-metric-emails-sent",
        "emails_skipped" => "ops-metric-emails-skipped",
        "browser_ms" => "ops-metric-browser-ms",
        "pdf_refused" => "ops-metric-pdf-refused",
        _ => "ops-metric-queue-ops",
    }
}

/// One metric against its free limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gauge {
    pub metric: &'static str,
    pub limit: i64,
    /// The latest day with a figure, and the figure; `None` when nothing was recorded.
    pub latest: Option<(NaiveDate, i64)>,
    /// The latest figure in percent of the limit, rounded down; 0 with no figure.
    pub percent: i64,
    /// At [`ALERT_PERCENT`] or more.
    pub alert: bool,
}

/// Whether `value` is at [`ALERT_PERCENT`] or more of `limit`.
pub fn is_alert(value: i64, limit: i64) -> bool {
    limit > 0 && value.saturating_mul(100) >= limit.saturating_mul(ALERT_PERCENT)
}

/// One gauge per metric of `db::usage::METRICS`, from the figures read, in that order.
pub fn gauges(rows: &[Usage]) -> Vec<Gauge> {
    METRICS
        .iter()
        .map(|metric| {
            let limit = free_limit(metric).unwrap_or(i64::MAX);
            let latest = rows
                .iter()
                .filter(|r| r.metric == *metric)
                .max_by_key(|r| r.day)
                .map(|r| (r.day, r.value));
            let percent = latest.map_or(0, |(_, v)| (v.saturating_mul(100) / limit).max(0));
            Gauge {
                metric,
                limit,
                latest,
                percent,
                alert: latest.is_some_and(|(_, v)| is_alert(v, limit)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, n).unwrap()
    }

    fn usage(n: u32, metric: &str, value: i64) -> Usage {
        Usage { day: day(n), metric: metric.into(), value }
    }

    #[test]
    fn every_metric_has_a_limit_and_a_name() {
        for metric in METRICS {
            assert!(free_limit(metric).is_some(), "{metric}");
            assert!(metric_key(metric).starts_with("ops-metric-"));
        }
        assert_eq!(free_limit("carrier_pigeons"), None);
    }

    #[test]
    fn the_alert_starts_at_exactly_seventy_percent() {
        assert!(!is_alert(69_999, 100_000));
        assert!(is_alert(70_000, 100_000));
        assert!(is_alert(100_001, 100_000));
        assert!(!is_alert(69, 100));
        assert!(is_alert(70, 100));
        assert!(!is_alert(5, 0), "no limit, no alert");
    }

    #[test]
    fn a_gauge_reads_the_latest_figure_of_its_metric() {
        let rows = [
            usage(1, "worker_requests", 90_000),
            usage(2, "worker_requests", 20_000),
            usage(2, "emails_sent", 70),
            usage(1, "queue_ops", 9_999),
        ];
        let g = gauges(&rows);
        assert_eq!(g.iter().map(|g| g.metric).collect::<Vec<_>>(), METRICS);
        let by = |m: &str| g.iter().find(|g| g.metric == m).unwrap().clone();
        // The latest day counts, not the worst: yesterday's alert is over.
        assert_eq!(by("worker_requests").latest, Some((day(2), 20_000)));
        assert_eq!(by("worker_requests").percent, 20);
        assert!(!by("worker_requests").alert);
        assert!(by("emails_sent").alert, "70 of 100 emails a day");
        assert!(by("queue_ops").alert);
        assert_eq!(by("hyperdrive_queries").latest, None);
        assert_eq!(by("hyperdrive_queries").percent, 0);
        assert!(!by("hyperdrive_queries").alert);
    }
}
