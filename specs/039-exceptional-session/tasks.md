# Tasks: 039 Exceptional extra session

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md).

**Tests**: requested by the spec (FR-037, FR-042 to FR-044) and the constitution (isolation, relationship
access, audit, RTL). Test tasks come before the code they cover.

## Format

`- [ ] T### [P?] [Story?] [Layer] [F?] Description with path`

- **[P]**: can run in parallel with other [P] tasks of the same phase (different files).
- **[Story]**: US1 to US5 from the spec.
- **[Layer]**: DB, Domain, Web, API, MCP, Android, iOS, Seed, Docs. Layers can be given to separate sessions
  once Phase 2 is done.
- **[F]**: needs the foundation phase (005 FR-029/FR-036 audience, 037 FR-020/FR-022 categories, 027
  FR-028–FR-033 attention list). Do not start an [F] task before the foundation is merged.

Progress = checked boxes / all boxes in this file.

---

## Phase 1: Setup

- [X] T001 [Docs] Confirm the next free migration numbers after `migrations/0083_notification_preferences.sql` against 038, 040 and the foundation, and record them in plan.md "Shared files"
- [X] T002 [P] [Domain] Create `crates/domain/src/extra_sessions/mod.rs` and add `pub mod extra_sessions;` to `crates/domain/src/lib.rs`
- [X] T003 [P] [DB] Create `crates/db/src/extra_sessions/mod.rs` and add `pub mod extra_sessions;` to `crates/db/src/lib.rs`
- [X] T004 [P] [Web] Create `crates/app/src/extra_sessions/mod.rs` and add `pub mod extra_sessions;` to `crates/app/src/lib.rs`
- [X] T005 [P] [Web] Add every `extra-*` Fluent key (form, check lines, list, modal, types, errors, notice, update, cancel follow-up, push text, hints of FR-004) to `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`, Arabic first (FR-040)

---

## Phase 2: Foundational (blocks every story)

### DB

- [X] T006 [DB] Migration `migrations/NNNN_cancel_reason_teacher.sql`: `ALTER TYPE cancel_reason ADD VALUE 'teacher'` (data-model "Changes to existing 003 objects", research R5)
- [X] T007 [DB] Migration `migrations/NNNN_extra_sessions.sql`: enums `extra_session_channel`, `extra_session_event_kind`, `extra_session_notice_kind`, `extra_session_type_default`; tables `extra_sessions`, `extra_session_types`, `extra_session_events`, `extra_session_seen`, `extra_session_notices` with RLS, composite keys and grants (`SELECT, INSERT` only on events and seen); `session_changes.reason` check rewritten so the reason is optional for extra sessions (data-model `session_changes.reason`); default types backfilled per school; one `extra_sessions` row backfilled per existing `one_off` session (data-model "Backfill")
- [X] T008 [DB] In the same migration: `app.extra_session_types_guard()` constraint trigger (1–12 active, data-model `SessionType.active`) and `app.extra_session_check(...)` (security invoker, `STABLE`), revoked from `PUBLIC`, `EXECUTE` to `manbitna_app`
- [X] T009 [DB] Add `app.extra_session_check` to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs` (FR-041)
- [X] T010 [DB] `CancelReason::Teacher` in `crates/db/src/sessions.rs`; `cancel` stores the optional note (data-model `sessions.cancel_note`)
- [X] T011 [DB] `crates/db/src/changes/{mod.rs,drafts.rs,publish.rs}`: optional reason for extra sessions; `session_date` in a `time` change of an extra session (research R3); an `add` keeps `after.extra {type_id, note, channel}` so drafts hold 039's fields; publishing an extra `add` inserts the `extra_sessions` row (data-model `ExtraSession.type_id`, `note`, `add_change_id`, `added_by`, `added_by_role`, `channel`, `review_reset_at`)
- [X] T012 [DB] `crates/db/src/extra_sessions/check.rs` + `check.sql`: call `app.extra_session_check` once, return findings, free rooms and free teachers (via `timetable::free_teachers`)
- [X] T013 [P] [DB] `crates/db/src/extra_sessions/types.rs`: list, add, rename, hide, show, with 001 audit events (data-model `SessionType.label`, `active`, `position`)
- [X] T014 [P] [DB] `crates/db/src/extra_sessions/events.rs`: insert history rows (data-model `ExtraSessionEvent.kind`, `before`, `after`, `change_id`, `channel`)

### Domain

- [X] T015 [Domain] Tests first in `crates/domain/src/extra_sessions/check.rs`: block vs warn per finding kind (FR-011, FR-012), window and holiday rules (FR-008–FR-010), teacher redaction (FR-013), second school with another weekend
- [X] T016 [Domain] Implement `crates/domain/src/extra_sessions/check.rs`: findings into viewer-specific lines; teacher view drops room holder and other sessions and keeps only own pupils
- [X] T017 [P] [Domain] `crates/domain/src/extra_sessions/edit.rs` with tests: editable until start, no register mark, adding teacher still assigned, group fixed, teacher change office-only (FR-025, FR-027)
- [X] T018 [P] [Domain] `crates/domain/src/extra_sessions/types.rs` with tests: 1–12 active, label 1–40, unrenamed default label from Fluent (FR-005, FR-005a)

### Shared mark

- [X] T019 [Web] `SessionMark::Extra` in `crates/app/src/ui.rs` (key, plus icon); `crates/db/src/timetable/reads.rs` `SessionView.extra` from `extra_sessions` with type label and note; `crates/app/src/schedule.rs` `session_marks()` uses it and the old «إضافية» chip goes (research R10)
- [X] T020 [P] [Web] `.wg-slot[data-extra]` and `.chip[data-kind="extra"]` in `static/css/components.css`, lesson-row variant in `static/css/components/schedule.css`, accent tokens only (FR-017)
- [X] T021 [Web] Render the mark, type sub-line and note in `crates/app/templates/components/week_grid.html`, `office/_grid.html`, `office/today.html`, `office/sessions.html`, `office/session_detail.html`, `schedule/week.html`, `schedule/_session_row.html`, `schedule/subject_week.html`; cancelled extra keeps the cancelled style, no room line without a room (FR-017, FR-018)

**Checkpoint**: schema, check and mark ready. Layers can now split.

---

## Phase 3: User Story 1 - A teacher adds an extra session (P1) 🎯 MVP

**Goal**: a teacher adds a live extra session for her own group from web and phones.
**Independent Test**: quickstart scenarios 1 and 2.

### Tests

- [X] T022 [P] [US1] [DB] `tests/access/tests/extra_sessions.rs` + `mod extra_sessions;` in `tests/access/tests/main.rs`: teacher adding for an unassigned group, for a group assigned only before the date, reading a room holder, seeing a pupil outside her groups; other school (FR-037, FR-044); a successful add writes one `added` event and one 001 audit event (constitution audit tests)
- [X] T023 [P] [US1] [Web] Page tests: add form renders RTL, field errors keep values, banner after save, mark in «جدولي»
- [X] T024 [P] [US1] [DB] Integration test: a live extra session counts in expected and late registers, resolves in the scanner and appears in session search (FR-016, 027 FR-005, FR-019); a cancelled one does not count (SC-006)

### Implementation

- [X] T025 [US1] [DB] `crates/db/src/extra_sessions/add.rs`: teacher add = `add` change published in one transaction + `extra_sessions` row + `added` event + audit, refused when `teacher_reaches_group` fails on the date (FR-001, FR-015)
- [X] T026 [US1] [Web] `crates/app/src/web/teacher/extra_sessions.rs` + `crates/app/templates/extra_sessions/{form.html,_check.html}`: form, htmx check fragment, save (contracts/web-routes.md "Teacher"); FR-004 hints under reason and note; one date and time range only, no repeat option, no switch to skip the families' notice, no school setting gating the action (FR-003, FR-007, FR-032)
- [X] T027 [US1] [Web] Header action in `crates/app/src/web/teacher/schedule.rs` / `schedule/week.html` and button in `crates/app/src/web/teacher/groups.rs` / `schedule/teacher_group.html` (group prefilled and locked) (FR-006); merge the router in `crates/app/src/web/mod.rs`
- [X] T028 [US1] [API] `crates/app/src/api/extra_sessions.rs`: `checkExtraSession`, `addExtraSession`, `listExtraSessionTypes` for teachers; merge in `crates/app/src/api/mod.rs`; `extra` object on 003 session payloads in `crates/app/src/api/schedule.rs` and `specs/003-staff-groups-timetable/contracts/openapi.yaml`
- [X] T029 [P] [US1] [Android] Hand-written calls and models in `api/SchedulingApi.kt`, `api/SchedulingModels.kt`; add form in two steps (when and where; why) in `extrasessions/`; «+» on her week (`schedule/ScheduleScreens.kt`, `WeekAgenda.kt`) and button on `groups/GroupsScreens.kt`
- [X] T030 [P] [US1] [Android] Extra mark in `ui/components/{WeekGrid,WeekTable,WeekTableLayout}.kt`, `schedule/WeekTimetable.kt`, register header in `attendance/RegisterScreens.kt`; snapshot tests
- [X] T031 [P] [US1] [iOS] Add `openapi.yaml` to `ios/ManbitnaAPI/sync-contracts.sh`; service calls in `Pages/Staff/{LiveSchedulingService,SchedModels}.swift`; two-step form in `Pages/ExtraSessions/`; «+» in `Pages/Schedule/WeekAgendaView.swift`, button in `Pages/Staff/GroupsViews.swift`
- [X] T032 [P] [US1] [iOS] Extra mark in `UI/Components/{WeekGrid,WeekTable,WeekTableLayout}.swift`, `Pages/Schedule/{DatedLessons,SubjectWeekView}.swift`, register header in `Pages/Register/RegisterView.swift`; snapshot tests
- [X] T033 [US1] [Android] [iOS] Run `cargo run -p tokens -- parity` and fix any gap (FR-038)

**Checkpoint**: teachers can add; sessions show and have registers (FR-016).

---

## Phase 4: User Story 2 - The direction is told and reviews (P1)

**Goal**: the direction sees new sessions, reviews them, marks them seen.
**Independent Test**: quickstart scenario 3.

### Tests

- [X] T034 [P] [US2] [DB] Access tests in `tests/access/tests/extra_sessions.rs`: seen per member (director vs administrator), reset on teacher edit, teacher cannot mark seen or list others' sessions (FR-021, FR-036)

### Implementation

- [X] T035 [US2] [DB] `crates/db/src/extra_sessions/{list.rs,seen.rs}`: list with filters and week summary, needs-decision flag (FR-024), seen and seen-all (data-model `SeenMark.seen_at`, `ExtraSession.review_reset_at`)
- [X] T036 [US2] [Web] `crates/app/src/web/office/extra_sessions.rs` + `templates/extra_sessions/{list.html,_detail.html}`: daily tab with uniform rows, filters in school tint, modal on desktop and bottom sheet below 600 px, history, actions (FR-019, FR-020); tab in `daily_ops_tabs()` in `crates/app/src/web/office/mod.rs` and `ops-tab-*` key
- [X] T037 [US2] [Web] [F] Register the two card types (new extra sessions; needing a decision) in the foundation's «يحتاج انتباهك» list (FR-045)
- [X] T038 [US2] [API] `listExtraSessions`, `getExtraSession`, `markExtraSessionSeen`, `markAllExtraSessionsSeen` in `crates/app/src/api/extra_sessions.rs`
- [X] T039 [US2] [Web] [F] Staff push "teacher added, edited or cancelled" to director and administrators, never the actor, through the queue (FR-034, 037 FR-022)
- [X] T040 [P] [US2] [Android] List and bottom sheet in `extrasessions/`, reached from the attention card and المدرسة → التخطيط [F for the card]
- [X] T041 [P] [US2] [iOS] List and bottom sheet in `Pages/ExtraSessions/`, same entry points [F for the card]
- [X] T042 [P] [US2] [Android] [F] Register `extrasessions/` screens in `home/OfficeNavigation.kt` and `home/SchoolNavigation.kt`; route the two staff pushes in `inbox/InboxLink.kt` (direction to the session sheet, teacher to the dated session page) (FR-034)
- [X] T043 [P] [US2] [iOS] [F] Register `Pages/ExtraSessions/` routes in `App/LinkRouter.swift` and route the two staff pushes in `App/NotificationRouter.swift` (FR-034)

**Checkpoint**: inform-only loop complete for the direction.

---

## Phase 5: User Story 3 - Families are told (P1)

**Goal**: notice, update and cancel follow-up with pushes.
**Independent Test**: quickstart scenario 4.

### Tests

- [X] T044 [P] [US3] [Web] `crates/app/tests/demo_mailbox.rs`: notice, update and cancel follow-up land in the demo mailbox for linked guardians only, none for an unlinked guardian; no reason or other pupil name in text or push (FR-029, FR-043, SC-005) [F]
- [X] T045 [P] [US3] [DB] Access tests: guardian of an unrelated child, ended guardian link (FR-037)

### Implementation

- [X] T046 [US3] [DB] `crates/db/src/extra_sessions/notices.rs`: enqueue `extra_session.notify {session_id, kind, change_id}` on go-live (add, apply, draft publish), date/time/room edit, and every cancel of an extra session, including holiday, closure and 004 cover cancels made through `db::sessions::cancel` (FR-030, spec edge cases); idempotent link rows (data-model `ExtraSessionNotice`)
- [X] T047 [US3] [Web] [F] `crates/app/src/inbox/extra_sessions.rs` projector: build the 005 notice with the per-pupil audience of the group's pupils on the date (005 FR-029, FR-036); update and cancel to first-notice recipients still eligible, first notice to newly eligible guardians, cancel to those no longer eligible (FR-028–FR-031); push in school notices (037 FR-020)
- [X] T048 [US3] [Web] [F] Route `extra_session.notify` in `crates/worker/src/events.rs`, small chunks within the request budget (FR-040a)
- [X] T049 [US3] [Web] [F] Demo sender: notices and pushes go to the demo mailbox through the existing demo delivery (`crates/app/src/demo/inbox_delivery.rs`) (FR-043)
- [X] T050 [P] [US3] [Android] Family week mark and note in `home/family/FamilyWeek.kt`; notice renders through 005 [F]
- [X] T051 [P] [US3] [iOS] Family week mark and note in `Pages/Family/FamilyWeekView.swift`; notice renders through 005 [F]

**Checkpoint**: families notified on every channel.

---

## Phase 6: User Story 4 - Edit or cancel before it starts (P2)

**Independent Test**: quickstart scenario 5.

- [X] T052 [P] [US4] [DB] Access tests: teacher editing a colleague's session; edit or cancel after start or with a register mark refused (FR-025, FR-027)
- [X] T053 [US4] [DB] `crates/db/src/extra_sessions/edit.rs`: edits as published 003 changes, type and note on `extra_sessions` with `edited` events and a 001 audit event (asserted in T052's tests); cancel through `db::sessions::cancel` (`teacher` or `office` reason); teacher edit or cancel moves `review_reset_at` (FR-021, FR-025, FR-026)
- [X] T054 [US4] [Web] Teacher edit and cancel pages and office edit and cancel actions (contracts/web-routes.md), optional reason dialog
- [X] T055 [US4] [API] `editExtraSession`, `cancelExtraSession`
- [X] T056 [US4] [Web] History block (actor, time, channel, reason when given) on the dated session page `office/session_detail.html` and the teacher's dated session view; teachers see only their own sessions' history (FR-035, FR-036)
- [X] T057 [US4] [US5] [Web] [F] Teacher push when someone else adds a session for her (US5 scenario 4), changes it or cancels it; never the actor (FR-034)
- [X] T058 [P] [US4] [Android] Edit and cancel from the dated session page and the sheet
- [X] T059 [P] [US4] [iOS] Edit and cancel from the dated session page and the sheet

---

## Phase 7: User Story 5 - The direction adds a session itself (P2)

**Independent Test**: quickstart scenario 6.

- [X] T060 [P] [US5] [DB] Access tests: teacher changing session types refused; other school's types unreadable (FR-037, FR-044)
- [X] T061 [US5] [Web] Extend `crates/app/src/web/office/sessions.rs` and `office/session_change_dialog.html`: type, note, optional reason, live check with names, teacher picker free first (FR-014), «تأكيد التغيير» or «حفظ المسودّة»; a published draft triggers the notice (FR-002, FR-028)
- [X] T062 [US5] [Web] Types settings page `templates/extra_sessions/types.html` under office settings (FR-005a)
- [X] T063 [US5] [API] Direction add with `teacher_id` and `draft`; `addExtraSessionType`, `changeExtraSessionType`
- [X] T064 [P] [US5] [Android] «+» on the director's «الجدول» tab, teacher picker step, types settings screen
- [X] T065 [P] [US5] [iOS] Same as T064 in `Pages/ExtraSessions/` and `Pages/Schedule/WeekAgendaView.swift`

---

## Phase 8: MCP, demo data and polish

- [X] T066 [MCP] 13 tools in `crates/app/src/mcp/catalog.rs` and `dispatch.rs` with annotations; cancel destructive (contracts/mcp-tools.md, FR-039)
- [X] T067 [P] [MCP] MCP tests: demo copy routes messages to the demo mailbox; non-director refused
- [X] T068 [Seed] `tools/seed/src/demo/extra_sessions.rs`: default types plus one renamed type, one session by أمينة, one by نبيلة, one cancelled, with history and notices; bump `VERSION` in `tools/seed/src/demo/mod.rs` (FR-042) — 2026-12-20: `VERSION` deliberately left at 19 in the 039 copy; the orchestrator bumps it at merge
- [X] T069 [Seed] `tests/access/tests/demo_template.rs` passes with the new tables
- [X] T070 [P] [DB] Second fixture school (different weekend, terms, palette) runs the check and add tests (FR-044)
- [X] T071 [P] [Web] RTL rendering tests of form, list, modal and week mark at 320 px and desktop
- [X] T072 [Web] Logs: no reason, note or names in any log line (constitution observability)
- [X] T073 [Docs] Measure add, check and cancel CPU locally with the devserver, record in plan.md; staging measurement stays a rollout gate
- [ ] T074 [Docs] Run quickstart.md end to end; list Arabic strings for the school's copy review — 2026-12-20: open. Done: the automated checks of quickstart and the list (`copy-review.md`). Not done: manual scenarios 1–8 on the demo server and phones (no 039 page opened in a browser yet); phones, staging and copy review are rollout gates

---

## Dependencies

- Phase 1 → Phase 2 → stories. Inside Phase 2: T006 before T007; T007–T008 before every DB task.
- US1 needs only Phase 2. US2, US4 and US5 need US1's add path (T025). US3 needs T046 and the foundation.
- [F] tasks wait for the foundation: T037, T039, T040 (card), T041 (card), T042, T043, T044, T047–T051, T057.
- API tasks (T028, T038, T055, T063) freeze the contract before Android and iOS tasks of the same story.
- T066 needs the API tasks (MCP dispatches to the API routes).

## Parallel lanes after Phase 2

- **DB**: T022, T024, T034, T045, T052, T060, T070 (tests) with T035, T046, T053.
- **Web**: T026–T027, T036, T054, T056, T061–T062.
- **API**: T028, T038, T055, T063.
- **Android**: T029–T030, T040, T042, T050, T058, T064.
- **iOS**: T031–T032, T041, T043, T051, T059, T065.

## Implementation strategy

1. MVP = Phases 1–3 (teacher adds; mark; registers). Demonstrable without the foundation.
2. Add US2 and US4 (review, edit, cancel), then US5.
3. After the foundation lands: US3 and the [F] tasks.
4. Phase 8 last; T074 and the rollout gates before release.

## Not verifiable locally

Arabic copy review; push on physical devices; CPU on staging Workers; Law 18-07 retention decision;
SC-001 (a teacher adds on a phone in under 1 minute, observed with a school user) and SC-004 (notice within
1 minute, measured on staging queues); the demo-mailbox test covers SC-004's audience locally.

## Amendment 2026-12-29 (issue 169)

- [x] T1691 The Home card opens the unseen view; the teacher's week opens on the added session's day (FR-045, FR-006)
- [x] T1692 The office picker preselects the group's teacher and refuses none; the notice omits a missing teacher (FR-014, FR-029)
- [x] T1693 [P] Android and iPhone: time control, no past day, preselected teacher (FR-008, FR-014)
