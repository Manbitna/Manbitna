# Tasks: Business monitoring on Grafana Cloud

**Feature**: `062-business-monitoring` | **Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md)

## Phase 1: Governance & Spec (Setup)

- [x] T001 Amend `.specify/memory/constitution.md` to v2.2.0 (Principle II + Observability)
- [x] T002 Create `specs/062-business-monitoring/` spec, checklist, plan, data model, contracts, and tasks
- [x] T003 Update `specs/README.md` and `specs/032-observability/contracts/log-fields.md`

## Phase 2: Slice 1 — Real-time domain events (`ev=biz`) [US2]

- [x] T004 Add `Kind::Biz`, `BizEvent`, `BizSurface`, `BizMode`, `BizRecord`, `biz()`, `Counters::biz_events()`, `Entry::biz()`, and `biz_entries()` to `crates/app/src/obs.rs`
- [x] T005 Emit `biz_entries` on 2xx/3xx responses in `crates/worker/src/lib.rs`
- [x] T006 Instrument shared domain mutation paths in `crates/app/src/` with `crate::obs::biz(...)`
- [x] T007 Add unit tests in `crates/app/src/obs.rs` for serialization, isolation, 32-entry cap, and enrichment

## Phase 3: Slice 2 — SQL snapshots, exporter, and cron [US1, US4]

- [x] T008 Add `migrations/0144_business_metrics.sql` with `business_metrics_schools`, `business_metrics_hourly`, and `business_metrics_daily`
- [x] T009 Add the 3 functions to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`
- [x] T010 Create `crates/db/src/business_metrics.rs` using `query_typed` only and export in `crates/db/src/lib.rs`
- [x] T011 Create `crates/app/src/business_metrics.rs` (`MetricsExporter`, `OtlpHttpMetricsExporter`, `NoopMetricsExporter`, `MemoryMetricsExporter`, hourly/daily collectors, unit tests) and export in `crates/app/src/lib.rs`
- [x] T012 Add `Cadence::Hourly`, `business_metrics.hourly`, `business_metrics.daily`, and production-only `metrics_exporter()` in `crates/worker/src/schedule.rs`, `runtime.rs`, and `lib.rs`
- [x] T013 Add demo isolation test in `crates/app/tests/demo_logs.rs`
- [x] T014 Add `tests/access/tests/business_metrics.rs` and register `mod business_metrics;` in `tests/access/tests/main.rs`

## Phase 4: Slice 3 — OpenTofu Grafana Cloud module, alerts, and runbook [US3]

- [x] T015 Create `infra/modules/grafana/{versions,variables,main,outputs}.tf`
- [x] T016 Create 5 Grafana dashboard JSON files in `infra/modules/grafana/dashboards/`
- [x] T017 Wire Grafana provider, module, and `worker_secrets` in `infra/envs/production/{versions,grafana,outputs}.tf`
- [x] T018 Pass `TF_VAR_grafana_stack_url`, `TF_VAR_grafana_token`, and `TF_VAR_grafana_alert_email` in `.github/workflows/{infra,infra-drift}.yml`
- [x] T019 Update `infra/README.md` runbook and update/validate OpenTofu lockfile

## Phase 5: Verification

- [x] T020 Run targeted Cargo tests, `access-tests --no-run`, `test-render-wrangler.py`, dashboard JSON checks, and `tofu validate` (DB access execution and `wasm32-unknown-unknown` target build left for CI: no local Postgres running and `wasm32-unknown-unknown` target not installed locally)
