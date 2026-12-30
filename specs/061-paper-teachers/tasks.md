---
description: "Tasks for 061 teachers on paper"
---

# Tasks: Teachers on paper («المتابعة الورقية»)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

Phases follow the plan's slices, so each one can ship alone. Tests are included: the plan lists required negative
tests. A story with screens is done only when web, Android and iPhone have it (017 FR-003).

## Phase 1: Learning unit "not set" (US4, without the sheet)

**Goal**: no suggested passage ever uses a unit nobody chose (FR-031 to FR-034, SC-006).

**Independent test**: in a group with no unit, progress shows "not set" and no passage; one action sets the whole
group; a pupil with a unit keeps it.

- [x] T001 [US4] `preference()` returns `Option<Preference>` (`data-model.md` Unit.missing) in `crates/db/src/progress/mod.rs`, with every caller in `crates/app`
- [x] T002 [US4] Migration for `progress_preferences.start_pos` and `sheet_id`-free start saving, in `migrations/0121_paper_sheets.sql`
- [ ] T003 [US4] Move `plan` to `crates/domain/src/progress/` with an explicit start (research R5), with tests
- [x] T004 [US4] Group unit write for pupils who have none (`data-model.md` Unit.group) in `crates/db/src/progress/mod.rs`
- [x] T005 [US4] "Not set" state, starting passage and group action on the web in `crates/app/src/web/progress/` and `crates/app/templates/progress/`, copy in `locales/{ar,fr,en}.ftl`
- [x] T006 [US4] API: unit may be absent; `POST /api/v1/groups/{id}/learning-unit` in `crates/app/src/api/`
- [x] T007 [P] [US4] Android: "not set" and group action under `android/app/src/main/java/com/manbitna/app/`
- [x] T008 [P] [US4] iPhone: the same under `ios/Manbitna/Pages/`
- [ ] T009 [US4] Explicit units for seeded pupils, one pupil left without, in `tools/seed/src/demo/progress.rs`
- [x] T010 [US4] Tests: `tests/access/tests/progress.rs`, `crates/app/tests/progress.rs`

## Phase 2: Attendance on paper and the weekly print (US1, US2)

**Goal**: set a teacher to paper, print the week, enter a day, families see it.

**Independent test**: quickstart steps 1 to 4 and 11.

- [x] T011 [US2] Migration: `staff_work_marks`, `paper_sheets`, `paper_sheet_events`, `registers.sheet_id` and `quiet` with its guard, `sheet_id` and `grade_word` columns, `behaviour_notes.written_by`, `capture_feature_push()`, in `migrations/0121_paper_sheets.sql` (every `data-model.md` table and column)
- [x] T012 [US2] Sheet states, due, landing, warnings, attendance taken and quiet in `crates/domain/src/paper.rs` with tests (`data-model.md` Rules)
- [x] T013 [US2] `ManagePaper` and `EnterForTeacher` in `crates/domain/src/policy.rs` with tests (research R10)
- [x] T014 [US2] Sheets, events, work marks in `crates/db/src/paper.rs`
- [x] T015 [US1] Optional sheet and quiet on submission and release in `crates/db/src/registers.rs` (research R7, R8)
- [ ] T016 [US2] Building sheets, codes (research R3) and attendance entry in `crates/app/src/paper/`
- [x] T017 [US2] `/p/{payload}` in `crates/app/src/web/paper.rs`, `school_host.rs`, `invalid_log.rs`, `web/well_known.rs`
- [ ] T018 [US2] Printed programme and attendance sheet with corner marks in `crates/app/templates/print/`
- [ ] T019 [US2] List, print dialog, enter dialog, attendance entry and review in `crates/app/src/web/paper.rs` and `crates/app/templates/paper/`, `static/css/paper.css`, `static/js/paper-entry.js`
- [ ] T020 [US2] Way of working on the teacher page, tab under «اليوم», home card, no reminder to paper teachers in `crates/app/src/{places,homes}.rs`, `web/office/staff.rs`
- [ ] T021 [US2] Source line on register detail, office only
- [x] T022 [US2] JSON API per `contracts/openapi.yaml` in `crates/app/src/api/paper.rs` (attendance only; `POST /paper/sheets`, entry without printing, is not built)
- [x] T023 [P] [US7] Android screens in `android/app/src/main/java/com/manbitna/app/paper/`, scanner and App Links
- [x] T024 [P] [US7] iPhone screens in `ios/Manbitna/Pages/Paper/`, scanner, `sync-contracts.sh` (calls written by hand through the queue transport; no `sync-contracts.sh` run)
- [ ] T025 [US2] Demo data in `tools/seed/src/demo/paper.rs`
- [ ] T026 [US1] Tests in `tests/access/tests/paper.rs` (+ `mod` line) and `crates/app/tests/paper.rs`, with the plan's negative cases

## Phase 3: Check-in, slips and requests (US8, US6)

- [x] T027 [US8] Check-in and undo (research R18) in domain, db and `crates/app/src/web/paper.rs`, API
- [x] T028 [US6] `written_by` on behaviour notes in `web/behaviour.rs` (API with T029); slips and request forms with teacher codes (research R19); «إدخال ورقة»
- [ ] T029 [P] [US7] Android and iPhone: check-in, slip and request scans
- [ ] T030 [US8] Tests

## Phase 4: Recitation and start sheet (US3, US4)

- [x] T031 [US3] Three words (`data-model.md` Grade.word, Repeat.done) in `crates/domain/src/paper.rs`
- [x] T032 [US3] Set-based `record_many`, `practise_many` in `crates/db/src/progress/` (research R9)
- [x] T033 [US3] Recitation and start sheets: print, entry web and API
- [x] T034 [P] [US7] Android and iPhone recitation and start entry
- [x] T035 [US3] Tests, including substitute and ended assignment

## Phase 5: Exercises, end of term, availability (US5)

- [ ] T036 [US5] `hand_in_many`, `write_notes`, `paper_choices`, `Note.compose`
- [ ] T037 [US5] Sheets, entry web and API, choices settings page
- [ ] T038 [P] [US7] Android and iPhone
- [ ] T039 [US5] Tests

## Phase 6: Assistant tools, demo, checks

- [ ] T040 MCP tools per `contracts/mcp.md` in `crates/app/src/mcp/catalog.rs`
- [ ] T041 Demo sheets in every state (FR-043)
- [ ] T042 `cargo run -p i18n-export`, `cargo run -p tokens -- parity`, [quickstart.md](quickstart.md)

## Dependencies

Phase 1 stands alone. Phase 2 precedes 3, 4 and 5. Phase 6 is last. The Android and iPhone tasks of one phase can
run in parallel once its API exists.

## Not tasks an agent can do

The printer check of SC-011, the staging CPU measures of research R4 and R9, and the school's review of the
sheets and of the three marks.

## Phase 7: Quick access

- [x] T043 Spotlight actions for printing the week and entering a sheet, web, Android and iPhone (FR-051)

## Phase 8: Quick access, round 2 (FR-004, FR-006, FR-001, FR-009, FR-053)

- [x] T044 Own menu entry with the number to enter: web, menu counts API, Android, iPhone
- [x] T045 Teacher page: way of working and print (web, Android, iPhone)
- [x] T046 «مسح» on the scan button; the web scanner opens sheet codes
