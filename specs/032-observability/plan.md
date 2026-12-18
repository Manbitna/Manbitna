# Implementation Plan: Observability for the server and the apps

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-17 | **Decisions**: [research.md](research.md)

## Summary

The server gets one small logging module with a fixed field list, one summary line per request, job and
outbound send, and a test that fails when private data reaches a log. The apps get Sentry behind a thin
adapter, with scrubbing on the phone and no key in demo or debug builds. Server and app errors meet at a
request ID the app reads from the response and a client ID the app sends. The three Sentry projects are
brought under OpenTofu. Two milestones: M1 server and docs; M2 Android, iPhone and Sentry as code.
Android and iPhone ship together (017 FR-003).

## Technical Context

Rust (Workers, no new crate), Kotlin/Compose (`sentry-android-core`), Swift/SwiftUI (`sentry-cocoa` through
Swift Package Manager), OpenTofu (`jianyuan/sentry` provider). No migration, no new table, no new
JavaScript.

- `crates/app/src/obs.rs`: the `LogSink` port, the typed `Entry` builder (fixed keys, enum values, no free
  text), the JSON line writer, the repeat collapser. Native tests.
- `crates/app/src/obs/decorators.rs`: `LoggedMailer`, `LoggedPush` wrap the existing `Mailer` and push ports.
  They log channel, school, outcome and error class only.
- `crates/app/src/http.rs`: a `RequestFacts` extension (school, surface, route, deny reason, counters).
  `Problem::into_response` copies its `ProblemCode` and deny reason into the response so one place covers the
  204 refusal sites. An inner `route_layer` copies axum's `MatchedPath` into the response.
- `crates/worker/src/lib.rs`: `fetch` emits the summary after the deadline race. It replaces the ad hoc
  `console_*` lines. `db_trace.rs` gains a statement counter and an HTTP subrequest counter.
- `crates/worker/src/{queue,consumer,schedule,push,events}.rs`: job entries with kind, school, attempt,
  duration, outcome.
- `crates/app/src/demo/`: `DemoLog`, the demo build's own sink (memory ring plus console). Test
  `crates/app/tests/demo_logs.rs` next to `demo_mailbox.rs`.
- `crates/app/tests/log_privacy.rs`: sends marker values through web, API, queue and send paths and fails
  if any appears in the captured lines.
- Android `app/.../obs/` (`Telemetry` interface, `SentryTelemetry`, `NoTelemetry`, scrubber),
  `ManbitnaApi.kt` header and breadcrumb hook, `ManbitnaApp.kt` init, `app/build.gradle.kts`.
- iPhone `Manbitna/App/Telemetry/` (same shape), `APIClient.swift`, `ManbitnaApp.swift`,
  `Config/*.xcconfig`, `PrivacyInfo.xcprivacy`, `ios/scripts/upload-symbols.sh`.
- `infra/modules/sentry/`: team, three projects (imported), issue alert, DSN outputs written to GitHub
  Actions secrets by the existing GitHub module.
- `tools/tokens` parity: no new screens, so no new rows.

The summary line is built from counters already in memory and written once: no subrequest, one `console_log`
call. Expected cost is far under 0.5 ms (R4). Contracts: [log-fields.md](contracts/log-fields.md),
[correlation.md](contracts/correlation.md). Entities: [data-model.md](data-model.md).

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | No new user-facing screen. One new privacy-notice paragraph goes in the Fluent catalog (FR-018). |
| II One tenant | School ID is read from the request context only (FR-002). No log query crosses schools. Cloudflare logs stay readable by the owner only. |
| III Access | Denials are logged with their reason class, never with the protected data. No new access path. |
| IV History | Logs are not records of the school. The audit table is untouched and keeps the server request ID. |
| V Money | Not touched. |
| VI Per school | Not touched. |
| VII Phone-first | Reporting never blocks a screen (FR-016). Size and start-up checked in M2. |
| VIII Simplicity | No `tracing` crate, no exporter, no log shipper, no tracing SDK in the apps. One module per platform. |
| Data protection | Marker-value tests on server and apps. Sentry's US region and Law 18-07 recorded as an open gate (R10). |
| Cost and vendors | Sentry Developer plan is free. It sits behind an adapter on each platform. A **new vendor**: add it to the constitution's vendor list with `/speckit-constitution` (task T001). |
| Infrastructure as code | Sentry team, projects, alerts and keys move under OpenTofu (R9). The three projects were first made with the CLI on 2026-12-17; they are imported, not recreated. |
| Parity | Android and iPhone in the same change; same events, same scrubbing, same tests. |
| Free limits | 10 ms CPU and 50 subrequests unchanged. Log volume estimated at 52% of the free allowance at the free request ceiling (R5). |

**Gate**: passes with two follow-ups, T001 (constitution) and T023 (import of the manually made projects).
Post-design re-check: no violation.

## Spec amendments made by this plan

Done in `spec.md` in the same change: FR-001 (wall time on the Worker, CPU from Cloudflare's invocation
record), FR-003 (refusals are logged; allowed checks are shown by the summary outcome), FR-004 (the server
keeps its own request ID, because it is stored in the audit trail; the client ID is logged next to it),
FR-013 and FR-018 (no person identifier; the SDK's random per-install ID; no opt-out switch in v1), US5
scenario 2 (the owner is warned through 001's existing usage thresholds).

## Milestones

1. **M1 server**: `obs.rs`, request summary, deny reasons, job and send entries, demo sink, privacy test,
   `infra/README.md` runbook (how to search, field list, what is never logged). Exit: SC-001, SC-003 (server
   half), SC-004, SC-005 on staging.
2. **M2 apps and Sentry**: OpenTofu module and import, both apps, scrubbers and their marker tests,
   request-ID correlation, symbol upload, alert rule. Exit: SC-002, SC-003 (app half), SC-006, SC-007.

## Open items kept for later

- Sentry data region (US today). Decide with the Law 18-07 review before any real school installs.
- Org quota: the Sentry organisation also holds other products. The Developer plan quota is per
  organisation, so their errors count too (R10).
- iOS symbol upload and Android mapping upload are wired but only run when a release pipeline exists
  (distribution spec). Proven locally against the staging project.
