# Tasks: Observability for the server and the apps

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/log-fields.md](contracts/log-fields.md), [contracts/correlation.md](contracts/correlation.md), [quickstart.md](quickstart.md)

Tests are included: the constitution asks for them wherever private data could leak, and FR-006, FR-013 and
FR-017 each name a failing test. M1 is Phases 1 to 4 and the server half of Phase 7; M2 is Phases 5, 6 and
the app halves of Phase 7. Android and iPhone tasks come in pairs and land in the same change (017 FR-003).

## Phase 1: Setup

- [X] T001 Amend `.specify/memory/constitution.md` with `/speckit-constitution`: add Sentry (free Developer plan, behind an adapter on each platform) to the accepted vendors and name observability as a technology constraint (plan: Constitution Check)
- [X] T002 Set the 032 row of `specs/README.md` to in progress

## Phase 2: Foundational (blocks US1, US2 and US4)

- [X] T003 [P] `crates/app/src/obs.rs` and `mod obs;` in `crates/app/src/lib.rs`: the `LogSink` port, the typed `Entry` builder with the fixed keys of `contracts/log-fields.md` (enums and UUIDs only, no free-text field), `ErrorClass`, the JSON line writer, level filter and the repeat collapser (`n`), and `mod decorators;` for T019. Native unit tests: key set is exactly the contract's, a collapse of three equal entries gives `n=3`, `debug` is dropped at `info`
- [X] T004 [P] `crates/worker/src/obs.rs`: `ConsoleSink` calling `console_log!` or `console_error!` once per entry; reads `LOG_LEVEL` (default `info`), `ENVIRONMENT` and `GIT_REVISION` from bindings in `crates/worker/src/runtime.rs`; a sink failure is swallowed (FR-007, R1)
- [X] T005 [P] `crates/app/src/demo/log.rs` (`DemoLog`: bounded memory ring plus console, which is Cloudflare's own log store and not external) and `crates/app/tests/demo_logs.rs`: a demo build wires `DemoLog` and never `ConsoleSink`, next to `demo_mailbox.rs` (FR-009)
- [X] T006 `RequestFacts` request extension (school, route, deny reason, counters) and the sink handle in `crates/app/src/http.rs`; `school` is written only by the context extractors in `crates/app/src/auth.rs` and `account.rs`, never from a path or body (FR-002)
- [X] T007 [P] Statement and database-wait counters in `crates/worker/src/db_trace.rs`, counted at each backend ReadyForQuery; unit tests with the existing fragmented-frame fixtures (FR-001)
- [X] T008 [P] Subrequest counter on the outbound HTTP adapter, queue sends and Durable Object calls in `crates/worker/src/adapters.rs`, `queue.rs` and `live.rs` (FR-001)
- [X] T009 Render `ENVIRONMENT`, `GIT_REVISION` and `LOG_LEVEL` into `wrangler.jsonc` in `tools/deploy/render-wrangler.sh` and expose `log_level` per environment in `infra/modules/cloudflare/variables.tf` and `outputs.tf`, so debug is a setting, not a code change (FR-007)

## Phase 3: US1 — Find why one request failed (P1)

**Test**: fail a request on staging, search its `X-Request-ID`, read one summary line with route template, outcome and reason.

- [X] T010 [US1] `Problem::into_response` in `crates/app/src/http.rs` puts its `ProblemCode` and optional `DenyReason` on the response extensions; the sites that turn a `domain::policy::Decision` deny into `Forbidden` or `NotFound` pass the `Action` as `check` and the `DenyReason` as `deny` (R7, FR-003)
- [X] T011 [US1] Inner `route_layer` in `crates/app/src/lib.rs` copying axum's `MatchedPath` into the response extensions; unmatched logs `unmatched` (R3)
- [X] T012 [US1] `fetch` in `crates/worker/src/lib.rs` emits the `ev=request` summary after the deadline race for every result, including timeouts and connection failures; every `console_*` call in `crates/worker/src` and `crates/app/src` moves to the sink: the staff-save, internal-cause and `db_wait` lines (with `req` and `school` added in `db_trace.rs` `log`), the binding-missing lines in `fetch_inner` (database, timetable queue, events queue, services, demo startup guard) as `ev=error` with `ErrorClass` `binding_missing`, and the ones in `live.rs`, `push.rs` and `runtime.rs` (FR-001, FR-002)
- [X] T013 [US1] A throwing or failing sink never changes a response: test in `crates/app/tests/request_summary.rs` with a sink that errors (spec edge case)
- [X] T014 [US1] `crates/app/tests/request_summary.rs`: field set and types match `contracts/log-fields.md`; a path holding a UUID logs its template; outcome classes for ok, refused, invalid, failed and timed out; refusal carries `code`, `check` and `deny`
- [X] T015 [US1] `crates/app/tests/log_privacy.rs`: marker values placed in web form fields, API bodies, query strings, headers and cookies never appear in any captured line (FR-006, SC-003)
- [X] T016 [US1] `crates/app/tests/no_raw_console.rs`: fails when `console_log!`, `console_error!` or `println!` appears in `crates/app/src` or `crates/worker/src` outside the sink modules, and when any template or route under `crates/app/src/web` imports `obs` log data (FR-010)
- [X] T017 [US1] `infra/README.md`: replace the "Worker traces" search paragraph with the field list link, how to search by `req` or `creq`, levels and how to turn `debug` on per environment (R1)

## Phase 4: US2 — See what the server does outside requests (P1)

**Test**: run an import, a cron tick and an outbound send in the demo build; force one failure each; read the lines.

- [X] T018 [US2] Job entries (kind, school, attempt from the message's delivery count, `ms`, outcome, class) in `crates/worker/src/queue.rs`, `consumer.rs`, `events.rs` and `schedule.rs`, and for import chunks in `crates/app/src/imports.rs` (start, complete, fail), replacing their `console_*` lines; the cron table logs each job's result line as a count, never a name (FR-005)
- [X] T019 [P] [US2] `LoggedMailer` decorator in `crates/app/src/obs/decorators.rs`, wired around the real and the demo `Mailer` in `crates/worker/src/runtime.rs`; logs channel, school, outcome and `ErrorClass` from `MailError` only (FR-005, R8)
- [X] T020 [P] [US2] `LoggedPush` for web push, FCM and APNs in `crates/worker/src/push.rs` and `crates/app/src/inbox/delivery.rs`; never the token or endpoint
- [X] T021 [US2] `crates/app/tests/job_send_logs.rs`: a materialise job, an import chunk, a failing send and a retry produce the right `ev=job` and `ev=send` lines; a marker address and a marker subject never appear; extend `log_privacy.rs` with the queue and send paths (FR-006)
- [X] T022 [US2] Demo check in `crates/app/tests/demo_logs.rs`: demo sends and jobs land in `DemoLog` only

## Phase 5: US3 — Know when an app crashes (P1)

**Test**: staging build of each app, force a crash and a handled error, both appear grouped in Sentry with release and platform, no private data.

- [ ] T023 [US3] `infra/modules/sentry/`: `jianyuan/sentry` provider, team `manbitna`, projects `manbitna-android`, `manbitna-ios` and `manbitna-server` with `import` blocks for the three created by CLI on 2026-12-17, DSN outputs; wire into the environment stacks under `infra/` and add the provider token to the bootstrap list in `infra/README.md` (R9, FR-021)
- [ ] T024 [US3] Create an organisation token scoped to release and debug-file upload with the Sentry provider, and write it as `SENTRY_AUTH_TOKEN` together with `SENTRY_DSN_ANDROID` and `SENTRY_DSN_IOS` into GitHub Actions secrets through the existing GitHub module in `infra/` (the provider token itself stays a bootstrap secret, T023); `manbitna-server` is removed in the same apply unless R11 changed (FR-017, FR-021)
- [X] T025 [P] [US3] Android: `Telemetry` interface, `NoTelemetry`, `SentryTelemetry` and the scrubber in `android/app/src/main/java/com/manbitna/app/obs/`; add `sentry-android-core` and the Gradle plugin to `android/gradle/libs.versions.toml` and `android/app/build.gradle.kts`; `manbitnaSentryDsn` empty by default (set only by the release job or by hand for a staging check) and ignored by the demo build type; automatic interaction, network, screenshot, view-hierarchy and tracing features off; ANR detection and session tracking left on; release set to `com.manbitna.app@<version>+<build>` (FR-011, FR-015); `beforeSend` and `beforeBreadcrumb` follow `data-model.md` "App report" and "Scrubber lists" (FR-011, FR-013, FR-017, R12, R15)
- [X] T026 [P] [US3] iPhone: `Telemetry` protocol, `NoTelemetry`, `SentryTelemetry` and the scrubber in `ios/Manbitna/App/Telemetry/`; add `sentry-cocoa` through Swift Package Manager; `MANBITNA_SENTRY_DSN` empty by default in `ios/Config/Base.xcconfig`, set by the release job or by git-ignored `Local.xcconfig`, and forced empty in `Demo.xcconfig`; same features off; app-hang detection and session tracking on; same release string; `ios/Manbitna/Config/PrivacyInfo.xcprivacy` declares crash data not linked to identity; same lists as T025 (FR-011, FR-013, FR-017, R13, R15)
- [X] T027 [US3] Android: start in `ManbitnaApp.kt`; breadcrumbs for each navigation destination change and for the write actions in a named list (register save, send, decide, import apply), capped at 50; API-call breadcrumbs (route template, status) and handled-error capture from the one Ktor client in `android/api/src/main/kotlin/com/manbitna/api/ManbitnaApi.kt`; tags `school` and `role`; clear scope on sign-out and school switch in `auth/SessionStore` flow (FR-011, FR-012, edge case)
- [X] T028 [US3] iPhone: start in `ManbitnaApp.swift`; same breadcrumbs (destination changes from the `Navigation/` router, the same named write actions, cap 50) from `APIClient.swift` and `AppModel.swift`; same tags; clear scope on sign-out and school switch (FR-011, FR-012, edge case)
- [X] T029 [P] [US3] Android tests in `android/app/src/test/`: `TelemetryScrubTest` (marker in exception message, breadcrumb data, URL and user block are gone), `DemoTelemetryTest` (the demo type has an empty DSN even when the property is passed, and a build with an empty DSN resolves to `NoTelemetry`), and a release-string and scope-cleared-on-sign-out assertion (FR-013, FR-017)
- [X] T030 [P] [US3] iPhone tests in `ios/ManbitnaTests/`: `TelemetryScrubTests` and `DemoTelemetryTests`, same cases (FR-013, FR-017)
- [X] T031 [US3] Test-crash and test-error actions in the debug-only source set of each app (`android/app/src/debug/`, an `#if DEBUG` hidden row in `ios/Manbitna/Pages/`), so a debug build run with the staging DSN can prove SC-002
- [ ] T032 [US3] Symbols: Sentry Gradle plugin mapping upload when `SENTRY_AUTH_TOKEN` is set in `android/app/build.gradle.kts`; `ios/scripts/upload-symbols.sh` running `sentry-cli debug-files upload` on the archive's dSYMs; both proved locally against the staging project (FR-020, R16)
- [ ] T033 [US3] Privacy notice paragraph (Arabic first, then other catalogs) under `crates/i18n` or `locales/`, wherever the existing privacy text lives; say what is sent and that it holds no personal details (FR-018)
- [ ] T034 [US3] Size and start-up: release size delta per app and home-screen time on the reference phones, recorded in `specs/032-observability/checklists/validation.md`; each stays under 15 MB and 2 seconds (FR-016)

## Phase 6: US4 — Connect an app error to the server (P2)

**Test**: force a server error from each app, copy the IDs from the Sentry issue, find the one request entry.

- [ ] T035 [US4] `secure` in `crates/app/src/http.rs` parses `X-Client-Request-ID` as a UUID and records `creq`; invalid, missing or oversized is ignored; it never replaces `X-Request-ID` and is never stored in the audit table. Tests in `crates/app/tests/http.rs` (FR-004, R6)
- [ ] T036 [US4] Tests in `crates/app/tests/http.rs` that `X-Request-ID` is on API success, API refusal, 404, timeout and database-unavailable responses (FR-004)
- [X] T037 [P] [US4] Android: send `X-Client-Request-ID` on every call in `ManbitnaApi.kt`; `ProblemException` in `android/api/.../ProblemException.kt` carries the response `X-Request-ID`; `SentryTelemetry` tags `request_id` and `client_request_id` on captured errors; unit test (FR-014)
- [X] T038 [P] [US4] iPhone: same in `ios/Manbitna/App/APIClient.swift` and `APIProblem`; unit test (FR-014)

## Phase 7: US5 — Be told when it matters (P2)

**Test**: ship a new crash type to staging, exactly one email arrives; a repeat within a day sends none.

- [ ] T039 [US5] OpenTofu issue alert per app project in `infra/modules/sentry/`: first-seen issue in a release, email to the owner, at most once per day per issue (FR-019)
- [ ] T040 [US5] `crates/app/src/jobs.rs` (or where 001's usage thresholds live): confirm the owner warning fires near the free request ceiling; add a test if none covers it (US5 scenario 2, R5)
- [ ] T041 [US5] Validate with a new crash type in staging and record the result in `specs/032-observability/checklists/validation.md` (SC-007)

## Phase 8: Polish and cross-cutting

- [ ] T042 [P] Add the logging rule to `AGENTS.md` non-negotiables: server logs use `obs::Entry` only; app telemetry goes through `Telemetry`; no free text in either
- [ ] T043 Update `infra/README.md` with the Sentry section: projects, who gets alerts, quota is shared with other products in the organisation, US region and the Law 18-07 gate (R10)
- [ ] T044 Measure SC-001, SC-004, SC-005, SC-006 on staging and fill `specs/032-observability/checklists/validation.md`
- [ ] T045 Run `cargo fmt`, `cargo clippy`, `cargo test` for the workspace, the Android unit tests, `ios/scripts/lint.sh`, `cargo run -p tokens -- parity` and `tofu fmt -check` under `infra/`
- [ ] T046 Run `/speckit-analyze` on 032 and set the README row to Built

## Phase 9: Evidence gaps found in production (FR-024 to FR-028)

**Test**: force each failure in `crates/app/tests/request_summary.rs` and `crates/worker/src/db_trace.rs` tests; read one summary line and one `db_wait` line.

- [X] T047 Amend `specs/032-observability/contracts/log-fields.md`: `route` holds on every response; `ev=request`, `ev=db_wait` and `ev=error` gain `sqlstate` (five characters, `0-9A-Z`) and `fault` (`server_error`, `peer_closed`, `socket_read`, `socket_write`, `connect`) (FR-024, FR-025)
- [X] T048 `RequestFacts` in `crates/app/src/obs.rs` holds the route template; `route_template` in `crates/app/src/http.rs` sets it before the handler runs; `request_summary_denied` falls back to it when the response carries none (FR-024)
- [X] T049 `SqlState` and `Fault` types and `Entry::db_failure` in `crates/app/src/obs.rs`; `SqlState::parse` accepts only five characters of `0-9A-Z` (FR-025, FR-006)
- [X] T050 `crates/worker/src/db_trace.rs`: record the SQLSTATE of the first server error, a peer close (end of stream mid-request), a socket read or write error and a connect failure; `wait_entry` and `DbTrace::failure` expose them; `crates/worker/src/runtime.rs` reports the connect failure (FR-025)
- [X] T051 `crates/worker/src/lib.rs`: put the failure on the summary and on the `database_error`, `connection_failure` and `deadline` entries (FR-025, FR-027)
- [X] T052 `tools/deploy/render-wrangler.sh`: default `GIT_REVISION` to the checked-out commit; `.github/workflows/deploy.yml` passes `github.sha`; extend `tools/deploy/test-render-wrangler.py` (FR-026)
- [X] T053 Tests: `crates/app/tests/request_summary.rs` (route kept when the response is replaced), `crates/worker/src/db_trace.rs` unit tests (SQLSTATE class 08, 57P01, 23514 and 42P01, peer close, write error), `crates/app/tests/log_privacy.rs` (a marker in an error message never reaches `sqlstate`) (SC-008, FR-006)
- [X] T054 `infra/README.md`: the `cf observability telemetry query` recipe for a ray ID or request ID, and a table of faults and SQLSTATE classes (FR-028)

## Phase 10: Business steps inside a request (FR-029 to FR-032)

**Test**: `crates/app/tests/request_summary.rs` and `crates/worker/src/db_trace.rs` tests; turn `log_level = "debug"` on in a dev run and read the steps of one write request.

- [X] T055 Amend `specs/032-observability/contracts/log-fields.md` with `ev=step` (FR-029 to FR-032)
- [X] T056 `crates/app/src/obs.rs`: `Kind::Step`, `Entry::step`, `Entry::access`, `Entry::write`, `Logger::enabled`; `Counters` records every policy decision through `decided`, bounded and counted by question (FR-029, FR-030, FR-032)
- [X] T057 `crates/worker/src/db_trace.rs`: classify each statement's verb and table from its template, match each `CommandComplete` to its statement in send order, and expose `DbTrace::writes` (FR-031, FR-032)
- [X] T058 `crates/worker/src/lib.rs`: emit the steps before the summary when the level is `debug` (FR-029)
- [X] T059 Tests: write classification (upsert, row lock, quoted and schema-qualified names), row counts from the tag, pipelined batch and error skipping, step lines at `info` and `debug`, access counting (SC-009)
- [X] T060 `infra/README.md`: what the steps are and how to turn them on and off (FR-029)

## Phase 11: Web failure monitoring (FR-034 to FR-036)

- [X] T061 Add a fixture test for the Cloudflare filter, result pagination, safe fields and runtime failure correlation (SC-010).
- [X] T062 Implement the paginated, environment-scoped failure list in `tools/obs/failures.sh` and support full Ray IDs in `tools/obs/request.sh` (FR-034, FR-035).
- [X] T063 Document dashboard queries, counting recurring failures, report lookup and aggregate email monitor setup in `infra/README.md` (FR-035, FR-036).
- [ ] T064 Validate the list, individual lookups and monitor preview with staging telemetry as described in `quickstart.md` (SC-010).

## Phase 12: Browser errors (FR-037 to FR-039)

- [X] T065 Add the browser envelope adapter, global failure listeners and fixture tests for bounded private delivery (FR-038, FR-039, SC-011).
- [X] T066 Wire shared error feedback, problem pages and error toasts to the browser reporter (FR-037, SC-011).
- [X] T067 Declare the Sentry web project and deployment wiring, verify the configured base layout and CSP, and stage and check minified shared scripts in CI so pages meet the existing budget (FR-039).
- [ ] T068 Document provider rollout and verify a real Sentry delivery after applying infrastructure and deploying the Worker (SC-011).
- [X] T069 Add diagnostic context to browser reports: field name and empty flag, and method, path shape, online state and visibility on transport failures; cover it in the browser fixture test (FR-039).
- [X] T070 Write the `invalid` entry for a 422: `crates/app/src/invalid_log.rs`, the actor in the request facts, redaction, the contract, `tools/obs/request.sh`, and tests that values are captured, credentials are not and other statuses write nothing (FR-040).

## Dependencies

- Phase 2 blocks Phases 3, 4 and the server half of Phase 6 (T035, T036).
- Phase 3 needs T003 to T008. Phase 4 needs T003, T004 and T006.
- Phase 5 does not depend on the server phases. T023 and T024 come before any DSN is used. T025 and T026 are
  independent of each other.
- Phase 6 app tasks (T037, T038) need T027 and T028. T035 needs T006.
- Phase 7 needs T023.
- Phase 8 last. T044 needs Phases 3 to 7 deployed to staging.

## Parallel examples

- Foundational: T003, T004, T005, T007, T008 together.
- Server and apps: Phase 3 and Phase 5 run side by side.
- App pairs: T025 with T026, T029 with T030, T037 with T038.

## Implementation strategy

1. **MVP**: Phases 1 to 3 (US1). One summary line per request with route, outcome and reason, plus the privacy
   test. Deployable alone.
2. Phase 4 adds jobs and sends.
3. Phase 5 and Phase 6 bring both apps together, never one platform alone.
4. Phase 7 and the polish phase close the feature.

## Grafana export (FR-041)

- [X] T071 [US1] Production-only OTLP destinations (`infra/envs/production/grafana.tf`), renderer, its test, CI secrets and runbook (FR-041)

## iPhone public key (FR-017)

- [X] T072 [US3] Commit the iPhone DSN in `ios/Config/Base.xcconfig`, empty for simulator builds; `ios/scripts/archive.sh` no longer passes its own (FR-017)

## Who hit it (2026-12-25)

- [X] T073 Name the signed-in person on web reports: request facts, script attributes, browser reporter (FR-042)
- [X] T074 Web trail, browser context and script frames, with the browser fixture test (FR-043, FR-044)
- [X] T075 Name the signed-in person on Android and iPhone reports; scrubbers, tests, iOS privacy manifest (FR-042)
- [X] T076 Privacy policy version 3 in three languages; store data forms in the runbook (FR-018, 035 FR-006)

## Phase: Screen replay of web errors (FR-045)

- [X] T069 `static/js/replay.js` and the hook in `static/js/browser-telemetry.js`
- [X] T070 `tests/e2e/browser-telemetry.spec.ts`: a signed-in page with an error sends a replay with no marker, host or identifier; no replay without an error
- [X] T071 Privacy notice version 4 in `crates/app/src/web/privacy.rs` and `locales/*.ftl`

## Phase: Errors found in production (2026-12-28)

- [X] T077 `static/js/browser-telemetry.js`: do not report a request cancelled by leaving or hiding the page (FR-038)
- [X] T078 Fix the script errors reported from production: the column picker's reset (056), the section tabs' resize
  loop (046 FR-007) and the conversation moderation forms (031); page tests for the first two and T077
- [X] T079 Visible feedback is a warning; field messages group by field (FR-037)
