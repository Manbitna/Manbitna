# Tasks: Paper sheets page

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [contracts/ui.md](contracts/ui.md).
Screens: [approved mockups](../../design/mockups/068-paper-sheets-page/). Tests are required by the constitution.

## Phase 1: Setup

- [X] T001 Confirm #203 is merged or rebase on it: the teacher page dialog in `crates/app/templates/office/staff_detail.html` comes from there

## Phase 2: Foundational

- [X] T002 Move `in_view` and the "still missing" chip label from `crates/app/src/api/paper.rs` to `crates/app/src/paper/mod.rs`, used by both
- [X] T003 [P] Add the new strings (tabs, views, filters, dialog, check-in, left-out notice) to `locales/{ar,en,fr}.ftl` and run `cargo run -p i18n-export`

## Phase 3: US1 See what waits (P1) 🎯 MVP

**Test**: with sheets in every state, find one teacher's sheet.

- [X] T004 [US1] In `crates/app/tests/paper.rs`: views and counts, search, teacher and kind filters, empty state, teacher refused
- [X] T005 [US1] In `crates/app/src/paper/web.rs`: four views, `teacher` and `kind` filters, `kind` column, chip label per row, header actions
- [X] T006 [US1] Rewrite `crates/app/templates/paper/list.html`: tabs, list (keeping `id="sheets"`), empty state; remove the print form and the stacked buttons

## Phase 4: US2 Print any week (P1)

**Test**: print last week for one teacher from the sheets page, then from the teacher's page.

- [X] T007 [US2] In `crates/app/tests/paper.rs`: preview steps weeks back and forward, counts pages, names left-out teachers, records nothing, refused to teacher and finance, ignores another school's teacher
- [X] T008 [US2] In `crates/app/src/paper/print.rs`: preview result with pages, teachers with no numbered sheet, and the 30-page limit
- [X] T009 [US2] Add `POST {base}/print/preview` to `crates/app/src/paper/web.rs` returning the week block (`contracts/ui.md`)
- [X] T010 [US2] Create `crates/app/templates/paper/_print_dialog.html`: week block with shipped arrows, teachers, options, attendance shown as included, page count; disabled with a reason at 0 or over 30 pages
- [X] T011 [US2] Open it from the header of `crates/app/templates/paper/list.html`, and on arrival at `#print` with a few lines in `static/js/`; `crates/app/tests/spotlight_web.rs` still passes (FR-016)
- [X] T012 [US2] Replace the date field dialog in `crates/app/templates/office/staff_detail.html` with the week block only, usual choices hidden (`crates/app/src/web/office/staff.rs`)
- [X] T013 [P] [US2] Style the options and week block in `static/css/components/`, bottom sheet when narrow; `cargo run -p tokens -- build`
- [X] T014 [P] [US2] Previous / this / next week in the print sheet of `android/app/src/main/java/com/manbitna/app/paper/PaperScreen.kt`, with its test
- [X] T015 [P] [US2] The same in `ios/Manbitna/Pages/Paper/PaperPages.swift`, with its test

## Phase 5: US3 Check the pile in (P2)

**Test**: check three sheets in by camera, image and typed number.

- [X] T016 [US3] In `crates/app/tests/paper.rs`: header count and progress values after take-in and undo, expected listed first, warnings still shown
- [X] T017 [US3] Rewrite `crates/app/templates/paper/check_in.html` and its view in `crates/app/src/paper/web.rs`: camera, image and type-number in the header, count with `<progress>`, one table; keep the success, warning and error banners (061 FR-048); focus the result banner or count after a reload so it is read out; keep `data-pile-*` hooks inside one root
- [X] T018 [US3] In `static/js/paper-sheets.js`: buffer hand scanner keystrokes outside fields and submit on Enter
- [X] T019 [P] [US3] Style the header progress in `static/css/components/`

## Phase 6: US4 Who works on paper (P2)

**Test**: move two teachers to paper and print one from the row.

- [X] T020 [US4] In `tests/access/tests/` (paper module): the group-label query returns nothing of another school
- [X] T021 [US4] Group labels per teacher in `crates/db/src/paper.rs`
- [X] T022 [US4] In `crates/app/tests/paper.rs`: teachers tab rows, change keeps the tab, print only for paper teachers
- [X] T023 [US4] Teachers tab in `crates/app/src/paper/web.rs` and `list.html`: groups, way-of-working menu as on the teacher page, per-row print dialog; `work` returns to the tab; delete `templates/paper/_way.html`

## Phase 7: Polish

- [X] T024 Update `tests/e2e/` for the new page: past week print, hand scanner, Arabic RTL at 1440 and 390 px, eight rows visible at 1440×900 (SC-002), dialog and tabs by keyboard (FR-015)
- [X] T025 Check every view has a demo sheet; if not, extend `tools/seed/src/demo/paper.rs`
- [ ] T026 Run `quickstart.md`, including the preview's CPU and subrequest budget
- [ ] T027 Check with the second fixture school (its digits, dates and colours) and have the Arabic copy reviewed by the founder
- [ ] T028 Run `ponytail-review` on the diff; open the PR with `ci:access`, `ci:e2e`, `ci:demo`, `ci:android`, `ci:ios`

## Dependencies

- T002, T003 before every story. US1 before US2 and US4 (same page). US3 independent after Phase 2.
- US4 uses the dialog from T010.
- `web.rs`, `list.html` and `paper.rs` tests are shared files: do those tasks in order.

## Parallel

- T013, T014, T015 together after T010's design is fixed. US3 (T016 to T019) beside US2.

## Strategy

MVP is US1 plus US2: together they remove everything that made the page unusable. US3 and US4 follow, each shippable alone.

## Phase 8: Founder feedback (2027-01-02)

- [X] T029 One print dialog everywhere: week centred, school colour, papers grouped, teachers and classes through one picker (`templates/paper/_print_dialog.html`, `_print_pick.html`, `static/js/paper-sheets.js`) (FR-006, FR-009)
- [X] T030 Exercises and end of term take the ticked classes on the web (`paper/web.rs`), with tests (FR-006)

## Phase 9: One page (founder, 2027-01-02, round 5)

- [X] T031 Receive sheets on the list: row action, selection, header count, undo, scanner, camera and image; `/check-in` redirects (`paper/web.rs`, `templates/paper/list.html`, `data-view.html`) (FR-002 to FR-004, FR-011 to FR-014)
- [X] T032 «قسيمة أو طلب» dialog replaces the entry page (`paper/web/form.rs`, `templates/paper/_slip_body.html`) (FR-018)
- [X] T033 Date the demo's sheet events so a visitor's receipt is not undone by «printed» (`tools/seed/src/demo/paper.rs`, `demo_template.rs`)
