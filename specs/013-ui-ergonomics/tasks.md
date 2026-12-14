---

description: "Task list for feature 013: UI Ergonomics (week tables, readable records, reachable actions)"
---

# Tasks: UI Ergonomics (Week Tables, Readable Records, Reachable Actions)

**Input**: Design documents from `/specs/013-ui-ergonomics/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/ui-screens.md](contracts/ui-screens.md),
[quickstart.md](quickstart.md)

**Tests**: The constitution requires access, RTL, accessibility and budget checks for every
feature; those test tasks are included, focused on behaviour this feature introduces.

**Organization**: by user story. Each task names its **stream** (plan, "Delivery and parallel
work"): **A** timetables (US1, US5), **B** records (US2), **C** actions and people (US3, US4),
**D** rail (US6). Streams run in parallel in this worktree; within a stream tasks run in order.

## Format: `[ID] [P?] [Story] [stream] Description`

---

## Phase 1: Setup

- [X] T001 [D] Start a PostgreSQL 17 server for tests (`docker run -d --rm --name pg17 -p 5432:5432 -e POSTGRES_HOST_AUTH_METHOD=trust postgres:17`), export `DATABASE_URL_OWNER`, run `cargo test --workspace --exclude access-tests` and `MANBITNA_REQUIRE_DB=1 cargo test -p access-tests` once on the untouched branch and record pre-existing failures in `specs/013-ui-ergonomics/checklists/validation.md`

---

## Phase 2: Foundational (shared sheet and header action, stream C)

**⚠️ Blocks US3, US4 and US5's create sheet.** US1, US2 and US6 can start immediately.

- [X] T002 [C] Add an optional labelled variant to the header band action in `crates/app/templates/components/navigation.html` (`page_header`/`header_band`, icon + word inside the existing `.band-actions`, which already sits at the inline end; research X5) and its style in `static/css/components/navigation.css`
- [X] T003 [C] Add an `action` variant and an `open` flag to the `sheet` macro in `crates/app/templates/components/feedback.html` (`<dialog class="sheet action-sheet">`, side panel at the inline end ≥ 600 px, bottom sheet below, scrolling body, persistent footer actions) with styles in `static/css/components/feedback.css`; keep the existing `dialog.sheet:target` no-JS rule working for it (research X1; data-model.md "Header action")
- [X] T004 [C] In `static/js/ui.js`, open a sheet rendered with `open` as a modal on load, focus its first invalid field, restore focus to the opener on close; no inline handlers, existing nonce plumbing (research X1, R05.3)
- [X] T005 [C] Extend `crates/app/tests/design_components.rs` (or the existing navigation/feedback component tests) for the labelled action and the action sheet markup (ids, `aria-labelledby`, `open` rendering)

**Checkpoint**: header action + action sheet available to every stream.

---

## Phase 3: User Story 1 - Every timetable is a week table, weekends included (P1, stream A) 🎯 MVP

**Goal**: every timetable renders through one seven-day `week_grid` with a phone day view.

**Independent Test**: spec US1 Independent Test; quickstart steps 1–3.

### Tests for US1

- [X] T006 [P] [US1] [A] Unit tests in `crates/app/src/ui.rs` (`#[cfg(test)]`): seven days in school week order from `domain::calendar::week_start`; shaded rest day, holiday and partial closure keep uncancelled slots (FR-003); lanes for 2–4 overlaps and overflow count beyond 4 or for too-short sessions (FR-006); hours bounded by the week's sessions; `selected_day` default and `?day=` (data-model.md WeekGrid.days, WeekGrid.overflow, WeekGrid.selected_day)
- [X] T007 [P] [US1] [A] New `crates/app/tests/week_tables_013.rs`: teacher week, teacher group (own sessions only), guardian child, student and office timetable render a `<table class="wg">` with seven `th[scope=col]`, today `aria-current="date"`, Saturday session present, no day-list markup (FR-001, FR-002, FR-004)
- [X] T008 [P] [US1] [A] Extend `tests/access/tests/schedule.rs` and `tests/access/tests/timetable_isolation.rs`: the calendar metadata read returns only the viewer's programmes; another school's or another family's sessions never appear; `?week=`/`?day=` tampering cannot widen scope
- [X] T009 [P] [US1] [A] New `tests/e2e/timetable/week-tables.spec.ts`: each role at 1280 and 390 px; phone switcher full day names, Saturday selectable, shaded Friday; week arrows; no-JS; 200 % text; axe; update selectors in `tests/e2e/timetable/schedule.spec.ts`, `editor.spec.ts`, `grid-island.spec.ts`, `groups.spec.ts` that relied on the day list or five columns

### Implementation for US1

- [X] T010 [US1] [A] Add the role-scoped week calendar metadata read in `crates/db/src/timetable/reads.rs` (rest days, published exceptions with scope, teaching programmes per weekday for the viewer; one query) (data-model.md "Reads added", Week calendar metadata)
- [X] T011 [US1] [A] Extend `WeekGrid`, `GridDay`, `GridSlot` in `crates/app/src/ui.rs`: seven display days (X4, never touching `teaching_days_for`), `DayShade`, typed `SessionMark`s, overflow clusters, bounded hours, `selected_day`, optional `WeekNav` (data-model.md WeekGrid.days, WeekGrid.overflow, WeekGrid.hours, WeekGrid.selected_day, WeekGrid.week, GridDay.shade, GridSlot.marks)
- [X] T012 [US1] [A] Add a dated-grid adapter in `crates/app/src/schedule.rs` building `WeekGrid` from `SessionView` rows + calendar metadata; keep `days`/`row` for home and queue consumers
- [X] T013 [US1] [A] Rewrite `crates/app/templates/components/week_grid.html`: semantic table per contracts/ui-screens.md, shaded days with reason, marks as icon + word, overflow `<details>`, week navigation and phone day switcher macros (ordinary links)
- [X] T014 [US1] [A] Update `static/css/components/schedule.css`: `.wg*` seven columns, shaded day, marks, overflow, phone single-day view keyed on the server-selected day, remove the rule that hides grids on phones; keep CSP (no inline styles)
- [X] T015 [US1] [A] Teacher week: `crates/app/src/web/teacher/schedule.rs` (`window`, `teacher_week`, `?week=&day=`) and `crates/app/templates/schedule/week.html` render the grid instead of the list macro
- [X] T016 [P] [US1] [A] Family and student weeks: `crates/app/src/web/family/schedule.rs` (`read_and_render`) through the same template, guardianship checks unchanged
- [X] T017 [P] [US1] [A] Teacher group: `crates/app/src/web/teacher/groups.rs` (`one`) and `crates/app/templates/schedule/teacher_group.html`, own sessions of the group only (FR-001)
- [X] T018 [US1] [A] Office: `crates/app/src/web/office/timetable.rs` (`grid_of`, `build_editor`, `day_response`, `grid_response`, `build_preview`) and `crates/app/templates/office/{timetable_editor,timetable_day,_grid,publish_preview}.html` with seven days; preview built from the plan's retained slots in `crates/db/src/timetable/preview.rs` (`Plan.slots`); keep drag enhancement in `static/js/timetable-grid.js` optional
- [X] T019 [US1] [A] Demo seed (FR-009): Saturday teaching for the Arabic programme in `tools/seed/src/demo/school.rs`, a Saturday "العربية للمبتدئين" slot taught by Amina Bouzid in `tools/seed/src/demo/timetable.rs`, a demo guardian's child enrolled in `tools/seed/src/demo/people.rs`, `group_days` beyond five days in `tools/seed/src/demo/attendance.rs`; extend `tests/access/tests/demo_template.rs` to assert the weekend session reaches teacher, guardian and office reads
- [X] T020 [US1] [A] Add `## 013 week tables` keys to `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` (shade reasons, session marks, week navigation, overflow count); reuse the existing full day-name keys

**Checkpoint**: US1 complete; quickstart steps 1–2 pass.

---

## Phase 4: User Story 2 - Records are readable at a glance (P1, stream B)

**Goal**: identity and state share a row on every audited record list; the office register shows
state, counts, submitter and corrections clearly.

**Independent Test**: spec US2 Independent Test; quickstart step 4.

### Tests for US2

- [X] T021 [P] [US2] [B] New `crates/app/tests/attendance_records.rs`: office register in not started / in progress / sent states; counts equal rows and are provisional before sending; unmarked never counted absent; submitter ≠ teacher shown separately; recorded time labelled and no late duration; corrections table before/after/who/when/reason; a register with no pupils and a pupil who left the group after the session (FR-011–FR-014, spec Edge Cases)
- [X] T022 [P] [US2] [B] Extend `tests/access/tests/attendance_register.rs`, `attendance_office_corrections.rs`, `attendance_family_access.rs`: submitter join stays school-scoped and keeps ended memberships; families still see released marks only (FR-015)
- [X] T023 [P] [US2] [B] New `tests/e2e/readable-records.spec.ts`: every audited screen (research 02 list) at 390 and 1440 px — identity and deciding state on the same row; correction sheets open with and without JS; RTL/LTR; 200 % text; axe; update `tests/e2e/attendance-office.spec.ts`, `attendance-family.spec.ts` selectors

### Implementation for US2

- [X] T024 [US2] [B] Add the paired-state modifier `[data-record-layout="state"]` on `.table` in `static/css/components/content.css`; remove the stale `.att-list`/`.att-row-main` grid rules in `static/css/components/register.css` (keep `.att-reg-row` for the teacher register)
- [X] T025 [US2] [B] Add submitter name and time to `SessionContext`/`RegisterView` via LEFT JOINs in `crates/db/src/registers.rs::load_context` (no extra round trip) (data-model.md "Reads added", Register submitter)
- [X] T026 [US2] [B] Office register view model in `crates/app/src/web/office/attendance/registers.rs` (`OfficePupilRow`, `HistRow`, `OfficeRegisterPage`, `show_register`): state, counts, rows with recorded time and latest correction reason, history (data-model.md Register office view.state, .counts, .rows, .history)
- [X] T027 [US2] [B] Rewrite `crates/app/templates/attendance/office/register_office.html`: session header facts, one state banner, counts strip, pupil table, correction sheets per pupil, corrections table (mockup 02)
- [X] T028 [P] [US2] [B] Apply the pattern to `crates/app/templates/attendance/office/{_affected_sessions,pupil_attendance,call_sheet,cover_history}.html` and `crates/app/src/web/office/attendance/absences.rs` (`affected_rows`)
- [X] T029 [P] [US2] [B] Family attendance: `crates/app/src/web/family/attendance/mod.rs` keeps the mark kind; `crates/app/templates/attendance/family/attendance.html` uses the pattern (FR-015)
- [X] T030 [P] [US2] [B] Remaining audited screens (research 02 "Remaining audited markup/chips"): `attendance/office/{absence_detail,cover_options,absent,outstanding,cover_desk,absences}.html`, `attendance/teacher/{absence_detail,my_registers,absences,register}.html` (read-only branch only), `inbox/{status,list}.html`
- [X] T031 [US2] [B] Add `## 013 records` keys (banner states, recorded time, counts captions, history captions) to `locales/{ar,fr,en}.ftl`

**Checkpoint**: US2 complete; quickstart step 4 passes.

---

## Phase 5: User Story 3 - "Add" is at the top, the form opens beside the list (P2, stream C)

**Goal**: every page with a list keeps its add action in the header band and its form in a sheet.

**Independent Test**: spec US3 Independent Test; quickstart step 6.

### Tests for US3

- [X] T032 [P] [US3] [C] Extend `crates/app/tests/groups_us3.rs` and `crates/app/tests/us1.rs`: header action rendered only with the POST's permission (add pupil = `ManageEnrolments`, invite = `ManageInvitations`); refused submit and picker search re-render the sheet `open` with values; invite has no grant preselected (FR-018, FR-020, FR-022)
- [X] T033 [P] [US3] [C] Extend `tests/e2e/timetable/groups.spec.ts`, `tests/e2e/admin/people-picker.spec.ts`, `tests/e2e/admin/grants.spec.ts`, `tests/e2e/admin/support.spec.ts`, `tests/e2e/timetable/calendar.spec.ts`: action visible without scrolling at 1280×800 and 390×844 with 40 rows, at the band's end edge in RTL and LTR, sheet opens, Escape returns focus, no-JS `:target` round trip, errors keep values and focus (SC-004, SC-005)

### Implementation for US3

- [X] T034 [US3] [C] Group detail: move "إضافة طالب" into a sheet in `crates/app/templates/office/group.html`, header action rendered only with the add POST's permission (`ManageEnrolments`; same rule for every header action in T036–T040, FR-020), `open` on refusal/search in `crates/app/src/web/office/groups.rs` (`detail`, `build_group`, `add`)
- [X] T035 [US3] [C] Group roster row actions: replace the inline end-membership disclosure in `crates/app/templates/office/groups/_roster.html` with per-row sheets (transfer, end membership) (FR-021)
- [X] T036 [US3] [C] People: "إضافة شخص" and "دعوة" as header actions opening sheets in `crates/app/templates/admin/people.html`; `open` on refusal in `crates/app/src/web/admin/people.rs` (`add_person`, `add_invitation`, `page_response`); invite grants unchecked by default (FR-022)
- [X] T037 [P] [US3] [C] Groups index create sheet: `crates/app/templates/office/groups.html`, `crates/app/src/web/office/groups.rs` (`list`, `create`)
- [X] T038 [P] [US3] [C] Calendar sheets (room, programme, year, exception): `crates/app/templates/office/calendar.html`, `office/calendar/{_rooms,_programmes,_years,_exceptions}.html`, `crates/app/src/web/office/calendar.rs` (`show`, `respond`)
- [X] T039 [P] [US3] [C] Admin sheets: `crates/app/templates/admin/{campuses,grants,support}.html` and `crates/app/src/web/admin/{campuses,grants,support}.rs`
- [X] T040 [P] [US3] [C] Labelled header entries for pages that keep their own creation page: `crates/app/templates/students/index.html`, `students/_tab_guardians.html`, `office/staff.html`, `inbox/list.html`
- [X] T041 [US3] [C] Add `## 013 actions` keys to `locales/{ar,fr,en}.ftl`

**Checkpoint**: US3 complete; quickstart step 6 passes.

---

## Phase 6: User Story 4 - The people page is one clear directory (P2, stream C, after US3)

**Goal**: one people table with access state and facets; one dialog, one atomic save.

**Independent Test**: spec US4 Independent Test; quickstart step 7.

### Tests for US4

- [X] T042 [P] [US4] [C] Extend `crates/app/tests/us1.rs` / `us4_us5.rs`: combined save writes both or neither; audits kept; no invitation sent and no account created; account-holder note shown; hidden guardian email neither shown nor counted; return context allowlist (FR-034–FR-036)
- [X] T043 [P] [US4] [C] Extend `tests/access/tests/students_people_email.rs`, `form_of_address.rs`, `budget.rs`: facet counts per viewer, account-link flag without exposing account IDs, multi-role person listed once, constant query count for 30 rows (FR-031–FR-033)
- [X] T044 [P] [US4] [C] New `tests/e2e/admin/people-edit.spec.ts`; update card selectors in `tests/e2e/admin/people-picker.spec.ts`, `tests/e2e/auth/staff-invite.spec.ts`, `tests/e2e/admin/revocation.spec.ts`: filters, edit dialog with and without JS, 422 keeps values and focus, list context kept, 390/1440 RTL and French LTR, axe

### Implementation for US4

- [X] T045 [US4] [C] Extend `crates/db/src/persons.rs` (`PeopleQuery`, `PersonEntry`, `list_people`, `with_memberships`): facet counts CTE over the unpaged search, account-linked flag and latest invitation state in the existing bulk read, `filter` parameter (data-model.md "Reads added", People facets and flags; PersonRow.access, PersonRow.email)
- [X] T046 [US4] [C] Add `update_contact` in `crates/app/src/people.rs`: validate both fields, `ManagePeople`, guardian contact visibility, one transaction, existing audit events (data-model.md "Combined person update")
- [X] T047 [US4] [C] Routes in `crates/app/src/web/admin/people.rs`: GET `/admin/people/{person_id}/edit` (full page; `HX-Request` → form only), POST `/admin/people/{person_id}` (422 with values; 303/`HX-Redirect` with allowlisted context), directory rows and facets (contracts/ui-screens.md "People"; data-model.md PersonEdit.has_account, PersonRow.access)
- [X] T048 [US4] [C] Templates: one directory table in `crates/app/templates/admin/_people_rows.html` (drop the per-person cards), filters and shared edit `<dialog>` in `crates/app/templates/admin/people.html`, new `crates/app/templates/admin/_person_edit.html` used by page and fragment; styles in `static/css/components/pages.css` (remove `.people-cards`, `.person-title-form`); dialog opened after swap in `static/js/ui.js`
- [X] T049 [US4] [C] Add `## 013 people` keys (access states, facets, sign-in note, saved confirmation) to `locales/{ar,fr,en}.ftl`

**Checkpoint**: US4 complete; quickstart step 7 passes.

---

## Phase 7: User Story 5 - The weekly timetables page explains itself (P2, stream A, after US1 and T003)

**Goal**: in force / preparing / scheduled / past at a glance; one primary action.

**Independent Test**: spec US5 Independent Test; quickstart step 3.

### Tests for US5

- [X] T050 [P] [US5] [A] Unit tests for the date-aware classifier in `crates/app/src/web/office/timetable.rs` (`#[cfg(test)]`): superseded predecessor still in force until its replacement starts, special before regular, published future = scheduled, discarded drafts excluded (FR-024)
- [X] T051 [P] [US5] [A] Extend `tests/access/tests/timetable.rs` and `tests/access/tests/budget.rs`: page states with isolated fixtures (current only; current + draft + published future special period), default copy source and blank, refusal keeps values, open regular draft explained, constant query count with many versions (FR-025–FR-028)
- [X] T052 [P] [US5] [A] New `tests/e2e/timetable/index.spec.ts`: both states, folded history, preview links, prepare sheet with and without JS, phone, axe; update `tests/e2e/timetable/editor.spec.ts` creation entry

### Implementation for US5

- [X] T053 [US5] [A] Batched preview slots `list_many` in `crates/db/src/timetable/slots.rs` (data-model.md "Reads added", Preview slots)
- [X] T054 [US5] [A] Classifier and view model in `crates/app/src/web/office/timetable.rs` (`VersionView`, `ListPage`, `build_list`, `list`, `create` refusal) (data-model.md Timetables page.in_force, .preparing, .scheduled, .past, .create)
- [X] T055 [US5] [A] Rewrite `crates/app/templates/office/timetables.html`: in-force card with compact `week_grid` preview, preparing cards, special periods list by academic year, one-line empty states, prepare action in the header opening the T003 action sheet with "copy of the timetable in force" preselected, history and publication log in `<details>`; scoped styles in `static/css/components/schedule.css` (`.tt-index*`)
- [X] T056 [US5] [A] Add `## 013 timetables page` keys to `locales/{ar,fr,en}.ftl`

**Checkpoint**: US5 complete; quickstart step 3 passes.

---

## Phase 8: User Story 6 - The rail fits and the person stays pinned (P3, stream D)

**Goal**: no rail-induced scroll under the demo strip; person card pinned.

**Independent Test**: spec US6 Independent Test; quickstart step 5.

- [X] T057 [P] [US6] [D] Extend `tests/e2e/demo/entrance.spec.ts` (demo project) with rail geometry at 1440×900 (no document overflow from the rail, person card inside the viewport) and 1440×640 (nav scrolls, school/search/person boxes unchanged), no-JS; extend `tests/e2e/auth/navigation.spec.ts` to assert non-demo geometry unchanged (FR-037–FR-039, SC-008)
- [X] T058 [US6] [D] Apply the desktop-only correction in `static/css/demo.css` after `.demo-strip` (research 04 R-04-02, R-04-03; contracts/ui-screens.md "Rail")

**Checkpoint**: US6 complete; quickstart step 5 passes.

---

## Phase 9: Polish & cross-cutting

- [X] T059 Regenerate `static/css/components.css` with the tokens tool; run `cargo run -q -p tokens -- verify` and `budget`, `npx --yes stylelint@18.1.0 "static/css/**/*.css"`
- [X] T060 Run `tests/e2e/students/no-hardcoded-strings.spec.ts`, the Fluent completeness lint and `tests/e2e/redesign/rtl.spec.ts`, `tests/e2e/design/{a11y,csp,text-scale}.spec.ts`, `tests/e2e/budget.spec.ts`, `tests/e2e/students/js-budget.spec.ts`; fix regressions
- [X] T061 Full suites per quickstart (Rust, access normal and demo, demo crate tests, Playwright product and demo); record results and pre-existing failures in `specs/013-ui-ergonomics/checklists/validation.md`
- [X] T062 Walk quickstart steps 1–7 in the demo against `design/mockups/013-ui-ergonomics/`; capture after-screenshots next to `today/` as `design/mockups/013-ui-ergonomics/after/*.png`
- [X] T063 Update `specs/README.md` 013 status paragraph and record the Android parity milestone (FR-043: week tables, records, actions and people in Compose) as an explicit pending milestone

---

## Dependencies & execution order

- **Setup (T001)** first. **Foundational (T002–T005)** blocks US3, US4 and T055 only.
- **Stream A**: US1 (T006–T020) → US5 (T050–T056; T055 also needs T003).
- **Stream B**: US2 (T021–T031), independent.
- **Stream C**: Foundational → US3 (T032–T041) → US4 (T042–T049).
- **Stream D**: US6 (T057–T058), independent; done by the coordinator.
- **Polish (T059–T063)** after all streams.
- Shared files: each stream edits only its own `## 013 …` section of `locales/*.ftl`;
  `static/css/components.css` is regenerated, never edited.

## Parallel opportunities

- Streams A, B, C and D run concurrently (different files).
- Within US1: T006–T009 tests in parallel; T016 and T017 after T013.
- Within US2: T028, T029, T030 in parallel after T024.
- Within US3: T037–T040 in parallel after T034.

## Implementation strategy

### 2026-12-14 amendment (FR-044–FR-046)

- [X] T090 Add the authorised all-groups dated week grid and session detail route for every state,
  with navigation and fitted hours, retaining existing schedule access boundaries (FR-044, FR-046).
- [X] T091 Fix shared dialog and sheet spacing and surface outlines, retain visible control focus,
  and regenerate the CSS bundle (FR-045).
- [ ] T092 Verify dated session navigation, status and denied access, plus calendar and modal layout,
  focus and scrolling on desktop and phone in RTL (FR-044–FR-046).

MVP = US1 + US2 (both P1): every timetable is a week table with weekends, and records are readable.
Then US3/US4 (stream C) and US5 (stream A) land; US6 is a small independent fix. Each story is
merged only with its tests green; Android parity (FR-043) follows in its own milestone.

### Web navigation and record targets (FR-047–FR-050)

- [X] T093 Repair shared disclosure and directional icons (FR-047).
- [X] T094 Scope page tabs to their area and use the same Settings strip on all its pages (FR-048).
- [X] T095 Use existing primary record anchors to expand table click targets (FR-049).
- [X] T096 Verify role-filtered tabs, disclosure state and row interactions on desktop and
  phone, and check asset budgets (FR-047–FR-049).
- [X] T097 Normalize peer destination headers and reserve Back for drill-down pages (FR-050).
- [X] T098 Verify the Tuition, Calendar, Today, Inbox and Settings journeys and header dimensions
  (FR-048, FR-050).
