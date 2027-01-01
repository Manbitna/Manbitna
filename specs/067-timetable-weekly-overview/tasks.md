# Tasks: Unified weekly timetable and overview

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Screens**: built from the approved round-2 [mockup](../../design/mockups/067-timetable-weekly-overview/index.html) and [NOTES.md](../../design/mockups/067-timetable-weekly-overview/NOTES.md), after reading `DESIGN.md`.

**Tests**: included as required by Constitution Principles II, III, VI, and FR-027/FR-031. Test tasks precede implementation in each story phase.

**Format**: `- [ ] [ID] [P?] [Story?] Description with file path`. `[P]` marks tasks that touch different files and have no unmet dependency inside the phase.

## Phase 1: Setup

- [X] T001 Add `maximize-2`, `minimize-2`, and `layers` icons to `design/tokens.json` and regenerate web sprite, Android vectors, and iOS assets via `cargo run -p tokens -- build`
- [X] T002 [P] Add Arabic, French, and English strings for view toggle (`الأسبوع`, `تركيز يوم`), cluster modal (`N حصص متزامنة`, `+N أخرى`, `تكبير يوم`), recurring summary count, and month tags in `locales/ar.ftl`, `locales/fr.ftl`, and `locales/en.ftl`, then run `cargo run -p i18n-export`
- [X] T003 [P] Verify and adjust `tools/seed/src/demo/timetable_changes.rs` so at least one slot with 3+ (target 5+) concurrent lessons and mixed normal, modified, cancelled, and extra statuses falls inside the default current demo week (FR-030, R8)

## Phase 2: Foundational

**Goal**: core calendar view models, compact week navigation, redirect validator, regular scope lock, and shared Askama/CSS components ready before story wiring.

- [X] T004 Extend `crates/app/src/schedule.rs` (`AxisInput`, `WeekAxis`, `week_axis`) with `data-model.md` `AxisMode` (`Overview` default, `Focus` opt-in), overlap-group clustering emitting `data-model.md` `AxisCluster.id`, `AxisCluster.classes`, `AxisCluster.count`, `AxisCluster.time_range`, `AxisCluster.preview_names`, `AxisCluster.more_count`, `AxisCluster.has_modified`, `AxisCluster.has_cancelled`, `AxisCluster.has_extra`, `AxisCluster.href`, `AxisCluster.full`, modal builder for `data-model.md` `ClusterDialog.title`, `ClusterDialog.subtitle`, `ClusterDialog.rows`, `ClusterLessonRow.mark_tone`, `ClusterDialog.zoom_href`, `ClusterDialog.close_href`, and teacher overlay `data-model.md` `AxisUnavailable.weekday`, `AxisUnavailable.classes` (FR-001 to FR-008, FR-018, R1, R5)
- [X] T005 [P] Extend `WeekNav` in `crates/app/src/ui.rs` with `data-model.md` `CompactWeekNav.previous`, `CompactWeekNav.current`, `CompactWeekNav.next`, `CompactWeekNav.is_current`, `CompactWeekNav.month_tag`, and add `data-model.md` `ToolbarSelect` (`Subject` / `Version`) helper types (FR-009 to FR-013, R3)
- [X] T006 [P] Implement validated `data-model.md` `TimetableOrigin` (`return_to` allowlist restricted to same-school office timetable paths) and `data-model.md` `RegularScopeLock` helper in `crates/app/src/web/office/timetable_week.rs` (FR-016, FR-020, FR-027, R4)
- [X] T007 Update `crates/app/templates/components/week_grid.html` (`week_axis`, compact `.of-week-nav` `week_nav`, single-row toolbar macro, `AxisCluster` card markup, centered `ClusterDialog` `<dialog class="sheet">`, day header zoom toggle, and `AxisUnavailable` hatch overlay) and add styling in `static/css/components/schedule.css` using `--mb-*` tokens and `--mb-hair` borders only (FR-001 to FR-013, R2, R3, R6)

## Phase 3: User Story 1 - Whole-week overview, clustering, and day focus (Priority: P1)

**Goal**: office weekly timetable defaults to equal 7-day whole-week overview with cluster cards for 3+ overlapping lessons, a centered cluster modal with direct edit + zoom button, and on-demand day focus with 6 narrow preview strips.

**Independent test**: open `/office/timetables` on a demo week with 3+ concurrent lessons; confirm 7 equal columns, cluster card legibility, centered modal opening lesson actions and `تكبير يوم`, and toggle back and forth between `الأسبوع` and `تركيز يوم`.

- [X] T008 [P] [US1] Add unit tests in `crates/app/src/schedule.rs` verifying `AxisMode::Overview` equal 7-day layout, 1 to 2 overlapping cards vs 3+ `AxisCluster` collapse, status dot flags, `ClusterDialog` row ordering, and `AxisMode::Focus` wide day + 6 narrow strips (FR-001 to FR-008)
- [X] T009 [P] [US1] Add web integration tests in `crates/app/tests/timetable_changes_web.rs` covering default Overview rendering, `?cluster=` dialog rendering with lesson action links and `تكبير يوم`, `?view=focus&day=N` zoom, and returning to Overview via active day header or `الأسبوع` (FR-001 to FR-008, SC-001, SC-002)
- [X] T010 [US1] Wire `?view=week|focus`, `?day=`, and `?cluster=` in `crates/app/src/web/office/timetable_week.rs` and `crates/app/templates/office/timetable_week.html` so office main week defaults to `Overview`, opens the server-rendered cluster dialog via htmx `#main` swap, and toggles cleanly between `الأسبوع` and `تركيز يوم` (FR-001 to FR-008, R1, R2)
- [X] T011 [US1] Update `static/js/timetable-grid.js` so pointer drag-and-drop works in both `Overview` (on individual lesson cards) and `Focus` (including dropping onto narrow preview strips) while keeping script size inside budget (FR-008, FR-031)
- [X] T012 [P] [US1] Update `tests/e2e/timetable/change-lesson.spec.ts` to assert 1280px zero horizontal overflow, cluster card legibility, cluster modal direct edit, and `الأسبوع` / `تركيز يوم` switching (SC-001, SC-002, SC-004)

## Phase 4: User Story 2 - Compact segmented week selector (Priority: P1)

**Goal**: every dated timetable displays the compact 3-part segmented week selector (`→ الأسبوع السابق | هذا الأسبوع | الأسبوع التالي ←`) with no long Gregorian/Hijri sentence, active school tint on the current week only, and a compact month/year tag off the current week.

**Independent test**: step forward and backward across office week and shared week helpers; verify no verbose date sentence, RTL arrow directions, school tint toggle, and `هذا الأسبوع` jump-back.

- [X] T013 [P] [US2] Add web tests in `crates/app/tests/timetable_changes_web.rs` asserting the compact 3-part `.of-week-nav`, absence of the verbose Gregorian/Hijri range sentence, `aria-current="true"` school tint on the current week only, `CompactWeekNav.month_tag` rendered only off the current week, and RTL arrow icons (`arrow-right` on previous, `arrow-left` on next) (FR-009 to FR-013)
- [X] T014 [US2] Populate `CompactWeekNav` (`is_current`, `month_tag`, concise day-header dates) in `crates/app/src/web/office/timetable_week.rs` and the shared week window helper in `crates/app/src/web/teacher/schedule.rs` (FR-009 to FR-013, R3)

## Phase 5: User Story 3 - Unified group, teacher, and room timetables with 066 editing (Priority: P1)

**Goal**: office group, teacher, and room timetables render on `week_axis` with direct 066 editing, pre-filled subject on add, group version selector in the leading toolbar dropdown (no pills above the panel), and teacher unavailable-hours hatching.

**Independent test**: open a group (with and without an open draft), a teacher, and a room timetable as director; verify toolbar version dropdown placement, teacher unavailability hatch, in-place 066 edit returning to the same page, and negative access refusals.

- [X] T015 [P] [US3] Add web and access tests in `crates/app/tests/timetable_changes_web.rs` and `tests/access/tests/timetable_changes.rs` covering group/teacher/room unified rendering, toolbar version `<select>` on all office subject views (and absence when no draft exists), teacher unavailability hatching, pre-filled subject on add, `TimetableOrigin` (`return_to`) redirect validation rejecting external and other-school URLs, reuse of 066 delayed notices and demo mailbox with zero messages added to `الرسائل` (FR-029), and negative access refusals for teacher, guardian, student, and cross-school IDs (FR-014 to FR-018, FR-027, FR-029, SC-005, SC-006, SC-007)
- [X] T016 [US3] Update `crates/app/src/web/subject_week.rs` and `crates/app/templates/schedule/subject_week.html` so office `group_week`, `teacher_week`, and `room_week` render `week_axis` with 066 edit links and drag island, place `ToolbarSelect::Version` (`الجدول الحالي` / open drafts) in the leading toolbar `<select>` on every office subject view including office student view (removing `nav::views_row` pills above the panel), load `db::staff::availability::list` for `AxisUnavailable` on office teacher views, and pre-fill the viewed subject on `إضافة حصة` (FR-014 to FR-018, R3, R4, R5)
- [X] T017 [US3] Propagate validated `TimetableOrigin` (`return_to`) through lesson action modals, preview, confirm, add, and undo POST handlers in `crates/app/src/web/office/timetable_week.rs`, `crates/app/templates/office/lesson_window.html`, and `crates/app/templates/office/change_confirm.html` so edits from group, teacher, or room pages return cleanly to that page (FR-016, R4)
- [X] T018 [P] [US3] Update `tests/e2e/timetable/subject-weeks.spec.ts` to verify the toolbar version dropdown on group pages, teacher unavailability hatching, and direct lesson edit returning to the group, teacher, or room page (SC-005, SC-006)

## Phase 6: User Story 4 - Regular timetable and prepared draft unification (Priority: P2)

**Goal**: regular timetable renders as a recurring 7-day `week_axis` calendar without a date stepper, locking edits to `Scope::Weekly` (no `هذه المرة فقط`), and prepared drafts gain the overview/focus toggle and subject filter beside `أوقات الحصص`.

**Independent test**: open `/office/timetables/regular` and a prepared Ramadan draft as director; verify recurring summary count replaces the date stepper, edits lock to `كل أسبوع` while preserving prior weeks/registers, and draft controls work.

- [X] T019 [P] [US4] Add web and access tests in `crates/app/tests/timetable_changes_web.rs` and `tests/access/tests/timetable_changes.rs` covering `/office/timetables/regular` recurring `week_axis` rendering (no date stepper, recurring summary count), `RegularScopeLock` (`Scope::Weekly` only, hiding `هذه المرة فقط`, rejecting `scope=once` with 422), targeting the governing regular timetable even while a special timetable covers today, preserving past weeks and submitted registers, reusing 066 delayed notices and demo mailbox with zero messages added to `الرسائل` (FR-029), and draft `Overview`/`Focus` plus subject filter (FR-019 to FR-021, FR-027, FR-029)
- [X] T020 [US4] Refactor `/office/timetables/regular` in `crates/app/src/web/office/timetable.rs` and `crates/app/templates/office/timetables.html` to load the governing regular timetable's active recurring slots into `week_axis` (`recurring = true`), render the single-row toolbar with subject filter, `الأسبوع`/`تركيز يوم`, and recurring summary count, and route edits via `RegularScopeLock` (`Scope::Weekly` only) through `db::timetable_changes::apply` (FR-019, FR-020, R4)
- [X] T021 [US4] Update prepared draft editor in `crates/app/src/web/office/timetable.rs` and `crates/app/templates/office/timetable_prepared.html` to include the `الأسبوع`/`تركيز يوم` toggle and subject filter dropdown alongside `أوقات الحصص` (FR-021)

## Phase 7: User Story 5 - Unified read-only role timetables, CSS cleanup, API delta, and mobile parity (Priority: P2)

**Goal**: teacher, guardian, and student web timetables move onto read-only `week_axis` with compact week navigation; legacy `of-week` and `wg::week_grid` code/CSS are retired under the 35 KB CSS budget; API adds optional `regular`, `scopeLocked`, and `lessonCount`; Android and iPhone match identically.

**Independent test**: verify read-only web views and negative access guards, confirm zero legacy timetable tables remain and CSS gzip fits under 35 KB, verify API delta contract, and confirm Android and iPhone tests and parity pass.

- [X] T022 [P] [US5] Add web and negative-access tests in `crates/app/tests/timetable_changes_web.rs` covering read-only `week_axis` and compact week bar on teacher `جدولي` (with `إضافة حصة إضافية` preserved), teacher group week, guardian child timetable (with child switcher), student timetable, and office student timetable, verifying zero edit handles/version dropdowns for non-office roles, zero leakage of other pupils, teacher phone numbers, or room occupancy on guardian and student views (FR-028), 404/403 on edit/draft attempts, and second fixture school rendering (FR-022 to FR-024, FR-027, FR-028, FR-031)
- [X] T023 [P] [US5] Add API contract tests in `crates/app/tests/timetable_changes_api.rs` covering `contracts/openapi.yaml`: `GET /timetable/week?regular=true` returning `data-model.md` `TimetableWeek.scopeLocked` (`"weekly"`) and per-day `data-model.md` `TimetableDay.lessonCount`, `POST /changes` with `regular=true` rejecting `scope="once"` (422) and accepting `scope="weekly"`, and non-office 403/404 refusals (FR-025 to FR-027, R7)
- [X] T024 [US5] Migrate read-only web handlers and templates (`crates/app/src/web/teacher/schedule.rs`, `crates/app/src/web/teacher/groups.rs`, `crates/app/src/web/family/schedule.rs`, `student_week` in `crates/app/src/web/subject_week.rs`, `crates/app/templates/schedule/week.html`, and `crates/app/templates/schedule/teacher_group.html`) onto read-only `week_axis` and compact `.of-week-nav` (FR-022 to FR-024)
- [X] T025 [US5] Retire legacy `of-week` / `of-lesson` / `GroupWeek` / `Overview` structs, template branches, and CSS in `crates/app/src/web/office/timetable.rs`, `crates/app/src/web/subject_week.rs`, and `static/css/components/office-redesign.css`, plus legacy `wg::week_grid` macro and `.wg-overflow` / `.wg-c2..c4` / `.wg-step` rules in `crates/app/templates/components/week_grid.html`, `crates/app/src/ui.rs`, and `static/css/components/schedule.css`; rebuild `static/css/components.css` via `cargo run -p tokens -- build` and verify total product CSS gzip stays under 35 KB (SC-003, R6)
- [X] T026 [US5] Implement the additive OpenAPI delta in `crates/app/src/timetable_changes.rs` and `crates/app/src/api/timetable_changes.rs`: optional `regular=true` query parameter, `data-model.md` `TimetableWeek.scopeLocked`, per-day `data-model.md` `TimetableDay.lessonCount`, and `regular=true` `Scope::Weekly` enforcement on `preview` and `apply` (FR-025, FR-026, R7)
- [X] T027 [P] [US5] Update Android timetable screens (`android/app/src/main/java/com/manbitna/app/timetable/OfficeDayScreen.kt`, `android/app/src/main/java/com/manbitna/app/timetable/LessonChangeViewModel.kt`, `android/app/src/main/java/com/manbitna/app/schedule/SubjectWeekScreen.kt`, `android/app/src/main/java/com/manbitna/app/schedule/WeekTimetable.kt`, `android/app/src/main/java/com/manbitna/app/schedule/TeacherWeekScreen.kt`, `android/app/src/main/java/com/manbitna/app/home/family/FamilyWeek.kt`) for the compact 3-part segmented week bar (RTL arrows, school tint, month tag off current week, omitted on regular), 7-day strip with `lessonCount`, and office edit bottom sheets on group/teacher/room/regular views honoring `scopeLocked`, plus unit tests under `android/app/src/test/java/com/manbitna/app/` (FR-025, FR-026, 017 FR-003)
- [X] T028 [P] [US5] Update iPhone timetable screens (`ios/Manbitna/UI/Components/WeekNavigator.swift`, `ios/Manbitna/Pages/Staff/OfficeDayView.swift`, `ios/Manbitna/Pages/Staff/LessonChangeModel.swift`, `ios/Manbitna/Pages/Schedule/SubjectWeekView.swift`, `ios/Manbitna/Pages/Family/FamilyWeekView.swift`) to match Android identically (compact 3-part segmented week bar, 7-day strip with `lessonCount`, office edit sheets on group/teacher/room/regular views honoring `scopeLocked`), plus unit tests under `ios/ManbitnaTests/Pages/Staff/` (FR-025, FR-026, 017 FR-003)

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T029 [P] Amend older specifications per FR-032 in `specs/066-easy-timetable-changes/spec.md`, `specs/019-timetable-access/spec.md`, `specs/013-ui-ergonomics/spec.md`, `specs/027-office-redesign/spec.md`, and `specs/048-record-pages/spec.md`
- [X] T030 [P] Update `tests/e2e/timetable/schedule.spec.ts`, `tests/e2e/redesign/week-overview.spec.ts`, and `tests/e2e/redesign/session-links.spec.ts` to replace retired `of-week` / `week-overview` / `overview-many` / `overview-pick` assertions with unified `week_axis` and cluster modal selectors, covering read-only views and second-school RTL/digit checks (SC-003, FR-031)
- [X] T031 Run targeted verification from `specs/067-timetable-weekly-overview/quickstart.md` (`i18n`, `tokens parity`, CSS/JS gzip budgets, `cargo test -p app --test timetable_changes_web --test timetable_changes_api`, `access-tests` `timetable_changes::` and `demo_template::`, Playwright `tests/e2e/timetable/` plus `tests/e2e/redesign/week-overview.spec.ts` and `tests/e2e/redesign/session-links.spec.ts`, Android and iOS unit tests) and update `specs/README.md` status

## Dependencies & Execution Order

- **Phase 1 (Setup)** -> **Phase 2 (Foundational)** must complete before any User Story phase.
- **Phase 3 (US1)** and **Phase 4 (US2)** can run in parallel after Phase 2 (except `T014` shares `timetable_week.rs` with `T010`, so sequence `T010` before `T014`).
- **Phase 5 (US3)** depends on Phase 2 and `T010`/`T014` (reuses `timetable_week.rs` edit modals and `CompactWeekNav`).
- **Phase 6 (US4)** depends on Phase 2 and `T006` (`RegularScopeLock`) + `T017` (edit return routing).
- **Phase 7 (US5)** web read-only migration (`T024`) depends on Phase 2 and Phase 4 (`T014`); legacy CSS/macro cleanup (`T025`) depends on `T016`, `T020`, and `T024` completing first so no template still calls `wg::week_grid` or `of-week`; mobile tasks (`T027`, `T028`) can run in parallel once `T026` defines the response shape.
- **Phase 8 (Polish)** runs after Phases 3 to 7 complete.

## Parallel Execution Examples

- **Phase 1**: `T001` (icons), `T002` (Fluent strings), and `T003` (demo overlap placement) run in parallel.
- **Phase 2**: `T005` (`ui.rs` types) and `T006` (`TimetableOrigin` / `RegularScopeLock`) run alongside `T004` (`schedule.rs`) before `T007` (templates + CSS).
- **Phase 3 (US1)**: `T008` (unit tests), `T009` (web tests), and `T012` (Playwright spec) run in parallel once `T010`/`T011` wire the behavior.
- **Phase 7 (US5)**: `T022` (web read-only tests), `T023` (API tests), `T027` (Android), and `T028` (iPhone) run in parallel after `T026`.

## Implementation Strategy

- **MVP scope**: Phases 1 to 3 (Setup + Foundational + US1 Whole-week overview, clustering, cluster modal, and day focus). Delivers the founder's core ask immediately on `/office/timetables` while keeping all other screens working.
- **Incremental delivery**:
  1. MVP: Phases 1 to 3 (`Overview` default, cluster modal, `Focus` toggle).
  2. Phase 4: compact segmented week selector across dated screens.
  3. Phase 5: group/teacher/room unified view + toolbar version dropdown + 066 editing.
  4. Phase 6: regular timetable (`Scope::Weekly` lock) and draft overview/focus.
  5. Phase 7: read-only web unification, legacy CSS/macro retirement (<35 KB gzip), API delta, Android + iPhone parity.
  6. Phase 8: spec amendments, E2E checks, quickstart verification.
