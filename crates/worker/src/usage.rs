//! Daily free-tier usage collection from Cloudflare GraphQL Analytics (feature 001 T084;
//! research R14).
//!
//! Collects `worker_requests`, `hyperdrive_queries` and `queue_ops` for a UTC day via one GraphQL
//! request. (`emails_sent` is already incremented as invitations go out by `app::jobs::deliver_invitation`.)
//! Uses `app::mail::HttpClient` so tests run natively without a Workers runtime. When
//! `CLOUDFLARE_ANALYTICS_TOKEN` or `CLOUDFLARE_ACCOUNT_ID` is not provisioned, returns empty
//! cleanly so the daily tick succeeds.

use std::sync::Arc;

use app::http::BoxFuture;
use app::jobs::{JobError, NaiveDate, UsageSource};
use app::mail::HttpClient;
use chrono::Days;
use serde_json::{Value, json};

const CLOUDFLARE_GRAPHQL_URL: &str = "https://api.cloudflare.com/client/v4/graphql";

/// Credentials and filter for Cloudflare GraphQL Analytics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyticsConfig {
    pub api_token: String,
    pub account_id: String,
    /// Optional Worker script name filter (`workersInvocationsAdaptive`).
    pub worker_name: Option<String>,
}

/// [`UsageSource`] backed by the Cloudflare GraphQL Analytics API.
pub struct CloudflareUsage {
    http: Arc<dyn HttpClient>,
    config: Option<AnalyticsConfig>,
}

impl CloudflareUsage {
    pub fn new(http: Arc<dyn HttpClient>, config: Option<AnalyticsConfig>) -> Self {
        CloudflareUsage { http, config }
    }

    /// A source that reports nothing (tests and unconfigured deployments).
    pub fn disabled(http: Arc<dyn HttpClient>) -> Self {
        CloudflareUsage { http, config: None }
    }
}

/// GraphQL payload querying one UTC day `[day 00:00:00Z, next 00:00:00Z)`.
fn graphql_body(config: &AnalyticsConfig, day: NaiveDate) -> String {
    let next = day.checked_add_days(Days::new(1)).unwrap_or(day);
    let from = format!("{day}T00:00:00Z");
    let to = format!("{next}T00:00:00Z");
    let mut worker_filter = json!({ "datetime_geq": from, "datetime_lt": to });
    if let Some(name) = &config.worker_name {
        worker_filter["scriptName"] = json!(name);
    }
    let query = r#"
query DailyUsage($accountTag: string!, $workerFilter: AccountWorkersInvocationsAdaptiveFilter_InputObject!, $dayFilter: AccountHyperdriveQueriesAdaptiveGroupsFilter_InputObject!, $queueFilter: AccountQueuesMessageOperationsAdaptiveGroupsFilter_InputObject!) {
  viewer {
    accounts(filter: { accountTag: $accountTag }) {
      workersInvocationsAdaptive(limit: 1000, filter: $workerFilter) {
        sum { requests }
      }
      hyperdriveQueriesAdaptiveGroups(limit: 1000, filter: $dayFilter) {
        count
      }
      queuesMessageOperationsAdaptiveGroups(limit: 1000, filter: $queueFilter) {
        count
      }
    }
  }
}
"#;
    json!({
        "query": query,
        "variables": {
            "accountTag": config.account_id,
            "workerFilter": worker_filter,
            "dayFilter": { "datetime_geq": from, "datetime_lt": to },
            "queueFilter": { "datetime_geq": from, "datetime_lt": to },
        }
    })
    .to_string()
}

fn sum_path(items: Option<&Value>, extract: impl Fn(&Value) -> Option<i64>) -> Option<i64> {
    let arr = items?.as_array()?;
    let mut total: i64 = 0;
    for row in arr {
        if let Some(v) = extract(row) {
            total = total.saturating_add(v.max(0));
        }
    }
    Some(total)
}

/// Parses a Cloudflare GraphQL analytics response into `(metric, value)` pairs.
pub fn parse_response(body: &str) -> Result<Vec<(&'static str, i64)>, JobError> {
    let root: Value = serde_json::from_str(body)
        .map_err(|e| JobError(format!("cloudflare analytics json: {e}")))?;
    let account = root
        .pointer("/data/viewer/accounts/0")
        .filter(|v| !v.is_null());
    let Some(account) = account else {
        if let Some(err) = root.pointer("/errors/0/message").and_then(Value::as_str) {
            return Err(JobError(format!("cloudflare analytics: {err}")));
        }
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    if let Some(n) = sum_path(account.get("workersInvocationsAdaptive"), |r| {
        r.pointer("/sum/requests").and_then(Value::as_i64)
    }) {
        out.push(("worker_requests", n));
    }
    if let Some(n) = sum_path(account.get("hyperdriveQueriesAdaptiveGroups"), |r| {
        r.get("count").and_then(Value::as_i64)
    }) {
        out.push(("hyperdrive_queries", n));
    }
    if let Some(n) = sum_path(account.get("queuesMessageOperationsAdaptiveGroups"), |r| {
        r.get("count").and_then(Value::as_i64)
    }) {
        out.push(("queue_ops", n));
    }
    Ok(out)
}

impl UsageSource for CloudflareUsage {
    fn figures<'a>(
        &'a self,
        day: NaiveDate,
    ) -> BoxFuture<'a, Result<Vec<(&'static str, i64)>, JobError>> {
        Box::pin(async move {
            let Some(config) = &self.config else {
                return Ok(Vec::new());
            };
            let body = graphql_body(config, day);
            let headers = [
                ("authorization", format!("Bearer {}", config.api_token)),
                ("content-type", "application/json".to_string()),
            ];
            let reply = self
                .http
                .post_json(CLOUDFLARE_GRAPHQL_URL, &headers, body)
                .await
                .map_err(|e| JobError(format!("cloudflare analytics http: {e}")))?;
            if !(200..300).contains(&reply.status) {
                return Err(JobError(format!(
                    "cloudflare analytics status {}",
                    reply.status
                )));
            }
            parse_response(&reply.body)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app::mail::HttpReply;
    use std::sync::Mutex;

    struct FakeHttp {
        reply: Result<HttpReply, String>,
        calls: Mutex<Vec<String>>,
    }

    impl FakeHttp {
        fn ok(body: &str) -> Arc<Self> {
            Arc::new(FakeHttp {
                reply: Ok(HttpReply {
                    status: 200,
                    body: body.to_string(),
                    retry_after_secs: None,
                }),
                calls: Mutex::new(Vec::new()),
            })
        }
    }

    impl HttpClient for FakeHttp {
        fn post_json<'a>(
            &'a self,
            url: &'a str,
            _headers: &'a [(&'a str, String)],
            body: String,
        ) -> BoxFuture<'a, Result<HttpReply, String>> {
            self.calls.lock().unwrap().push(format!("{url}|{body}"));
            let reply = self.reply.clone();
            Box::pin(async move { reply })
        }
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    }

    #[tokio::test]
    async fn unconfigured_returns_empty_without_calling_http() {
        let http = FakeHttp::ok("{}");
        let source = CloudflareUsage::disabled(http.clone());
        assert_eq!(source.figures(day()).await.unwrap(), vec![]);
        assert!(http.calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn collects_worker_hyperdrive_and_queue_metrics() {
        let payload = json!({
            "data": {
                "viewer": {
                    "accounts": [{
                        "workersInvocationsAdaptive": [
                            { "sum": { "requests": 1200 } },
                            { "sum": { "requests": 300 } }
                        ],
                        "hyperdriveQueriesAdaptiveGroups": [
                            { "count": 4500 }
                        ],
                        "queuesMessageOperationsAdaptiveGroups": [
                            { "count": 40 },
                            { "count": 15 }
                        ]
                    }]
                }
            }
        });
        let http = FakeHttp::ok(&payload.to_string());
        let source = CloudflareUsage::new(
            http.clone(),
            Some(AnalyticsConfig {
                api_token: "tok".into(),
                account_id: "acct-1".into(),
                worker_name: Some("manbitna-staging".into()),
            }),
        );
        let figures = source.figures(day()).await.unwrap();
        assert_eq!(
            figures,
            vec![
                ("worker_requests", 1500),
                ("hyperdrive_queries", 4500),
                ("queue_ops", 55)
            ]
        );
        let call = &http.calls.lock().unwrap()[0];
        assert!(call.contains("2026-12-01T00:00:00Z"));
        assert!(call.contains("2026-12-02T00:00:00Z"));
        assert!(call.contains("manbitna-staging"));
    }

    #[test]
    fn parse_handles_graphql_error_and_partial_datasets() {
        let err =
            parse_response(r#"{"data":null,"errors":[{"message":"unauthorized"}]}"#).unwrap_err();
        assert!(err.0.contains("unauthorized"));
        let partial = parse_response(r#"{"data":{"viewer":{"accounts":[{"workersInvocationsAdaptive":[{"sum":{"requests":7}}]}]}}}"#).unwrap();
        assert_eq!(partial, vec![("worker_requests", 7)]);
    }
}
