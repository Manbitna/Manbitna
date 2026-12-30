---
description: "Implementation tasks for Feature 041, Notification Center and Web Push"
---

# Tasks: Notification Center and Web Push

**Input** — [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [OpenAPI](contracts/openapi.yaml), [web and MCP contracts](contracts/web-and-mcp.md), and [quickstart.md](quickstart.md).

**Tests** — The spec requires access, replay, browser, native parity, demo and staging coverage. Add tests in the indicated suites before implementing each behaviour.

**Format** — IDs are sequential. `[P]` identifies independent work once the listed prerequisites are available. `[US1]`, `[US2]` and `[US3]` identify story tasks. Paths are repository-relative. `migrations/0093_notification_center.sql` is the current next slot and is provisional until the migration is added.

## Phase 1 — Setup

- [x] T001 Confirm the migration slot and source occurrence mapping in `migrations/0092_staff_alerts.sql`, `migrations/0084_feature_push.sql`, `crates/db/src/absences.rs` and `crates/db/src/inbox/attendance.rs`. Record any actual slot or path changes in `specs/041-notification-center/plan.md` before editing the schema. (FR-007, FR-019)
- [x] T002 [P] Identify the existing staging Web Push deployment inputs and fictional school/device fixtures in `infra/README.md`, `.github/workflows/deploy.yml` and `specs/041-notification-center/quickstart.md`. Record prerequisite gaps without inspecting secret values or changing provider resources. (FR-015, FR-017, FR-019, SC-004)

## Phase 2 — Foundation

- [ ] T003 Add the real-role schema/access tests in `tests/access/tests/notification_center.rs` and register its module in `tests/access/tests/main.rs`. Cover unset context, two schools, same-school recipient isolation, invalid membership/source combinations, FK/uniqueness, and insert-only entry and receipt history. Keep one access test binary. (FR-001, FR-009, FR-010, FR-019, SC-003)
- [x] T004 Implement the projection and receipt schema in `migrations/0093_notification_center.sql` with indexes, RLS, same-school FKs, and least privilege. Use [data-model.md](data-model.md#notification-center-entry) for `Notification center entry.id`, `Notification center entry.school_id`, `Notification center entry.recipient_membership_id`, `Notification center entry.event_kind`, `Notification center entry.occurrence_id`, `Notification center entry.target_id`, `Notification center entry.occurred_at`, and `Notification center entry.created_at`. Use the [Read receipt model](data-model.md#read-receipt) for the school, membership, alert and first-read timestamp. If adding any SQL function, revoke PUBLIC and add only app-callable functions to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`. (FR-006, FR-008–FR-010, FR-019)
- [x] T005 Implement typed center event kinds and transactional, bounded projection writes in `crates/domain/src/notifications.rs`, `crates/db/src/notification_center.rs` and `crates/db/src/lib.rs`, following the [entry model](data-model.md#notification-center-entry) for `Notification center entry.event_kind`, `Notification center entry.occurrence_id` and `Notification center entry.target_id`. Use 001 tenant context and a conflict-safe insert with no cross-recipient RETURNING. Keep dispatch and historical backfill outside projection. (FR-006, FR-007, FR-009–FR-011)
- [x] T006 Add fictional projections, unread/read examples and an older actionable alert to `tools/seed/src/demo/mod.rs` and the relevant `tools/seed/src/demo/` feature fixtures; update the demo template version and verify `tests/access/tests/demo_template.rs`. Land seed coverage with the migration. (FR-017, SC-006)

**Checkpoint** — Verified tenant context, projection identity and seeded test data are ready for the story phases.

## Phase 3 — User Story 1: Review school alerts in one place (P1)

**Goal** — The direction can find an authorized alert, open its source and track outstanding work independently of push.

**Independent test** — Generate all five event families in a fictional school. Compare director and administrator access, open and mark-all across clients and MCP, and observe a resolved item leave Needs follow-up.

### Tests

- [ ] T007 [US1] Extend `tests/access/tests/notification_center.rs` for current source rights, unrelated child, separate payer, expired cover, ended role, suggestion exclusions, five-family projection replay, late arrivals, 30-day cutoff, older pending work, reassignment, reopen, simultaneous reads and bulk-command retry. (FR-006–FR-011, SC-002, SC-003)
- [ ] T008 [P] [US1] Cover query filters, keyset cursors, scope failures, safe open, read and read-all and current badge in `crates/app/tests/notification_center.rs` against `specs/041-notification-center/contracts/openapi.yaml`. Verify inaccessible and missing alerts have the same safe response. (FR-001, FR-006, FR-008–FR-010, SC-002, SC-003)
- [ ] T009 [P] [US1] Cover rail, mobile Home and More ordering, no changed bottom tabs, RTL focus and long names at 320 CSS px, empty and retry states, and approved source opens in `tests/e2e/notification-center.spec.ts`. (FR-002, FR-006, FR-008, FR-018, SC-006)
- [ ] T010 [P] [US1] Add iPhone and Android Home placement, School search, Back-state, filter, badge and typed routing coverage in `ios/ManbitnaUITests/OfficeTests.swift`, `ios/ManbitnaTests/OfficeHome/OfficeHomeTests.swift` and `android/app/src/test/java/com/manbitna/app/redesign/OfficeHomeScreensTest.kt`. (FR-003, FR-008, FR-018, SC-006)
- [ ] T011 [P] [US1] Add director-only list, mark-read, mark-all, safe audit, demo and retry assertions in `crates/app/tests/mcp.rs` for `specs/041-notification-center/contracts/web-and-mcp.md`. (FR-010, FR-012, FR-017, SC-003)

### Implementation

- [x] T012 [P] [US1] Project urgent presence escalations and call requests within `crates/db/src/presence/mod.rs` using the immutable presence event and authorized owner/backup. Reuse tracking and current responsibility checks in `crates/db/src/presence/read.rs` and `crates/app/src/presence/cards.rs`. (FR-007, FR-010)
- [x] T013 [P] [US1] Project cover events in the recoverable attendance outbox path in `crates/db/src/inbox/attendance.rs` and `crates/db/src/absences.rs`. Use explicit linked amendment identity with existing 004/037 audiences and current work state. Preserve existing notice behavior and exclude draft edits and unrelated recipients. (FR-007, FR-009–FR-011)
- [x] T014 [P] [US1] Project each initial behaviour note sent to the director in `crates/db/src/behaviour/send.rs`. Use incident acknowledgement and due follow-up predicates in `crates/db/src/behaviour/read.rs`. Preserve the existing grouped push and keep author replies from creating initial-send rows. (FR-007, FR-010, FR-011)
- [x] T015 [P] [US1] Project suggestion submission in `crates/db/src/suggestions.rs` with the original submission ID and current director audience. Keep the 0084 dispatch grouping, use generic center copy and source review state, and exclude suggestion counts from badges. (FR-007, FR-010, FR-011)
- [x] T016 [P] [US1] Project teacher-created exceptional session changes and cancellations in `crates/db/src/extra_sessions/alerts.rs`. Use immutable per-change identity and 039's direction recipients, excluding actor. Resolve the valid cancellation record. (FR-007, FR-009, FR-010)
- [x] T017 [US1] Implement shared set-based authorization, filters, keyset paging and unread badge in `crates/db/src/notification_center.rs`. Combine the indexed recent slice with older source-owned open work. Apply membership/source gates before count or paging and exclude suggestions from the badge. (FR-006, FR-007, FR-009–FR-011, SC-002, SC-003)
- [x] T018 [US1] Implement idempotent open, single read and all-visible snapshot commands in `crates/db/src/notification_center.rs` and `crates/app/src/notification_center.rs` per the [Read receipt model](data-model.md#read-receipt). Resolve the authorized destination before writing, reuse command receipts for replay and keep source state independent. (FR-008–FR-012)
- [x] T019 [US1] Implement authorized non-cacheable JSON routes in `crates/app/src/api/notification_center.rs` and `crates/app/src/api/mod.rs`. Add the optional count to `crates/app/src/api/home.rs` and `specs/012-school-styles-redesign/contracts/openapi.yaml`. Reuse current scope on every read and mutation. (FR-001, FR-003, FR-006, FR-008, FR-010)
- [x] T020 [P] [US1] Add Arabic, French and English center labels and event summaries in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`. Keep suggestion copy generic and support time/digit preferences, urgency and accessible unread states. (FR-006, FR-010, FR-018)
- [x] T021 [US1] Render the web feed, filters, open and mark-all actions, settings link and retry states in `crates/app/src/web/notification_center.rs` and `crates/app/templates/notifications/index.html`. Wire the rail and More row in `crates/app/src/nav.rs`, and the mobile Home row via `crates/app/src/web/home.rs` and `crates/app/templates/homes/director.html`. Preserve existing Home and Messages destinations. (FR-001, FR-002, FR-004, FR-006, FR-008, FR-011, FR-018)
- [x] T022 [P] [US1] Wire 041 and the refreshed Home contract in `android/api/build.gradle.kts`, then build the Android center and typed destination adapters in `android/app/src/main/java/com/manbitna/app/notifications/NotificationCenterScreen.kt`, `android/app/src/main/java/com/manbitna/app/MainActivity.kt` and the existing `home/OfficeHome.kt`, `home/SchoolNavigation.kt`, `home/SchoolSections.kt` and `home/SchoolHubScreen.kt` under that app package. Preserve the existing Account preferences screen and navigation state. (FR-003, FR-004, FR-006, FR-008, FR-011, FR-018)
- [x] T023 [P] [US1] Wire 041 and refresh Home in `ios/ManbitnaAPI/Package.swift`, `ios/ManbitnaAPI/sync-contracts.sh` and `ios/Manbitna.xcodeproj/project.pbxproj`. Build the iPhone center in `ios/Manbitna/Pages/Notifications/NotificationCenterView.swift`; connect `ios/Manbitna/App/APIClient.swift`, `ios/Manbitna/Pages/OfficeHome/OfficeHomeView.swift`, `ios/Manbitna/Home/SchoolPageRouter.swift`, `ios/Manbitna/Home/RoleShell.swift` and `ios/Manbitna/Home/SchoolHubView.swift` to existing preferences and typed sources. (FR-003, FR-004, FR-006, FR-008, FR-011, FR-018)
- [x] T024 [P] [US1] Register director list, mark-read and mark-all tools and write-body validation in `crates/app/src/mcp/catalog.rs` and `crates/app/src/mcp/body_types.rs`. Use the center handlers, correct hints and an additive 026 audit record for actual mutation with no suggestion details or affected counts. (FR-010, FR-012, FR-019)

**Checkpoint** — The center works through ordinary navigation on all three clients with push disabled. Android and iPhone ship together.

## Phase 4 — User Story 2: Receive school alerts on the mobile web (P1)

**Goal** — Offer setup proactively on the next eligible signed-in visit, including restored sessions. Deliver authorized Web Push after deliberate opt-in.

**Independent test** — Open a fresh and a resumed school session. Verify the setup offer appears before any browser permission request, skip and recover through preferences, then validate closed-site delivery on supported Android and installed iPhone web apps.

### Tests

- [ ] T025 [P] [US2] Test login, existing signed-in page restore/foreground, no permission call or new registration before Enable even when browser permission already exists, Later/dismissal persisted across visits, account/school/role isolation, open tabs, already-enabled and unsupported states, blocked recovery, temporary outage and iOS tab-to-standalone independence in `tests/e2e/web-push-onboarding.spec.ts`. (FR-013, FR-014, FR-016, FR-020, SC-004)
- [ ] T026 [P] [US2] Test Web Push ownership and lifecycle in `tests/access/tests/inbox_access.rs`, `tests/access/tests/staff_alerts.rs` and `crates/worker/tests/inbox_push.test.mjs`: opt-out, provider-invalid destination, sign-out, permission reconciliation, rotation, stale source, allowlisted providers and cross-tenant refusal. Verify the 037 inventory mapping and staff push-only behavior. (FR-015, FR-016, SC-003–SC-005)

### Implementation

- [x] T027 [US2] Add browser registration status/reconciliation, owned registration and stop operations in `crates/app/src/web/inbox/preferences.rs` and `crates/db/src/inbox/dispatch.rs` per [browser state](data-model.md#browser-state-and-shared-preferences) and the [web contract](contracts/web-and-mcp.md). Bind to trusted school origin and active membership/session, use existing request protections and keep credentials out of responses. Verify existing logout behavior in `crates/app/src/web/auth.rs` and complete revocation where required. (FR-014–FR-016)
- [x] T028 [P] [US2] Gate the web enable control on usable deployment configuration in `crates/worker/src/lib.rs` and `crates/worker/src/push.rs` using existing CI inputs. Preserve provider allowlists, native adapters and low-cost queued scope; exercise incomplete configuration without logging values. (FR-014–FR-017, FR-019)
- [x] T029 [US2] Extend the existing status/enable/stop flows and legacy-scope reconciliation in `static/js/inbox-push.js`, `static/sw.js` and `crates/app/templates/inbox/preferences.html`. Offer iOS/iPadOS Home Screen instructions, permission recovery and explicit opt-in even if browser permission already exists. Avoid duplicate subscriptions and browser-wide unsubscribe for a one-role stop. (FR-013, FR-014, FR-016, FR-020)
- [x] T030 [US2] Add the proactive offer to the signed-in school shell in `crates/app/templates/layouts/app.html`, `crates/app/templates/notifications/_web_push_offer.html` and `static/js/inbox-push.js`. Evaluate on entry, restored session and visibility return using the active role, route to installation or recovery when needed, and call the browser permission API only inside the Enable action. Defer while an active form would be interrupted. (FR-013, FR-018, FR-020)
- [x] T031 [US2] Persist Later, dismissal and completed permission choices in `static/js/inbox-push.js` per [browser state](data-model.md#browser-state-and-shared-preferences). Scope the marker to origin, opaque membership and browser versus standalone, reconcile shared-tab state and preserve the Account retry path. Skip already-enabled or unsupported contexts and leave a sender outage eligible for a later visit. (FR-013, FR-014, FR-016, FR-020)
- [x] T032 [US2] Add shared translations for the offer, Later, Enable, Home Screen steps, available/blocked/recovery states and unavailable delivery in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`. Verify Arabic reading order and accessible dismiss/focus behavior. (FR-013, FR-014, FR-018, FR-020)
- [ ] T033 [US2] Apply live source authority, relevance, category and session checks at claim and push link resolution in `crates/db/src/inbox/staff_dispatch.rs`, `crates/db/src/inbox/dispatch_scope.sql`, `crates/app/src/inbox/delivery.rs` and `crates/app/src/api/inbox.rs`. Close verified gaps against 037's full event matrix via existing producers and queues, preserving grouping, cancellation links, privacy-safe wording, retry behavior and email exclusions. (FR-011, FR-015, FR-016)
- [ ] T034 [US2] Verify the fictional web path uses only the existing demo mailbox sender in `crates/app/src/demo/inbox_delivery.rs` and add a no-provider-call/visit-isolation case in `crates/app/tests/demo_mailbox.rs`. Ensure demo use adds no real subscription. (FR-017, SC-006)

**Checkpoint** — The web onboarding and delivery path works for an eligible teacher or guardian without using the direction's center. A real-device delivery claim still requires T041.

## Phase 5 — User Story 3: Control notification preferences (P2)

**Goal** — Account and the center lead to one school-role preferences destination, with separate browser controls, category choices and email fallback.

**Independent test** — Open web and native preferences for the same membership, stop delivery on one browser and change an optional category. Verify the category syncs, a second role/device is isolated as applicable, and source access and existing email fallback rules remain correct.

### Tests

- [ ] T035 [P] [US3] Add cross-client consent, mandatory category, per-context browser stop, direct Account entry for a non-direction role, native Back state and email fallback checks in `tests/e2e/notification-preferences.spec.ts`, `tests/access/tests/notifications.rs` and `ios/ManbitnaTests/Inbox/NotificationCategoriesTests.swift`. (FR-001, FR-004, FR-005, FR-014, FR-016, SC-003, SC-005)

### Implementation

- [x] T036 [US3] Wire the authenticated Account shortcut and canonical/legacy settings routes in `crates/app/src/web/account.rs`, `crates/app/templates/account/sessions.html` and `crates/app/src/web/inbox/preferences.rs`. Give the proactive offer and center the same destination; resolve membership from trusted context and support signed-in web roles outside the center. (FR-001, FR-004, FR-013, FR-014, FR-020)
- [x] T037 [US3] Present per-device status, shared category preferences and separate email fallback in `crates/app/templates/inbox/preferences.html` and `crates/app/src/web/inbox/preferences.rs` using `crates/db/src/notifications.rs` and the existing 005 consent operations. Reuse stored values, show required states and reject changes to mandatory categories. Preserve email eligibility and the exclusions for child items and category-off alone. (FR-004, FR-005, FR-014, FR-018, SC-005)
- [ ] T038 [P] [US3] Finish caller-aware Back and shared preference reload in `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt` and `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`. Preserve the existing Account links and native controls while reflecting web changes for the same membership. (FR-004, FR-005, FR-018, SC-005)

**Checkpoint** — A user can reach preferences and manage eligible delivery settings even with the center or Web Push disabled for their role/device.

## Phase 6 — Polish and cross-cutting validation

- [ ] T039 Register both native surfaces in `tools/tokens/src/parity.rs`. Run the access binary, API and MCP contract checks, demo/isolation and log privacy cases, generated-client builds and parity checks in `specs/041-notification-center/quickstart.md`. (FR-003, FR-010, FR-012, FR-016–FR-019, SC-003, SC-006)
- [ ] T040 Measure list, unread badge, open, bulk reads, onboarding startup, device reconciliation and dispatch at representative pilot volume. Record query plans and Worker CPU/subrequests, DB round trips, page JS and usable Home timings in `specs/041-notification-center/checklists/validation.md`. Verify the ceilings in `specs/041-notification-center/plan.md`. (FR-009, FR-013, FR-019, SC-002, SC-006)
- [ ] T041 Run fictional staging validation in `specs/041-notification-center/quickstart.md` and record results in `specs/041-notification-center/checklists/validation.md`: Android and installed iPhone closed-site delivery, supported desktop, iOS pre-install/standalone offers, first and resumed login, Later, blocked permission, stale links, revoked roles and isolated school origins. Record queue recovery, complete sender inputs and applicable rollout gates. (FR-013–FR-020, SC-003–SC-006)
- [ ] T042 Validate the approved screens and push copy with Arabic-speaking school staff using fictional accounts and the timed director journey. Record RTL, large text, narrow mobile web and focus-order evidence in `specs/041-notification-center/checklists/validation.md`. (FR-018, FR-019, SC-001, SC-006)
- [x] T043 Update rollout readiness in `specs/README.md` and `specs/041-notification-center/checklists/validation.md` from the measured evidence, including privacy and no-real-data gates. Keep failed or pending checks open. (FR-017, FR-019, SC-001–SC-006)

## Dependencies and execution order

- Setup T001–T002 precedes the foundation. T003 precedes T004; T004 precedes T005–T006. Ship T004 and T006 together.
- US1 starts after the foundation. Establish T007–T011 before the corresponding implementation. The five producer tasks T012–T016 can proceed independently after T005. Integrate their source checks in T017, then implement T018–T019. T020 is independent of those changes. T021–T024 consume the stable contracts and services; coordinate native integration together.
- US2 can develop without the center after the foundation. Establish T025–T026 first. T027 and T028 gate the browser path. T029 precedes T030–T031. T032 shares the Fluent files with T020 and follows that write. T033 follows source predicate availability from T017 for shared staff checks, while Web Push settings and onboarding can be tested independently. T034 completes demo integration.
- US3 can write tests once the foundation is available. The final web preferences UI and shortcut build on US2 registration operations, and the center shortcut consumes US1 routing. Run T035 before T036–T038. T038 follows T022–T023 before editing native preferences. Close the final phase after the feature paths work. T040–T042 write distinct subsections of one validation record and must serialize edits to that document.
- Do not gate browser registration on having center access. Do not enable a product release until T039–T043 record the required results.

### Parallel examples

| Story | Independent work | Join point |
| --- | --- | --- |
| US1 | Split T008–T011 by API, browser, native and MCP. Split the five source producers after T005. Android and iPhone integrations can run together after the contract stabilizes. | Common feed and source-authority tests |
| US2 | Split T025 and T026 by in-browser onboarding versus server/adapter checks. The environment gate T028 can be developed while registration operations are being defined. | Browser enable and closed-site delivery |
| US3 | Develop native preference parity T038 independently of the web preference templates once both native center routes exist. | Cross-client role consent and preference-state checks |

## Implementation strategy

1. Ship the shared foundation with fictional data and validate US1 as the first demonstrable slice.
2. Add US2 as the second P1 slice, including T030–T031 in the rollout unit. Validate the first eligible session and resumed session with Web Push independent of the center.
3. Complete US3's shared settings paths and source-preserving consent behavior. Native parity and actual mobile-browser delivery are release gates for the full feature.

## Subjects (FR-006, issue 168)

- [x] T044 Subject of each entry in the one visibility statement, one `subject()` for the page and the API, absence date in the cover target, with access tests per kind
- [x] T045 Android and iPhone: show the subject and open the cover desk on the date of the target
