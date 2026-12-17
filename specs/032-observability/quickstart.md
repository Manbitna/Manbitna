# Quickstart: validating observability

Prerequisites: staging deployed with this feature; the Sentry projects imported by OpenTofu; a staging build
of each app with its DSN.

## Server (M1)

1. `cargo test -p app --test log_privacy` — marker values sent through web, API, queue and send paths do
   not appear in any captured line.
2. `cargo test -p app --test demo_logs` — the demo build wires `DemoLog`, not the Worker sink.
3. On staging, request a missing page and a forbidden page. In Workers Logs, search the response's
   `X-Request-ID`. Expect one `ev=request` line with `route` as a template, `outcome=refused`, `code`.
4. Force a timeout (existing runbook). Expect `ev=db_wait` and `ev=request outcome=timed_out` with the same
   `req` (SC-001).
5. Run an import and let the cron tick run. Expect `ev=job` lines with attempt and outcome, and `ev=send`
   with no address (US2).
6. Read the invocation log's CPU time for 100 requests before and after (SC-004). Check a week of volume
   against the free allowance (SC-005).

## Apps (M2)

1. Android: `./gradlew :app:testDebugUnitTest --tests '*TelemetryScrubTest'` and the demo-no-key test.
   iPhone: `ios/scripts/xcb.sh test -only-testing:ManbitnaTests/TelemetryScrubTests`.
2. Staging build of each app: tap the test crash action (debug build run with the staging DSN: `-PmanbitnaSentryDsn=...` on Android, `MANBITNA_SENTRY_DSN` in `Local.xcconfig` on iPhone),
   then a handled error. Within 5 minutes both appear in the Sentry project with release and platform
   (SC-002).
3. Force a failed API call. The Sentry issue shows `client_request_id` and `request_id`; search either in
   Workers Logs and find the entry (SC-006).
4. Type a marker string into a form and crash. It is absent from the report (SC-003).
5. Ship a new crash type in staging. Exactly one email arrives (SC-007).
6. Offline: put a phone in airplane mode, crash the app, reconnect. The report arrives once online and the screen was never blocked (spec edge cases).
7. Size: compare the release APK and the iPhone build with the previous build; each stays under 15 MB and
   the home screen opens within 2 seconds on the reference phone.
