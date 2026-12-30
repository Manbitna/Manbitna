# Tasks: School activities (047)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md). Screens:
[`design/mockups/047-school-events/`](../../design/mockups/047-school-events/index.html).

**Rules**: strings go to `locales/{ar,fr,en}.ftl` in the task that shows them. A task with a screen is
done only with its Arabic right-to-left view checked. Android and iPhone screens land in the same change.
`[P]` = different files, no dependency on an unfinished task.

Milestones (plan.md): M1 = phases 1 to 4, M2 = phase 5, M3 = phase 6, M4 = phase 7, M5 = phases 8 and 9.

## Phase 1: Setup

- [X] T001 Add `ALTER TYPE outbox_kind ADD VALUE 'activity.notify'` alone in `migrations/00NN_activity_outbox.sql` (next free number at merge)
- [X] T002 [P] Create empty modules and register them: `crates/domain/src/activities.rs`, `crates/db/src/activities/mod.rs`, `crates/app/src/web/activities/mod.rs`, `crates/app/src/api/activities.rs`, each in its parent `lib.rs` or `mod.rs`

## Phase 2: Foundational (blocks all stories)

- [X] T003 Tables of [data-model.md](data-model.md) in `migrations/00NN_activities.sql` with tenant RLS and grants (no DELETE): `activities` (`activities.name`, `place`, `day`, `starts`, `ends`, `description`, `bring`, `consent_required`, `reply_by`, `state`, `round`, `cancel_reason`), `activity_students`, `activity_supervisors.kind`, `activity_answers.answer`/`channel`/`note`, `activity_supervisor_replies`, `activity_events.kind`; checks exactly as each column states
- [X] T004 Add the six tables to `TENANT_TABLES` in `tests/access/src/lib.rs`
- [X] T005 Pure rules with unit tests in `crates/domain/src/activities.rs`: current answer, participant, can answer, can record, supervisor read, note reader, input validation (`data-model.md` `activities.name`, `place`, `ends > starts`, `reply_by` present iff `consent_required` and `<= day`), derived `past`, `discarded` hidden
- [X] T006 [P] New module `mod activities;` in `tests/access/tests/main.rs` and `tests/access/tests/activities.rs` with a two-school fixture

## Phase 3: US1 Prepare and publish (P1)

**Goal**: draft and publish an activity with its pupils and supervisors.
**Independent test**: two groups, two single pupils, four supervisors; list and page show the same people; nothing sent.

- [X] T007 [US1] Access tests in `tests/access/tests/activities.rs`: only director and administrator write; drafts invisible to others; only drafts can be discarded; other school gets nothing
- [X] T008 [US1] Queries in `crates/db/src/activities/mod.rs`: create, update draft, discard draft (state, never a delete), publish, list by view, get, expand groups to deduplicated pupils, supervisor candidates (teachers, staff, verified guardians; no students), overlapping sessions of a teacher or staff supervisor (FR-006); append `activity_events`; audit entries
- [X] T009 [US1] Demo seed in `tools/seed/src/demo/activities.rs`: one upcoming and one past activity, with rows in all six tables (pupils, supervisors, office-recorded mixed answers, supervisor replies, events) so `tests/access/tests/demo_template.rs` passes; call it from `tools/seed/src/demo/mod.rs`, bump `VERSION`
- [X] T010 [US1] JSON endpoints list, create, get, update, discard, publish per `contracts/openapi.yaml` in `crates/app/src/api/activities.rs`
- [X] T011 [US1] Web list as a 046 data view and the new/edit form with pupil and supervisor pickers in `crates/app/src/web/activities/mod.rs` and `crates/app/templates/activities/`
- [X] T012 [US1] Navigation entry «الأنشطة» in the planning section: `crates/app/src/nav.rs`, `android/app/src/main/java/com/manbitna/app/home/SchoolNavigation.kt`, `ios/Manbitna/Navigation/SchoolNavigation.swift`
- [X] T013 [P] [US1] Android list, form and pickers in `android/app/src/main/java/com/manbitna/app/activities/`
- [X] T014 [P] [US1] iPhone API module `ios/ManbitnaAPI/Sources/Activities047/` (register in `ios/ManbitnaAPI/Package.swift` and `sync-contracts.sh`) and list, form, pickers in `ios/Manbitna/Pages/Activities/`

## Phase 4: US3 See who is coming and print (P1)

**Goal**: counts, the pupil list, answers recorded by the office, details, a printed list.
**Independent test**: record mixed answers, counts match the filtered list, print with and without numbers.

- [X] T015 [US3] Access tests in `tests/access/tests/activities.rs`: numbers only with `contact_visibility`; notes only to note readers; finance officer and teacher refused
- [X] T016 [US3] Queries in `crates/db/src/activities/mod.rs`: pupil rows with current answer and recipient guardian, a `no_guardian` flag for pupils with no verified recipient, counts, record answer for a guardian with `channel`, actor and time (FR-012)
- [X] T017 [US3] Activity page with counts, the students tab (no-guardian flag shown), record-answer dialog, supervisors tab and details tab (FR-007) in `crates/app/src/web/activities/mod.rs` and `crates/app/templates/activities/`
- [X] T018 [US3] PDF print (`scope`, `phones`) on `crates/app/templates/print/table.html` through `crates/app/src/pdf.rs`: name, group, departure and return boxes, confirmed supervisors, no notes (FR-016); log the `printed` event
- [X] T019 [US3] Record-answer endpoint (office branch) in `crates/app/src/api/activities.rs`
- [X] T020 [P] [US3] Android activity page with its three tabs, record answer, print in `android/app/src/main/java/com/manbitna/app/activities/`
- [X] T021 [P] [US3] iPhone activity page with its three tabs, record answer, print in `ios/Manbitna/Pages/Activities/`
- [X] T022 [P] [US3] Director MCP tools for list, get, create, update, publish, discard and record answer (no notes, FR-014) in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`

**Milestone 1 as built**: the Android screens are `api/ActivitiesApi.kt` and `home/ActivitiesScreen.kt`, not
`activities/`. The current answer is picked in the query (newest of the round) and covered by the access tests.
The `supervising` list view waits for the milestone that asks supervisors.

## Phase 5: US2 Guardians approve (P1)

**Goal**: invite from the activity page; card on Home and child page; answer until the deadline; reminders.
**Independent test**: invite from the page; one pupil, two guardians; answer, change before the deadline; refused after it.

- [X] T023 [US2] Access tests in `tests/access/tests/activities.rs`: unrelated guardian, ended link, sibling isolation, after deadline, adult pupil not invited, repeated invite sends nothing twice, past activity gives no card
- [X] T024 [US2] Send invitations as 005 child items of type `activity_invitation` through `inbox::publish_confirmed` (research R1), only for pupils without one in this round, store `activity_students.notice_id`, and a close function for that item (FR-031), in `crates/db/src/activities/invite.rs`. The close function is not built here: nothing calls it before T053, which builds it.
- [X] T025 [US2] Guardian answer (FR-010, FR-011) and remind all unanswered or one (FR-013) in `crates/db/src/activities/mod.rs`
- [X] T026 [US2] Push events `activity_invitation`, `activity_reminder` per `contracts/push-and-cards.md` in `crates/domain/src/notifications.rs` and `crates/db/src/inbox/dispatch.rs`; demo mailbox assertion in `crates/app/tests/demo_mailbox.rs`; no pupil, place or activity in lock-screen text, asserted in `crates/app/tests/log_privacy.rs`. The lock-screen assertion is in `demo_mailbox.rs`.
- [X] T027 [US2] «دعوة أولياء الأمور» and remind actions on the activity page in `crates/app/src/web/activities/mod.rs` and `crates/app/templates/activities/`
- [X] T028 [US2] Guardian card with agree/decline (hidden once the day has passed), activity page and child-page «الأنشطة» list in `crates/app/src/web/home.rs`, `crates/app/src/web/family.rs` and `crates/app/templates/activities/`
- [X] T029 [US2] `invitations`, answer and reminder endpoints in `crates/app/src/api/activities.rs`
- [X] T030 [US2] Demo seed: invitations for the upcoming activity, with their messages in the demo mailbox, in `tools/seed/src/demo/activities.rs`. Seeded invitations write no mailbox row: the seed stores no messages, so the mailbox shows what is sent while the demo runs.
- [X] T031 [P] [US2] Android invite and remind actions, guardian card, activity screen, child list, deep link in `android/app/src/main/java/com/manbitna/app/activities/` and `inbox/InboxLink.kt`. The deep link resolves through the child item type, so `InboxLink.kt` is unchanged.
- [X] T032 [P] [US2] iPhone invite and remind actions, guardian card, activity screen, child list, deep link in `ios/Manbitna/Pages/Activities/` and `ios/Manbitna/App/LinkRouter.swift`. The deep link resolves through the child item type, so `LinkRouter.swift` is unchanged.
- [X] T033 [P] [US2] Director MCP tools for invite and remind in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`

## Phase 6: US4 Supervisors (P2)

**Goal**: ask from the activity page, accept or decline, read the pupil list until the day ends.
**Independent test**: ask one teacher and one guardian; both accept; check access before and after the day and after removal.

- [X] T034 [US4] Access tests in `tests/access/tests/activities.rs`: not accepted, removed, expired, guardian supervisor sees no numbers or notes, teacher not supervising refused
- [X] T035 [US4] Ask (only those not yet asked, set `asked_at`) and reply queries (office can reply for a person), supervisor projection, in `crates/db/src/activities/mod.rs`
- [X] T036 [US4] Push `supervisor_requested` in `crates/db/src/inbox/dispatch.rs` with demo mailbox assertion in `crates/app/tests/demo_mailbox.rs`
- [X] T037 [US4] «إشعار المشرفين» action on the supervisors tab in `crates/app/src/web/activities/mod.rs` and `crates/app/templates/activities/`
- [X] T038 [US4] Supervisor page and Home card for teacher, staff and guardian in `crates/app/src/web/activities/supervisor.rs` and `crates/app/src/homes.rs`
- [X] T039 [US4] `supervisor-requests`, `supervisor-reply` and supervising view endpoints in `crates/app/src/api/activities.rs`
- [X] T040 [US4] Demo seed: supervisor requests with their messages in the demo mailbox, in `tools/seed/src/demo/activities.rs` (as with invitations, the seed writes no mailbox row; a request sent in a copy lands there, `demo_mailbox.rs`)
- [X] T041 [P] [US4] Android ask action, home card and supervisor screens in `android/app/src/main/java/com/manbitna/app/activities/` and `home/RoleHomeScreen.kt`
- [X] T042 [P] [US4] iPhone ask action, home card and supervisor screens in `ios/Manbitna/Pages/Activities/` and the role home views
- [X] T043 [P] [US4] Director MCP tools for asking and replying for a supervisor in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`

## Phase 7: US5 Next steps and group chats (P2)

**Goal**: one step after publishing that invites, asks and creates the groups.
**Independent test**: send with families' group unticked; dismiss on another activity and run each action from its page.

- [X] T044 [US5] Add segments `activity_supervisors`, `activity_guardians` with `conversation_segments.activity_id` in `migrations/00NN_activity_segments.sql`, `crates/domain/src/conversations.rs`, `crates/db/src/conversations/access.rs` (research R5); amend `specs/031-school-conversations/spec.md` FR-004
- [X] T045 [US5] Access tests in `tests/access/tests/conversations.rs`: membership follows supervisors and answers; students never members; guardian names hidden from guardians
- [X] T046 [US5] Next-steps preview and run (counts, unreachable, text, chat opt-in, `client_id` replay safe), calling the invite and ask functions of US2 and US4, in `crates/db/src/activities/next.rs` and `crates/app/src/api/activities.rs`
- [X] T047 [US5] Next-steps dialog, conversation tab and create-group action in `crates/app/src/web/activities/mod.rs` and `crates/app/templates/activities/`
- [X] T048 [US5] Demo seed: the supervisors' group of the upcoming activity, in `tools/seed/src/demo/activities.rs`
- [X] T049 [P] [US5] Android next-steps sheet and conversation tab in `android/app/src/main/java/com/manbitna/app/activities/`
- [X] T050 [P] [US5] iPhone next-steps sheet and conversation tab in `ios/Manbitna/Pages/Activities/`
- [X] T051 [P] [US5] Director MCP tool for creating the activity groups in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`

## Phase 8: US6 Change or cancel (P3)

**Goal**: edit a published activity, add people later, cancel with a reason.
**Independent test**: change the date (asked again), then cancel.

- [x] T052 [US6] Tests in `tests/access/tests/activities.rs`: new day or time opens a new `round`, keeps old answers and closes old items; cancel needs a reason, closes items and leaves the activity read-only
- [x] T053 [US6] The item close function (FR-031, left from T024), reschedule (close each item, new round, invite again), add and remove pupils (close the removed pupil's item) and supervisors, cancel (close all items) in `crates/db/src/activities/mod.rs`; consumer of `activity.notify` in `crates/worker/src/events.rs` and `crates/app/src/activities_notify.rs` with pushes `activity_changed`, `activity_cancelled` and demo mailbox assertion Built without the `activity.notify` consumer: change and cancel notices use the existing alert path, so the `activity.notify` value of migration 0098 is unused.
- [x] T054 [US6] Edit and cancel on web and API: `crates/app/src/web/activities/mod.rs`, `crates/app/src/api/activities.rs`
- [ ] T055 [P] [US6] Android edit and cancel in `android/app/src/main/java/com/manbitna/app/activities/`
- [x] T056 [P] [US6] iPhone edit and cancel in `ios/Manbitna/Pages/Activities/`
- [x] T057 [P] [US6] Director MCP tools for cancel and add or remove people in `crates/app/src/mcp/catalog.rs` with tests in `crates/app/tests/mcp.rs`

## Phase 9: Cross-cutting

- [x] T058 Register mark (FR-025): optional `activity` on roster rows in `crates/db/src/registers.rs` with a test in `tests/access/tests/activities.rs`; show «في نشاط» in `crates/app/templates/attendance/teacher/register.html` and `attendance/office/register_office.html`; add it to the register API
- [ ] T059 [P] «في نشاط» on the Android register in `android/app/src/main/java/com/manbitna/app/attendance/`
- [x] T060 [P] «في نشاط» on the iPhone register screens under `ios/Manbitna/Pages/`
- [x] T061 Direction feed `activity_reply` (per supervisor reply; one per activity per day for answers): new migration `migrations/00NN_activity_feed.sql` for the constraint, `crates/db/src/notification_center.rs` and its clients' link handling
- [x] T062 Add pages to `tools/tokens/src/parity.rs` and `specs/017-ios-app/contracts/parity.md`; run `cargo run -p tokens -- parity`
- [ ] T063 Run [quickstart.md](quickstart.md) on web, Android and iPhone; check the CI script and CSS size budgets; record results and gates G1 to G5 in `specs/047-school-events/checklists/validation.md`
- [x] T064 Update the 047 row in `specs/README.md`

## Amendment 2026-12-29: answered invitations and answers from the list (FR-032, FR-033)

- [x] T172-11 Web family page: the answer and «تغيير الردّ»
- [x] T172-12 Web pupil list: «سجّل موافقة» and «سجّل رفضًا»; phone links on the answer sheet; «لا وليّ أمر موثّق»
- [x] T172-13 [P] Android and iPhone: answered invitation, form errors and leaving, activity actions

## Dependencies

- Phase 2 before everything. US1 before all other stories.
- US3 needs US1. US2 needs US1 and the activity page from US3. US4 needs US1 and US3.
- US5 reuses the invite (US2) and ask (US4) actions. US6 needs US2 and US4.
- T058 to T060 need US2. T061 needs US2 and US4.

## Parallel work

Inside each story the Android, iPhone and MCP tasks are parallel once the API task of that story is
done. US2 and US4 share `crates/db/src/activities/mod.rs` and the activity page, so do them in order.

## Strategy

First release: M1 (phases 1 to 4). It is useful alone: the school builds activities, takes answers by
phone and prints the list, and no family receives anything. Then one pull request per milestone.
Each pull request includes its own demo data, demo mailbox, access, MCP and parity checks.
