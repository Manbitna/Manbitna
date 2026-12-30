# Contract: OTLP metrics export (`/v1/metrics`)

Production pushes aggregate gauges to `${GRAFANA_OTLP_ENDPOINT}/v1/metrics` using `Content-Type: application/json` and `Authorization: ${GRAFANA_OTLP_AUTHORIZATION}` (reusing the secrets from feature 032 FR-041).

## Payload shape

Standard OpenTelemetry `ExportMetricsServiceRequest` JSON:

- `resourceMetrics[0].resource.attributes`:
  - `service.name`: `"manbitna"`
  - `deployment.environment`: `"production"` (or active environment in unit tests)
  - `service.version`: deployed git revision
- `resourceMetrics[0].scopeMetrics[0].scope.name`: `"manbitna.business_metrics"`
- `resourceMetrics[0].scopeMetrics[0].metrics[]`:
  - `name`: `"manbitna_<metric>"`
  - `gauge.dataPoints[]`:
    - `timeUnixNano`: decimal string (`timestamp_ms * 1_000_000`)
    - `asInt`: decimal string (exact 64-bit integer)
    - `attributes`: subset of `{ school, dimension, currency, slug, status }`

## Cardinality rules

- Allowed attribute keys: `school`, `dimension`, `currency`, `slug`, `status`, `env`.
- Forbidden attribute keys: `person`, `student`, `guardian`, `email`, `phone`, `name`, `group`, `session`, `request`, `req`, `path`.
- All money metrics carry `currency` (3-letter ISO code from `schools.currency`) and exact integer minor units (`*_minor`).
