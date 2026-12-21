# Implementation Plan: 005 School Inbox, Notices and Parent App

**Feature** `005-school-inbox` · **Date** 2026-12-01 · [Specification](spec.md)

## Summary

**Audience-first web composer (FR-007a):** Present existing modes as broad choices, with a staff
scope choice and only relevant group or staff controls visible. Progressively enhance the form so
it remains usable without JavaScript; retain the saved selection, server authorization and preview
contract. Restore visible controls after offline draft recovery and verify the demo browser flows.

**Searchable audience choices (FR-007b):** Progressively enhance the already authorized group and
staff checkboxes with a bounded suggestion list and separate visible selections. Normalize Arabic in
the browser, retain the native checkbox fallback, and keep search text out of draft submissions.
Exercise matching, multiple choices, keyboard use and draft restoration in the browser suite.

Ship the same school inbox on the web and Android. A teacher or the office publishes one
immutable notice with an exact audience snapshot. Recipients open and acknowledge notices in
their own school role, reply privately, or start an enquiry. Office staff can follow up, correct
and archive notices without rewriting history. The inbox also receives feature 004's events.
Push and opt-in fallback email are queued alerts with authenticated links. Demo builds send both
channels to the visitor's demo mailbox.

## Technical Context

| Area | Decision |
|---|---|
| Language and platform | Workspace Rust toolchain, plain Rust domain and data crates, workers-rs WebAssembly adapter on Cloudflare. Kotlin and Jetpack Compose on Android using the 009 Gradle project and 001 authentication and school context. |
| Web and translations | Askama, htmx, 009 components and one Fluent catalog exported for Android. Use 009 components #22, #23, #25, #28–29, #35 and #37 where applicable. Use server-rendered forms and pagination. |
| Storage | Neon PostgreSQL over Hyperdrive. Handwritten SQL, 001 transaction context, tenant RLS, composite tenant foreign keys and per-operation predicates. |
| Delivery | Existing 004 Events queue and cron dispatcher, FCM HTTP v1 for Android, standards-based Web Push for browsers, existing Resend email adapter and shared quota. App-owned ports serve Workers, devserver and tests. |
| Contracts | [Android JSON API](contracts/openapi.yaml), [web routes](contracts/web-routes.md) and [queue and dispatch contract](contracts/delivery.md). Generate the Android client with the 001 approach. |
| Validation | Rust domain, app and PostgreSQL access tests, Playwright and Android checks. Validate both build editions and both schools. Run pilot scorecard journeys on a low-end Android phone over a slow connection. |
| Budget and scale | Per request ≤10 ms CPU and ≤50 subrequests, common paths target ≤5 ms CPU and ≤5 DB round trips. Web ≤30 KB compressed JS and usable in ≤2 s. Android usable home in ≤2 s and download <15 MB. Pilot planning workload of two differently configured schools, a 41-recipient publication and a synthetic 500-recipient fan-out. |

## Constitution Check

| Principle or gate | Pre-design and post-design result |
|---|---|
| I. Arabic and RTL | Pass. The web and Android share Fluent and school date/digit preferences. Test Arabic RTL, focus order and bidi isolation. Review errors, push, email and inbox with an Arabic-speaking school user before release. |
| II. Tenant isolation | Pass. RLS and composite foreign keys use 001's unforgeable school context. HTTP uses `begin_request`, each background transaction uses `begin_job`. Grant app execution only when required, revoke new SQL functions from `PUBLIC`, update allowlists in the same migration change. Guests and out-of-scope identifiers give no data. |
| III. Verified relationships | Pass. Use active roles, teacher/group assignments or 004's explicit group grant, and qualifying guardian links. Scope detail, status, counts, filters, threads, and outbound delivery. Test unrelated child, sibling under another payer, expired substitute, dual-role account, ended links and the other school. Private review requires an audited reason before the thread is read. |
| IV. History | Pass. Store audience, corrections, reviews, messages, state transitions and contact events with actor/time and applicable reason. Store earlier acknowledgements across correction epochs. Limit updates to drafts and operational projections. |
| V. Money | Pass. No ledger writes. A payer grant carries no inbox or guardian contact privileges. |
| VI. School configuration | Pass. Use school branding, timezone, digits and dates, plus office duties, student question age bands and sender correction policy. Verify with a second fixture school. |
| VII. Phone-first | Pass. Web and Android cover all school-role workflows. Deep links lead through sign-in to the exact role. Inbox works with alerts off and on slow connections. The office uses the existing 002 contact permission to call. |
| VIII. Simplicity and free tier | Pass. The existing Worker, database, queue, cron, mail adapter and demo mailbox cover the feature. Transport work is bounded and measured. See Complexity Tracking for new integrations. |
| Data protection and demo | Pass. Store delivery credentials for routing only. Deep links are opaque locators. Store no additional recipient addresses in inbox or queue data. Use fictional data in all checks. Every added tenant table gets template rows. Demo sender wiring and real mailbox tests must pass in both entrypoints. |
| Infrastructure and release | Pass. Manage provider resources, bindings, secrets and deployment through existing OpenTofu and CI. Document any provider operation that cannot be automated in `infra/README.md`. Feature 001's pilot data protection decision also covers 005's providers, device identifiers, retention and transfer. Record approval before processing real school data. |

## Project Structure

```text
specs/005-school-inbox/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── openapi.yaml
│   ├── web-routes.md
│   └── delivery.md
└── tasks.md
```

| Area | Implementation paths |
|---|---|
| Schema and policy | `migrations/`, `migrations/demo/`, `crates/domain/src/inbox.rs`, `crates/db/src/inbox/`, `tests/access/src/lib.rs` |
| App and UI | `crates/app/src/inbox/`, `crates/app/src/api/inbox.rs`, `crates/app/src/web/inbox.rs`, `crates/app/templates/inbox/`, `crates/app/templates/email/inbox.html`, `locales/`, `static/sw/push.js`, `static/js/inbox-push.js`, `static/js/inbox-draft.js` |
| Android | `android/app/src/main/java/com/manbitna/app/inbox/`, existing OpenAPI generation, invitation/sign-in and app navigation modules |
| Transport and deployment | `crates/worker/src/events.rs`, `crates/worker/src/queue.rs`, `crates/worker/src/schedule.rs`, `crates/worker/src/push.rs`, `crates/devserver/src/main.rs`, `tools/deploy/render-wrangler.sh`, `wrangler.dev.jsonc`, `infra/`, `.github/workflows/` |
| Demo and verification | `crates/app/src/demo/`, `tools/seed/src/demo/inbox.rs`, `tests/access/tests/demo_template.rs`, `crates/app/tests/demo_mailbox.rs`, `tests/e2e/inbox/` |

## Delivery phases

- **Phase 0** records the technical and privacy decisions in [research.md](research.md).
- **Phase 1** defines the [data model](data-model.md), three contracts and [quickstart](quickstart.md).
- **Implementation** follows [tasks.md](tasks.md). Start with a two-group publish and in-app recipient
  read. Add recipient actions and outbound delivery, then office announcements, follow-up, enquiries,
  corrections and student access. Use fixtures to test each story after its dependencies.
- **Integration gates**. 009 T006 supplies the Android Gradle project. 001 supplies authenticated
  Android role context and invitation routing. The Android tasks and device gates depend on both
  foundations and a configured SDK. 002
  supplies family reach and contact grants. 003 supplies group and teacher reach. The 004 event
  bridge depends on its relevant producers and audience queries. Urgent calls depend on 004's
  contact-attempt service. Enable the Events subscription only when the legacy event projector
  and cutover checks are in place. Use 009 components and 010 copy/mailer infrastructure. Do not assign
  numeric migration filenames until the implementation session receives its range per
  [session rules](../../docs/SESSIONS.md).

## Complexity Tracking

| Addition | Why needed | Simpler option considered |
|---|---|---|
| FCM Android messaging dependency and FCM HTTP v1 Worker adapter | Native push in phone-first Android journeys. Deploy against the free FCM service with an expiry-aware OAuth cache and CI-managed credentials. | Browser push only cannot notify the native app. The HTTP adapter avoids a server SDK in WASM. |
| Web Push adapter, VAPID key and small worker module | Browser and installed iPhone web app push. Use Workers Web Crypto for standardized encryption and signing. | FCM-only native alerts leave the web experience without its required channel. |
| Durable projection and dispatch records | Queue replay, recipient rechecks, recoverable fan-out and provider outcome tracking require durable state. | Sending on publish would exceed budget and could lose alerts on rollback or a crash. Reuse 004's queue, DLQ and cron. |
| Mailbox-backed push and school-scoped email ports | Demo must simulate both channels with no external transport. Scope and dispatch identity travel with the internal call. | The existing bare demo `Mailer::send` has no school to store against. Reuse the mailbox and existing product email adapter. |
| Encrypted pending draft recovery | An author on an intermittent connection can resume after closing the client. Recovery is scoped to the current session and membership, and expires after 24 hours. | Server autosave alone loses unconfirmed edits when the connection drops. No received notice or thread content is stored for recovery. |

The design needs no constitution exception. Provider credential availability, legal approval and
measured performance are implementation and release gates documented in the quickstart.

## Foundation for 038–040 (2026-12-20)

The amendment (FR-029 to FR-036) adds a `pupils` audience and child-specific items on top of the existing publication, recipient-path, dispatch and thread tables, without a parallel sender. One copy per pupil per guardian; the child-specific item carries a type code that 038 and 040 register. Tasks: Phase 11 of `tasks.md` (T063 to T074).

### Shared files

These files are touched by more than one foundation task, in 005, 037, 027 and 033, and later by 038, 039 and 040. One writer at a time; merge in the order given.

- **Migrations**: the last migration is `0083_notification_preferences.sql`. The foundation takes `0085_inbox_child_items.sql` (005 T063) and `0086_notification_categories_038_040.sql` (037 T040). 027 and 033 add none. 038, 039 and 040 take the next free numbers when they merge, never reusing one.
- **Strings**: `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` (005 T071, 037 T042, 027 T060).
- **Demo seed**: `tools/seed/src/demo/` and `VERSION` in `tools/seed/src/demo/mod.rs` (now 18): bump once per merged change that adds seed rows (005 T074), and keep `tests/access/tests/demo_template.rs` passing.
- **Access tests**: `tests/access/tests/main.rs` gets one `mod` line per new suite (005 T073 adds `inbox_child_items`; `notifications` exists).
- **Allowlist**: `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`, for any new SQL function the app calls (005 T063).
- **Routes**: `crates/app/src/api/inbox.rs` and `crates/app/src/api/home.rs`, merged in `crates/app/src/api/mod.rs` (005 T070, 037 T046, 027 T059).
- **OpenAPI**: `specs/005-school-inbox/contracts/openapi.yaml`, `specs/037-mobile-push-notifications/contracts/openapi.yaml`, `specs/012-school-styles-redesign/contracts/openapi.yaml`, and the client copies `ios/ManbitnaAPI/Sources/Inbox005/openapi.yaml` and `ios/ManbitnaAPI/Sources/Home012/openapi.yaml`; Android `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt` and `android/app/src/main/java/com/manbitna/app/api/OfficeApi.kt`.
- **Web styles**: `static/css/components.css` (005 T071, 027 T058).
- **Android home and inbox**: `android/app/src/main/java/com/manbitna/app/home/OfficeHome.kt`, `home/OfficeHomeBlocks.kt`, `home/family/FamilyHomeScreen.kt`, `family/ChildProfileScreen.kt`, `inbox/NotificationPreferencesScreen.kt`, `inbox/InboxLinkGate.kt`, and `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt`.
- **iPhone home and inbox**: `ios/Manbitna/Pages/OfficeHome/OfficeHomeView.swift`, `OfficeHomeModels.swift`, `ios/Manbitna/Home/FamilyHomeView.swift`, `FamilyHomeModel.swift`, `ios/Manbitna/Pages/Family/FamilyProfileViews.swift`, `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`, `InboxLinkGate.swift`, `ios/Manbitna/App/NotificationRouter.swift` and `ios/Manbitna/Manbitna.entitlements`.
- **Push delivery**: `crates/app/src/inbox/delivery.rs`, `crates/db/src/inbox/dispatch.rs`, `crates/worker/src/push.rs`, `crates/worker/src/push.js`, `crates/app/src/demo/inbox_delivery.rs` (005 T069, 037 T042 to T048).

Files with recent edits from another session, read before writing: `migrations/0083_notification_preferences.sql`, `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt`, `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt` and `.specify/memory/constitution.md`.

037 extends the existing push dispatcher with private-thread events and an authenticated destination for an enquiry in the office handover list.
