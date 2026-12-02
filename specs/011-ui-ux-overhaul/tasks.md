---

description: "Task list for UI/UX Cohesion, Tabular Workspaces and Demo Polish"
---

# Tasks: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Input**: Design documents from `/specs/011-ui-ux-overhaul/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/ui-overhaul.md](contracts/ui-overhaul.md)

**Tests**: Existing unit, integration, budget, stylelint and Playwright suites are preserved and extended where selectors or contracts evolve.

**Organization**: Phase 1 & Phase 2 establish shared localization keys, CSS primitives and `crates/app/src/ui.rs` view-models so Phases 3–8 (`US1`–`US6`) touch strictly disjoint file sets and execute in parallel.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: User story label (`[US1]` to `[US6]`)

---

## Phase 1: Setup & Localization Catalog

**Purpose**: Add all localized strings (`ar`, `fr`, `en`) required across tables, tabs, audit trail events, disclosures and CTAs before parallel template work begins.

- [X] T001 Add Arabic, French and English Fluent keys for table column headings, daily-operations tabs, inbox compose action, guardian disclosures, historical roster section and localized audit event labels in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`
- [X] T002 Verify Fluent completeness and formatting parity with `cargo run -p i18n-export -- --check` against `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`

---

## Phase 2: Foundational (Shared CSS Primitives & Core Component View-Models)

**Purpose**: Upgrade shared 009 CSS modules, `crates/app/src/ui.rs` structs and core component macros that multiple user stories depend on.

**⚠️ CRITICAL**: Complete Phase 2 and regenerate `static/css/components.css` before launching parallel User Story phases.

- [X] T003 [P] Extend `ui::Cell` (`Cell.text`, `Cell.ltr`, `Cell.href`, `Cell.sub`, `Cell.chip_kind`, `Cell.chip_label` per `data-model.md`) and `WeekGrid::assign_lanes` (`GridSlot.start`, `GridSlot.end`, `GridSlot.classes` per `data-model.md`) in `crates/app/src/ui.rs`
- [X] T004 [P] Update `components/content.html` (forward `#i-chevron-right` in `row`, and `Cell.href` / `Cell.sub` / `Cell.chip_kind` / `Cell.chip_label` + `full` flag in `table` per `data-model.md`) and `components/feedback.html` (`#i-triangle-alert` for warning banner) in `crates/app/templates/components/content.html` and `crates/app/templates/components/feedback.html`
- [X] T005 [P] Add `data-size="small"` button styling in `static/css/components/actions.css` and start-aligned `.check` (`grid-template-columns: auto 1fr`) in `static/css/components/choices.css`
- [X] T006 [P] Add full-height `content::table` (`data-full="true"`), single-DOM `.table-responsive` mobile stacked fallback, `.td-actions` and `.avatar` `line-height: 1.2` in `static/css/components/content.css`
- [X] T007 [P] Add desktop sidebar `.school-header` CSS Grid placement in `static/css/components/navigation.css`, `.filter-bar` / `.form-body` / compact `.person` layout in `static/css/components/pages.css`, and single-gutter `.student-header` + `.guardian-disclosure` rules in `static/css/components/students.css`
- [X] T008 [P] Fix undefined `--mb-surface-2` / `--mb-r-sm` tokens, shape+word register segments and `< 600 px` `.att-sticky-bar` clearance above `.bottom-bar` in `static/css/components/register.css`, and add `wg-c{2..4}-{0..3}` concurrent lane classes + wider `.tt-slot` time column in `static/css/components/schedule.css` and `static/css/components/office.css`
- [X] T009 [P] Align `.demo-persona-form` full-width chevrons and compact single-row `.demo-strip` in `static/css/demo.css`, and fix `/design` toolbar `<select>` height and `<code>` bidi isolation in `static/css/design.css` and `crates/app/templates/design/_chrome.html`
- [X] T010 Regenerate `static/css/components.css` with `cargo run -p tokens -- generate` and validate `tokens verify`, `tokens budget` and `npx stylelint "static/css/**/*.css"`

**Checkpoint**: Foundation ready — User Stories 1 through 6 now own strictly disjoint files and can execute in parallel.

---

## Phase 3: User Story 1 - Demo Entrance, WebKit Loopback Entry & Calm Shell (Priority: P1) 🎯 MVP

**Goal**: Ensure Arabic-first demo entrance regardless of browser locale, 1-click entry in Safari/WebKit on `http://localhost`, aligned persona rows with brand mark, compact demo strip, and single sidebar-top school header on desktop with language-aware person names.

**Independent Test**: Open `http://localhost:8799/` with `Accept-Language: en-US` in WebKit and Chrome; verify `lang="ar"`, `dir="rtl"`, aligned chevrons, 1-click entry into Director home without redirect loops, sidebar-top `.school-header` on desktop, and Latin person name under `?lang=fr`.

- [X] T011 [P] [US1] Add plain-HTTP loopback WebKit cookie-compatibility middleware (`__Host-mb_session` <-> `mb_session` and `Secure` stripping for local Safari/WKWebView only) in `crates/devserver/src/main.rs`
- [X] T012 [P] [US1] Default `demo::entrance::language` to `Lang::Ar` when no explicit `lang` parameter is provided and clean up entrance/bar view data in `crates/app/src/demo/entrance.rs`, `crates/app/src/demo/bar.rs` and `crates/app/src/demo/try_list.rs`
- [X] T013 [P] [US1] Add brand mark, full-width persona buttons with forward `#i-chevron-right` chevrons, and compact single-row demo bar in `crates/app/templates/demo/entrance.html`, `crates/app/templates/demo/_bar.html` and `crates/app/templates/demo/mailbox.html`
- [X] T014 [P] [US1] Place the single `.school-header` for desktop sidebar-column grid positioning and render language-aware person names (`display_name_for_lang`) in `crates/app/src/page.rs` and `crates/app/templates/layouts/app.html`

---

## Phase 4: User Story 2 - Tabular Directories, Operational Queues & Audit Trail (Priority: P1)

**Goal**: Replace flex-soup stacks with aligned desktop data tables and `< 600 px` list fallbacks across Students, Guardians, Staff, Groups, Group Roster (deduplicated), Today/Sessions, People and localized Audit Trail.

**Independent Test**: Open `/students`, `/guardians`, `/office/staff`, `/office/groups`, `/office/groups/{id}`, `/office/today`, `/admin/people` and `/admin/audit` at `1280 px` and `390 px`; verify multi-column `<table>` headers on desktop, single-list active group roster, localized Arabic audit actions, and zero mobile horizontal overflow.

- [X] T015 [P] [US2] Upgrade Students Directory (`students/index.html`, `students/_rows.html`) and Guardians Directory (`students/guardians_index.html`, `students/_guardian_rows.html`) to `content::table` (`Cell.text`, `Cell.ltr`, `Cell.href`, `Cell.sub`, `Cell.chip_kind`, `Cell.chip_label` per `data-model.md`) with `.filter-bar` toolbars and remove redundant top-level `back_href` in `crates/app/src/web/students/directory.rs`, `crates/app/src/web/students/guardians.rs`, `crates/app/templates/students/index.html`, `crates/app/templates/students/_rows.html`, `crates/app/templates/students/guardians_index.html` and `crates/app/templates/students/_guardian_rows.html`, updating desktop row locators in `tests/e2e/students/directory.spec.ts` and `tests/e2e/students/js-budget.spec.ts`
- [X] T016 [P] [US2] Localize Audit Trail event codes (`AuditRow.action_label` and `AuditRow.at_formatted` per `data-model.md`), fill empty optional cells with `Cell.text` `"–"` (`data-model.md`), and convert the 4-field audit filter to `.filter-bar` in `crates/app/src/web/admin/audit.rs` and `crates/app/templates/admin/audit.html`
- [X] T017 [P] [US2] Restructure People, Grants and Support lists for clean tabular column alignment on desktop and bounded `.form-body` disclosures for "Add person" and "Send invitation" (preserving `li.person` semantics) in `crates/app/src/web/admin/people.rs`, `crates/app/templates/admin/people.html`, `crates/app/templates/admin/_people_rows.html`, `crates/app/templates/admin/grants.html` and `crates/app/templates/admin/support.html`
- [X] T018 [P] [US2] Convert Staff Directory, Groups Directory, Group Detail Roster (deduplicating active roster from ended history), Today, Sessions, Changes and Publications to `.table-responsive` data tables with `.filter-bar` toolbars and daily-ops `nav::tabs` in `crates/app/src/web/office/staff.rs`, `crates/app/src/web/office/groups.rs`, `crates/app/src/web/office/today.rs`, `crates/app/src/web/office/sessions.rs`, `crates/app/src/web/office/changes.rs`, `crates/app/templates/office/staff.html`, `crates/app/templates/office/staff/_rows.html`, `crates/app/templates/office/groups.html`, `crates/app/templates/office/group.html`, `crates/app/templates/office/groups/_roster.html`, `crates/app/templates/office/today.html`, `crates/app/templates/office/sessions.html`, `crates/app/templates/office/changes.html`, `crates/app/templates/office/publications.html` and `crates/app/templates/schedule/teacher_groups.html`

---

## Phase 5: User Story 3 - Attendance & School Inbox 009 Convergence (Priority: P1)

**Goal**: Eliminate all 122 legacy `.btn-*` / `.input` classes and raw HTML controls across 004 Attendance and 005 Inbox, convert Attendance queues to `.table-responsive`, add `nav::tabs` + "New notice" CTA to Inbox, add shape+word icons to Teacher Register segments, and keep mobile "Submit register" above `.bottom-bar`.

**Independent Test**: Open `/inbox`, `/inbox/settings`, `/cover`, `/registers/outstanding`, `/teacher/registers` and `/teacher/sessions/{id}/register` on desktop and `390 x 844` mobile; verify zero raw inputs, `nav::tabs` active state, shape+word attendance segments, and unobstructed mobile submit button.

- [X] T019 [P] [US3] Replace legacy `.btn-*` / `.input` controls with 009 `data-variant` buttons, `.field` / `.filter-bar` inputs, daily-ops `nav::tabs`, `.table-responsive` queues, and em-dash-free labels across `crates/app/src/web/office/attendance/absences.rs`, `crates/app/src/web/office/attendance/cover.rs`, `crates/app/src/web/office/attendance/outstanding.rs`, `crates/app/src/web/office/attendance/registers.rs`, `crates/app/src/web/office/attendance/release.rs`, `crates/app/src/web/office/attendance/absent.rs` (`contact.rs`), `crates/app/src/web/office/attendance/settings.rs` and `crates/app/templates/attendance/office/*.html`
- [X] T020 [P] [US3] Upgrade Teacher Registers, Teacher Absences and Teacher Session Register (`attendance/teacher/register.html`: status shape icons + words on all 4 segments, deduplicated top status text, 009 `data-variant` buttons and `.field-input` controls) in `crates/app/src/web/teacher/attendance/registers.rs`, `crates/app/src/web/teacher/attendance/absences.rs` and `crates/app/templates/attendance/teacher/*.html`
- [X] T021 [P] [US3] Converge all School Inbox templates and view-models onto 009 `nav::tabs` (marking active view), header/toolbar primary "New notice" CTA, and styled `inputs::*` / `choices::*` fields in `crates/app/src/web/inbox.rs`, `crates/app/src/web/inbox/settings.rs`, `crates/app/src/web/inbox/threads.rs`, `crates/app/src/web/inbox/history.rs`, `crates/app/src/web/inbox/followup.rs`, `crates/app/src/web/inbox/preferences.rs` and `crates/app/templates/inbox/*.html`

---

## Phase 6: User Story 4 - Balanced Forms, Progressive Enrolment & Record Alignment (Priority: P2)

**Goal**: Unify form measure (`.form-body`), collapse empty Guardian 2 & 3 sections on Student Enrolment, fix Student Record double-gutter alignment, fix Student Import zero-gap sample buttons and duplicate label, and remove em-dashes in student call/import helpers.

**Independent Test**: Open `/students/new`, `/students/{id}`, `/students/import` and `/admin/settings`; verify aligned `<= 42rem` form measure, collapsed Guardian 2 & 3 disclosures (opening automatically on data/error), single aligned start margin on Student Record, and spaced sample buttons on Student Import.

- [X] T022 [P] [US4] Add `.form-body` consistency, progressive `<details class="guardian-disclosure">` for Guardians 2 & 3 on Student Enrolment, single-gutter alignment on Student Record, spaced sample buttons on Student Import, and em-dash removal in `crates/app/src/web/students/enrol.rs`, `crates/app/src/web/students/import.rs`, `crates/app/src/web/students/call.rs`, `crates/app/templates/students/new.html`, `crates/app/templates/students/edit.html`, `crates/app/templates/students/_record_header.html`, `crates/app/templates/students/import_index.html`, `crates/app/templates/students/_call_sheet.html` and `crates/app/templates/admin/settings.html` (updating `crates/app/tests/students_us2.rs` call-sheet separator expectation if needed)

---

## Phase 7: User Story 5 - Non-Overlapping Week Grid & Clean Timetable Headers (Priority: P2)

**Goal**: Invoke `WeekGrid::assign_lanes` on every week grid so concurrent classes split columns side by side without overlap, remove duplicate headings on Timetable Editor, and remove redundant back buttons on top-level Calendar, Timetables and Schedule pages.

**Independent Test**: Open `/office/timetables/{id}` in the demo; verify `الأولى أ` and `الأولى ب` (`08:00–09:00`) sit side by side with disjoint horizontal bounding boxes, only one page title renders, and top-level Calendar/Timetables/Schedule pages show no back arrow.

- [X] T023 [P] [US5] Wire `WeekGrid::assign_lanes` across timetable editor, teacher/student schedules and family child schedules, remove duplicate editor heading, and drop redundant top-level `back_href` on Timetables, Calendar and Schedule pages in `crates/app/src/timetable.rs`, `crates/app/src/schedule.rs`, `crates/app/src/web/office/timetable.rs`, `crates/app/src/web/office/calendar.rs`, `crates/app/src/web/teacher/schedule.rs`, `crates/app/src/web/teacher/groups.rs`, `crates/app/src/web/teacher/me.rs`, `crates/app/src/web/family/schedule.rs`, `crates/app/templates/office/timetable_editor.html`, `crates/app/templates/office/timetables.html`, `crates/app/templates/office/calendar.html` and `crates/app/templates/office/staff_new.html`

---

## Phase 8: User Story 6 - Navigation Ownership & Actionable Role Homes (Priority: P2)

**Goal**: Expand `nav.rs` `also` ownership for `today` and `my-week`, populate Role Homes with accurate 7-day missing-register counts, clickable Teacher due-register rows (`RegisterLink` fields per `data-model.md`), recent school notices, deduplicated Director tuition sections, and `SchoolFormat::date`-formatted Student profile dates.

**Independent Test**: Sign into Demo as Director, Teacher, Guardian and Student; verify Director Home shows 6 missing registers matching `/registers/outstanding` and recent notices without duplicate tuition empties, Teacher Home links each due register directly to `/register`, and Student Home formats all dates consistently.

- [X] T024 [P] [US6] Expand `also` child-route ownership on `today` and `my-week` in `crates/app/src/nav.rs` while preserving top-level role navigation item counts
- [X] T025 [US6] Populate clickable `RegisterLink` rows (`RegisterLink.href`, `RegisterLink.primary`, `RegisterLink.secondary`, `RegisterLink.chip_kind`, `RegisterLink.chip_label` per `data-model.md`), rolling 7-day outstanding register count, recent inbox notices, deduplicated Director tuition areas, and `SchoolFormat::date` student profile dates in `crates/app/src/homes.rs`, `crates/app/src/web/home.rs`, `crates/app/src/web/family.rs`, `crates/app/templates/homes/_sections.html`, `crates/app/templates/homes/director.html`, `crates/app/templates/homes/administrator.html`, `crates/app/templates/homes/teacher.html`, `crates/app/templates/homes/guardian.html` and `crates/app/templates/homes/student.html`

---

## Phase 9: Polish, Cross-Cutting Verification & Live Browser Re-Audit

**Purpose**: Run static hygiene gates, full Rust/Wasm/DB/Playwright checks, and live Chrome + WebKit visual & accessibility re-audit across desktop, mobile, RTL/LTR and light/dark.

- [X] T026 Sweep remaining `U+2014` em-dashes, legacy `.btn-*`/`.input` classes and undefined `--mb-*` variables across `crates/app/` and `static/css/`, then run `cargo run -p tokens -- generate`, `tokens verify`, `tokens budget`, `i18n-export --check` and `npx stylelint "static/css/**/*.css"`
- [X] T027 Run native + `wasm32-unknown-unknown` builds, `cargo clippy --workspace --all-targets`, `cargo test` suites (including `--features demo` and `navigation_us1`), and targeted Playwright E2E suites (`demo`, `students`, `timetable`, `attendance`, `inbox`, `auth`, `security`)
- [X] T028 Start the live demo server and execute the full browser re-audit (Chrome desktop `1440x900` + mobile `390x844` + dark mode + French LTR + `axe-core` WCAG AA + Tauri WebKit Browser Canvas entry) per `specs/011-ui-ux-overhaul/quickstart.md`

---

## Dependencies & Execution Order

- **Phase 1 (Setup)** -> **Phase 2 (Foundational)**: Sequential prerequisites; complete T001–T010 first so every shared CSS class, `ui.rs` struct and Fluent key exists.
- **Phases 3–8 (`US1`–`US6`)**: **100% parallelizable** after Phase 2 completes (strictly disjoint file ownership across T011–T025).
- **Phase 9 (Polish & Verification)**: Runs after Phases 3–8 merge into the working tree.

## Parallel Execution Plan

```text
Wave 1 (Coordinator): T001–T010 (Fluent locales + 009 CSS modules + ui.rs + tokens generate)
Wave 2 (5 Parallel Agents simultaneously):
  ├─ Agent A (US1): T011–T014 (devserver WebKit bridge, demo entrance/bar, desktop sidebar header, LTR names)
  ├─ Agent B (US2a + US4): T015–T017, T022 (Students, Guardians, Audit, People, Student Enrol/Record/Import, Admin Settings)
  ├─ Agent C (US2b + US5): T018, T023 (Staff, Groups, Roster dedup, Today/Sessions, WeekGrid concurrent lanes, Timetables/Calendar)
  ├─ Agent D (US3): T019–T021 (004 Attendance office/teacher + Register mobile fix + 005 School Inbox tabs & forms)
  └─ Agent E (US6): T024–T025 (nav.rs child-route ownership + live Role Homes for Director, Admin, Teacher, Guardian, Student)
Wave 3 (Coordinator): T026–T028 (tokens/stylelint/clippy/wasm/tests + real Chrome & WebKit visual & axe re-audit)
```
