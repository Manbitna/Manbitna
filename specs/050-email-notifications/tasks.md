# Tasks: Email and Push for Every Notification

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/)

Tests are included: the constitution requires access tests, and FR-023 requires a content test. Migration numbers assume `0102` is still last; renumber if not.

## Phase 1: Setup

- [X] T001 Add the OpenAPI delta from `contracts/openapi.yaml` and the title fields from `contracts/messages.md` to the API contract sources the Android and iPhone clients are built from (`specs/005-school-inbox/contracts/openapi.yaml`, `specs/030-suggestion-box/contracts/`, `specs/037-mobile-push-notifications/contracts/openapi.yaml`)

## Phase 2: Foundational (titles, FR-019 to FR-022)

Blocks US1: several approved lines name a title.

- [X] T002 Migration `migrations/0104_titles.sql`: `title` per `data-model.md` Titles on `inbox_notice_revisions`, `inbox_drafts`, `suggestions`, `inbox_threads`, with grants
- [X] T003 Title validation (trim, 1 to 120, empty means none) with unit test in `crates/domain/src/notifications.rs`
- [X] T004 Read and write titles, including notice correction, in `crates/db/src/inbox/{notices,revisions,threads}.rs`, `publish.sql`, `read_notice.sql` and `crates/db/src/suggestions.rs`
- [X] T005 Title in JSON requests and reads in `crates/app/src/api/{inbox,suggestions}.rs`, tests in `crates/app/tests/{inbox,suggestions}.rs`
- [X] T006 [P] Web title field with FR-022 hint, and titles in lists and item pages, in `crates/app/templates/inbox/{compose,list,notice,threads,thread}.html`, the suggestion templates, and `crates/app/src/web/{inbox.rs,inbox/,suggestions.rs}`
- [X] T007 [P] Android title field, hint and display in `android/app/src/main/java/com/manbitna/app/inbox/{ComposeNoticeScreen,EnquiryScreen,InboxScreen,NoticeScreen,ThreadScreen,OfficeThreadsScreen}.kt`, `suggestions/SuggestionsScreen.kt`, `android/api/.../inbox/InboxApi.kt`, `app/api/SuggestionsApi.kt`
- [X] T008 [P] iPhone title field, hint and display in `ios/Manbitna/Pages/Inbox/{ComposeViews,InboxPages,NoticeViews,ThreadViews,InboxService}.swift` and `ios/Manbitna/Pages/Suggestions/`
- [X] T009 [P] Title on the connector's notice draft, thread and suggestion tools that write or read them in `crates/app/src/mcp/{catalog,body_types,dispatch}.rs`, test in `crates/app/tests/mcp.rs`
- [X] T010 [P] Title strings in `locales/{ar,fr,en}.ftl` and demo titles in `tools/seed/src/demo/{inbox,suggestions}.rs`

## Phase 3: US1 - Know why the phone buzzed (P1, MVP)

**Goal**: every push says what happened, exactly as `contracts/content.md`.
**Test**: trigger each row and version; compare the push text on Android, iPhone and web.

- [X] T011 [US1] Content test in `crates/app/tests/message_content.rs`: every row and version of `contracts/content.md`, line, detail labels and order, from fixed facts; also the shorter line when an optional fact is missing
- [X] T012 [US1] Builder in `crates/app/src/inbox/message.rs` (it needs the school date formatter and Fluent): facts (`data-model.md` Message facts) to line and details, 60-character title cut (research R7)
- [X] T013 [US1] `notify-*` and `notify-label-*` keys in `locales/{ar,fr,en}.ftl`, Arabic verbatim from `contracts/content.md`, with gender and plural selectors for every variant in its «Other forms» section
- [ ] T014 [US1] Facts for notices and their corrections and reminders, attendance, arrival, register reminder, cover and absence in `crates/db/src/inbox/facts.rs`
  - Done: notices, corrections, reminders (`facts.rs`). Left: attendance, arrival, register, cover, absence.
- [ ] T015 [US1] Facts for presence requests, behaviour notes, extra sessions, session cancellations and activities (old values from their event records) in `crates/db/src/inbox/facts.rs`
- [ ] T016 [US1] Facts for threads, conversations, suggestions, progress and every staff alert in `crates/db/src/inbox/facts.rs`
  - Done: threads, conversations, suggestions. Left: progress and staff alerts.
- [ ] T017 [US1] Keep the version (published, corrected, reminded, changed, cancelled, restored, call requested) distinguishable on each intent and alert where source data cannot tell, in `migrations/0105_alert_note_pupil.sql` and the producers under `crates/db/src/` (`data-model.md` `inbox_alert_intents.variant`, `staff_alerts.variant`)
- [ ] T018 [US1] Use the builder at claim time, replacing `prompt_key`, in `crates/app/src/inbox/delivery.rs`, `crates/db/src/inbox/{dispatch,staff_dispatch}.rs`
  - Done: inbox dispatches. Left: staff alert dispatches.
- [ ] T019 [US1] Access tests in `tests/access/tests/notification_content.rs` (add `mod` in `tests/access/tests/main.rs`): two schools, unrelated guardian, ended link, two children, no reason, note, message text, mark or amount in any line
  - Done: notice facts and school isolation in `notification_content.rs`; feature facts asserted in `notifications.rs`. Left: guardian, ended-link, two-children and no-private-text checks.

## Phase 4: US2 - Choose email per category (P2)

**Goal**: email switch per category and role, off by default.
**Test**: email on for one category; only its events reach the demo mailbox.

- [ ] T020 [US2] Migration `migrations/0105_email_preferences.sql`: table and RLS per `data-model.md`; `staff_alert_dispatches` channel; drop the push-only check on feature dispatches; backfill per research R3
- [ ] T021 [US2] Read and write email preferences in `crates/db/src/notifications.rs`; category policy (mandatory push locked, email free) with test in `crates/domain/src/notifications.rs`
- [ ] T022 [US2] Email rows beside push rows, no fallback, in `crates/db/src/inbox/{dispatch,feature_scope.sql,dispatch_scope.sql}` (keep the registration cursor correct)
- [ ] T023 [US2] Email rows, claim and recovery for staff alerts in `crates/db/src/inbox/staff_dispatch.rs`
- [ ] T024 [US2] Send and record email for all paths in `crates/app/src/inbox/delivery.rs`; replace fallback tests in `crates/app/tests/inbox.rs`
- [ ] T025 [US2] API per `contracts/openapi.yaml`, retiring the old `inbox/preferences/email` write without breaking installed apps, in `crates/app/src/api/inbox.rs`
- [ ] T026 [P] [US2] Web switches in `crates/app/templates/inbox/preferences.html` and `crates/app/src/web/inbox/preferences.rs`, as in the mockup; switches disabled with the reason when there is no verified address (FR-006)
- [ ] T027 [P] [US2] Android switches in `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt`; switches disabled with the reason when there is no verified address (FR-006)
- [ ] T028 [P] [US2] iPhone switches in `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`; switches disabled with the reason when there is no verified address (FR-006)
- [ ] T029 [P] [US2] Connector tools `notification_preferences_get` and `_set` in `crates/app/src/mcp/`
- [ ] T030 [US2] Demo preferences in `tools/seed/src/demo/inbox.rs`; every event's email in the demo mailbox (`crates/app/tests/demo_mailbox.rs`)
- [ ] T031 [US2] Access tests for preferences and email eligibility in `tests/access/tests/notification_content.rs`
- [ ] T032 [US2] Tests in `crates/app/tests/inbox.rs`: one email per event and recipient, 15-minute grouping, retry limits, nothing sent after 23 hours (FR-015)

## Phase 5: US3 - Details and leaving (P3)

**Goal**: subject, details, button and footer as approved.
**Test**: open each email in the demo mailbox; follow both links.

- [ ] T033 [US3] Detail table, button «فتح في منبتنا», category line and preference link in `crates/app/templates/email/inbox.html` and `render_inbox_alert` in `crates/app/src/mail.rs` (text part too)
- [ ] T034 [US3] Preference link per role and safe "unavailable" page after access ends, tests in `crates/app/tests/inbox.rs`

## Phase 6: Release gates and polish

- [ ] T035 Daily email limit from a Worker variable (research R5) in `crates/app/src/{mail.rs,ops.rs}`, `crates/worker/src/{runtime.rs,consumer.rs}`, `infra/`
- [ ] T036 Skipped-for-quota emails visible in the operator console without content (FR-016) in `crates/app/src/ops.rs` and `crates/app/src/web/ops.rs`
- [ ] T037 Run `quickstart.md`, `cargo run -p tokens -- parity`, Android and iPhone tests; measure subrequests and CPU of one dispatch batch
- [ ] T038 Gates before real use, recorded in `specs/050-email-notifications/plan.md`: paid email plan with its price, Arabic review by a school user, data-handling decision

## Dependencies

Setup, then titles (T002 first), then US1, US2, US3, polish. US2 needs US1's builder. T026 to T029 need T025. T033 needs T012 and T024.

**Parallel**: T006 to T010 together after T005; T026 to T029 together after T025.

**MVP**: phases 1 to 3 (richer push, no email). It can ship alone.
