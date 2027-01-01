# Feature Specification: Business monitoring on Grafana Cloud

**Feature Branch**: `business_monitoring_metrics`

**Created**: 2026-12-30

**Status**: Draft

**Input**: Full-scale business monitoring with Grafana Cloud as the single monitoring hub, school-level drilldown alongside platform-wide rollups, Grafana email alerts only, and currency-tagged exact integer ledger aggregates (`DZD` for the founding pilot).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Monitor platform and school overview in Grafana Cloud (Priority: P1)

The platform operator opens Grafana Cloud to review Manbitna as a whole or filter down to one school (during the founding pilot, a single school). Five dashboards cover executive overview, school-day operations, family and community communication, learning and finance, and reliability and capacity. Every school-level metric carries the `school` UUID and joins against `manbitna_school_info` so dropdowns show readable public slugs while supporting an `All` view for platform totals.

**Why this priority**: Without a single consolidated view by school and across the platform, the operator cannot evaluate the pilot scorecard or spot adoption gaps early.

**Independent Test**: Run the hourly and daily metrics collectors against two fixture schools, export to a test HTTP receiver, verify every metric series has valid OTLP JSON formatting, school UUIDs, `currency` labels on money metrics, and zero personal data.

**Acceptance Scenarios**:

1. **Given** an active school with students, sessions, registers, notices, progress marks, and tuition ledger entries, **When** the hourly and daily metrics jobs run, **Then** production exports valid OTLP/HTTP JSON gauges to `${GRAFANA_OTLP_ENDPOINT}/v1/metrics` containing both per-school series and platform-wide rollups.
2. **Given** two fixture schools with different currencies or calendars, **When** the operator selects one school or `All` in Grafana, **Then** counts filter accurately by `school` UUID and money totals stay separated by `currency`.
3. **Given** the founding pilot runs with one school, **When** the operator checks dashboards, **Then** the single school's lifecycle milestones, daily operations, engagement, delivery, learning, finance, and free-tier runway are all visible in one place.

---

### User Story 2 - Emit real-time domain events without latency or PII (Priority: P1)

Every committed user action across web, API, MCP, and background flows leaves a structured `ev=biz` log entry alongside the existing `ev=request` summary. These entries power live event rates, feature adoption counts, and correlation with request logs in Grafana Cloud Loki without adding subrequests or noticeable CPU time.

**Why this priority**: Periodic SQL snapshots measure state and ratios, while `ev=biz` events capture real-time action flow and surface/role breakdown with zero extra database queries.

**Independent Test**: Invoke representative mutation paths and verify `ev=biz` entries carry only closed-enum fields, `req`, `school`, `role`, `surface`, optional `mode`, and `count`, with zero marker leaks and no emissions on 4xx/5xx responses.

**Acceptance Scenarios**:

1. **Given** a successful mutation (2xx or 3xx response), **When** the Worker finishes the request, **Then** it emits one `ev=biz` JSON line per recorded domain event containing only schema-approved fixed fields.
2. **Given** a failed, refused, or invalid request (4xx or 5xx response), **When** the Worker finishes the request, **Then** zero `ev=biz` entries are emitted for that request.
3. **Given** marker values placed in form bodies, query strings, headers, and cookies, **When** requests run through the router, **Then** zero markers appear in any emitted `ev=biz` or `ev=request` line.

---

### User Story 3 - Receive proactive email alerts in Grafana Cloud (Priority: P2)

The operator does not watch dashboards continuously. High-signal email alerts notify the founder when free-tier usage approaches 70%, when email or PDF quotas turn users away, when background outbox rows get stuck, when an urgent guardian presence request goes overdue without escalation, when an active school has scheduled sessions today with zero submitted registers past midday, when 5xx errors spike, or when metrics snapshots stop arriving.

**Why this priority**: Early warnings protect school-day reliability and prevent silent free-tier exhaustion.

**Independent Test**: Validate the OpenTofu Grafana module (`infra/modules/grafana/`) declaring contact point, notification policy, and alert rule group, ensuring email is the sole notification channel and all dashboards load valid JSON.

**Acceptance Scenarios**:

1. **Given** `GRAFANA_STACK_URL`, `TOFU_GRAFANA_TOKEN`, and `GRAFANA_ALERT_EMAIL` are configured in production CI, **When** OpenTofu applies `infra/envs/production`, **Then** it provisions the Grafana folder, five dashboards, email contact point, notification policy, and alert rule group.
2. **Given** those secrets are unset, **When** OpenTofu validates or plans `infra/envs/production`, **Then** the module stays cleanly disabled with zero errors.

---

### User Story 4 - Enforce strict tenant, access, and demo isolation (Priority: P2)

Aggregate metrics never bypass database access controls and never leak outside production. Non-operator and member transactions receive SQLSTATE `42501` when attempting to call the metric SQL functions. Staging, dev, and demo builds never export metrics to Grafana Cloud.

**Why this priority**: Upholds Constitution Principle II, Principle III, and feature 010's demo isolation guarantee.

**Independent Test**: Call `app.business_metrics_schools()`, `app.business_metrics_hourly()`, and `app.business_metrics_daily()` with no context and under director, teacher, and guardian contexts (all fail with `42501`). Scan the demo build's `metrics_exporter` binding to verify it returns `NoopMetricsExporter` and references no external OTLP endpoint or secret.

**Acceptance Scenarios**:

1. **Given** a member request context or no context, **When** `manbitna_app` calls any `business_metrics_*` SQL function, **Then** PostgreSQL refuses with SQLSTATE `42501`.
2. **Given** a `begin_job` or `begin_operator_console` transaction, **When** `manbitna_app` calls the `business_metrics_*` functions, **Then** PostgreSQL returns aggregate counts with zero personal data.
3. **Given** a demo, staging, or dev Worker build, **When** scheduled jobs run, **Then** no HTTP request is sent to Grafana Cloud.

---

### Edge Cases

- No active schools in a fresh database: hourly and daily snapshot jobs return cleanly with zero samples and do not error.
- Grafana Cloud is down, slow, or returns HTTP 401/429/500: the exporter returns a typed error without logging response bodies or secrets; other scheduled jobs keep running and the Worker logs `ev=job` with `outcome=failed`.
- Request emits more than 32 `ev=biz` events in a single invocation: extra events are dropped so log lines stay bounded; the request summary is always emitted.
- A school uses a currency other than `DZD`: ledger metrics keep separate series per `currency` attribute from `schools.currency` without hardcoding `DZD` or summing across currencies.
- High school count approaching Grafana Cloud Free 10k active series limit: metrics never attach high-cardinality labels (`person_id`, `student_id`, `group_id`, `request_id`). At 1 pilot school the series count stays around ~100-150; at 20 schools it stays well below 10,000.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** The server MUST emit real-time domain events (`ev=biz`, `lvl=info`) via `app::obs` using closed-enum event names (`BizEvent`), closed-enum surface (`BizSurface`), optional closed-enum mode (`BizMode`), `school` UUID from the request context, `role` from the verified actor context, and integer `count`.
- **FR-002** `ev=biz` entries MUST be emitted only when a request completes with a 2xx or 3xx status. They MUST add zero subrequests and under 0.1 ms CPU per common request.
- **FR-003** Each request MAY record at most 32 `ev=biz` entries; excess entries are dropped without dropping `ev=request`.
- **FR-004** PostgreSQL MUST expose three `STABLE SECURITY DEFINER` functions with `SET search_path = pg_catalog, public, pg_temp`, each calling `app.require_platform_actor()`, revoked from `PUBLIC`, granted to `manbitna_app`, and listed in `APP_CALLABLE_FUNCTIONS`: `app.business_metrics_schools()`, `app.business_metrics_hourly()`, and `app.business_metrics_daily()`.
- **FR-005** `app.business_metrics_schools()` MUST return only `school_id`, `slug`, `status`, and `currency` for labeling Grafana views via `manbitna_school_info`.
- **FR-006** The hourly snapshot MUST collect: `schools_by_status`, `sessions_today_scheduled`, `registers_today_submitted`, `registers_today_in_progress`, `presence_urgent_open`, `presence_urgent_overdue`, `outbox_pending`, `outbox_stuck`, `delivery_24h`, `usage_daily_latest`, and `operator_access_active`.
- **FR-007** The daily snapshot MUST collect all seven business domains:
  1. Lifecycle and onboarding: `students_by_status`, `staff_active`, `groups_active`, `timetables_published`, `onboarding_milestone`, `invitations_by_role_status`.
  2. Engagement and adoption: `schools_active`, `active_accounts` (DAU/WAU/MAU by `client` and `role`, excluding operator access sessions).
  3. School-day operations (7d): `sessions_7d`, `registers_7d`, `attendance_marks_7d`, `attendance_marks_source_7d`, `teacher_absences_7d`, `cover_decisions_7d`, `extra_sessions_7d`, `pupil_absences_7d`, `presence_requests_7d`, `presence_answers_7d`, `paper_sheets_7d`.
  4. Family and community (7d/30d/stock): `notices_7d`, `notice_recipients_7d`, `notice_acks_7d`, `inbox_messages_7d`, `conversation_posts_7d`, `conversations_active`, `behaviour_notes_7d`, `activities_published_30d`, `activity_answers_30d`, `suggestions_open`, `suggestions_decided_30d`, `push_devices_active`, `delivery_7d`.
  5. Learning and live audio (7d): `progress_lessons_7d`, `progress_students_7d`, `progress_exercises_7d`, `progress_handins_7d`, `voice_lessons_7d`.
  6. Finance and ledger health (exact minor units, tagged by `currency`): `tuition_billed_minor`, `tuition_collected_minor`, `tuition_allocated_minor`, `tuition_unapplied_credit_minor`, `tuition_payments_30d`, `tuition_receipts_30d`, and matching `*_30d_minor` flows.
  7. Support (30d): `operator_accesses_30d`.
- **FR-008** Metric export MUST sit behind a vendor-replaceable `MetricsExporter` trait in `crates/app/src/business_metrics.rs` with an OTLP/HTTP JSON implementation targeting `${GRAFANA_OTLP_ENDPOINT}/v1/metrics`, plus `NoopMetricsExporter` and `MemoryMetricsExporter`.
- **FR-009** Every exported metric name MUST start with `manbitna_`, use exact integer `asInt` gauge data points, and attach only low-cardinality attributes (`school`, `dimension`, `currency`, `slug`, `status`, `env`). High-cardinality identifiers (`person_id`, `student_id`, `group_id`, `request_id`) are prohibited.
- **FR-010** Only production builds with `ENVIRONMENT=production` and non-empty `GRAFANA_OTLP_ENDPOINT` and `GRAFANA_OTLP_AUTHORIZATION` MAY wire `OtlpHttpMetricsExporter`. Demo builds MUST unconditionally wire `NoopMetricsExporter` and contain no reference to `OtlpHttpMetricsExporter` or `GRAFANA_OTLP_*`.
- **FR-011** Both snapshot jobs (`business_metrics.hourly` and `business_metrics.daily`) MUST run on the Worker's existing cron schedule (001 research R16) without adding a trigger of their own.
- **FR-012** Production OpenTofu (`infra/modules/grafana/` and `infra/envs/production/grafana.tf`) MUST manage the Grafana folder, five dashboards (`01-executive-overview`, `02-school-day-operations`, `03-family-and-community`, `04-learning-and-finance`, `05-reliability-and-capacity`), email-only contact point, notification policy, and alert rule group.
- **FR-013** Every Grafana dashboard MUST include a `$school` variable sourced from `label_values(manbitna_school_info, school)` supporting both a single school and `All`.
- **FR-014** Grafana alert rules MUST email the owner for: free-tier usage >= 70% or `emails_skipped > 0` or `pdf_refused > 0`; `manbitna_outbox_stuck > 0` for 20 minutes; `manbitna_presence_urgent_overdue > 0`; active school with scheduled sessions today and zero submitted registers for 3 hours; snapshot export absent for 2 hours; and 5xx error spikes from Loki `ev=request` logs.
- **FR-015** Zero school-facing notifications or mobile pushes are produced by this feature (Principle VII assessment). All monitoring views and alerts are operator-only.
- **FR-016** No new personal-data fields are collected. Under Algerian Law 18-07 (as amended by Law 25-11), anonymous aggregate counts, ratios, durations, and currency-tagged ledger totals carry no personal data identifying any natural person.
- **FR-017** OpenTofu configuration for `infra/envs/production` MUST continue to validate and plan cleanly when `grafana_stack_url` and `grafana_token` are empty or unset.
- **FR-018** `infra/README.md` MUST document the runbook for provisioning `TOFU_GRAFANA_TOKEN`, `GRAFANA_STACK_URL`, `GRAFANA_ALERT_EMAIL`, confirming datasource UIDs, and verifying the first exported metrics and test email alert.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** Every `ev=biz` event adds 0 subrequests and <0.1 ms CPU; marker-leak tests confirm 0 private markers in emitted log lines.
- **SC-002** Access tests confirm `manbitna_app` receives SQLSTATE `42501` outside operator/system contexts and succeeds inside `begin_job` and `begin_operator_console` across two fixture schools.
- **SC-003** Demo isolation tests prove the demo Worker unconditionally uses `NoopMetricsExporter`.
- **SC-004** Hourly export uses 1 HTTP subrequest/hour; daily export uses 1 HTTP subrequest/day.
- **SC-005** Active metric series remain well under Grafana Cloud Free's 10,000 series limit (under 200 series for 1 pilot school, under 3,000 series at 20 schools).
- **SC-006** All 5 Grafana dashboard JSON files parse cleanly, `infra/envs/production` passes `tofu validate`, and `tools/deploy/test-render-wrangler.py` passes.

## Assumptions

- Grafana Cloud is the sole UI surface for v1; operator console pages inside Manbitna (`/ops/`) remain unchanged until needed.
- Alerts use email only in v1 (`grafana_contact_point.owner_email`).
- The founding pilot school uses `DZD`; all finance metrics keep a `currency` label read from `schools.currency` so additional currencies work automatically without code changes.
- `grafana/grafana` OpenTofu provider manages dashboards, folder, contact point, notification policy, and alert rules in `envs/production`.
