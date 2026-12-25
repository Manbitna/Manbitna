# Research: Observability

Decisions, with what was checked in the code on 2026-12-17.

## R1. Logging mechanism on the Worker

**Decision** A small typed module in the `app` crate (`obs.rs`) with a `LogSink` port. The Worker's sink calls
`console_log!` or `console_error!` once per entry with one JSON line. Workers Logs indexes JSON fields, so
every key is searchable.
**Why** The Worker already logs this way (`crates/worker/src/lib.rs`, `db_trace.rs`). The `tracing` crate adds
size and CPU in WebAssembly and a subscriber to write. A port in `app` keeps the native test path the repo
already uses (`app::mail::Mailer` is the pattern).
**Rejected** `tracing` plus a JSON subscriber; an external log shipper (needs a paid or extra service).

## R2. Privacy by construction

**Decision** An `Entry` has fixed keys. Values are numbers, UUIDs, enums or `&'static str` route templates.
There is no `String` field and no format-a-message call. Error text enters only as an `ErrorClass` enum
(`database`, `timeout`, `provider_refused`, `internal`, ...). The one existing source of free text,
`InternalCause`, is reduced to its class before it is logged.
**Why** A review rule is weaker than a type. A test with marker values (`log_privacy.rs`) backs it.
**Rejected** Redacting strings after the fact (misses new fields).

## R3. Route template

**Decision** The router's `MatchedPath` is copied into the response by an inner `route_layer`; the summary
reads it there. Unmatched requests log the literal `unmatched`.
**Why** `fetch` sees the raw path, which holds identifiers. The matched template does not. A native test
checks that a path with a UUID logs its template.

## R4. What can and cannot be measured in a Worker

**Decision** Log wall time (`ms`). Do not log CPU time from inside the Worker. Cloudflare's invocation log
already records CPU time for each request; SC-004 reads it from there on staging.
**Why** A Worker's clock does not advance during pure computation, so in-process CPU timing is not
reliable. Statement count comes from `db_trace.rs`, which already sees each backend message. Subrequests
(mail, push, Analytics) are counted in the existing HTTP adapter.

## R5. Volume

**Decision** One summary line per request, about 600 bytes. No sampling in v1. Repeated entries inside one
request (for example the same retry) collapse to one entry with `n`.
**Why** The free plan caps requests at 100k a day, so the summary lines cannot pass 60 MB a day. Cloudflare
traces share the 0.5 GB allowance; at about 2 KB a request the total stays near 260 MB at the ceiling, 52%.
SC-005 measures it on staging.
**Alert** 001 already reads daily usage and warns near the free request ceiling (`usage.rs`). The log
allowance cannot run out before that ceiling does, so no new alert is built.

## R6. Request IDs and the apps

**Decision** The server keeps generating its own request ID. It is stored in the audit trail
(`migrations/0007_entry_functions.sql` writes `request_id`), and a client-chosen value could collide or be
replayed. The apps send `X-Client-Request-ID` (a UUID per call). The server logs it as `creq` when well
formed and ignores it otherwise. The apps attach both IDs to any reported error: the response's
`X-Request-ID` when there is one, and their own always.
**Why** It satisfies spec FR-004's goal (find the server side from an app error), including when no response
came back (timeout), without weakening the audit ID.
**Rejected** Trusting a client ID as the server ID (spec text as first written; amended).

## R7. Refusals in one place

**Decision** Every refusal is a `Problem`. `Problem::into_response` puts its `ProblemCode` and, when the
refusal came from `domain::policy::can`, its `DenyReason` on the response. The summary maps code to outcome
class (`refused`, `invalid`, `failed`, `timed_out`). Allowed requests need no separate decision line.
**Why** 204 sites build `Forbidden` or `NotFound`. Hooking one function beats editing each.

## R8. Jobs and sends

**Decision** Queue consumers (`queue.rs`, `consumer.rs`, `events.rs`), the scheduled handler and push log
`ev=job` with kind, school, attempt, duration and outcome. Sends go through decorators over the existing
`Mailer` and push ports, so the demo mailbox and the real sender are both covered.
**Why** The ports already exist and the demo build already swaps them.

## R9. The Sentry account as code

**Decision** An `infra/modules/sentry` module with the `jianyuan/sentry` provider: the `manbitna` team, the
three projects, one issue alert per project (new issue, email the owner) and each project's DSN, passed to
GitHub Actions secrets by the GitHub module. The three projects and the team were created by the CLI on
2026-12-17; they are imported. The provider token is a bootstrap secret listed in `infra/README.md`.
**Why** Constitution: nothing by hand. `manbitna-server` stays only if an error source for it exists
(R11); otherwise it is removed in the same apply.

## R10. Sentry account facts

- The organisation `dogganidhal` is on the US region (`o296029.ingest.us.sentry.io`). Data would be stored
  in the US. Reports carry no person identifier or school data, but Law 18-07 still needs the recorded review
  before real use. Moving to the EU region means a new organisation.
- The Developer plan limits are per organisation. The organisation also holds bridgepay and two prizy
  projects, so their errors share the quota.
- Developer plan: one user. Alert emails go to the owner only.

## R11. Server errors in Sentry

**Decision** None in v1. There is no maintained Sentry SDK for Rust on Workers, and Workers Logs plus the
request ID cover the server. The `manbitna-server` project is not wired.
**Revisit** if Workers Logs retention (7 days) proves too short.

## R12. Android SDK shape

**Decision** `sentry-android-core` only (no NDK module: the app has no native code, and it saves size).
Automatic user-interaction, network, screenshot, view-hierarchy and tracing features off. `sendDefaultPii`
false. Breadcrumbs are our own: screen name, action name, and API calls as route template plus status, added
from the one place the Ktor client is built (`ManbitnaApi.kt`). `beforeSend` removes exception messages
(keeps class and stack), request data and the user block; `beforeBreadcrumb` keeps only our categories.
**Why** `ProblemException` and server detail strings can carry names. Dropping messages is the safe default.

## R13. iPhone SDK shape

**Decision** `sentry-cocoa` through Swift Package Manager. Off: screenshots, view hierarchy,
user-interaction and network breadcrumbs, tracing, profiling, session replay. `sendDefaultPii` false.
Same own breadcrumbs, same `beforeSend` (drops exception values, request, user). Update
`PrivacyInfo.xcprivacy` to declare crash data not linked to identity.
**Why** Same as R12; parity (017 FR-003).

## R14. Identity and opt-out

**Decision** No person or membership ID is sent. Each SDK's random per-install ID counts affected installs.
Tags: `school` (opaque UUID) and `role` (a role name). Both are cleared on sign-out and school switch. No
in-app switch in v1; the privacy notice says what is sent. Reconsider with the Law 18-07 review.

## R15. Keys, builds and demo

**Decision** The DSN is a Gradle property (`manbitnaSentryDsn`) and an `xcconfig` variable
(`MANBITNA_SENTRY_DSN`). Android's is set only by the release job from the OpenTofu-fed secret. The iPhone's
is public and committed in `ios/Config/Base.xcconfig`, empty for simulator builds. Android debug builds and
demo builds leave it empty; the SDK is not started when it is empty. A unit test per app asserts the demo build type
and scheme have no DSN and that `Telemetry` resolves to `NoTelemetry`.

## R16. Symbols

**Decision** Android: the Sentry Gradle plugin uploads the R8 mapping when `SENTRY_AUTH_TOKEN` is set.
iPhone: `ios/scripts/upload-symbols.sh` runs `sentry-cli debug-files upload` on the archive's dSYMs. Both are
CI steps that only run with the token. No release pipeline exists yet (distribution spec), so v1 proves them
locally.
