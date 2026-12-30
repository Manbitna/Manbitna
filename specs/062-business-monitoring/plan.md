# Implementation Plan: Business monitoring on Grafana Cloud

**Feature**: `062-business-monitoring` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

## Summary

Add full-scale business monitoring exported solely from production to Grafana Cloud, supporting per-school filtering (for the single-school pilot and future multi-school growth) alongside platform-wide totals, with email alerts managed in OpenTofu.

Two frugal telemetry pipes carry everything with zero impact on web JS budgets, zero extra DB round trips on user requests, and zero personal data:

1. Real-time domain events (`ev=biz`, `lvl=info`) emitted through `crates/app/src/obs.rs` on 2xx/3xx responses and shipped via the existing Workers Logs OTLP pipe to Grafana Cloud Loki.
2. Hourly and daily SQL snapshot functions (`app.business_metrics_schools`, `app.business_metrics_hourly`, `app.business_metrics_daily`) called inside `begin_job` on the existing `*/10 * * * *` cron trigger and pushed via a vendor-replaceable `MetricsExporter` adapter (`OtlpHttpMetricsExporter`) to `${GRAFANA_OTLP_ENDPOINT}/v1/metrics`.

## Technical Context

- **Language / Runtime**: Rust (`crates/app`, `crates/db`, `crates/worker`), Cloudflare Workers (`wasm32-unknown-unknown`)
- **Database**: PostgreSQL (Neon via Hyperdrive), hand-written SQL using `query_typed` (no prepared statements)
- **IaC**: OpenTofu (`>= 1.10.0`), `grafana/grafana` provider (`~> 3.25`), under `infra/modules/grafana/` and `infra/envs/production/grafana.tf`
- **Performance Budget**: 0 extra subrequests and <0.1 ms CPU for `ev=biz`; 1 HTTP POST/hour and 1 HTTP POST/day for OTLP metrics snapshots
- **Testing**: `cargo test -p db`, `cargo test -p app`, `cargo test -p worker@0.1.0`, `cargo build --target wasm32-unknown-unknown`, `access-tests` (`request_context::`, `demo_functions::`, `business_metrics::`), `tofu validate`, dashboard JSON validation

## Constitution Check

| Principle / Section | Status | Notes |
|---|---|---|
| I. Arabic First, RTL | Pass | No user-facing school screens or strings added. |
| II. One School, One Tenant | Pass | Amended in v2.2.0 to allow operator-only anonymous aggregate metrics. No cross-school records exposed to any school. |
| III. Access Follows Verified Relationships | Pass | All three SQL functions call `app.require_platform_actor()`; member and no-context calls fail with `42501`. |
| IV. History Preserved | Pass | Read-only snapshots and append-only structured log lines. |
| V. Money Is a Ledger | Pass | Exact integer minor-unit aggregates tagged by `currency` (`schools.currency`). Tuition and teacher pay remain separate. |
| VI. Configured per School | Pass | Reads `timezone` and `currency` per school; zero hardcoded `DZD` or Algeria constants. |
| VII. Phone-First / Push | Pass | Operator-only feature; no mobile push or school inbox notices. |
| VIII. Pilot-First Simplicity | Pass | Reuses existing Grafana Cloud OTLP credentials, existing cron trigger, and existing `app::obs` pipeline. No new JS or `/ops/` UI. |
| Observability & IaC | Pass | Closed-enum `ev=biz` lines; production-only OTLP export; demo uses `NoopMetricsExporter`; dashboards and email alerts declared in OpenTofu. |

## Architecture & File Map

- **Slice 1 (`ev=biz`)**:
  - `crates/app/src/obs.rs` (`Kind::Biz`, `BizEvent`, `BizSurface`, `BizMode`, `BizRecord`, `biz()`, `Counters::biz_events()`, `Entry::biz()`, `biz_entries()`)
  - `crates/worker/src/lib.rs` (emit `biz_entries` on 2xx/3xx responses)
  - Shared mutation call sites in `crates/app/src/` (attendance/registers, cover/absences, students/imports, invitations, inbox, conversations, behaviour, activities, suggestions, presence, pupil absences, tuition, progress, voice lessons, paper sheets, operator access, pdf, mcp)
  - `specs/032-observability/contracts/log-fields.md`
- **Slice 2 (SQL snapshots, exporter, cron)**:
  - `migrations/0144_business_metrics.sql`
  - `tests/access/src/lib.rs` (`APP_CALLABLE_FUNCTIONS`: +3 entries)
  - `crates/db/src/business_metrics.rs` and `crates/db/src/lib.rs`
  - `crates/app/src/business_metrics.rs` and `crates/app/src/lib.rs`
  - `crates/worker/src/schedule.rs`, `crates/worker/src/runtime.rs`, `crates/worker/src/lib.rs`
  - `tests/access/tests/business_metrics.rs` and `tests/access/tests/main.rs`
  - `crates/app/tests/demo_logs.rs`
- **Slice 3 (OpenTofu Grafana Cloud)**:
  - `infra/modules/grafana/{versions,variables,main,outputs}.tf`
  - `infra/modules/grafana/dashboards/01..05-*.json`
  - `infra/envs/production/{versions,grafana,outputs}.tf`
  - `.github/workflows/{infra,infra-drift}.yml`
  - `infra/README.md`

## Complexity Tracking

No constitution violations. Reuses existing OpenTofu state, `*/10 * * * *` cron trigger, `HttpClient` adapter, and `GRAFANA_OTLP_*` secrets.
