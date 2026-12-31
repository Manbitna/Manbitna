# Tasks: Easy timetable changes

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: required by FR-049 and the constitution. A test task comes before the code it checks.

**Format**: `[P]` can run beside the other `[P]` tasks of its phase. `[US1]` to `[US7]` are the stories of the spec. New
migrations take the next free number when they are written; 0149 to 0152 are the numbers free today. In phone tasks, a path that starts with `app/` or `inbox/` is under
`android/app/src/main/java/com/manbitna/`.

**Screens**: built from the [mockup](../../design/mockups/064-easy-timetable-changes/index.html), after reading `DESIGN.md`.

| Pull request | Phases |
|---|---|
| 1. Ground | 1, 2 |
| 2. Change a lesson | 3 to 6 |
| 3. Family card and marks | 7 |
| 4. Add and Spotlight | 8, 9 |
| 5. Prepare | 10, 11 |

## Phase 1: Setup

- [ ] T001 Create `tests/access/tests/timetable_changes.rs` with its `mod` line in `tests/access/tests/main.rs`, and helpers for a published timetable with 40 weeks in both fixture schools (FR-049, FR-051)

## Phase 2: Foundational

**Goal**: the database and the rules can hold a weekly change and a lesson moved to another day. Nothing changes on screen.

**Check**: the timetable, reconcile, session and attendance modules pass with the new columns.

### Tests

- [ ] T002 [P] Unit tests of the rules in `crates/domain/src/timetable_change.rs`: what fits, warnings, swaps, first date (R3, both examples), undo reasons, card window (FR-016, FR-021 to FR-024, FR-032a, FR-035)
- [ ] T003 [P] Generate validity ranges in `tests/access/tests/desired_sessions_diff.rs`, and check that SQL and Rust agree
- [ ] T004 [P] Constraint and guard tests in `tests/access/tests/timetable_constraints.rs`: two rows of one slot on the same day, a double booking that starts in a later week, an edit or delete of a published row, an end date in the past (FR-021, SC-004)
- [ ] T005 [P] Tests in `tests/access/tests/reconcile.rs`: only the chosen slots change, a lesson moved to another day is not created again, taught and marked lessons stay as they are (R2, R4, SC-009)

### Database

- [ ] T006 `migrations/0149_timetable_change_types.sql`: the enum types of data-model.md `timetable_changes.action` and `timetable_changes.scope`, and the value `date` of `sessions.override_field`, alone in its file because a new enum value cannot be used in the transaction that adds it
- [ ] T007 `migrations/0150_timetable_changes.sql`, slots: data-model.md `timetable_slots.valid_from`, `timetable_slots.valid_to`, `timetable_slots.change_id`, `timetable_slots.closed_by_change_id`, the constraints and the guard described there
- [ ] T008 The same migration, sessions: data-model.md `sessions.slot_date` with its backfill and unique index, `session_changes.change_id` with the optional reason and the date of a `time` change, `attendance_outbox.not_before`; `app.desired_sessions` reads the rows valid on each day
- [ ] T009 The same migration, changes: data-model.md `timetable_changes.id`, `timetable_changes.client_id`, `timetable_changes.effective_from`, `timetable_changes.timetable_id`, `timetable_changes.publication_id`, `timetable_changes.undoes_id`, `timetable_changes.replaced`, `timetable_changes.assignment_id`, `timetable_changes.cancellation_id`, `timetable_changes.extra_session_id`, `timetable_changes.notify_families`, `timetable_changes.notices_at`, `timetable_changes.created_by`, `timetable_changes.created_role`, `timetable_changes.channel`, `timetable_changes.created_at`; tenant RLS, grants, audit (FR-036)
- [ ] T010 Add `timetable_changes` to the tenant lists, the school erase and the demo copy (`migrations/0150_timetable_changes.sql`, following `0027_school_maintenance.sql`), and any new function to `APP_CALLABLE_FUNCTIONS` only when the app calls it

### Code

- [ ] T011 The rules in `crates/domain/src/timetable_change.rs`: blocks and warnings with their codes from contracts/openapi.yaml `Finding`, swaps, first date, undo reasons, card window (R3, R6)
- [ ] T012 Validity in `desired_sessions` in `crates/domain/src/timetable.rs`
- [ ] T013 `crates/db/src/timetable/slots.rs`: `list` takes a date. Update its callers in `check.rs`, `clone.rs`, `preview.rs`, `publish.rs`, `versions.rs` and `reads.rs`, `crates/db/src/session_cancel/mod.rs` and `crates/app/src/web/office/timetable.rs`; search for every other reader of `timetable_slots`
- [ ] T014 `crates/db/src/timetable/reconcile.rs`: match by `slot_date`, take an optional list of slot keys, set `slot_date` in the seeds (`tools/seed/src/demo/timetable.rs`, `tools/seed/src/scheduling/timetable.rs`)
- [ ] T015 Measure a swap over a full year on 200 slots in `tests/access/tests/budget.rs`, and stop here if it does not fit one request (FR-052)

**Checkpoint**: pull request 1.

## Phase 3: User Story 1 - Move a lesson (P1)

**Goal**: move a lesson, change its length or swap it, once or every week, and undo it.

**Independent test**: quickstart V1 to V8.

### Tests

- [ ] T016 [P] [US1] In `tests/access/tests/timetable_changes.rs`: move once, to another day, every week; swap; a clash in a later week; kept and replaced single changes; a holiday week; a temporary timetable; an already published next timetable; a prepared timetable that follows or keeps its own; undo, each refusal, an undo when the old time has already passed, and the audit event of a change and of an undo (FR-011 to FR-013, FR-016 to FR-018, FR-024, FR-035)
- [ ] T017 [P] [US1] In the same file: another school's lesson, teacher, group and room; teacher, guardian and student; a role ended before confirming; an old fingerprint; two confirmations at once; the same `clientId` twice (FR-025, FR-048, FR-049, SC-004)
- [ ] T018 [P] [US1] `crates/app/tests/timetable_changes_api.rs`: each office operation of contracts/openapi.yaml with its problem codes
- [ ] T019 [P] [US1] `tests/e2e/timetable/change-lesson.spec.ts`: drag, length, Escape, keyboard, press then new time, typed time, no JavaScript, right to left, narrow page (FR-008, FR-009, FR-045)

### Server

- [ ] T020 [US1] `crates/db/src/timetable_changes/facts.rs`: in at most 5 round trips, the week, the lesson hours, and what one lesson's rules need, for once and for every later week (FR-003, FR-017, FR-052)
- [ ] T021 [US1] `crates/db/src/timetable_changes/preview.rs`: before, after, both scopes, single changes, prepared timetable, audience, fingerprints (FR-010, FR-017, FR-018, FR-029)
- [ ] T022 [US1] `crates/db/src/timetable_changes/apply.rs`: lock, compare, check again, write once or weekly in at most 15 round trips and one transaction, with the audit event and a line in `tests/access/tests/budget.rs`; carry weekly changes already planned for later dates (FR-012, FR-016, FR-025, FR-036)
- [ ] T023 [US1] `crates/db/src/timetable_changes/undo.rs` and `list.rs` as data-model.md «Undoing a weekly change» describes (FR-034, FR-035)
- [ ] T024 [US1] `crates/db/src/changes/publish.rs` writes a `timetable_changes` row for the changes published apps still send (R5)
- [ ] T025 [US1] `crates/app/src/timetable_changes.rs`: sentences, findings and JSON shared by every surface; words in `locales/ar.ftl`, `fr.ftl` and `en.ftl`, then `cargo run -p i18n-export` (FR-021, FR-051)
- [ ] T026 [US1] `crates/app/src/api/timetable_changes.rs`: week, options, preview, list, confirm, undo
- [ ] T027 [P] [US1] Assistant tools `timetable_week_get`, `lesson_change_options`, `lesson_change_preview`, `lesson_change_apply`, `lesson_changes_list`, `lesson_change_undo` in `crates/app/src/mcp/catalog.rs` and `dispatch.rs`, with tests in `crates/app/tests/mcp.rs` (FR-047)

### Web

- [ ] T028 [US1] `crates/app/src/schedule.rs` and `crates/app/templates/components/week_grid.html`: time axis to scale, stripes, lanes, the open day and the narrow days, current time, tooltip, highlight (FR-002 to FR-005)
- [ ] T029 [US1] `crates/app/src/web/office/timetable_week.rs` and `crates/app/templates/office/timetable_week.html`: the week by school, group, teacher or room, week by week, with the recent changes and «تراجع» below; `office/timetables` opens it and today's list moves to `office/timetables/regular` (FR-001, FR-006, FR-034)
- [ ] T030 [US1] `crates/app/templates/office/lesson_window.html`: the lesson's window with «وقت آخر» (times that fit, swaps, typed time) and its links to the lesson and its register (FR-007, FR-009, FR-023, FR-024)
- [ ] T031 [US1] `crates/app/templates/office/change_confirm.html`: before and after, «متى؟», warnings, the families' box, the button that repeats the answer; toast with «تراجع» (FR-010, FR-029, FR-034)
- [ ] T032 [US1] `static/js/timetable-grid.js`: move, length, swap, label, Escape, keyboard, from the `blocks` of the lesson; read-only on touch (FR-008, FR-009)
- [ ] T033 [US1] Leave the web push scripts out of this page; set `GRID_ISLAND_GZIP_MAX` to 3.8 KB and count the install script in `tools/tokens/src/budget.rs` and `tests/e2e/budget.spec.ts` (R7)
- [ ] T034 [US1] Redirect `office/sessions/{id}/change` and `office/sessions/week` to the week in `crates/app/src/web/office/changes.rs` and `sessions.rs`; show the weekly changes in the history of their timetable in `crates/app/src/web/office/timetable.rs` (FR-001, FR-020)

## Phase 4: User Story 2 - Teacher, room, cancel (P1)

**Goal**: the other three choices of the window.

**Independent test**: change a teacher once and every week and a room once, cancel once and every week.

- [ ] T035 [P] [US2] Tests in `tests/access/tests/timetable_changes.rs`: teacher and room once and weekly, a new assignment and its removal on undo, a teacher who already had one, cancel every week with registers kept (FR-013, FR-019)
- [ ] T036 [P] [US2] `tests/e2e/timetable/change-people.spec.ts`: search without hamza, sections, a taken room, cancel once and every week (FR-013, FR-014)
- [ ] T037 [US2] Teachers and rooms in `crates/db/src/timetable_changes/facts.rs`, reusing `crates/db/src/timetable/free.rs`: sections, who is inside, until when (FR-014, FR-050)
- [ ] T038 [US2] Teacher, room and weekly cancel in `apply.rs` and `undo.rs`; assign the teacher through `crates/db/src/groups.rs` (FR-013, FR-019)
- [ ] T039 [US2] Teacher and room lists with search in `crates/app/templates/office/lesson_window.html`, with the link to absence and cover (FR-014, FR-015)
- [ ] T040 [US2] Cancel once through the 038 window, recorded in `timetable_changes` by `crates/db/src/session_cancel/mod.rs`, its undo restoring the lesson; the weekly answer in the same window (FR-013, FR-034)

## Phase 5: User Story 7, part 1 - Notices (P2)

**Goal**: teachers and families are told five minutes later, and an undone change stays silent. This ships with the changes:
the window says who will be told, so it must be true from the first release.

**Independent test**: quickstart V9 and V10, without the card.

- [ ] T041 [P] [US7] Tests in `tests/access/tests/timetable_changes.rs`: who is told, the person who changed is not, the box unticked, undone before and after, two changes to one lesson, changes that cancel out, link or enrolment ended before sending, one push for each child, start within two hours (FR-028 to FR-031, FR-033a, SC-005)
- [ ] T042 [P] [US7] Every line in the demo mailbox in `crates/app/tests/demo_mailbox.rs`, and the time-sensitive push in `crates/worker/tests/inbox_push.test.mjs` (FR-033a, FR-053)
- [ ] T043 [US7] `migrations/0151_timetable_change_alerts.sql`: data-model.md `inbox_alert_intents.feature_kind` and `inbox_feature_sources.source_table`
- [ ] T044 [US7] Audience of a change in `crates/db/src/inbox/feature_scope.sql`, intents written by `apply.rs` and `undo.rs`, the last state people were told (FR-028 to FR-030)
- [ ] T045 [US7] Events `lesson_changed`, `lesson_changed_soon`, `lesson_changed_weekly`, `lesson_change_undone` in `crates/domain/src/notifications.rs`; lines, email details and links in `crates/app/src/inbox/delivery.rs` and `locales/` (FR-031, FR-033, FR-033b)
- [ ] T046 [US7] Delayed queue message and sweep in `crates/app/src/inbox/`; `not_before` in `crates/db/src/outbox.rs`, used by the 038 and 039 notices, which an undo cancels (FR-030)
- [ ] T047 [US7] `crates/app/src/inbox/session_change.rs` waits for `not_before`, writes nothing for an undone change, and no longer sends its own push, so a guardian gets one. The message in «الرسائل» stays until the card replaces it in T065 (FR-030, FR-033a)
- [ ] T048 [US7] Time-sensitive event in `crates/worker/src/push.js` and `push_payload`; Android channel «تغييرات عاجلة في الحصص» in `android/app/src/main/java/com/manbitna/app/inbox/PushRegistrations.kt` (R9)
- [ ] T049 [P] [US7] The push opens the changed lesson in the child's or the teacher's week: Android `inbox/InboxLink.kt`, iPhone `ios/Manbitna/Pages/Inbox/InboxLinkGate.swift`, web `/inbox/open` (FR-033)

## Phase 6: User Story 6 - Phones (P2)

**Goal**: stories 1 and 2 on both phones, in the same pull request (017 FR-003).

**Independent test**: quickstart V8 on both phones, and confirm with no connection.

- [ ] T050 [P] [US6] Android tests `android/app/src/test/java/com/manbitna/app/timetable/LessonChangeViewModelTest.kt`: list of times, swap, typed time, confirm, refusal, no connection, undo
- [ ] T051 [P] [US6] iPhone tests `ios/ManbitnaTests/Pages/Staff/LessonChangeModelTests.swift`, the same cases
- [ ] T052 [US6] Android `app/timetable/LessonChangeViewModel.kt`, `LessonChangeSheets.kt` and `OfficeDayScreen.kt`, calls in `app/api/SchedulingApi.kt`: a day at a time, the four choices, the confirmation, recent changes, a line when a timetable is being prepared (FR-045, FR-046)
- [ ] T053 [US6] iPhone `ios/Manbitna/Pages/Staff/LessonChangeModel.swift`, `LessonChangeSheets.swift` and `OfficeDayView.swift`, the same
- [ ] T054 [US6] Run `cargo run -p tokens -- parity`
- [ ] T055 [US6] Demo data in `tools/seed/src/demo/timetable.rs`: a recent change of each kind so far, an undone one, eight lessons at one hour; `demo_template::` (FR-053)
- [ ] T056 [US6] Amend 003, 013 FR-006, FR-007 and FR-026, 019, 038 and 037/050 for what this pull request changes (FR-054)

**Checkpoint**: pull request 2, the first the office can use.

## Phase 7: User Story 7, part 2 - Family card and marks (P2)

**Goal**: families see a change on Home while it matters, and in the timetable.

**Independent test**: quickstart V11 and V12.

- [ ] T057 [P] [US7] Tests in `tests/access/tests/timetable_changes.rs`: the card at each moment of FR-032a, one for each child, three changes at most, dismissed and changed again, a link that ended, another family, another school, the three sources (FR-032 to FR-032b, SC-010)
- [ ] T058 [P] [US7] `tests/e2e/family/change-card.spec.ts`: the card, «فهمت», the mark, right to left
- [ ] T059 [US7] `migrations/0152_family_change_dismissals.sql`: the type and columns of data-model.md `family_change_dismissals.membership_id`, `family_change_dismissals.student_id`, `family_change_dismissals.source`, `family_change_dismissals.source_id`, `family_change_dismissals.dismissed_at`; tenant lists, erase, demo copy
- [ ] T060 [US7] `crates/db/src/timetable_changes/family.rs`: the cards, read inside the guardian Home query, from changes, cancellations and extra sessions, and the dismissal (R10)
- [ ] T061 [US7] Card on the web in `crates/app/templates/homes/guardian.html`, in `home_json` and the two family operations of contracts/openapi.yaml in `crates/app/src/api/family.rs`
- [ ] T062 [US7] Marks «معدّلة», the old time and the moved place in the weeks of the child, the student and the teacher, and on the child's page: `crates/app/src/schedule.rs` and `crates/app/src/api/schedule.rs`; a weekly change only in its first week (FR-011, FR-032c)
- [ ] T063 [P] [US7] Android card in `app/home/family/FamilyHomeScreen.kt` and marks in `FamilyWeek.kt`, `app/schedule/WeekTimetable.kt`, with a test in `app/home/family/`
- [ ] T064 [P] [US7] iPhone card in `ios/Manbitna/Pages/Family/FamilyPages.swift` and marks in `FamilyWeekView.swift`, `Pages/Schedule/WeekAgendaView.swift`, with a test in `ios/ManbitnaTests/Pages/`
- [ ] T065 [US7] Stop writing the message in «الرسائل» in `crates/app/src/inbox/session_change.rs`; messages already sent stay (FR-032)
- [ ] T066 [US7] A card due today for a demo guardian in `tools/seed/src/demo/timetable.rs`; parity; amend 003 FR-025 for the card (FR-053, FR-054)

**Checkpoint**: pull request 3.

## Phase 8: User Story 3 - Add a lesson (P2)

**Goal**: draw a lesson where it belongs, once or every week.

**Independent test**: add from the school's, a teacher's and a group's week, once and every week.

- [ ] T067 [P] [US3] Tests in `tests/access/tests/timetable_changes.rs` and `tests/e2e/timetable/add-lesson.spec.ts`: what is filled in, a single press, a busy group, weekly, once as an extra session with families told, undo of both (FR-026, FR-027)
- [ ] T068 [US3] Weekly `add` in `crates/db/src/timetable_changes/apply.rs`; `add` once through `crates/db/src/extra_sessions/`, recorded in `timetable_changes` (FR-027)
- [ ] T069 [US3] `crates/app/templates/office/lesson_new.html` and its route: teacher, group or room from the week, a group brings its teacher, checked at once, type and note for once (FR-026, FR-027)
- [ ] T070 [US3] Drawing a time in `static/js/timetable-grid.js`, within its budget (FR-026)
- [ ] T071 [P] [US3] Android «+» and form in `app/timetable/LessonAddSheet.kt`, with a view model test (FR-045)
- [ ] T072 [P] [US3] iPhone «+» and form in `ios/Manbitna/Pages/Staff/LessonAddSheet.swift`, with a model test (FR-045)
- [ ] T073 [US3] A weekly lesson added in `tools/seed/src/demo/timetable.rs`; amend 039 FR-006 and FR-028 (FR-053, FR-054)

## Phase 9: User Story 4 - Spotlight (P2)

**Goal**: both actions from Spotlight, for the office only.

**Independent test**: quickstart V13, as director, administrator and teacher.

- [ ] T074 [P] [US4] Tests in `crates/domain/src/spotlight_values.rs`, `tests/access/tests/spotlight.rs` and `crates/app/tests/spotlight_web.rs`: typed times, any order, two similar names, everyday words in three languages, order before typing, roles, words not understood (FR-041 to FR-044)
- [ ] T075 [US4] Read a time of day in `crates/domain/src/spotlight_values.rs` (FR-042)
- [ ] T076 [US4] `add-extra-lesson` and `change-timetable` in `crates/app/src/spotlight.rs`, their words in `locales/`, their place before typing (FR-041, FR-043, FR-044)
- [ ] T077 [P] [US4] Open both from Android `app/home/SearchScreen.kt`, `SpotlightParts.kt`, with a case in `SpotlightRolesTest.kt`
- [ ] T078 [P] [US4] Open both from iPhone `ios/Manbitna/Pages/Search/LiveSpotlightService.swift` and `SearchPages.swift`, with a test
- [ ] T079 [US4] Parity; amend 044 FR-005 and FR-011 (FR-054)

**Checkpoint**: pull request 4.

## Phase 10: User Story 5 - Prepare a timetable (P2)

**Goal**: Ramadan, exams or a new term, prepared privately with the same gestures. Web only (FR-046).

**Independent test**: quickstart V14.

- [ ] T080 [P] [US5] Tests in `tests/access/tests/timetable.rs`: the copy on its first day, all hours at once, neighbours that touch, hours that overlap, a lesson that matches no hour, undoing one line, nobody else sees it, publishing stays silent (FR-037 to FR-040)
- [ ] T081 [P] [US5] `tests/e2e/timetable/prepare.spec.ts`: from «الجدول» to publishing, and the return of the regular timetable
- [ ] T082 [US5] «إعداد جدول جديد» with period, dates and a name from the dates, in `crates/app/src/web/office/timetable.rs`; the clone reads the rows valid on the first day in `crates/db/src/timetable/clone.rs` (FR-037)
- [ ] T083 [US5] The prepared week in `timetable_week.rs`: same gestures, no «متى؟», the bar that counts changes (FR-038)
- [ ] T084 [US5] The hours window: one statement in `crates/db/src/timetable/slots.rs`, `POST timetables/{id}/hours`, and the assistant tool `timetable_hours_update` (FR-039, SC-007)
- [ ] T085 [US5] The review as sentences from `diff_slots`, with clashes, hours outside a teacher's, who will see it, and undoing a line, in `crates/app/templates/office/publish_preview.html` (FR-040)
- [ ] T086 [US5] Remove the old drag editor `crates/app/templates/office/timetable_editor.html` and what only it uses; move its budget entry and `tests/e2e/timetable/editor.spec.ts` to the new page
- [ ] T087 [US5] A Ramadan draft with three changes in `tools/seed/src/demo/timetable.rs`; amend 013 FR-026 and FR-028 (FR-053, FR-054)

## Phase 11: Polish

- [ ] T088 Run the quickstart on the demo build and in the second fixture school, V1 to V16 (FR-051)
- [ ] T089 [P] Check keyboard and screen reader on the web, TalkBack and VoiceOver on the phones, and the eight-lesson day at 1280 pixels (FR-005, FR-009, SC-006)
- [ ] T090 [P] Arabic review of all new text by a school user
- [ ] T091 Watch two or three office staff do the tasks of the quickstart, with times (SC-001, SC-002, SC-003, SC-008)
- [ ] T092 Update the status of 064 in `specs/README.md` and `spec.md`

## Dependencies

```text
Phase 2 ──> US1 ──> US2 ──> US7 notices ──> US6 phones ──> US7 card
                                                  │
                                                  ├──> US3 add ──> US4 Spotlight
                                                  └──> US5 prepare
```

- US2 fills in the window of US1. US4 opens the window of US3.
- US7's card, US3 and US5 do not need each other after pull request 2.
- In a phase, tests come first, then `crates/db`, then `crates/app`, then the screens.

## Running in parallel

- Phase 2: T002 to T005.
- US1: T016 to T019; after T025, T027 beside the web tasks.
- US2: T035 and T036. Notices: T041 and T042; T049 after T045.
- Phones: Android (T050, T052) beside iPhone (T051, T053). The same split for T063 and T064, T071 and T072, T077 and T078.
- US5: T080 and T081.

## Strategy

Pull request 2 is the first useful release: moving, changing and cancelling, with notices, on the web and both phones. The
story alone (US1) can be shown to the founder on the demo build before the rest of that pull request is done.
