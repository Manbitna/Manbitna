//! Aggregate business metrics collection and vendor-replaceable OTLP export (feature 062).
//!
//! Only production exports to Grafana Cloud (`${GRAFANA_OTLP_ENDPOINT}/v1/metrics`). Demo, staging,
//! and dev builds wire [`NoopMetricsExporter`]. Metrics contain counts, ratios, durations, and
//! currency-tagged exact integer minor-unit ledger totals. High-cardinality or personal identifiers
//! are never emitted.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use db::business_metrics::{self, MetricRow, SchoolInfoRow};
use db::context::{active_school_ids, begin_job};
use serde_json::{Value, json};

use crate::http::{BoxFuture, Db, uuid_v7};
use crate::jobs::JobError;
use crate::mail::HttpClient;

/// Error returned when exporting a metrics batch fails. Holds no response body or secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetricsExportError {
    Unconfigured,
    Transport,
    Rejected { status: u16 },
}

impl std::fmt::Display for MetricsExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetricsExportError::Unconfigured => write!(f, "metrics exporter unconfigured"),
            MetricsExportError::Transport => write!(f, "metrics export transport error"),
            MetricsExportError::Rejected { status } => {
                write!(f, "metrics export rejected with status {status}")
            }
        }
    }
}

impl std::error::Error for MetricsExportError {}

/// One gauge sample with low-cardinality attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetricSample {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub value: i64,
}

/// One timestamped collection of gauge samples.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetricBatch {
    pub timestamp_ms: u64,
    pub environment: &'static str,
    pub revision: String,
    pub samples: Vec<MetricSample>,
}

/// Vendor-replaceable port for shipping aggregate business metrics.
pub trait MetricsExporter: Send + Sync {
    fn export<'a>(&'a self, batch: &'a MetricBatch) -> BoxFuture<'a, Result<(), MetricsExportError>>;
}

/// Discards exported metrics. Wired by demo, staging, and dev builds.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopMetricsExporter;

impl MetricsExporter for NoopMetricsExporter {
    fn export<'a>(&'a self, _batch: &'a MetricBatch) -> BoxFuture<'a, Result<(), MetricsExportError>> {
        Box::pin(async { Ok(()) })
    }
}

/// Captures exported batches in memory for tests.
#[derive(Clone, Debug, Default)]
pub struct MemoryMetricsExporter(Arc<Mutex<Vec<MetricBatch>>>);

impl MemoryMetricsExporter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn batches(&self) -> Vec<MetricBatch> {
        self.0.lock().map(|b| b.clone()).unwrap_or_default()
    }
}

impl MetricsExporter for MemoryMetricsExporter {
    fn export<'a>(&'a self, batch: &'a MetricBatch) -> BoxFuture<'a, Result<(), MetricsExportError>> {
        if let Ok(mut guard) = self.0.lock() {
            guard.push(batch.clone());
        }
        Box::pin(async { Ok(()) })
    }
}

/// Pushes OTLP/HTTP JSON `ExportMetricsServiceRequest` payloads to `${endpoint}/v1/metrics`.
pub struct OtlpHttpMetricsExporter {
    http: Arc<dyn HttpClient>,
    url: String,
    authorization: String,
}

impl OtlpHttpMetricsExporter {
    pub fn new(http: Arc<dyn HttpClient>, endpoint: String, authorization: String) -> Self {
        let base = endpoint.trim().trim_end_matches('/');
        let url = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/v1/metrics")
        };
        OtlpHttpMetricsExporter {
            http,
            url,
            authorization: authorization.trim().to_owned(),
        }
    }
}

/// Encodes a [`MetricBatch`] into standard OpenTelemetry OTLP/HTTP JSON.
pub fn encode_otlp_json(batch: &MetricBatch) -> Value {
    let time_unix_nano = (u128::from(batch.timestamp_ms) * 1_000_000).to_string();
    let mut grouped: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for sample in &batch.samples {
        let attributes: Vec<Value> = sample
            .attributes
            .iter()
            .map(|(k, v)| {
                json!({
                    "key": k,
                    "value": { "stringValue": v }
                })
            })
            .collect();
        grouped.entry(sample.name.as_str()).or_default().push(json!({
            "timeUnixNano": time_unix_nano,
            "asInt": sample.value.to_string(),
            "attributes": attributes
        }));
    }
    let metrics: Vec<Value> = grouped
        .into_iter()
        .map(|(name, data_points)| {
            json!({
                "name": name,
                "gauge": { "dataPoints": data_points }
            })
        })
        .collect();
    json!({
        "resourceMetrics": [{
            "resource": {
                "attributes": [
                    { "key": "service.name", "value": { "stringValue": "manbitna" } },
                    { "key": "deployment.environment", "value": { "stringValue": batch.environment } },
                    { "key": "service.version", "value": { "stringValue": batch.revision } }
                ]
            },
            "scopeMetrics": [{
                "scope": { "name": "manbitna.business_metrics" },
                "metrics": metrics
            }]
        }]
    })
}

impl MetricsExporter for OtlpHttpMetricsExporter {
    fn export<'a>(&'a self, batch: &'a MetricBatch) -> BoxFuture<'a, Result<(), MetricsExportError>> {
        Box::pin(async move {
            if self.url.is_empty() || self.authorization.is_empty() {
                return Err(MetricsExportError::Unconfigured);
            }
            if batch.samples.is_empty() {
                return Ok(());
            }
            let body = encode_otlp_json(batch).to_string();
            let headers = [
                ("authorization", self.authorization.clone()),
                ("content-type", "application/json".to_string()),
            ];
            let reply = self
                .http
                .post_json(&self.url, &headers, body)
                .await
                .map_err(|_| MetricsExportError::Transport)?;
            if !(200..300).contains(&reply.status) {
                return Err(MetricsExportError::Rejected { status: reply.status });
            }
            Ok(())
        })
    }
}

/// Converts raw database rows into `manbitna_*` samples plus `manbitna_school_info`.
pub fn build_batch(
    schools: &[SchoolInfoRow],
    rows: &[MetricRow],
    environment: &'static str,
    revision: &str,
    timestamp_ms: u64,
) -> MetricBatch {
    let mut samples = Vec::with_capacity(schools.len() + rows.len());
    for school in schools {
        samples.push(MetricSample {
            name: "manbitna_school_info".to_owned(),
            attributes: vec![
                ("school".to_owned(), school.school_id.to_string()),
                ("slug".to_owned(), school.slug.clone()),
                ("status".to_owned(), school.status.clone()),
                ("currency".to_owned(), school.currency.clone()),
            ],
            value: 1,
        });
    }
    for row in rows {
        let mut attributes = Vec::with_capacity(3);
        if let Some(school_id) = row.school_id {
            attributes.push(("school".to_owned(), school_id.to_string()));
        }
        if let Some(dim) = &row.dimension {
            if row.metric.ends_with("_minor") {
                attributes.push(("currency".to_owned(), dim.clone()));
            } else {
                attributes.push(("dimension".to_owned(), dim.clone()));
            }
        }
        samples.push(MetricSample {
            name: format!("manbitna_{}", row.metric),
            attributes,
            value: row.value,
        });
    }
    MetricBatch {
        timestamp_ms,
        environment,
        revision: revision.to_owned(),
        samples,
    }
}

/// Collects and exports the hourly operational snapshot. Returns exported sample count.
pub async fn collect_and_export_hourly(
    db: &Db,
    exporter: &dyn MetricsExporter,
    environment: &'static str,
    revision: &str,
    now_ms: u64,
) -> Result<usize, JobError> {
    collect_and_export(db, exporter, environment, revision, now_ms, false).await
}

/// Collects and exports the daily business snapshot. Returns exported sample count.
pub async fn collect_and_export_daily(
    db: &Db,
    exporter: &dyn MetricsExporter,
    environment: &'static str,
    revision: &str,
    now_ms: u64,
) -> Result<usize, JobError> {
    collect_and_export(db, exporter, environment, revision, now_ms, true).await
}

async fn collect_and_export(
    db: &Db,
    exporter: &dyn MetricsExporter,
    environment: &'static str,
    revision: &str,
    now_ms: u64,
    daily: bool,
) -> Result<usize, JobError> {
    let mut conn = db.lease().await?;
    let Some(first_school) = active_school_ids(&*conn).await?.into_iter().next() else {
        return Ok(0);
    };
    let job = begin_job(&mut conn, first_school, uuid_v7(now_ms)).await?;
    job.tx.query_typed("SET TRANSACTION READ ONLY", &[]).await.map_err(db::Error::from)?;
    let schools = business_metrics::schools(&job.tx).await?;
    let rows = if daily {
        business_metrics::daily(&job.tx).await?
    } else {
        business_metrics::hourly(&job.tx).await?
    };
    job.commit().await?;
    let batch = build_batch(&schools, &rows, environment, revision, now_ms);
    let count = batch.samples.len();
    exporter
        .export(&batch)
        .await
        .map_err(|e| JobError(e.to_string()))?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::HttpReply;
    use uuid::Uuid;

    struct FakeHttp {
        reply: Result<HttpReply, String>,
        calls: Mutex<Vec<(String, String)>>,
    }

    impl FakeHttp {
        fn status(status: u16) -> Arc<Self> {
            Arc::new(FakeHttp {
                reply: Ok(HttpReply {
                    status,
                    body: String::new(),
                    retry_after_secs: None,
                }),
                calls: Mutex::new(Vec::new()),
            })
        }

        fn fail() -> Arc<Self> {
            Arc::new(FakeHttp {
                reply: Err("network down".into()),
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
            self.calls.lock().unwrap().push((url.to_owned(), body));
            let reply = self.reply.clone();
            Box::pin(async move { reply })
        }
    }

    #[test]
    fn encodes_otlp_json_with_currency_and_school_info() {
        let school = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001);
        let batch = build_batch(
            &[SchoolInfoRow {
                school_id: school,
                slug: "alnour".into(),
                status: "active".into(),
                currency: "DZD".into(),
            }],
            &[
                MetricRow {
                    metric: "schools_by_status".into(),
                    school_id: None,
                    dimension: Some("active".into()),
                    value: 1,
                },
                MetricRow {
                    metric: "tuition_collected_minor".into(),
                    school_id: Some(school),
                    dimension: Some("DZD".into()),
                    value: 250_000,
                },
            ],
            "production",
            "abc1234",
            1_700_000_000_000,
        );
        let payload = encode_otlp_json(&batch);
        let text = payload.to_string();
        assert!(payload.pointer("/resourceMetrics/0/resource/attributes/0/value/stringValue").unwrap() == "manbitna");
        let metrics = payload.pointer("/resourceMetrics/0/scopeMetrics/0/metrics").unwrap().as_array().unwrap();
        assert_eq!(metrics.len(), 3);
        assert!(text.contains("\"manbitna_school_info\""));
        assert!(text.contains("\"manbitna_tuition_collected_minor\""));
        assert!(text.contains("\"currency\""));
        assert!(text.contains("\"DZD\""));
        assert!(text.contains("\"asInt\":\"250000\""));
        assert!(text.contains("\"timeUnixNano\":\"1700000000000000000\""));
        for forbidden in ["email", "phone", "guardian", "person_id", "student_id", "marker"] {
            assert!(!text.contains(forbidden), "unexpected key {forbidden}");
        }
    }

    #[tokio::test]
    async fn otlp_exporter_handles_success_rejection_transport_and_empty_endpoint() {
        let batch = MetricBatch {
            timestamp_ms: 1000,
            environment: "production",
            revision: "abc1234".into(),
            samples: vec![MetricSample {
                name: "manbitna_schools_by_status".into(),
                attributes: vec![("dimension".into(), "active".into())],
                value: 1,
            }],
        };

        let ok_http = FakeHttp::status(200);
        let ok = OtlpHttpMetricsExporter::new(ok_http.clone(), "https://otlp.example/otlp/".into(), "Basic x".into());
        assert!(ok.export(&batch).await.is_ok());
        assert_eq!(ok_http.calls.lock().unwrap()[0].0, "https://otlp.example/otlp/v1/metrics");

        let denied = OtlpHttpMetricsExporter::new(FakeHttp::status(401), "https://otlp.example/otlp".into(), "Basic x".into());
        assert_eq!(denied.export(&batch).await, Err(MetricsExportError::Rejected { status: 401 }));

        let down = OtlpHttpMetricsExporter::new(FakeHttp::fail(), "https://otlp.example/otlp".into(), "Basic x".into());
        assert_eq!(down.export(&batch).await, Err(MetricsExportError::Transport));

        let empty = OtlpHttpMetricsExporter::new(FakeHttp::status(200), "".into(), "".into());
        assert_eq!(empty.export(&batch).await, Err(MetricsExportError::Unconfigured));
    }
}
