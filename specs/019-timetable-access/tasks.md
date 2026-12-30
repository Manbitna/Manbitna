# Tasks: Timetables where you look for them

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/timetable-views.md](contracts/timetable-views.md),
[quickstart.md](quickstart.md)

**Tests**: Included. Constitution II and III require second-school and negative access tests for
any feature that returns school data, and the spec's success criteria SC-005 and SC-006 are access
properties.

**Format**: `- [ ] T### [P?] [US?] Description with file path`. `[P]` means a different file with
no dependency on an unfinished task.

## Phase 1: Setup

- [x] T001 Start branch `worktree/019-timetable-access` from `main` at 5520791c (018 merged);
  confirm `crates/app/src/web/office/{staff,groups}.rs`, `crates/app/src/nav.rs` and
  `android/app/src/main/java/com/manbitna/app/api/SchedulingApi.kt` include 018's changes
  (plan.md "Risks").
- [X] T002 [P] Add the 019 keys to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`:
  `subject-timetable-action`, `nav-children-timetable`, subject week titles (group, teacher,
  student, room), `subject-week-inactive`, `subject-week-empty`, the draft switch (`subject-week-in-force`,
  `subject-week-draft`, `subject-week-draft-label` with name and start), `subject-week-overlap`,
  and the child switcher label (cover reuses the grid's `wg-cover` mark). Arabic is the source text.

## Phase 2: Foundational (blocks every story)

- [X] T003 Add `Action::ViewGroupSchedule` on `Resource::Group` (director and administrator allow;
  teacher defers to `RelationshipCheck::TeacherReachesGroup`; others deny) and a teacher arm on
  `Action::ViewChildSchedule` deferring to `TeacherReachesStudent`, in
  `crates/domain/src/policy.rs`. Extend the action matrix test (around the `ViewDraftTimetable` and
  `ViewSchedule` rows) with both, per data-model.md "Viewer's reach" (research R2).
- [X] T004 [P] Add `Reach::Teacher` to `family_week` in `crates/db/src/timetable/reads.rs`: the
  `reach` CTE gets the condition of `relationships::teacher::reaches_student` at `$4` (today),
  still one query, `None` when it fails (research R1). Test in the db crate's timetable read tests
  against the fixture schools: pupil of a taught group (some), unrelated pupil (none), assignment
  ending today (none), withdrawn student (none).
- [X] T005 [P] Add `CalendarViewer::Subject(Subject)` and the `Subject` enum (group, teacher,
  room, student ids) to `week_calendar` in `crates/db/src/timetable/reads.rs`, with one `visible`
  branch per subject as in research R3; office roles for all subjects, teachers only for group and
  student; document that callers decide reach first. Test that a partial closure of another
  programme no longer shades a group's week, a student in two programmes gets both, and the second
  fixture school's weekend is used.
- [X] T006 Change `crate::schedule::week_grid` in `crates/app/src/schedule.rs` to take one closure
  returning the cell's primary link and its subject links (group, teacher, room, each optional),
  per research R7 and data-model.md "Cell". Render subject names under the time in
  `crates/app/templates/components/week_grid.html`, as links only when present; the cell is a
  link only when it has a primary link. Update the three callers with their current behaviour and
  no subject links: `crates/app/src/web/family/schedule.rs`, `crates/app/src/web/teacher/schedule.rs`,
  `crates/app/src/web/teacher/groups.rs`; existing `tests/e2e/timetable/schedule.spec.ts` and
  `grid-island.spec.ts` stay green.
- [X] T007 Create `crates/app/src/web/subject_week.rs` and
  `crates/app/templates/schedule/subject_week.html`: resolve a subject (data-model.md "Subject
  week": `subject`, `week_from`/`week_to`, `days`, `cells`, `active`), parse `week` and `day` like
  `web/teacher/schedule.rs::window`, compute the viewer's link set once (data-model.md "Link set"),
  drop `is_holiday()` rows from cells, show `subject-week-empty` and `subject-week-inactive`
  states, hide the subject's own kind on its cells (FR-008), and answer an unknown or refused
  subject with the same `ProblemCode::NotFound` (FR-012). Mount it from `crates/app/src/web/mod.rs`.
  Routes are added per story.
- [X] T008 [P] Create `tests/access/tests/timetable_subjects.rs` with the fixture setup (both
  fixture schools, the personas of each role, one group per programme, a shared room, a student in
  two groups, a cover substitute) and a helper that asserts a refused request and an unknown id
  give byte-identical status and body. Story phases add their cases.

**Checkpoint**: reads, policy and the shared page exist; no route uses them yet.

## Phase 3: User Story 1, office sees a subject's week from its page (P1) 🎯 MVP

**Goal**: The director and office open the week of any group, teacher, student or room from its
page, and move between them from any session.

**Independent test**: quickstart.md walkthrough steps 1 to 3.

- [X] T009 [US1] Add `GET …/office/groups/{id}/timetable` and `GET …/office/staff/{id}/timetable`
  to `crates/app/src/web/subject_week.rs` (contracts "Web routes"), reading
  `office_sessions(Filter { group_id })` and `office_sessions(Filter { teacher_id })`; teacher
  weeks mark cover from `SessionView.cover` with the grid's `wg-cover` mark (US1 scenario 2).
- [X] T010 [US1] Add `GET …/students/{id}/timetable` for office roles in
  `crates/app/src/web/subject_week.rs`, reading `family_week(.., Reach::Office, ..)` and marking
  sessions that overlap in time with `subject-week-overlap` (US1 scenario 3).
- [X] T011 [US1] Add `get(room_page)` to the existing `rooms/{id}` route in
  `crates/app/src/web/office/calendar.rs`, delegating to `subject_week` with
  `office_sessions(Filter { room_id })`; room name with campus in the title (research R5). Link
  each room name in the calendar's rooms tab to it.
- [X] T012 [P] [US1] Add the "الجدول" header action (`subject-timetable-action`) to
  `crates/app/templates/office/group.html` (via `crates/app/src/web/office/groups.rs`),
  `crates/app/templates/office/staff_detail.html` (via `crates/app/src/web/office/staff.rs`) and
  the student record header `crates/app/templates/students/_record_header.html` (via
  `crates/app/src/web/students/record.rs`), shown only when the viewer may open the week.
- [X] T013 [P] [US1] Map the new routes to their sections' active nav items (groups, teachers,
  students, calendar) in `crates/app/src/nav.rs` and extend its path tests, including that the
  office "timetable" item still opens `office/timetables` (FR-004).
- [X] T014 [US1] Office subject links: in `subject_week.rs`, office link sets link every group,
  teacher and room to its timetable for the same `week` (FR-002, US1 scenario 5); one-off changes
  and cancellations keep their marks (US1 scenario 6).
- [X] T015 [P] [US1] Access cases in `tests/access/tests/timetable_subjects.rs`: director and
  administrator open all four kinds; finance officer, guardian and student get not found on all
  office routes; director of the second fixture school gets not found for every subject of the
  first; unknown and refused ids are identical (SC-005).
- [X] T016 [P] [US1] Create `tests/e2e/timetable/subject-weeks.spec.ts` with the office cases at
  desktop and 390 px: group week from the group page, jump to teacher and room, cover mark on the
  substitute's previous week, student in two groups with overlap mark, room page from the rooms
  tab, and no day-by-day list (013).

**Checkpoint**: US1 works on the web and is shippable on its own.

## Phase 4: User Story 2, office checks a draft against what is in force (P2)

**Goal**: The office switches any subject's week between the timetable in force and an open
draft; nobody else ever sees a draft.

**Independent test**: quickstart.md walkthrough step 4, plus SC-006.

- [X] T017 [US2] Move the week projection out of `build_list` in
  `crates/app/src/web/office/timetable.rs` into `crates/app/src/timetable.rs` as one function
  taking version rows, an optional draft treated as published from its start, the slots, the
  calendar and an optional subject, using `governing` per day (research R4); `build_list` calls it
  with no draft and no subject and renders as before. Unit tests: a special draft lies over the
  regular timetable only on its dates; a regular draft replaces it from its start; a week that
  straddles the start mixes both; a student subject follows enrolments per date.
- [X] T018 [US2] Add the `version` parameter and the draft switch to `crates/app/src/web/subject_week.rs`
  and `subject_week.html` for office roles (data-model.md "Subject week": `version`, `drafts`;
  "Draft projection"): list open drafts regular first, label with name and planned start (FR-013),
  open on the draft's first week when it starts after the viewed week, render projected cells
  without status or marks, ignore `version` for other roles, not found for an id that is not an
  open draft of the school. Applies to all four subjects from Phase 3.
- [X] T019 [P] [US2] Seed an open special period draft (exam week a few weeks after the visit) with
  one group moved to another day and one room change in `tools/seed/src/demo/timetable.rs`
  (research R9); update the demo expectation of `tests/e2e/timetable/index.spec.ts` (013 US5) and
  any draft count in the template coverage test `tests/access/tests/demo_template.rs`. Add a seed
  test that the demo has everything FR-017 lists: a room used by two groups, a student enrolled in
  two groups, a cover session, the guardian persona with two current children and the open draft.
- [X] T020 [P] [US2] Access cases in `tests/access/tests/timetable_subjects.rs`: teacher, guardian
  and student requests with `version=<draft id>` return the published week only and no draft slot
  appears anywhere in their pages (SC-006); a draft id of the second school is not found.
- [X] T021 [P] [US2] E2e in `tests/e2e/timetable/subject-weeks.spec.ts`: switch a group to the
  draft and back; the moved session changes day; the header names the draft.

## Phase 5: User Story 3, teacher finds their own, their groups' and their pupils' weeks (P2)

**Goal**: From "جدولي" a teacher opens a group's full week and, from its roster, a pupil's week;
nothing outside their current groups.

**Independent test**: quickstart.md walkthrough step 5.

- [X] T022 [US3] Rewrite `one` in `crates/app/src/web/teacher/groups.rs` (research R6): check
  `ViewGroupSchedule`, read the group's sessions with `office_sessions(Filter { group_id })`, read
  the viewer's groups today once (reach, link set and own staff ids), link a cell to its register
  only when the viewer is its teacher of record, link group names to the group's week, never
  teacher or room names; roster names link to `…/teacher/students/{id}/timetable`. Update
  `crates/app/templates/schedule/teacher_group.html`.
- [X] T023 [US3] Make the "جدولي" cells in `crates/app/src/web/teacher/schedule.rs` link their
  group names to `…/teacher/groups/{id}` (US3 scenario 1).
- [X] T024 [US3] Serve `GET …/students/{id}/timetable` for teachers in
  `crates/app/src/web/subject_week.rs` with `family_week(.., Reach::Teacher, ..)` and the teacher
  link set; keep "my groups" active in `crates/app/src/nav.rs` (research R5).
- [X] T025 [P] [US3] Access cases in `tests/access/tests/timetable_subjects.rs`: unrelated pupil,
  pupil of a group whose assignment ends today, the cover substitute for the covered group and its
  pupils, a teacher who is also a guardian (teacher role cannot open their own child's classmates
  outside their groups; guardian role sees only their child), colleague's and room's weeks, second
  school: each answers exactly like an unknown id (404 on the 019 pages, 403 on 003's group page).
- [X] T026 [P] [US3] E2e: teacher cases in `tests/e2e/timetable/subject-weeks.spec.ts` (group from
  a session, pupil from the roster, refused pupil by address); update `tests/e2e/timetable/groups.spec.ts`
  where it expected only the teacher's own sessions on the group page.

## Phase 6: User Story 4, guardians and students reach the timetable in one step (P2)

**Goal**: Guardians open the timetable from the navigation and switch child inside it.

**Independent test**: quickstart.md walkthrough steps 6 and 7.

- [X] T027 [US4] Add a guardian arm to `week` in `crates/app/src/web/teacher/schedule.rs` that
  redirects (303) to the first authorised child's week (contracts "Web routes"); a guardian with no
  current child gets the empty state.
- [X] T028 [US4] Add the child switcher to `crates/app/src/web/family/schedule.rs` and its
  template: authorised children as of today, hidden with one child, keeps `week` and `day` when
  switching (US4 scenarios 1 and 2).
- [X] T029 [P] [US4] Add the guardian navigation item (`nav-children-timetable`, path `schedule`) in
  `crates/app/src/nav.rs`; check the student's existing "my-week" item still shows.
- [X] T030 [P] [US4] Access and e2e: guardian link ended today removes the child from the switcher
  and its address answers like an unknown child (003's 403; `tests/access/tests/timetable_subjects.rs`); guardian persona
  switches between two children and the student opens their week from the navigation
  (`tests/e2e/demo/timetable-019.spec.ts`: the demo has the guardian with two children).

## Phase 7: API and native apps (FR-015, all stories)

**Goal**: Every timetable above on Android and iPhone with the same access rules.

- [X] T031 Add `GET /groups/{groupId}/sessions`, `GET /calendar/week` and teacher reach on
  `GET /students/{studentId}/sessions` (`reach_of(Role::Teacher) => Some(Reach::Teacher)`) in
  `crates/app/src/api/schedule.rs`, and `GET /timetables/{timetableId}/projection` in
  `crates/app/src/api/timetable.rs`, per contracts "JSON API"; `/calendar/week` runs the subject's
  policy check before reading the calendar (research R3).
- [X] T032 Add the four endpoints to `specs/003-staff-groups-timetable/contracts/openapi.yaml`,
  copy it to `ios/ManbitnaAPI/Sources/Scheduling003/openapi.yaml` and regenerate the Swift client
  with that folder's `openapi-generator-config.yaml`.
- [X] T033 [P] API access cases in `tests/access/tests/timetable_subjects.rs`: each endpoint per
  role, refused and unknown both `403 forbidden` (projection: `404` for a non-draft id), second
  school, and a teacher calling `/calendar/week` for a stranger's group or pupil gets `403`.
- [X] T034 [P] Android client: methods for the new and widened endpoints in
  `android/app/src/main/java/com/manbitna/app/api/SchedulingApi.kt` and models in
  `SchedulingModels.kt`; matching fakes in
  `android/app/src/test/java/com/manbitna/app/api/FakeSchedulingApi.kt`.
- [X] T035 Android `SubjectWeekScreen` and `SubjectWeekViewModel` in
  `android/app/src/main/java/com/manbitna/app/schedule/`, on `SessionWeekTable` and
  `WeekNavigator`, with subject links, cover and overlap marks, the office draft switch and the
  empty and inactive states.
- [X] T036 Android entries: group detail (`groups/`), staff detail (`staff/StaffScreens.kt`),
  student record (`students/`), room rows (`calendar/`), the teacher group screen showing the full
  week with pupil links, and the guardian child switcher plus navigation item (`schedule/ScheduleScreens.kt`,
  `home/SchoolNavigation.kt`). Strings in `android/app/src/main/res/values{,-ar,-fr}/strings.xml`.
- [X] T037 [P] iPhone service: the new and widened reads in
  `ios/Manbitna/Pages/Staff/LiveSchedulingService.swift` and the family service
  `ios/Manbitna/Pages/Family/FamilyService.swift`.
- [X] T038 iPhone `ios/Manbitna/Pages/Schedule/SubjectWeekView.swift` on
  `ios/Manbitna/UI/Components/WeekTable.swift`, same states, links and draft switch as T035.
- [X] T039 iPhone entries: `ios/Manbitna/Pages/Staff/GroupsViews.swift`, `StaffViews.swift`,
  `CalendarViews.swift` (rooms), `ios/Manbitna/Pages/Student/StudentRecordPage.swift`, the teacher
  group view, and the guardian child switcher and navigation item in
  `ios/Manbitna/Pages/Family/FamilyWeekView.swift` and `ios/Manbitna/Navigation/`.
- [ ] T040 [P] Native tests: Compose tests in
  `android/app/src/androidTest/java/com/manbitna/app/timetable/` and unit tests for the view model;
  XCTest in `ios/ManbitnaTests/` and an XCUITest journey in `ios/ManbitnaUITests/` (group to
  teacher to room, teacher to pupil, guardian switch); then `cargo run -p tokens -- parity`.
  Progress: view model unit tests on both platforms (`SubjectWeekViewModelTest.kt`,
  `SubjectWeekModelTests.swift`) and `parity` pass. Still open: the Compose tests in `androidTest/timetable/`
  and the XCUITest journey.

## Phase 8: Polish

- [ ] T041 Add `tests/access/tests/timetable_budget.rs` on the model of `students_budget.rs`:
  published group week at most five queries after `begin_request`, office student week in draft
  view at most eight (plan.md "Performance Goals").
- [ ] T042 [P] Create `specs/019-timetable-access/checklists/arabic-review.md` listing every new
  label and state for review by an Arabic-speaking school user (constitution I).
- [ ] T043 Run quickstart.md end to end on the demo (desktop, 390 px, Android and iPhone demo
  builds), record results in `specs/019-timetable-access/checklists/validation.md`, and add the 019
  status paragraph to `specs/README.md`. Include the SC-003 hallway test: a first-time office user
  answers the three questions in under 30 seconds each; record times in the same file.

- [X] T044 [US3] `GET /calendar/week` answers a teacher for their own staff id (FR-010), access case in
  `tests/access/tests/timetable_subjects.rs`; the iPhone teacher week reads `/my/sessions` (issue 165)

## Dependencies

- Phase 1, then Phase 2 (T003 to T008) before any story.
- US1 (Phase 3) first: it creates the office routes that US2's draft switch applies to.
- US2 depends on US1's routes. US4 depends only on Phase 2. US3 depends on Phase 2 and, for T024,
  on T010 (the student timetable route it extends to teachers); T022, T023, T025 and T026 can run
  alongside US1.
- Phase 7 depends on the reads and policy of Phase 2 and on each story's web behaviour as the
  reference; T031 to T033 can start after Phase 2.
- Phase 8 last.

## Parallel examples

- Phase 2: T004, T005 and T008 together (different files); T006 and T007 after T003.
- US1: T012, T013, T015 and T016 together once T009 to T011 exist.
- Across stories: US3 (T022 to T026) and US4 (T027 to T030) in parallel with US1, since they touch
  `web/teacher/`, `web/family/` and `nav.rs` sections the office routes do not; coordinate the
  `nav.rs` edits (T013, T024, T029).
- Native: T034 and T037 in parallel; T035 with T038 once the contract (T032) is regenerated.

## Implementation strategy

Phases follow the spec's priorities (US1, then US2 to US4 at P2). Delivery order differs: US3 and
US4 come before US2 because the draft switch matters only a few times a year.

1. MVP: Phases 1 to 3. The office can find every group's, teacher's, student's and room's week on
   the web, which is the main complaint.
2. Add US3 and US4 (teachers and families on the web), then US2 (draft switch).
3. Phase 7 brings Android and iPhone together; the feature is not done before the parity check
   passes (FR-015, 017 FR-003).
4. Phase 8: budget, Arabic review, validation record.
