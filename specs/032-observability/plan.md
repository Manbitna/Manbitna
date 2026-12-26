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

## Web failure monitoring (FR-034 to FR-036)

Use the existing Workers Logs store. The read-only `tools/obs/failures.sh` command uses `cf` and
`jq` like the request lookup tool. Query one Worker over a fixed time range, select numeric
`status >= 400` on request summaries and non-OK fetch invocation records, and page with
Cloudflare's event cursor. Output JSON lines with allowlisted fields and both kinds of
correlation IDs. Use Query Builder to group response counts by route, status and code. Use
`tools/obs/request.sh` or the dashboard for individual follow-up.

The runbook documents a Cloudflare threshold monitor for aggregate email alerts where the
account exposes the required dataset. Cloudflare documents configuring these monitors
through its dashboard. Keep that setup in the infrastructure runbook.

**Constitution check**. Existing operator access applies. The command carries no school
identifiers, person data, headers, raw URLs or free-text errors. This work adds no request
CPU, subrequests, ingestion, schema, user interface, push sender or dependency.

**Verification**. Exercise the CLI with fabricated Cloudflare result pages for multiple
status and runtime cases, cursor continuation and privacy markers. Validate live fields and
alert preview on staging with account access.

## Browser errors (FR-037 to FR-039)

Use the existing OpenTofu Sentry module to provision a production web project with the
same scrubbing settings. Pass its public DSN through deployment outputs. Only the
production Worker may expose a validated ingest endpoint to the base layout. Extend
the CSP connection policy to that endpoint's exact origin when configured.

Use a small first-party browser script to submit Sentry event envelopes. Use fixed
feedback codes from shared UI, problem pages, and typed error toasts. Observe error
feedback inserted by htmx or revealed on the page. Use the response reference for
response feedback and the document reference for initial feedback. Keep transport and
JavaScript issues separately identifiable. Cap events per page and keep only a bounded
in-memory queue when offline. An ordinary abort or HTTP response does not constitute a
transport failure.

**Constitution check.** The existing crash and error-reporting provider and data
categories apply. The adapter sends fixed diagnostic fields only. A sandboxed sender with an
opaque origin posts without credentials or a referrer so the school host stays private.
Sentry scrubs IP addresses. No changes to school data, roles,
localized copy, mobile screens, or request data storage. Using Sentry's envelope intake
directly avoids bundling a browser SDK or adding a Worker proxy to the request path.

**Verification.** Use intercepted envelopes and fictional markers to check the event
schema, response IDs, hidden and successful UI, offline and abort behavior, and unconfigured
pages. Confirm the application renders the script only with a valid production DSN and
check the compressed JavaScript budget.

**Complexity tracking.** The reporter puts several product pages above the 30 KB
compressed limit when served with unminified shared scripts. Pin the esbuild CLI for
deploy-time minification of the reporter, shared UI and shared forms scripts. The
development files stay readable. CI runs the existing budget against the same staged
assets used for deployment. No browser dependency or service is added.

## Refused requests (FR-040)

One middleware inside `secure` covers web pages, the API and every form, so no handler changes. It copies
the body of an unsafe request only when its declared size is within axum's 2 MiB default, hands the handler
the same bytes, and builds the entry only when the answer is 422. Error messages are read from the rendered
page (`data-kind="error"`), which covers each form's own error type at once.

**Constitution check.** Allowed by the Observability exception of 1.13.0, decided by the founder on
2026-12-24. The entry holds personal data of minors and guardians and stays in Cloudflare Workers Logs
under that service's retention.

## Grafana export (FR-041)

Cloudflare's own OTLP export: no SDK, no CPU cost in the request. `terraform_data` creates the two
destinations through the API (no provider resource in 5.27), production only; the renderer merges their
names into `observability`. Cloudflare offers no filter, so the export is whole, as FR-041 says.

## Screen replay of web errors (FR-045)

`static/js/replay.js`, injected by the reporter after `load` on pages with a signed-in user. It loads
`bundle.replay.min.js` 11.29.0 from Sentry's CDN with its integrity hash, with every default integration off,
in buffer mode (on error only). A custom transport rebuilds the envelope from approved fields, scrubs the
recording, and hands it to the reporter's sandboxed sender. Recordings are uncompressed so they can be scrubbed
and tested.

**Constitution check.** Exception of 1.15.0: the recorder is outside the 30 KB budget. Personal data of minors
on screen is masked before it leaves the device. Sentry's free plan keeps about 50 replays a month.

Server tracing stays in Grafana (FR-041); nothing new is exported to Sentry.
