# Tasks: 031 School Conversations

**Input**: Design documents from `/specs/031-school-conversations/`
**Prerequisites**: `spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/openapi.yaml`, `contracts/live.md`, `quickstart.md`

## Phase 1: Setup & Prototype (Completed in PR #65)

- [x] T001 Build RTL workspace and fictional catalog under `design/mockups/031-school-conversations/` (FR-007).
- [x] T002 [US1] Demonstrate official answers, useful votes, and separate private/public drafts in `design/mockups/031-school-conversations/app.js` (FR-002–003).
- [x] T003 [US2] Add group creation, chat, poll, and non-operational partnership storyboard in `design/mockups/031-school-conversations/app.js` (FR-004–005, FR-008).
- [x] T004 [US3] Add notice publishing, policy, and closure controls in `design/mockups/031-school-conversations/app.js` (FR-001, FR-006).
- [x] T005 Exercise `specs/031-school-conversations/quickstart.md` prototype flows and capture desktop/phone previews.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Schema, RLS, domain rules, contracts, translations, and navigation plumbing required by every user story.

- [x] T006 Create tenant-isolated schema, constraints, indexes, and RLS policies in `migrations/0081_school_conversations.sql` implementing `data-model.md` entities and constrained fields: `inbox_drafts.discussion_enabled`, `inbox_notices.discussion_enabled`, `conversation_settings.{group_chat_enabled,notice_discussions_enabled}`, `conversations.{kind,name,purpose,state,access_generation,last_change_pos,last_post_pos,pinned_text}`, `conversation_segments.{segment_kind,group_id,membership_id,starts_on,ends_on}`, `conversation_member_windows.{history_from_pos,ended_at}`, `conversation_posts.{post_pos,kind,author_role,body,body_norm,hidden_reason}`, `conversation_poll_options.{option_index,label}`, `conversation_votes.{vote_kind,poll_option_id,active}`, `conversation_changes.{change_pos,change_kind}`, `conversation_participation.{last_read_pos,muted}`, `conversation_reports.{reason,status}`, `conversation_moderation_events.{action,reason}`, `conversation_write_receipts.{client_id,payload_digest}`, and `conversation_delivery_outbox.{channel,change_pos}`.
- [x] T007 [P] Implement pure domain types, policy actions (`ViewConversations`, `CreateConversationRoom`, `ManageConversationSettings`), cursor signing/validation, preview-token digesting, guardian attribution rules, and input validation in `crates/domain/src/conversations.rs`, `crates/domain/src/policy.rs`, and `crates/domain/src/lib.rs` (FR-001–006, FR-009, FR-011).
- [x] T008 [P] Extend `specs/005-school-inbox/contracts/openapi.yaml` with `discussionEnabled` on drafts/notices and `discussionConversationId` on notice detail, register `Conversations031` in `ios/ManbitnaAPI/Package.swift` and `ios/ManbitnaAPI/sync-contracts.sh`, and wire OpenAPI generation in `android/api/build.gradle.kts` (FR-001–002).
- [x] T009 [P] Add all Arabic, English, and French Fluent strings for conversations, visibility warnings, moderation, polls, settings, and non-operational partnership preview in `locales/ar.ftl`, `locales/en.ftl`, and `locales/fr.ftl`, and export to Android `strings.xml` and iOS `Localizable.xcstrings` via `cargo run -p i18n-export` (FR-007).
- [x] T010 Implement shared database access eligibility, live segment/notice verification, member history-floor windows (`conversation_member_windows`), conversation settings (`conversation_settings`), write receipts (`conversation_write_receipts`), and audit event wiring in `crates/db/src/conversations/mod.rs`, `crates/db/src/conversations/access.rs`, `crates/db/src/conversations/settings.rs`, `crates/db/src/audit.rs`, `crates/db/src/audit_trail.rs`, and `crates/db/src/lib.rs` (FR-002, FR-004, FR-010–011).

**Checkpoint**: Migration applies cleanly, domain unit tests pass, OpenAPI contracts sync cleanly, and core DB eligibility/settings compile.

---

## Phase 3: User Story 1 - Ask once or ask privately (Priority: P1) 🎯 MVP

**Goal**: Enable opt-in public recipient-only discussions on general 005 notices with official answers, useful votes, and strictly isolated 005 private threads & drafts.

**Independent Test**: Publish a general notice with discussion enabled and another private-only; verify recipients see questions, one-level answers, official publisher badge, useful votes, and separate private drafts without leaking private threads or triggering 005 acknowledgements.

- [x] T011 [US1] Extend 005 draft/notice DB queries in `crates/db/src/inbox/notices.rs`, `crates/db/src/inbox/publish.sql`, `crates/db/src/inbox/read_notice.sql`, and `crates/domain/src/inbox.rs` to persist `discussion_enabled`, enforce `notice_discussions_enabled` & non-student general notice constraints, atomically create the `notice_discussion` row in `conversations`, and expose `discussion_conversation_id` only to eligible adult readers (FR-001–003, FR-011).
- [x] T012 [US1] Implement notice-discussion posting (questions, one-level answers, publisher `is_official_answer`), `useful` voting, monotonic read tracking (`conversation_participation`), and cursor-scoped change reading in `crates/db/src/conversations/posts.rs` (FR-002–003, FR-005).
- [x] T013 [US1] Expose `discussionEnabled` / `discussionConversationId` in `crates/app/src/api/inbox.rs` and implement the core conversations JSON API routes (`GET conversations`, `GET conversations/{id}/changes`, `POST conversations/{id}/posts`, `PUT conversations/{id}/me`, `PUT conversations/{id}/posts/{postId}/vote`) in `crates/app/src/api/conversations.rs` and `crates/app/src/api/mod.rs` (FR-001–003).
- [x] T014 [US1] Extend notice compose & notice detail web handlers and Askama templates in `crates/app/src/web/inbox.rs`, `crates/app/templates/inbox/`, and `static/js/conversations.js` to add the private-only default policy toggle, discussion vs private-reply switcher, official-answer badge, useful votes, destination label, and strictly isolated in-memory drafts keyed by `(school, role, conversation, visibility, parent)` (FR-001–003, FR-007).

---

## Phase 4: User Story 2 - Coordinate a group (Priority: P1)

**Goal**: Authorised organisers (office + teachers within remit) preview deduplicated reach and create segment-backed group rooms with chronological chat, quoted replies, single `أعجبني` reaction, single-choice polls (2–6 options), pinned context, mute, unread counts, and Arabic search.

**Independent Test**: Create a room combining overlapping segments, verify unique reach and preview token check, send messages, quote, react, create & vote in a poll, mute, search in Arabic, and revoke/rejoin a member to verify access denial & history floor.

- [x] T015 [US2] Implement organiser options, deduplicated segment preview with signed `previewToken`, room creation (`conversation_segments` + initial `conversation_member_windows`), quoted replies, `like` toggle, poll creation (`conversation_poll_options`) & single-choice aggregate voting (`conversation_votes`), and Arabic-normalised search (`conversation_posts.body_norm`) in `crates/db/src/conversations/rooms.rs`, `crates/db/src/conversations/posts.rs`, and `crates/db/src/conversations/search.rs` (FR-004–005).
- [x] T016 [US2] Wire `GET conversations/options`, `POST conversations/preview`, `POST conversations`, and `GET conversations/search` in `crates/app/src/api/conversations.rs` (FR-004–005).
- [x] T017 [US2] Add the web conversations workspace (`/s/{slug}/{role}/conversations` and `/s/{slug}/{role}/conversations/{id}`), navigation entry in `crates/app/src/nav.rs` and `crates/app/src/page.rs`, Askama templates in `crates/app/templates/conversations/`, component styles in `static/css/conversations.css`, and the non-operational inter-school partnership storyboard dialog in `crates/app/src/web/conversations.rs` (FR-004–005, FR-007–008).

---

## Phase 5: User Story 3 - Publish and moderate (Priority: P2)

**Goal**: Provide reporting, moderation (hide with reason, pin/unpin, close/reopen, archive, transfer moderator, automatic pause when last active moderator leaves), linked corrections, and per-school opt-in toggles.

**Independent Test**: Toggle school opt-in flags, report a post, hide it with reason (confirming original stays in DB/audit while quotes/pins/search suppress it), close discussion while confirming 005 private threads remain open, issue a linked correction, and deactivate the moderator to confirm automatic pause.

- [x] T018 [US3] Implement reporting (`conversation_reports`), moderation actions (`hide_post`, `pin_post`, `unpin_post`, `close`, `reopen`, `archive`, `assign_moderator`), linked corrections (`kind = 'correction'`, `corrects_post_id`), automatic pause when moderator loses active staff status, and append-only audit/moderation event recording in `crates/db/src/conversations/moderation.rs` (FR-006, FR-011).
- [x] T019 [US3] Wire `GET/PUT conversations/settings`, `GET/POST conversations/{id}/reports`, and `POST conversations/{id}/actions` in `crates/app/src/api/conversations.rs` and expose moderation controls, report modal, linked correction flow, and school opt-in switches in `crates/app/src/web/conversations.rs`, `crates/app/src/web/inbox.rs`, and `crates/app/templates/conversations/` (FR-006, FR-011).

---

## Phase 6: User Story 4 - Stay in sync on a phone & Live Delivery (Priority: P1)

**Goal**: Deliver real-time generic refresh signals through a hibernating Cloudflare Durable Object (`SchoolLive`) and local devserver WebSocket hub, backed by the transactional outbox, `EVENTS_QUEUE`, cron sweep, session invalidation, and OpenTofu/wrangler deployment config.

**Independent Test**: Connect two authenticated clients to `/api/v1/m/{membershipId}/conversations/live` (`manbitna.live.v1`), commit a post, verify generic `{"v":1,"type":"refresh"}` wake without payload leakage, test idempotent retry with duplicate `clientId` and payload conflict (409), revoke membership and verify socket closure + 404 + state clear, and confirm HTTP refresh works when live transport returns 503.

- [x] T020 [US4] Implement the transport-agnostic `LiveNotifier` port, HMAC tag derivation, outbox dispatch/recovery (`conversation_delivery_outbox`), and demo mailbox push routing in `crates/db/src/conversations/outbox.rs`, `crates/app/src/conversations/mod.rs`, `crates/app/src/conversations/live.rs`, `crates/app/src/conversations/delivery.rs`, and `crates/app/src/demo/inbox_delivery.rs` (FR-007, FR-009–010).
- [x] T021 [US4] Implement the hibernating Cloudflare Durable Object `SchoolLive` (`accept_websocket_with_tags`, minimal expiry attachment, close 1008 on unexpected client frames, `/internal/wake`, `/internal/invalidate`), Worker WebSocket upgrade handler, `EVENTS_QUEUE` conversation delivery handling, and `outbox_sweep` scheduling in `crates/worker/src/live.rs`, `crates/worker/src/lib.rs`, `crates/worker/src/events.rs`, `crates/worker/src/schedule.rs`, and `crates/worker/src/runtime.rs` (FR-009–010).
- [x] T022 [US4] Implement the local in-process WebSocket hub (`LocalLiveHub`) and `/api/v1/m/{membershipId}/conversations/live` route in `crates/devserver/src/main.rs` and hook membership/session revocation in `crates/app/src/api/admin/memberships.rs` to call `LiveNotifier::invalidate_sessions` (FR-009–010).
- [x] T023 [P] [US4] Declare the `CHAT_LIVE` Durable Object binding, `v1-school-live` SQLite class migration, and `CONVERSATIONS_LIVE_ENABLED` variable in `infra/modules/cloudflare/{variables.tf,outputs.tf}`, `wrangler.dev.jsonc`, `tools/deploy/render-wrangler.sh`, and `tools/deploy/test-render-wrangler.py` (FR-009–011).
- [x] T024 [US4] Complete `static/js/conversations.js` WebSocket client (`manbitna.live.v1`, jittered exponential backoff ≤ 60s, coalesced HTTP `/changes` sync, optimistic pending/failed send retry with `clientId`, context-change/401/404 state wipe) and verify compressed JS budget stays ≤ 30 KB (FR-009–010).

---

## Phase 7: Native Android & iPhone Parity (FR-007, 017 FR-003)

**Goal**: Deliver full native Android (Jetpack Compose) and iPhone (SwiftUI) screens with identical `SchoolPage` parity, generated OpenAPI clients, live WebSocket refresh, draft isolation, and unit tests.

- [x] T025 [P] Implement Android Conversations API client, live WebSocket client, ViewModel, and Compose screens (`ConversationsListScreen`, `ConversationDetailScreen`) in `android/app/src/main/java/com/manbitna/app/api/ConversationsApi.kt` and `android/app/src/main/java/com/manbitna/app/conversations/`, register `SchoolPage.Conversations` & `SchoolPage.ConversationDetail` in `android/app/src/main/java/com/manbitna/app/home/SchoolNavigation.kt`, `OfficeNavigation.kt`, `PageTitles.kt`, and `MainActivity.kt`, and add unit tests in `android/app/src/test/java/com/manbitna/app/conversations/ConversationsViewModelTest.kt` (FR-001–011).
- [x] T026 [P] Implement iPhone Conversations generated client integration (`Conversations031`), ViewModel, and SwiftUI screens in `ios/Manbitna/App/APIClient.swift`, `ios/Manbitna/Navigation/{SchoolNavigation.swift,NavSections.swift}`, `ios/Manbitna/Home/{SchoolPageRouter.swift,RoleShell.swift,RoleHomeView.swift}`, `ios/Manbitna/Pages/Conversations/`, `ios/Manbitna.xcodeproj/project.pbxproj`, and unit tests in `ios/ManbitnaTests/Pages/ConversationsTests.swift`, and update `specs/017-ios-app/contracts/parity.md` (FR-001–011).

---

## Phase 8: Demo Data, Automated Verification & Polish

**Goal**: Complete fictional demo seed, full negative access matrix, app/E2E tests, budget/parity checks, and validation checklist.

- [x] T027 Add fictional Arabic conversation demo data (enabled school settings, trip notice with discussion + official answer + useful votes, trip team room with pin + poll + messages, guardian room with role-only post) in `tools/seed/src/demo/conversations.rs` and wire into `tools/seed/src/demo/mod.rs`, `tests/access/tests/demo_copy.rs`, `tests/access/tests/demo_isolation.rs`, `tests/access/tests/demo_template.rs`, `tests/access/tests/no_context.rs`, and `tests/access/tests/tenant_isolation.rs` (FR-007, 010 FR-012/014).
- [x] T028 [P] Add comprehensive database access and isolation test suite in `tests/access/tests/conversations.rs` and register `mod conversations;` in `tests/access/tests/main.rs` covering: two differently configured schools, student exclusion, role switch, guardian attribution masking, hidden-post suppression with preserved original/audit, private 005 isolation, idempotency & 409 conflict, rejoin history floor, opt-in toggle enforcement, and absence of partnership routes (SC-003, FR-001–011).
- [x] T029 [P] Add app-level HTTP, Web, live notifier, and demo mailbox integration tests in `crates/app/tests/conversations.rs`, `crates/app/tests/demo_mailbox.rs`, and `crates/app/tests/navigation_us1.rs` (FR-001–011, SC-004).
- [x] T030 [P] Add Playwright RTL & interactive E2E tests in `tests/e2e/conversations.spec.ts` covering conversations list, detail, RTL, and zero horizontal overflow on 390px and 1440px (FR-001–011).
- [x] T031 Run all validation suites from `specs/031-school-conversations/quickstart.md`, update `specs/README.md`, and write `specs/031-school-conversations/checklists/validation.md` with observed results and remaining staging/human-review items.

---

## Phase 9: New-message menu and audience picker on phones (FR-012, FR-013)

**Goal**: Let directors and staff start an announcement from the conversations tab, and replace the per-class two-button audience list with a grouped, searchable picker. Web unchanged.

- [x] T032 [P] iPhone: the create button of `ios/Manbitna/Pages/Conversations/ConversationsViews.swift` opens a choice of إعلان (005 compose route `SchoolRoute(.Inbox, relatedId: "compose")`) and مجموعة, each gated per FR-012; the room sheet uses the grouped picker in `ios/Manbitna/Pages/Conversations/AudiencePicker.swift`; selection logic tested in `ios/ManbitnaTests/Pages/ConversationsTests.swift` (FR-012, FR-013).
- [x] T033 [P] Android: same in `android/app/src/main/java/com/manbitna/app/conversations/{ConversationsScreen.kt,AudiencePicker.kt}`, with an `onNewNotice` argument passed by `home/RoleShell.kt` and `MainActivity.kt` (`SchoolRoute(SchoolPage.Inbox, COMPOSE_ID)`); selection logic tested in `android/app/src/test/java/com/manbitna/app/conversations/AudienceSelectionTest.kt` (FR-012, FR-013).
- [x] T034 Add the picker's strings to `locales/{ar,en,fr}.ftl` and their Android and iOS outputs (`cargo run -p i18n-export -- --check`), and fix the direction of forward chevrons in the conversations screens (FR-007).

## Dependencies & Execution Order

- **Phase 2 (T006–T010)** blocks all user story work (`T006` migration first; `T007`, `T008`, `T009` in parallel; `T010` after `T006` & `T007`).
- **Phase 3 (US1: T011–T014)** is the MVP vertical slice and can be validated independently.
- **Phase 4 (US2: T015–T017)** and **Phase 5 (US3: T018–T019)** build on Phase 2/3 DB & API modules.
- **Phase 6 (US4: T020–T024)** adds live Durable Object + Devserver WebSocket + Infra (`T023` parallelizable).
- **Phase 7 (T025–T026)** Android & iPhone screens can be built in parallel after `T008` + `T009` + API routes stabilize.
- **Phase 8 (T027–T031)** validates demo coverage, full negative access matrix, E2E, budgets, and parity.

Remaining mobile push integration and validation are tracked in [037 T059–T061](../037-mobile-push-notifications/tasks.md).
