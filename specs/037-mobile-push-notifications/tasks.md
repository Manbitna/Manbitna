# Tasks: Mobile Push Notifications

**Input**: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md), [contracts](contracts/openapi.yaml), [research.md](research.md), [quickstart.md](quickstart.md).
**Format**: `[ID] [P?] [USn]` with `[P]` only for independent work in different files. Tests are included because the spec and constitution require them. Paths for new files are proposed locations.

## Phase 1: Setup

- [x] T001 Audit existing 004/005/017/020/029/030/031 producers, queues, push adapters and routing; document event ownership and avoid duplicate sends in `specs/037-mobile-push-notifications/checklists/implementation.md` (FR-001, FR-013).
- [ ] T002 Verify Workers-to-APNs HTTP/2 support and FCM/APNs test setup; record findings, free-tier constraints, infrastructure exceptions and any blocking adapter decision in `specs/037-mobile-push-notifications/checklists/implementation.md` (plan phase 1).
- [x] T003 Verify the amended 005, 017, 029 and 037 requirements and record source-spec alignment and decisions in `specs/037-mobile-push-notifications/checklists/implementation.md` before implementing impacted tasks (FR-001, FR-013).

## Phase 2: Foundational prerequisites

- [x] T004 Add typed categories and policy in `crates/domain/src/notifications.rs` and register module in `crates/domain/src/lib.rs`; implement [`Category.code`, `Category.mandatory`, `Category.translated label`](data-model.md) and default-on semantics (FR-001–002).
- [ ] T005 Add tenant-scoped schema migration in `migrations/` for [`Preference.school`, `Preference.membership`, `Preference.category`, `Preference.enabled`, `Preference.updated_at`](data-model.md), [`Outbox event.school`, `Outbox event.source type/id/version`, `Outbox event.category`, `Outbox event.occurrence time`, `Outbox event.expiry`, `Outbox event.processing state`](data-model.md), [`Delivery.school`, `Delivery.event or grouping key`, `Delivery.recipient membership`, `Delivery.installation`, `Delivery.state`, `Delivery.attempt count`, `Delivery.next attempt`, `Delivery.provider outcome code`](data-model.md), and [`Aggregation.school`, `Aggregation.recipient membership`, `Aggregation.category`, `Aggregation.pupil`, `Aggregation.window start/end`, `Aggregation.pending source references`](data-model.md); enforce school foreign keys, uniqueness, RLS and function grants/allowlist per constitution (FR-002, FR-007, FR-011–012).
- [ ] T006 Implement school-scoped persistence and transaction-bound outbox in `crates/db/src/notifications.rs` and register in `crates/db/src/lib.rs`; enforce the constrained fields cited in T005 and only use 001's verified context (FR-004, FR-007, FR-011).
- [ ] T007 Extend existing registrations in `crates/db/src/inbox/settings.rs` and related migration in `migrations/` for [`Registration.school membership`, `Registration.installation`, `Registration.transport`, `Registration.destination secret`, `Registration.last refresh`, `Registration.active/revoked status`](data-model.md); preserve separate contexts and never return tokens (FR-008).
- [ ] T008 Add fixture rows for every new tenant table and mailbox-supported events in `tools/seed/src/demo/` and `migrations/demo/` so `tests/access/tests/demo_template.rs` passes (FR-010).
- [ ] T009 Add school-isolation and constraint tests in `tests/access/tests/notifications.rs`, register `mod notifications;` in `tests/access/tests/main.rs`, and cover RLS under the app role, cross-school references and function allowlist (FR-004, FR-011).
- [ ] T010 Implement delivery orchestration in `crates/app/src/inbox/delivery.rs` and `crates/worker/src/push.rs`: bounded batches, source-transaction outbox, dispatch-time access and expiry checks, retry limits, one logical delivery, bounded retry of unknown outcomes, permanent failure cleanup and generic payloads; do not promise exactly-once provider delivery (FR-004–008, FR-011).
- [ ] T011 Implement demo-only mailbox-backed notification adapter in `crates/app/src/demo/inbox_delivery.rs`; extend `crates/app/tests/demo_mailbox.rs` to prove zero external sends, copy isolation and replay safety (FR-010).
- [x] T012 Add shared Arabic, French and English notification labels and generic text in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; no personal content (FR-005, FR-009).

## Phase 3: User Story 1 — Essential communications (P1)

**Goal**: Essential notices and cover actions reach eligible devices with safe fallback.
**Independent test**: Trigger urgent notice and cover event with permission enabled and denied; verify recipients, generic payload and authorised destination.

- [ ] T044 [US1] Add Android and iPhone first-login notification explanation, permission and current-role registration; provide account links to alert preferences, and validate acceptance, decline, denial and retry (FR-003a).
- [ ] T040 [US2] Connect iPhone notification category preferences to the 037 API with default-on optional switches and disabled-on required switches (FR-002, FR-003a, FR-009).

- [ ] T013 [US1] Test urgent versus ordinary notice classification including correction/reminder version changes, cover recipients, denied permission, revocation, retries including provider acceptance followed by lost response, and safe links in `tests/access/tests/notifications.rs` and `crates/app/tests/demo_mailbox.rs` (FR-001, FR-003–008; SC-001, SC-003–004).
- [ ] T014 [US1] Integrate notice publishing, significant corrections and outstanding reminders with essential event mapping in `crates/db/src/inbox/notices.rs`, `crates/db/src/inbox/revisions.rs`, `crates/db/src/inbox/followup.rs` and `crates/app/src/inbox/delivery.rs`; preserve 005 source audience and email behaviour (FR-001, FR-006, FR-013).
- [ ] T015 [US1] Emit absence and cover events with current coordinator, backup, affected teacher and substitute eligibility through `crates/db/src/absences.rs` and `crates/app/src/inbox/attendance.rs` (FR-001, FR-004).
- [ ] T016 [US1] Implement permission, registration, rotation and safe notification routing for Android in `android/app/src/main/java/com/manbitna/app/inbox/PushRegistrations.kt`, `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt` and `android/app/src/main/java/com/manbitna/app/inbox/InboxLinkGate.kt` (FR-003, FR-005, FR-008–009).
- [ ] T017 [P] [US1] Implement equivalent permission, registration, rotation and safe routing for iPhone in `ios/Manbitna/Inbox/PushRegistrations.swift` and `ios/Manbitna/Pages/Inbox/InboxLinkGate.swift` (FR-003, FR-005, FR-008–009).
- [ ] T018 [US1] Add Android and iPhone permission and deep-link tests in `android/app/src/androidTest/java/com/manbitna/app/inbox/InboxFlowTest.kt` and `ios/ManbitnaTests/Inbox/PushRegistrationTests.swift`, including denied permission and revoked relationship (FR-003–005; SC-003–004).

## Phase 4: User Story 2 — Optional categories (P1)

**Goal**: Per-membership category settings start on, persist across devices and do not disable mandatory categories.
**Independent test**: Disable one optional category, trigger it and another, then switch device and school; verify settings and source records.

- [ ] T019 [US2] Add preference contract and access tests for default-on, unknown and mandatory writes, cross-role isolation and concurrent updates in `tests/access/tests/notifications.rs` and `crates/app/tests/` (FR-002, FR-004; SC-002–003).
- [x] T020 [US2] Implement GET/PUT from `specs/037-mobile-push-notifications/contracts/openapi.yaml` in `crates/app/src/api/inbox.rs` and preference queries in `crates/db/src/inbox/settings.rs`, enforcing T005's `Preference` constraints and current membership (FR-002, FR-004).
- [ ] T021 [US2] Apply optional category policy at dispatch and implement ordinary notices, private replies/assignment, register reminders, released attendance, arrival and conversations in `crates/app/src/inbox/delivery.rs`, `crates/app/src/inbox/attendance.rs` and `crates/app/src/conversations/delivery.rs`, retaining all source feature filters and original inbox/email semantics (FR-001–002, FR-004, FR-006, FR-013).
- [ ] T022 [US2] Update Android client contract and settings UI in `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt` and `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt`; display mandatory categories without toggles, optional defaults and OS permission guidance (FR-002–003, FR-009).
- [ ] T023 [P] [US2] Update iPhone API client and settings UI in `ios/ManbitnaAPI/Sources/Inbox005/openapi.yaml` and `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`; match Android policy and permission guidance (FR-002–003, FR-009).
- [ ] T024 [US2] Add mobile settings and category suppression tests in `android/app/src/androidTest/java/com/manbitna/app/inbox/InboxFlowTest.kt` and `ios/ManbitnaTests/Inbox/`, including second school, two devices, mandatory categories and no email fallback solely from category suppression (FR-002–003, FR-009; SC-002–003).
- [ ] T025 [US2] Add inventory-specific negative and duplicate tests for ordinary notices, category suppression with and without active push destinations and email opt-in, private threads, attendance release, arrival 30-minute cutoff, register reminders and conversation participants in `tests/access/tests/notifications.rs` (FR-001, FR-004; SC-001, SC-004).

## Phase 5: User Story 3 — Suggestions and progress (P2)

**Goal**: Alert eligible directors, suggestion authors and guardians without exposing content.
**Independent test**: Submit and decide a suggestion, save progress, and verify only eligible recipients receive generic grouped alerts.

- [ ] T026 [US3] Add tests for 030 suggestion submission, decision, corrected decision, revoked author/director, grouping and no content/count leakage in `tests/access/tests/notifications.rs` and `crates/app/tests/demo_mailbox.rs` (FR-001, FR-004–006, FR-012; SC-001, SC-006).
- [ ] T027 [US3] Add tests for every listed 029 teacher-authored progress trigger, qualifying content corrections, excluded metadata-only/no-op changes, 15-minute per-pupil grouping, unrelated guardians, separate payers and revoked links in `tests/access/tests/notifications.rs` and `crates/app/tests/demo_mailbox.rs` (FR-001, FR-004–006, FR-012; SC-001, SC-006).
- [ ] T028 [US3] Emit transactional suggestion events in `crates/db/src/suggestions.rs` and deliver only to authorised directors or originating author in `crates/app/src/api/suggestions.rs`; retain 030's exclusion from general search and inbox previews (FR-001, FR-004–006, FR-013).
- [ ] T029 [P] [US3] Emit transactional progress events for the explicitly listed saves and content-changing corrections, excluding no-op and metadata-only corrections in `crates/db/src/progress/`, and resolve only authorised linked guardians in `crates/app/src/api/students/progress.rs` (FR-001, FR-004–006, FR-013).
- [ ] T030 [US3] Implement per-school 15-minute grouping and authorised list navigation in `crates/db/src/notifications.rs`, `crates/app/src/inbox/delivery.rs`, `android/app/src/main/java/com/manbitna/app/inbox/InboxLinkGate.kt` and `ios/Manbitna/Pages/Inbox/InboxLinkGate.swift`, satisfying T005's `Aggregation` constraints (FR-012).

## Phase 6: Cross-cutting validation

- [ ] T031 Run targeted access binary, `crates/app/tests/demo_mailbox.rs`, contract and client suites, and `cargo run -p tokens -- parity`; record results and failures in `specs/037-mobile-push-notifications/checklists/validation.md` (SC-001–004, SC-006).
- [ ] T032 Perform signed Android and iPhone device checks of FCM/APNs, denial, rotation and deep links; record evidence or explicit blockers in `specs/037-mobile-push-notifications/checklists/validation.md` (FR-003, FR-008–009).
- [ ] T033 Measure staging queue operations, Worker CPU and subrequests, establish retention and legal transfer gate, and record decisions in `specs/037-mobile-push-notifications/checklists/validation.md` and `infra/README.md` as applicable (FR-007, FR-011).
- [ ] T034 Run the five-user phone usability exercise and Arabic-speaking school review; record results in `specs/037-mobile-push-notifications/checklists/validation.md` (SC-005).
- [ ] T035 Verify all inventory events, demo fixtures, isolation, 005 opt-in email fallback and affected-spec consistency with `specs/037-mobile-push-notifications/quickstart.md`; record remaining rollout gates in `specs/037-mobile-push-notifications/checklists/validation.md` (FR-001, FR-010, FR-013).

## Firebase staging setup (Android)

- [ ] T036 Define and validate a separate Firebase staging project, Android registration, messaging API and least-privilege sender identity with OpenTofu in `infra/modules/` and `infra/envs/staging/`; update `.github/workflows/infra.yml` for CI authentication without storing private key material in state (FR-014).
- [ ] T037 Document and perform the approved CI credential bootstrap, project/app configuration and 005 queue cutover in `infra/README.md` and `specs/037-mobile-push-notifications/checklists/validation.md`; keep staging fictional and preserve free-tier and data-transfer gates (FR-014).
- [ ] T038 Build a staging Android app with the staging project configuration and verify real FCM registration, delivery, optional suppression, mandatory delivery and authorised tap on a test device; record outcomes in `specs/037-mobile-push-notifications/checklists/validation.md` (FR-014).
- [x] T039 Replace the Android notification envelope with the monochrome Manbitna mark and validate the Android build (FR-015).

## Dependencies and execution order

Setup T001–T003 precedes foundation T004–T012. US1 T013–T018 and US2 T019–T025 require the foundation; US3 T026–T030 requires foundation and the routing/dispatch produced in US1 and US2. Execute cross-cutting validation after all stories. Tests are written first within each story. Avoid concurrent edits to shared files.

**Parallel examples**: Within US1, T017 can proceed independently of Android T016 after foundation. Within US2, T023 can proceed independently of Android T022 after the API contract is stable. Within US3, progress producer T029 can proceed independently of suggestion producer T028 after the shared outbox is ready. T030 waits for both producers and routing.

## Implementation strategy

MVP: complete setup, foundation and US1, then validate essential notices and cover with both clients and demo before extending scope. Deliver US2 next, followed by US3 and the full validation phase. Do not release until both mobile clients, demo safety, legal, performance and Arabic review gates are met.

## Remaining optional delivery slice

- [x] T041 Extend the existing dispatcher with push-only feature intents, transactional event capture and 15-minute windows (T021, T026–T030).
- [x] T042 Extend the authenticated link response and both native shells and enable the four categories on both platforms (T022–T024, T030).
- [ ] T043 Validate migration, demo, audience, retry/idempotency and parity, then verify Android staging delivery, tap and suppression for each new path (T025–T027, T031–T032).
