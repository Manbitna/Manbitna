# Tasks — 029

T001–T022 built the design walkthrough (done, see git history). Production tasks follow. Run the
slices in order; inside a slice, run tasks in order. Tests come with the code they check.

## Slice 1 · Recitations and repetitions (US5)

- [x] T023 Domain: position and interval types, lesson validation, mark average, capped repetitions, with unit tests, in `crates/domain/src/progress/` (FR-012, FR-013).
- [x] T024 Migration `migrations/0075_progress_lessons.sql`: `progress_lessons`, `progress_practice`; add them to the access suite's tenant table lists (FR-023, FR-024).
- [x] T025 Policy: `ViewProgress` and `RecordProgress` in `crates/domain/src/policy.rs`; recording uses teaching assignments only, no cover; unit tests for every role (FR-020–FR-022).
- [x] T026 Data: record, correct, void, practice and period reads with audit actions in `crates/db/src/progress/` (FR-003, FR-024, FR-025).
- [x] T027 Web: teacher lesson entry, correction and practice (passage chosen by page or surah and verses), read-only view for guardian, student and office, three-result header for the current month; Fluent ar/en/fr; links from the pupil record, teacher group and family home (FR-005, FR-010, FR-014, FR-016).
- [x] T028 Demo data `tools/seed/src/demo/progress.rs` for both tables.
- [x] T029 Access tests `tests/access/tests/progress.rs`: isolation, SC-009 negatives, append-only, correction audit, results agreeing across roles (SC-006).

## Slice 2 · Maps and learning units (US8, US7)

- [x] T030 Generate `crates/domain/src/progress/warsh.rs` from the walkthrough tables with a script in `tools/`; invariant tests (FR-006, research).
- [x] T031 Domain: seven unit partitions, verse groups, display grouping, passage state; tests for gap-free coverage 1–6214 (FR-017–FR-019, FR-006).
- [x] T032 Migration `0076_progress_preferences.sql`, `SetLearningUnit` action, data layer, audit, demo data, access tests (FR-017, FR-025).
- [x] T033 Web: memorization and repetition maps as server-side SVG with juz and hizb selection, passage dialog, next incomplete passage, unit picker with worked example, guardian preview, licence page; check Worker bundle size (FR-014–FR-018, SC-005, SC-008).
  - Worker bundle size was not checked: no wasm target on the build machine. Check it before rollout.

## Slice 3 · Report, roster and absences (US1, US3, US6)

- [x] T034 Domain: month, term and year periods with previous period; FR-011 day counting and deduction; tests for daily and per-session modes (FR-001, FR-011).
- [x] T035 Migration `0077_progress_report.sql`: `progress_settings`, `progress_notes`; data layer, audit, demo data, access tests (FR-011, FR-028).
- [x] T036 Web: الحصيلة with comparison, dated absences, teacher note and home activity, deduction setting (FR-001, FR-002, FR-028).
- [x] T037 Web: filterable group roster and one-pupil A4 printout; roster within 5 round trips (FR-004, SC-003).

## Slice 4 · Homework (US2)

- [x] T038 Migration `0078_progress_homework.sql`: `progress_exercises`, `progress_handins`; domain outstanding rule; data layer, audit, demo data, access tests (FR-026, FR-027).
- [x] T039 Web: teacher creates and withdraws exercises and records hand-ins; outstanding list and subject counts on the report; roster filter (FR-002, FR-026, FR-027).

## Slice 5 · Goals and recognition (US4)

- [x] T040 Migration `0079_progress_goals.sql`; domain revision suggestion and five awards with tests; data layer, demo data, access tests (FR-029, FR-030).
- [x] T041 Web: goals, recommended revision, achievements and certificate printout (FR-009, FR-029, FR-030).

## Close

- [x] T042 Second-school test for the slice 1, 3 and 4 journeys (SC-010).
- [x] T043 RTL, phone widths, keyboard juz selector, hard-coded strings and JS budget checks; run `quickstart.md`; update `checklists/` and `specs/README.md` status (SC-001, SC-007).
  - Checked in the browser on a local demo school: RTL and no sideways scroll at 320 and 390 px and desktop on the new pages. A4 pagination of the certificate and printout was not checked on paper.

## Slice 6 · Android and iPhone, read only (FR-031)

- [x] T044 Contract `contracts/openapi.yaml` (report, absences, map, printout) and JSON handlers in `crates/app/src/api/students/progress.rs` reusing the web's access check, periods, results and maps (FR-031, FR-020–FR-023, SC-006).
- [x] T045 Access tests in `tests/access/tests/progress.rs`: linked guardian, unrelated guardian, guardian without attendance, assigned and unassigned teacher, own student, other student, other school (SC-009).
- [x] T046 iPhone: `Progress029` client, `StudentProgress` page with the four destinations, period switch, ring, hizb list and print; entries from the pupil record and the child and own profiles (FR-031).
- [x] T047 Android: same page and entries, `ProgressApi`, print through the system sheet; `cargo run -p tokens -- parity` (FR-031, 017 FR-003).
- [x] T048 Check in the demo school on both apps as guardian, teacher and director; demo data shows recitations for the pupils those personas reach.
  - Checked on 2026-12-19 on an iPhone 17 Pro simulator and an Android 15 emulator against the demo devserver: guardian (all four destinations), teacher and director (report), printout on both. Not checked: VoiceOver/TalkBack, landscape, tablets.

## Slice 7 · Recording for a class and in the apps (US9, issue #175)

- [x] T049 Domain: `next_passage` and unit neighbours with tests (FR-034).
- [x] T050 Data: client ids looked up under the lock and compared, absences of a class on one day, units of a class; access tests (FR-033, FR-035).
- [x] T051 Web: class sheet `groups/{group}/recitation`, its entries on the group and class progress pages, return to the group (FR-032 to FR-034, FR-037, SC-011).
- [x] T052 Contract and API: class sheet, passage options, lesson, correction, void and practice; `canRecord`, lesson ids and values in the reads; tests for each operation, its repeat and its refusals (FR-031, FR-035, SC-009).
- [x] T053 Short absence figure with its deduction and the reached goal, on web and in the report JSON (FR-010, FR-029).
- [x] T054 iPhone: record, correct, void and practise from the map, plan and report; class sheet; learner tile; header figures (FR-031 to FR-036).
- [x] T055 Android: the same, in the same change; `cargo run -p tokens -- parity` (017 FR-003).

Remaining mobile push integration and validation are tracked in [037 T059–T061](../037-mobile-push-notifications/tasks.md).
