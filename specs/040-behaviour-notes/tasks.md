# Tasks: Student behaviour notes (040)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md),
[contracts/mcp-tools.md](contracts/mcp-tools.md), [quickstart.md](quickstart.md)

Tests are required by the constitution for school data. Each task names its layer (**DB**, **Domain**,
**Server**, **Web**, **API**, **MCP**, **Android**, **iOS**, **Seed**, **Tests**) so layers can run in parallel.
`[F-005]`, `[F-037]`, `[F-027]` mark tasks that need that Foundation piece merged first (plan, Summary).
`<android>` = `android/app/src/main/java/com/manbitna/app`. Progress = checked boxes / all boxes.

## Phase 1: Setup

- [X] T001 Check that the Foundation phase is merged (F-005 item types and per-pupil audience, F-037 «ملاحظات المعلّمين» category with send-time filtering, F-027 «يحتاج انتباهك» list) and write the real paths of its item-type registry and card registry into the "Shared files" table of `specs/040-behaviour-notes/plan.md`
- [X] T002 [P] **iOS**: add `Behaviour040` to `modules` in `ios/ManbitnaAPI/Package.swift` and its copy pair to `ios/ManbitnaAPI/sync-contracts.sh`, then run the script to copy `specs/040-behaviour-notes/contracts/openapi.yaml` into `ios/ManbitnaAPI/Sources/Behaviour040/`

## Phase 2: 040 core (blocks every story; not the shared Foundation)

- [X] T003 **DB**: create `migrations/NNNN_behaviour_notes.sql` (next free number) with the enums and the six tables of `data-model.md`, their constraints (`behaviour_notes.client_note_id` uniqueness, `behaviour_notes.student_id` (one pupil per row), `behaviour_note_items.note_id` and `behaviour_note_items.item_id` uniqueness, `behaviour_notes.author_role`, `behaviour_notes.audience`, `behaviour_note_versions.version`, `behaviour_note_versions.kind`, `behaviour_note_versions.motives`, `behaviour_note_versions.body`, `behaviour_note_versions.reason`, `behaviour_note_events.kind`, `behaviour_note_events.reason`, `behaviour_note_events.direction_word`, `behaviour_note_staff_messages.body`), composite foreign keys, SELECT and INSERT grants only, `app.enable_tenant_rls` and the read policy of `data-model.md` "Row-level security" (FR-030, FR-042)
- [X] T004 **DB**: in the same migration, the SQL functions (including `app.behaviour_note_for_item`), each revoked from `PUBLIC`, `EXECUTE` to `manbitna_app` only where the app calls it; if the contact purpose enum needs a value, `ALTER TYPE … ADD VALUE 'behaviour_note'` (research §10) (FR-042)
- [X] T005 [P] **Domain**: `crates/domain/src/behaviour.rs` with unit tests: kinds, preset motive keys per kind plus `<kind>.other` (FR-006), text rules for `data-model.md` `behaviour_note_versions.body` and `behaviour_note_versions.reason`, the author's correction window (FR-027), the two card rules (FR-044); module line in `crates/domain/src/lib.rs`
- [X] T006 [P] **Domain**: `WriteBehaviourNote` (assigned or covering teacher, director) and `DirectBehaviourNotes` (Director role only, FR-019) in `crates/domain/src/policy.rs` with role tests (administrator, finance officer, guardian, student refused)
- [X] T007 [P] **Server**: Arabic copy first, then French and English, in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`: kinds, every preset as one message with a `$gender` selector (research §5), compose, audience, preview, hints («لا تكتب تفاصيل صحية», do not name other pupils), states, direction actions, guardian labels, card titles; then regenerate the mobile catalogs with `tools/i18n-export` (FR-005 to FR-008)
- [X] T008 **DB**: `crates/db/src/behaviour/mod.rs` with the access helpers (author still teaches or covers the pupil, viewer holds the Director role) re-checked on every call; module line in `crates/db/src/lib.rs` (FR-026, FR-032)
- [X] T009 **Tests**: add the six tables to `TENANT_TABLES` and `PRIVATE_TABLES` and the new functions to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`; create `tests/access/tests/behaviour_notes.rs` with the two-school isolation test and add `mod behaviour_notes;` to `tests/access/tests/main.rs` (FR-041, FR-042)
- [X] T010 [P] **Web**: `static/css/behaviour.css` with the `bn-*` pieces (kind chip with icon and word, preset tags, family preview card, timeline dots, row button); selected states use the school tint, danger tint only for «حادثة», never the attendance green or red; linked from the 040 templates (FR-005, FR-037)
- [X] T011 **Server**: `crates/app/src/behaviour/mod.rs` skeleton, module line in `crates/app/src/lib.rs`, empty `routes()` in `crates/app/src/web/behaviour.rs` and `crates/app/src/api/behaviour.rs` merged in `crates/app/src/web/mod.rs` and `crates/app/src/api/mod.rs`

**Checkpoint**: migration applies, isolation test passes, layers can start.

## Phase 3: US1 — Note a pupil from the register (P1) 🎯 MVP

**Independent test**: from the register on web, Android and iPhone, one note of each kind, online and offline; marks never lost; each note arrives once.

- [X] T012 [US1] **Tests**: in `tests/access/tests/behaviour_notes.rs`, writing is refused for a teacher not assigned, an ended assignment, an expired cover, an administrator and another school; a repeated `client_note_id` returns the stored note; the same id from another author is a new note (FR-001, FR-003, FR-032)
- [X] T013 [US1] **DB**: `crates/db/src/behaviour/send.rs`: send N notes in one transaction (one multi-row insert into `behaviour_notes` and `behaviour_note_versions`, one outbox row per note), idempotent per `data-model.md` `behaviour_notes.client_note_id`, one row per pupil (`behaviour_notes.student_id`), lesson and group stored in `behaviour_notes.session_ref` and `behaviour_notes.group_id`, audience stored as `behaviour_notes.audience`, motives checked against the kind (`behaviour_note_versions.motives`, `behaviour_note_versions.body`) (FR-006, FR-009, FR-010, FR-043)
- [X] T014 [US1] [F-005] **DB**: compose data (kinds and motives worded per pupil, guardian recipient count from 005's per-pupil audience) and per-row note counts for one lesson in `crates/db/src/behaviour/read.rs` (FR-002, FR-011, FR-012)
- [X] T015 [US1] [F-005] [F-037] **Server**: `crates/app/src/behaviour/delivery.rs`: the queue job that, per note, creates the 005 child-specific item of type `behaviour_note` when the audience includes guardians and inserts its `behaviour_note_items` link and emits teacher-notes pushes to guardians and to current directors (never the actor), and puts 005's reminders to outstanding recipients of a note in the same category; register the job kind in `crates/worker/src/events.rs` and `crates/devserver/src/main.rs` (FR-013, FR-035, FR-043)
- [X] T016 [US1] **Web**: compose sheet `crates/app/templates/behaviour/compose.html` (step 1 kind and motives with count and «أخرى» focus; step 2 audience with no default, family preview, generic-push line) and the `new`, `preview` and send routes in `crates/app/src/web/behaviour.rs` per `contracts/web-routes.md`; after sending, back to the same row with a toast (FR-002, FR-005 to FR-011)
- [X] T017 [US1] **Web**: optional note button and count argument on the `register_row` macro in `crates/app/templates/components/attendance.html` (other callers unchanged); pass it in `crates/app/templates/attendance/teacher/register.html` and `attendance/office/register_office.html` (directors only); counts in `crates/app/src/web/teacher/attendance/registers.rs` and `crates/app/src/web/office/attendance/registers.rs` (FR-002)
- [ ] T018 [US1] **Web**: queue note posts with the register in `static/sw/register.js`, replayed after the register's marks with the same `client_note_id`; a refusal at replay (assignment ended) keeps the note in the queue with its reason and shows it on the register page (FR-003, spec edge case)
- [X] T019 [US1] **Tests**: `crates/app/tests/behaviour_notes.rs`: note from a register row keeps unsent marks, «أخرى» without text refused, 281 characters refused, no default audience, toast and count, compose page RTL at 320 px (FR-002 to FR-011, SC-002)
- [X] T020 [US1] **API**: `getBehaviourCompose`, `previewBehaviourNotes`, `sendBehaviourNotes` in `crates/app/src/api/behaviour.rs` per `contracts/openapi.yaml`; tests in `crates/app/tests/behaviour_notes_api.rs`
- [X] T021 [P] [US1] **Android**: hand-written client `<android>/api/BehaviourNotesApi.kt` for the 040 operations
- [X] T022 [US1] **Android**: optional note action and count on `MbRegisterRow` in `<android>/ui/components/Attendance.kt` (default absent); `<android>/attendance/RegisterScreens.kt` opens the compose sheet and returns to the same row (FR-002)
- [X] T023 [US1] **Android**: compose bottom sheet `<android>/behaviour/ComposeSheet.kt` (kind, motives, text with counter and hint, audience, family preview) (FR-005 to FR-011)
- [X] T024 [US1] **Android**: notes outbox table and Room migration in `<android>/attendance/local/{RegisterDatabase,RegisterStorage,RegisterMigrations}.kt`, synced after the marks in `<android>/attendance/sync/{SyncEngine,RegisterWorkers}.kt`; a refusal keeps the note with its reason (FR-003, spec edge case)
- [X] T025 [US1] **Android**: Paparazzi snapshots of the row and the sheet (RTL, 200 % text, smallest width) and a unit test of outbox order and idempotency
- [X] T026 [P] [US1] **iOS**: optional note action and count on `MbRegisterRow` in `ios/Manbitna/UI/Components/Attendance.swift`; `ios/Manbitna/Pages/Register/RegisterView.swift` opens the compose sheet (FR-002)
- [X] T027 [US1] **iOS**: `ios/Manbitna/Pages/BehaviourNotes/ComposeSheet.swift` using the `Behaviour040` client (FR-005 to FR-011)
- [X] T028 [US1] **iOS**: notes outbox in `ios/Manbitna/Offline/RegisterStore.swift` and `SyncEngine.swift`, synced after the marks (FR-003)
- [X] T029 [US1] **iOS**: XCTest for the sheet, the row and the outbox order
- [X] T030 [US1] **Tests**: parity rows for the register row and compose sheet in `tools/tokens/src/parity.rs`; `cargo run -p tokens -- parity` passes (FR-036)

## Phase 4: US2 — Guardian reads, acknowledges and replies (P1)

**Independent test**: as a linked guardian, open the note from the push, the Home card and the child's page; acknowledge and reply; nothing in «الرسائل».

- [X] T031 [US2] **Tests**: in `tests/access/tests/behaviour_notes.rs`: a guardian reads only notes of linked children through the item; ended link, unverified relative, sibling under another payer, teacher-who-is-parent (two contexts), student account refused; a withdrawn note never opened is gone (FR-018, FR-029, FR-032, FR-033, SC-003)
- [X] T032 [US2] [F-005] **DB**: family copy in `crates/db/src/behaviour/read.rs` through `app.behaviour_note_for_item` (resolved by `data-model.md` `behaviour_note_items.item_id`) (worded motives without `*.other`, text, author, date, versions, withdrawn line; never `behaviour_notes.batch_id`, other pupils or recipients) (FR-011, FR-016, FR-033)
- [X] T033 [US2] [F-005] **Server**: register the `behaviour_note` item type in the Foundation item-type registry: Home card label «قراءة الملاحظة» / «قراءة الإشادة» (calmer tint, secondary button for praise), child's-page section «ملاحظات المعلّمين» right under «طلبات المدرسة», closing rule = acknowledged (FR-014, FR-015)
- [X] T034 [US2] [F-005] **Web**: item page renderer `crates/app/templates/behaviour/family_note.html` with «أؤكّد الاطّلاع» and «ردّ خاص» wired to the 005 item endpoints (FR-016, FR-017)
- [X] T035 [US2] [F-005] [F-037] **Server**: name the note's author as the family-thread participant (005 FR-032), and emit teacher-notes pushes for a guardian acknowledgement or reply (to the author) and for the author's answer (to the guardians still linked), never the private-messages category, never the actor (FR-017, FR-035)
- [X] T036 [US2] **API**: `getFamilyBehaviourNote` in `crates/app/src/api/behaviour.rs`; test in `crates/app/tests/behaviour_notes_api.rs`
- [X] T037 [US2] [F-005] [F-037] **Android**: `<android>/behaviour/FamilyNoteScreen.kt` registered as the `behaviour_note` renderer for the Foundation Home card, child's page and push target; Paparazzi snapshots
- [X] T038 [US2] [F-005] [F-037] **iOS**: `ios/Manbitna/Pages/BehaviourNotes/FamilyNoteView.swift` registered the same way; push opens it through `ios/Manbitna/App/NotificationRouter.swift`; XCTest
- [X] T039 [US2] **Tests**: in `crates/app/tests/behaviour_notes.rs`: the note never appears in «الرسائل» or its count; the push body is only the school name and «لديك تنبيه جديد من المدرسة.»; opening is not acknowledgement; the push opens the note in one tap and acknowledgement takes one more (SC-005); the guardian push lands in the demo mailbox (FR-013, FR-016, FR-035, FR-040, SC-004)

## Phase 5: US3 — The direction handles notes (P1)

**Independent test**: as the director on web and phone, filter the feed, open a direction-only note, do every action; each becomes an event and the teacher sees it.

- [X] T040 [US3] **Tests**: in `tests/access/tests/behaviour_notes.rs`: only the Director role reads the feed and other teachers' notes; an administrator sees none (feed, cards, counts); a teacher sees only her own; calling needs the contact permission; two directors acknowledging at once record one acknowledgement; a director opens a family thread only after recording a reason and an administrator never can (FR-017, FR-019, FR-022, FR-026)
- [X] T041 [US3] **DB**: `crates/db/src/behaviour/direction.rs`: feed with filters and summary (one query, 50 per page), staff reads (`data-model.md` `behaviour_note_reads.membership_id`, `behaviour_note_reads.at`) with per-director unread, acknowledge, follow-up set and clear (`data-model.md` `behaviour_note_events.follow_up_on`), `called` event with `behaviour_note_events.contact_attempt_id` after `crates/db/src/contact.rs::record_outcome`, staff thread messages (`behaviour_note_staff_messages.body`) (FR-019, FR-020 to FR-023)
- [X] T042 [US3] [F-005] **DB**: forward in `crates/db/src/behaviour/direction.rs`: creates the 005 item and its `behaviour_note_items` link when none exists, recipients reviewed per 005 FR-030, `behaviour_note_events.direction_word` and `behaviour_note_events.ack_requested`; ends the author's correction window (FR-021, FR-027)
- [X] T043 [US3] [F-027] **Server**: `crates/app/src/behaviour/cards.rs`: the two card types of FR-044 (incident awaiting a director; follow-up due) registered in the Foundation card registry, Director role only, leaving rules, no text or motives on the card
- [X] T044 [US3] [F-037] **Server**: teacher-notes pushes for a direction acknowledgement or staff-thread reply (to the author) and for the author's staff-thread answer (to directors) in `crates/app/src/behaviour/delivery.rs` (FR-035)
- [X] T045 [US3] **Web**: feed `crates/app/templates/behaviour/feed.html`, detail `detail.html`, forward sheet, follow-up, staff thread and call (reuse `crates/app/templates/students/_call_sheet.html` and the 004 outcome form) in `crates/app/src/web/behaviour.rs`; nav entry «ملاحظات السلوك» with unread badge in `crates/app/src/nav.rs` and its actor flag in `crates/db/src/context.rs` (FR-019 to FR-023, FR-037)
- [X] T046 [US3] **API**: `listBehaviourNotes`, `getBehaviourNote`, `acknowledgeBehaviourNote`, `getBehaviourForwardPreview`, `forwardBehaviourNote`, `setBehaviourFollowUp`, `recordBehaviourContactOutcome`, the two staff-message operations; tests in `crates/app/tests/behaviour_notes_api.rs`
- [X] T047 [US3] **Tests**: in `crates/app/tests/behaviour_notes.rs`: author sees «اطّلعت المديرة» (worded for the director), forward sends the author's text unchanged with the signed word, follow-up notifies nobody, cards appear and leave as FR-044 says, uniform rows with at most two motive chips
- [X] T048 [US3] **Android**: `<android>/behaviour/{FeedScreen,NoteDetailScreen,ForwardSheet}.kt` (call through `<android>/ui/MbCallSheet.kt`), entry in `<android>/home/SchoolSections.kt`, deep link in `<android>/MainActivity.kt`; Paparazzi snapshots
- [X] T049 [US3] **iOS**: `ios/Manbitna/Pages/BehaviourNotes/{FeedView,NoteDetailView,ForwardSheet}.swift` (call through `Pages/Student/StudentCallSheet.swift`), entry in `ios/Manbitna/Navigation/NavSections.swift`, link in `ios/Manbitna/App/LinkRouter.swift`; XCTest
- [X] T050 [US3] **Tests**: parity rows for feed, detail and forward in `tools/tokens/src/parity.rs`

## Phase 6: US4 — Several pupils at once (P2)

**Independent test**: tick a boy and a girl, one note with two motives; two records, each family's copy worded for its own child, no other name.

- [X] T051 [US4] **Tests**: in `tests/access/tests/behaviour_notes.rs`: each family's copy of a multi-pupil note names only its child, never `behaviour_notes.batch_id` or recipient counts (FR-009, FR-033, SC-003)
- [X] T052 [US4] **Web**: row checkboxes and «ملاحظة سلوك للمحدَّدين (N)» in `crates/app/templates/schedule/teacher_group.html` and `crates/app/src/web/teacher/groups.rs`; the compose preview switches child by child; the "do not name other pupils" warning (FR-004, FR-009, FR-011)
- [X] T053 [US4] **Tests**: in `crates/app/tests/behaviour_notes_api.rs`: preview for a boy and a girl gives each the agreeing preset; a send for 35 pupils stays within one request's subrequest budget and leaves delivery to the queue (FR-007, FR-043)
- [X] T054 [P] [US4] **Android**: selection and batch action in `<android>/groups/GroupsScreens.kt`; per-child preview in `ComposeSheet.kt`
- [X] T055 [P] [US4] **iOS**: selection and batch action in `ios/Manbitna/Pages/Staff/GroupsViews.swift`; per-child preview in `ComposeSheet.swift`

## Phase 7: US5 — Correct or withdraw (P2)

**Independent test**: correct before acknowledgement, no correct after it, withdraw an opened and an unopened note; the audit keeps everything.

- [X] T056 [US5] **Tests**: in `tests/access/tests/behaviour_notes.rs`: author correction refused after a guardian acknowledgement, a direction acknowledgement or a forward; another teacher refused; director may withdraw any time; stale `expectedVersion` refused; nothing after `withdrawn` (FR-027, FR-029)
- [X] T057 [US5] [F-005] **DB**: `crates/db/src/behaviour/versions.rs`: correction as a new `behaviour_note_versions` row (`data-model.md` `behaviour_note_versions.version`, `behaviour_note_versions.reason`) published as a 005 significant correction asking for a fresh acknowledgement; withdrawal as a `withdrawn` event (`behaviour_note_events.reason`) that closes the 005 item (one line if opened, hidden otherwise); audit rows without text (FR-027 to FR-030)
- [X] T058 [US5] **Web**: correct sheet (original shown, reason required, «تصحيح مهم» warning) and withdraw dialog in `crates/app/templates/behaviour/`; family renderer shows «تصحيح مهم», history with the first version, and «سحبت المعلّمة هذه الملاحظة» with the reason (FR-027 to FR-029)
- [X] T059 [US5] **API**: `correctBehaviourNote`, `withdrawBehaviourNote`; tests in `crates/app/tests/behaviour_notes_api.rs`
- [X] T060 [P] [US5] **Android**: correct and withdraw in `<android>/behaviour/NoteDetailScreen.kt`; corrected and withdrawn states in `FamilyNoteScreen.kt`
- [X] T061 [P] [US5] **iOS**: correct and withdraw in `NoteDetailView.swift`; corrected and withdrawn states in `FamilyNoteView.swift`
- [X] T062 [US5] **Tests**: in `crates/app/tests/behaviour_notes.rs`: the Home card stays or comes back with «تصحيح مهم»; `audit_events` rows hold no text, motives or reason; withdrawal sends no push (FR-028, FR-030, FR-035, SC-006)

## Phase 8: US6 — History, timeline and export (P3)

**Independent test**: «ملاحظاتي» states and the student «السلوك» tab with term counts are right; the director export is audited; an administrator sees nothing.

- [X] T063 [US6] **DB**: `crates/db/src/behaviour/read.rs`: teacher history with states and unread markers; student timeline with call outcomes and per-term counts by latest kind from the school's terms; `crates/db/src/behaviour/export.rs`: CSV for directors with a required purpose and a confidentiality line, at most 200 notes, one `behaviour_note.exported` audit row with the note ids (FR-024, FR-025, FR-031a)
- [X] T064 [US6] **Web**: «ملاحظاتي» page and nav entry in المجتمع المدرسي (`crates/app/src/nav.rs`); «السلوك» tab and «ملاحظة سلوك» header action in `crates/app/templates/students/record.html`, `_record_header.html` and `crates/app/src/web/students/record.rs`; export link on the feed and the tab (FR-004, FR-024, FR-025, FR-026, FR-031a)
- [X] T065 [US6] **API**: `listStudentBehaviourNotes`, `exportBehaviourNotes`; tests in `crates/app/tests/behaviour_notes_api.rs`
- [X] T066 [P] [US6] **Android**: `<android>/behaviour/MyNotesScreen.kt`, the tab in `<android>/students/StudentRecordScreen.kt`, export to the share sheet; «ملاحظاتي» entry in `<android>/home/SchoolSections.kt`
- [X] T067 [P] [US6] **iOS**: `ios/Manbitna/Pages/BehaviourNotes/MyNotesView.swift`, the tab in `ios/Manbitna/Pages/Student/StudentRecordPage.swift`, export to the share sheet; entry in `NavSections.swift`
- [ ] T068 [US6] **Tests**: export refused to administrators and teachers; the audit row lists ids, no text; term counts correct for the second fixture school; no 029 report reads notes; a 200-note export stays under the CPU budget in the devserver timing test (staging confirms) (FR-025, FR-031a, FR-043, SC-006)

## Phase 9: MCP, demo and cross-cutting

- [X] T069 **MCP**: the 15 tools of `contracts/mcp-tools.md` in `crates/app/src/mcp/catalog.rs` with their read-only or destructive annotations; exclusions documented; tests in `crates/app/tests/mcp.rs` and `tests/access/tests/mcp.rs` (administrator refused, demo copy sends only to the mailbox, MCP search never matches note text) (FR-038)
- [X] T070 **Seed**: `tools/seed/src/demo/behaviour.rs` with mild fictional notes of each kind and each state (direction-only, forwarded, acknowledged, replied, corrected, withdrawn, follow-up due, multi-pupil); module and call in `tools/seed/src/demo/mod.rs`; bump `VERSION`; `cargo test -p access-tests --test access -- demo_template::` passes (FR-039)
- [X] T071 **Tests**: 040 cases in `crates/app/tests/demo_mailbox.rs`: every note push in a demo build lands in the visitor's mailbox and nothing is sent out (FR-040)
- [X] T072 **Tests**: marker value in note text, motives, reasons and staff messages never reaches logs (`crates/app/tests/log_privacy.rs`), search (`crates/db/src/search.rs`, `crates/app/src/search.rs`), inbox previews or non-director exports (FR-031)
- [X] T073 **Tests**: second fixture school (other days, terms, branding) runs the US1, US3 and US6 app tests (constitution VI)
- [X] T074 **Tests**: RTL rendering checks for compose, feed, detail, family note and the student tab (constitution, Development Workflow)
- [X] T075 **Tests**: `cargo run -p tokens -- parity`, `-- verify` and `-- budget` pass with every 040 screen on web, Android and iPhone (FR-036)
- [X] T076 Write `specs/040-behaviour-notes/checklists/rollout.md` with the gates that cannot be checked locally: Arabic copy review by a school user, SC-001 on a physical low-end Android phone and the oldest iPhone, real FCM and APNs lock-screen text, CPU against the Workers limit on staging, the Law 18-07 retention period (FR-034), the school's agreement on who receives exported files and how long they are kept (FR-031a)
- [ ] T077 Run every step of `specs/040-behaviour-notes/quickstart.md` on the demo school and record the result in `specs/040-behaviour-notes/checklists/rollout.md`

## Amendment 2026-12-29: finished follow-ups, signatures and actions (FR-045 to FR-047)

- [x] T172-7 `follow_up_done`: migrations, `crates/db/src/behaviour/`, API, MCP tool, web page and demo event; tests `behaviour_notes.rs`, `behaviour_notes_api.rs`, `mcp.rs`
- [x] T172-8 Role of the author and of the person who withdrew in the family copy, preview and JSON; school name in the lock-screen line
- [x] T172-9 Web note page: two actions and the menu; one confirmation per action; «اختر النوع.»
- [x] T172-10 [P] Android and iPhone: the same follow-up sheet, signatures, action row, confirmations and notice page

## Dependencies

- Foundation (F-005, F-037, F-027) → T001 → Phase 2 (040 core) → stories.
- US1 is the MVP and has no dependency on other stories. US2 needs US1's send path (a note to deliver). US3 needs
  US1's send path. US4 extends US1's compose. US5 needs US2 (family side of corrections) and US3 (direction
  withdraw). US6 needs US1 and US3.
- Within a story: Tests → DB → Server → Web / API → Android and iOS (after their API task).
- MCP (T069) after US3, US5 and US6 APIs. Seed (T070) after US5.

## Parallel lanes

- After Phase 2: **Server/Web** (T014 to T019, …), **API** (T020, T036, …), **Android** (T021 to T025, …) and
  **iOS** (T026 to T029, …) run side by side; mobile tasks wait only for their story's API task.
- Example for US1: T021 and T026 start at once; T016 and T020 in parallel after T013.
- Tasks marked [P] touch different files and depend on nothing unfinished.

## Implementation strategy

1. Foundation merged, Phase 1 and 2.
2. US1 on all layers, demo it (register note, offline).
3. US2 and US3 (both P1) in parallel lanes.
4. US4, US5, then US6.
5. Phase 9, then the rollout checklist.

## Home cards (FR-014, issue 168)

- [x] T090 `kindLabel` and `praise` in the child items (005 openapi), never the text or a motive
