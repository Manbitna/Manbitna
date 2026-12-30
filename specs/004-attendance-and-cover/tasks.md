---

description: "Tasks for 004-attendance-and-cover"
---

# Tasks: Teacher Absence, Cover and Student Attendance

**Input**: Design documents from `/specs/004-attendance-and-cover/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md)
- Features 001, 002 and 003 built first (build order 001, 002, 003, 004; see "Dependencies &
  Execution Order"), and the 009 components named there

**Tests**: Required. The constitution mandates tenant-isolation, access-matrix (including negative
cases), audit-entry and RTL tests for every feature touching school data. The offline sync
(idempotent batches, conflicts, submitted-register corrections) has its own tests on both the web
island and Android. Each story lists its tests first; they must fail before the implementation makes
them pass.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US7 from [spec.md](spec.md). Setup, Foundational and Polish tasks carry no story.
- A constrained field is cited as data-model.md `Entity.field` (the entity name is the heading in
  [data-model.md](data-model.md) "Entities"). A citation replaces repeating the constraint; a task
  states a constraint only where it narrows or adds to the canonical rule.
- Test function names in the 004 suites start with `attendance_`, `absence_` or `cover_`, so the filters of the
  quickstart "Run" commands select them (cargo filters match function names, not file names).
- Migration numbers (`NNNN`) are assigned at implementation, after the highest number then in
  `migrations/`; the four 004 files keep this order.

## Path Conventions

Repository root as in [plan.md](plan.md) → Project Structure. 004 creates no crate. Android paths are
under `android/app/src/main/java/com/manbitna/app/<area>/` with areas `attendance`, `absence`,
`cover`, `followup`, `family`, `admin/attendance` and `home` (001's). Android unit tests live in
`android/app/src/test/java/com/manbitna/app/<area>/`, instrumented tests in
`android/app/src/androidTest/java/com/manbitna/app/<area>/`. The Android SDK is not available in
every environment; the Android tasks exist regardless and are verified where an SDK is present.

---

## Phase 1: Setup (Shared Infrastructure)

**Infrastructure first** (constitution "Infrastructure as code"): the queue is code, not a console
step. T001 and T002 add it; T003 is the budget spike of research R16.

- [x] T001 Add the Queue `<prefix>-events` to `infra/modules/cloudflare/main.tf` (`cloudflare_queue.events`, next to the email queue, same `local.name_prefix`) and expose it as `events_queue` in the `deploy` output of `infra/modules/cloudflare/outputs.tf`; staging and production both get it from the existing `infra/envs/*/main.tf` module call (research R12, R19)
- [x] T002 Render the producer binding `EVENTS_QUEUE` (queue `$d.events_queue`) in `tools/deploy/render-wrangler.sh`, next to `EMAIL_QUEUE`, with no consumer (005 adds the consumer; research R18), and no new cron trigger (research R19). Make the check in `.github/workflows/deploy.yml` fail when the rendered `wrangler.jsonc` lacks `EVENTS_QUEUE`; add one line to `infra/README.md` stating the queue is managed by OpenTofu and never created by hand
- [x] T003 Budget spike (research R16, quickstart V31). In `spikes/register-budget/`, prototype the three hot statements against the 003 fixtures on local Postgres through the devserver: the register fetch, a 25-pupil sync-with-submit CTE and a cover decision CTE. Count round trips with the counting wrapper in `crates/db/src/context.rs` and measure CPU as in 001's spike. Record the result in `specs/004-attendance-and-cover/research.md` R16; any figure above 5 ms CPU or 5 round trips is fixed in the statement design before Phase 2 continues
- [x] T004 [P] Add the two AndroidX dependencies justified in plan.md Complexity Tracking, Room (with its KSP compiler) and WorkManager, to `android/gradle/libs.versions.toml` and `android/app/build.gradle.kts`; point the instrumented-test assets at `tests/fixtures/attendance/` so Android replays the shared offline scenario (research R17); confirm the growth stays well under 1 MB in the size report of `tools/tokens/src/budget.rs` (created by 009 T081)
- [x] T005 [P] Create the module skeletons `crates/domain/src/attendance/mod.rs`, `crates/domain/src/absence/mod.rs`, `crates/domain/src/cover/mod.rs` and `crates/domain/src/events.rs`, and export them from `crates/domain/src/lib.rs` (no I/O in any of them)
- [x] T006 [P] Create the module skeletons `crates/db/src/registers.rs`, `absences.rs`, `cover.rs`, `contact.rs`, `outbox.rs`, `attendance_settings.rs` and `relationships/cover.rs` in `crates/db/src/` and export them from `crates/db/src/lib.rs` and `crates/db/src/relationships/mod.rs` (`attendance_settings.rs` holds the settings, mode-period and coordinator queries)
- [x] T007 [P] Create the handler skeletons `crates/app/src/web/teacher/attendance/mod.rs`, `crates/app/src/web/office/attendance/mod.rs`, `crates/app/src/web/family/attendance/mod.rs`, `crates/app/src/api/registers.rs`, `crates/app/src/api/absences.rs`, `crates/app/src/api/cover.rs` and `crates/app/src/api/attendance.rs`, mount them in `crates/app/src/web/mod.rs` and `crates/app/src/api/mod.rs`, and add the template directory `crates/app/templates/attendance/`
- [x] T008 Extend `.github/workflows/ci.yml` (001 T016): run `seed fixtures --with-attendance`, `cargo test -p access-tests -- attendance_ cover_ absence_`, `cargo test -p domain -- attendance_ absence_ cover_`, Playwright `tests/e2e/attendance-*.spec.ts` and `tests/e2e/budget.spec.ts`; add a `webkit` project (Playwright WebKit with an iPhone device) to `playwright.config.ts`, next to the existing `desktop` and `phone` projects, and run the offline spec in `phone` and `webkit`, and the Android unit tests of the `attendance`, `absence`, `cover`, `followup` and `family` packages (the instrumented offline test runs only where an emulator exists)

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: No user-story work starts before this phase is complete. The migrations are written
here, as in 001; each story then adds its db functions, handlers and screens.

### Tests first (they fail until the migrations and crates below exist)

- [x] T009 Extend the access harness with `tests/access/src/attendance.rs`: helpers to act as the 004 cast through `app.begin_request` (cover coordinator, morning teacher, busy teacher, afternoon-only teacher, external substitute, Amina, the second teacher, both administrators, guardians, a student, Nour's roles), a test `Clock`, and fixture ids loaded by `seed fixtures --with-attendance`
- [x] T010 [P] Tenant isolation suite `tests/access/tests/attendance_isolation.rs`: every one of the 12 new tables and the views `student_attendance_effective`, `absence_evidence_v` and `cover_given_v` return nothing of the other fixture school; with no request context every table returns zero rows; no `DELETE` is granted on any 004 table to `manbitna_app` (constitution II)
- [x] T011 [P] Immutability suite `tests/access/tests/attendance_immutability.rs`, run as `manbitna_app` (research R17, quickstart V28; data-model.md `Attendance mark.mark`, `Attendance correction.reason`, `Cover decision.kind`, `Cover assignment.substitute_staff_id`, `Register.status`, `Family contact attempt.outcome`): `UPDATE` or `DELETE` of a submitted mark, a correction, a decision's identity fields, an assignment's identity fields, a submitted register's status or `submitted_*`, and an already-set contact outcome all fail; the only `DELETE` is `app.purge_register_syncs()`
- [x] T012 [P] Teacher-of-record suite `tests/access/tests/attendance_teacher_of_record.rs` (research R7): the replaced `app.session_teacher_of_record` returns the substitute with `source = 'cover'` while an assignment is active and the planned teacher with `source = 'regular'` otherwise; `sessions.teacher_id` never changes; `app.student_ids_in_reach` for a substitute returns the covered session's roster for that date only and nothing of the substitute's other groups
- [x] T013 [P] Domain unit tests `crates/domain/tests/attendance_rules.rs`: expected registers for `daily` (one per group per day, anchored on the first non-cancelled session) and `per_session`, `due_at` (daily cutoff versus session end plus grace, across a daylight-saving change), the correction window counted in teaching days, and the effective mark
- [x] T014 [P] Policy matrix tests `crates/domain/tests/attendance_policy.rs`: `domain::policy::can` for every 004 action against every role, including the cover coordinator holding a teacher membership, a guardian, a student, a teacher who is also a parent, and the director as backup (constitution III)
- [x] T015 [P] Outbox suite `tests/access/tests/attendance_outbox.rs` (research R12; data-model.md `Attendance outbox.dedupe_key`, `Attendance outbox.payload`): a row is written in the same transaction as its change and rolls back with it; the same `dedupe_key` never creates a second row; payloads hold ids only; rows older than 2 minutes with no `processed_at` are returned by the sweep; messages carry at most 25 ids and one school; the sweep re-enqueues with the exponential spacing and the 6-attempt cap of data-model.md `Attendance outbox.attempts` (a row at 6 attempts is no longer swept); a second `register.reminder` for the same register in the same clock hour finds its `dedupe_key`; the sweep enters each school through `app.begin_job`

### Database

- [x] T016 Create `migrations/NNNN_attendance_settings.sql`, part 1: every enum of data-model.md "Enumerations" (`attendance_mark`, `register_status`, `register_scope`, `release_policy`, `release_kind`, `absence_status`, `cover_decision_kind`, `cover_end_cause`, `override_flag`, `contact_purpose`, `contact_outcome`, `outbox_kind`) and the table `attendance_settings` with data-model.md `Attendance settings.school_id`, `Attendance settings.release_policy`, `Attendance settings.correction_window_teaching_days`, `Attendance settings.daily_cutoff_time`, `Attendance settings.session_grace_minutes`, `Attendance settings.excuse_conversion_roles`, `Attendance settings.mark_labels`, `Attendance settings.updated_at` and `Attendance settings.updated_by`; a trigger on `schools` that creates the defaults row on insert, and the same for existing schools; RLS with `FORCE` and the composite keys of data-model.md "Conventions"
- [x] T017 In `migrations/NNNN_attendance_settings.sql`, part 2: `attendance_mode_periods` (data-model.md `Attendance mode period.mode`, `Attendance mode period.starts_on`, `Attendance mode period.created_at`), the trigger on `schools` that writes a period on insert and on update of `attendance_mode` starting the next school-local day (research R14), the seeded period `0001-01-01` per existing school, and `app.mode_on(school, date)`
- [x] T018 In `migrations/NNNN_attendance_settings.sql`, part 3: `cover_coordinators` (data-model.md `Cover coordinator.membership_id`, `Cover coordinator.starts_on`, `Cover coordinator.ends_on`, `Cover coordinator.designated_by`, `Cover coordinator.ended_by`, `Cover coordinator.ended_reason`) with the partial unique index on `ends_on IS NULL`, the `EXCLUDE ... daterange(starts_on, ends_on) WITH &&` constraint and the rule that the member is active staff (not guardian or student)
- [x] T019 Create `migrations/NNNN_absence_and_cover.sql`, part 1: `teacher_absences` with data-model.md `Teacher absence.staff_id`, `Teacher absence.starts_at`, `Teacher absence.ends_at`, `Teacher absence.reason`, `Teacher absence.status`, `Teacher absence.reported_by`, `Teacher absence.reported_at`, `Teacher absence.on_behalf`, `Teacher absence.entered_after_start`, `Teacher absence.late_reason`, `Teacher absence.confirmed_by`, `Teacher absence.confirmed_at`, `Teacher absence.withdrawn_by`, `Teacher absence.withdrawn_at`, `Teacher absence.withdrawn_reason`, `Teacher absence.replaces_absence_id` and `Teacher absence.created_at`; the `EXCLUDE USING gist` no-overlap constraint, the column-level `UPDATE` grant, and the trigger that enforces the state transitions and freezes the times once `status <> 'reported'`; no column or key reaches a 006 or 007 table (FR-003)
- [x] T020 In `migrations/NNNN_absence_and_cover.sql`, part 2: `cover_decisions` with data-model.md `Cover decision.session_id`, `Cover decision.absence_id`, `Cover decision.kind`, `Cover decision.note`, `Cover decision.change_reason`, `Cover decision.late`, `Cover decision.decided_by`, `Cover decision.decided_at`, `Cover decision.supersedes_id`, `Cover decision.superseded_at` and `Cover decision.end_cause`; the partial unique index of one current decision per session; `INSERT` plus `UPDATE (superseded_at, end_cause)` only, once from `NULL`, enforced by trigger
- [x] T021 In `migrations/NNNN_absence_and_cover.sql`, part 3: `cover_assignments` with data-model.md `Cover assignment.decision_id`, `Cover assignment.session_id`, `Cover assignment.substitute_staff_id`, `Cover assignment.published_at`, `Cover assignment.override_flags`, `Cover assignment.override_reason`, `Cover assignment.invitation_id`, `Cover assignment.announcements_grant_id`, `Cover assignment.ended_at`, `Cover assignment.ended_by` and `Cover assignment.ended_cause`; the partial unique index of one active assignment per session; the constraint trigger that refuses a substitute who is the absent person, has a confirmed overlapping absence, or is not active on the session date (half-open, `staff.ends_on` exclusive)
- [x] T022 In `migrations/NNNN_absence_and_cover.sql`, part 4: replace the 003 view with `CREATE OR REPLACE VIEW app.session_teacher_of_record` (same columns `(school_id, session_id, staff_id, source)`; an active assignment gives `source = 'cover'`, else `sessions.teacher_id` with `source = 'regular'`; `security_invoker`); create `app.affected_sessions(absence_id)` (research R8) and the read-only views `absence_evidence_v` and `cover_given_v` for 007 (data-model.md "Views and functions")
- [x] T023 Create `migrations/NNNN_registers.sql`, part 1: `registers` with data-model.md `Register.session_id`, `Register.group_id`, `Register.register_date`, `Register.scope`, `Register.status`, `Register.revision`, `Register.created_at`, `Register.created_by`, `Register.due_at` (stamped at creation, never updated), `Register.roster_size`, `Register.submitted_at`, `Register.submitted_by`, `Register.submitted_batch_id`, `Register.late_reason`, `Register.released_at`, `Register.release_kind` and `Register.released_by`; unique `(school_id, group_id, register_date) WHERE scope = 'day'`; the trigger that allows no way back from `submitted` and limits each column to its legal transition; the column-level grants
- [x] T024 In `migrations/NNNN_registers.sql`, part 2: `attendance_marks` (data-model.md `Attendance mark.register_id`, `Attendance mark.student_id`, `Attendance mark.mark`, `Attendance mark.marked_by`, `Attendance mark.marked_at`, `Attendance mark.received_at`, `Attendance mark.batch_id`, `Attendance mark.added_after_submit`; the mark is never null on a submitted register) with the freeze-on-submit trigger and its indexes; `attendance_corrections` (data-model.md `Attendance correction.mark_id`, `Attendance correction.register_id`, `Attendance correction.student_id`, `Attendance correction.seq`, `Attendance correction.from_mark`, `Attendance correction.to_mark`, `Attendance correction.reason`, `Attendance correction.corrected_by`, `Attendance correction.corrected_at`, `Attendance correction.marked_at`, `Attendance correction.batch_id`, `Attendance correction.op_id`; `op_id` unique per school) with the trigger that rejects `UPDATE` and `DELETE`
- [x] T025 In `migrations/NNNN_registers.sql`, part 3: `register_syncs` (data-model.md `Register sync receipt.school_id`, `Register sync receipt.batch_id`, `Register sync receipt.session_id`, `Register sync receipt.kind`, `Register sync receipt.request_hash`, `Register sync receipt.response`, `Register sync receipt.received_at`, `Register sync receipt.received_by`) and the `SECURITY DEFINER` function `app.purge_register_syncs()` (current school only, 30 days, at most 2,000 rows per call; the only delete in 004)
- [x] T026 In `migrations/NNNN_registers.sql`, part 4: the view `student_attendance_effective` (submitted registers of sessions not `cancelled` or `withdrawn`; the only read path for attendance, research R2), `app.expected_registers(from, to)` (research R1, complete for both modes through `app.mode_on`: the daily anchor rule, an existing `day` register keeping its anchor, and `due_at`; User Story 7 adds no SQL), `app.correction_window_end(school, date)` (research R6, via 003 `app.next_teaching_day`), and `CREATE OR REPLACE FUNCTION app.student_ids_in_reach(membership_id, on)` extended with cover reach: the roster of the covered session, for that session's date only, while the assignment is active or the substitute submitted the register inside the window (research R7); then the grants of data-model.md "Conventions"
- [x] T027 Create `migrations/NNNN_contact_events_outbox.sql`, part 1: `family_contact_attempts` (data-model.md `Family contact attempt.student_id`, `Family contact attempt.guardian_id`, `Family contact attempt.contact_number_id`, `Family contact attempt.purpose`, `Family contact attempt.attendance_mark_id`, `Family contact attempt.started_by`, `Family contact attempt.started_at`, `Family contact attempt.outcome`, `Family contact attempt.outcome_by`, `Family contact attempt.outcome_at`, `Family contact attempt.note`; a reference to the number, never the digits) with composite keys to 002 `students`, `guardians` and `contact_numbers`, and `UPDATE (outcome, outcome_by, outcome_at, note)` only while `outcome IS NULL`
- [x] T028 In `migrations/NNNN_contact_events_outbox.sql`, part 2: `attendance_outbox` (data-model.md `Attendance outbox.kind`, `Attendance outbox.dedupe_key`, `Attendance outbox.payload`, `Attendance outbox.created_at`, `Attendance outbox.enqueued_at`, `Attendance outbox.processed_at`, `Attendance outbox.attempts`) with unique `(school_id, dedupe_key)`, the partial index on `processed_at IS NULL` and `UPDATE (enqueued_at, processed_at, attempts)` only; then run `cargo run -p migrate -- up` on a fresh database and on one holding the 001–003 fixtures to confirm the four files apply cleanly in order

### Crates

- [x] T029 [P] Implement `crates/domain/src/attendance/mark.rs` and `effective.rs`: the `Mark` and `RegisterStatus` types, the untouched / in-progress / submitted derivation (research R1), the effective-mark rule (latest correction else submitted mark), and the label lookup with per-school overrides limited to the four marks (data-model.md `Attendance settings.mark_labels`, FR-013), making the mark and effective cases of T013 pass
- [x] T030 [P] Implement `crates/domain/src/attendance/expected.rs` and `window.rs`: expected registers for both modes (statuses `scheduled`, `changed`, `taught`; group with an enrolled pupil on the date; the daily anchor is the first non-cancelled session), `due_at` (data-model.md `Attendance settings.daily_cutoff_time`, `Attendance settings.session_grace_minutes`, evaluated in the school timezone and stamped on the register row at creation, `Register.due_at`) and the correction window in teaching days (data-model.md `Attendance settings.correction_window_teaching_days`), making the expectation and window cases of T013 pass
- [x] T031 [P] Implement `crates/domain/src/events.rs`: the six `outbox_kind` events and their id-only payload structs (research R12), the `dedupe_key` builders for all six kinds, including the hourly reminder key `register.reminder:{session_id}:{yyyymmddhh}` (data-model.md `Attendance outbox.dedupe_key`), and the message schema `{school_id, outbox_ids[≤25]}` shared with 005
- [x] T032 Extend `crates/domain/src/policy.rs` and the `RelationshipProvider` trait with the 004 actions (`OpenRoster`, `WriteRegister`, `CorrectMark`, `ConvertToExcused`, `SubmitLate`, `ReleaseRegister`, `RemindTeacher`, `ReportAbsence`, `ConfirmAbsence`, `AmendAbsence`, `CoverDesk`, `DecideCover`, `ViewChildAttendance`, `StartContactAttempt`, `ManageAttendanceSettings`) and `is_cover_coordinator(membership_id, on)`; cover-desk access is director ∨ administrator ∨ coordinator, and the coordinator gets nothing else (research R10); `absent → excused` follows data-model.md `Attendance settings.excuse_conversion_roles` with the director always allowed (FR-025); teaching-assignment teachers may read but not write (research R7); making T014 pass
- [x] T033 Implement `crates/db/src/relationships/cover.rs`: `is_cover_coordinator`, the register reach (teacher of record, submitter inside the window, teaching-assignment read) and the cover reach through the extended `app.student_ids_in_reach`, evaluated per request in one query and never cached (research R7); wire it into the `RelationshipProvider` implementation next to 002's `family.rs` and 003's `teacher.rs`, making T012 pass
- [x] T034 Implement `crates/db/src/outbox.rs`: `write` (same transaction, multi-row, `ON CONFLICT (school_id, dedupe_key) DO NOTHING`), `due_for_sweep` (no `processed_at`, fewer than 6 attempts, older than 2 minutes × 2^attempts; data-model.md `Attendance outbox.attempts`), `mark_enqueued` and `mark_processed` (data-model.md `Attendance outbox.enqueued_at`, `Attendance outbox.processed_at`, `Attendance outbox.attempts`), making T015 pass
- [x] T035 Implement `crates/db/src/attendance_settings.rs`: read and update `attendance_settings` (data-model.md `Attendance settings.release_policy`, `Attendance settings.correction_window_teaching_days`, `Attendance settings.daily_cutoff_time`, `Attendance settings.session_grace_minutes`, `Attendance settings.excuse_conversion_roles`, `Attendance settings.mark_labels`, `Attendance settings.updated_by`), designate and end the cover coordinator (reason required when ended, data-model.md `Cover coordinator.ended_reason`), each change audited as `attendance_settings.updated` through `crates/db/src/audit.rs`
- [x] T036 Implement `crates/worker/src/events.rs` (the `EVENTS_QUEUE` producer helper: after commit, enqueue `{school_id, outbox_ids[≤25]}` and `mark_enqueued`) and register the job `outbox_sweep` (every tick) in the dispatch table of `crates/worker/src/schedule.rs`, entering each school through `app.begin_job(school_id)` and handling at most 10 schools per tick (research R19); no cron trigger is added in `infra/`
- [x] T037 [P] Register the 004 problem types in `crates/app/src/http.rs`, each with a Fluent `title` (`absence_overlaps`, `override_reason_required`, `cover_conflict`, `roster_incomplete`, `register_submitted`, `session_cancelled`, `session_in_future`, `session_has_marks`, `mark_changed`, `batch_id_reused`, `correction_window_closed`, `guardian_link_ended`, `rate_limited` and the others named in `contracts/openapi.yaml`); add `ui::mark_label` in `crates/app/src/web/attendance_ui.rs` using the school's labels (research R5, web-routes.md "Conventions specific to 004")
- [x] T038 Add the shared Fluent strings (`problem-*`, `mark-*`, `register-status-*`, `sync-*` for the indicator states) to `locales/ar.ftl` (source), `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export` (`tools/i18n-export/src/main.rs`) to refresh `android/app/src/main/res/values-ar/strings.xml`
- [x] T039 [P] Extend `tools/seed` with the Sidr fixtures of quickstart "Fixture additions" in `tools/seed/src/attendance/sidr.rs`: `daily` mode, release on submission, window 1 teaching day, cutoff 10:00; the cover coordinator (the timetable manager, teacher role); 003's morning teacher (free at 08:00), second teacher (session at 08:00), afternoon teacher, external substitute with no account, Yusuf as occasional substitute; an administrator with `contact_visibility` and one without; guardians flagged and not flagged to receive attendance, and one whose link has ended; Amina's two sessions and her child سلمى in «الثانية ب». Fictional data only, dates relative to the test clock
- [x] T040 [P] Extend `tools/seed` with the Nour fixtures in `tools/seed/src/attendance/nour.rs`: `per_session` mode, office release, window 0, Europe/Paris, grace 15; 003's first Nour group with four sessions a day (Monday–Friday), Yusuf as a regular teacher, a day crossing a daylight-saving change, Nour's own director and administrator
- [x] T041 Wire the flag `--with-attendance` in `tools/seed/src/main.rs` and `tools/seed/src/attendance/mod.rs` (runs after the 001, 002 and 003 fixtures; adds no pupils, groups or staff of its own) and make `tests/access/src/attendance.rs` load it

**Checkpoint**: migrations apply cleanly, the isolation, immutability, teacher-of-record, policy and
outbox suites are green, and the budget spike (T003) is recorded.

---

## Phase 3: User Story 1 - Report a teacher absence and see what it affects (Priority: P1) 🎯 MVP

**Goal**: A teacher, or the office on her behalf, reports an absence; the cover coordinator (director
as backup) confirms it and sees every affected session; the director's home counts them; web, API and
Android (FR-001–FR-004, FR-011, FR-003).

**Independent Test**: quickstart V1, V2, V3; US1 acceptance scenarios 1–3.

### Tests for User Story 1 ⚠️

- [x] T042 [P] [US1] Access tests `tests/access/tests/attendance_absence.rs` (data-model.md `Teacher absence.starts_at`, `Teacher absence.ends_at`, `Teacher absence.status`, `Teacher absence.on_behalf`, `Teacher absence.entered_after_start`, `Teacher absence.late_reason`, `Teacher absence.replaces_absence_id`): report and confirm; an overlapping report is refused with `absence_overlaps` and the existing id (V3); on-behalf entry records reporter and absent person; `late_reason` required when on behalf after the start (V2); edits only while `reported`; the times freeze once confirmed; amendment creates a linked replacement; the affected sessions of V1 (08:00 and 10:00) appear as `pending_confirmation` before and `pending` after confirmation; every change writes its audit event with actor, time and reason
- [x] T043 [P] [US1] Access tests `tests/access/tests/attendance_absence_access.rs`: a teacher reports and reads only her own absences; another teacher, a guardian and a student are refused; the coordinator holding a teacher membership sees the absence pages and cover desk and nothing else of the office (research R10); the director is backup; another school's ids return 404 on web and API
- [x] T044 [P] [US1] Evidence-only test `tests/access/tests/attendance_no_pay.rs` (FR-003, research R15, quickstart V30): no 004 migration references a 006 or 007 table, and no 004 operation touches an amount
- [x] T045 [P] [US1] Domain tests `crates/domain/tests/absence.rs`: range validity (data-model.md `Teacher absence.ends_at`), reason length, state machine, affected-session overlap against session times in school time
- [x] T046 [P] [US1] Playwright `tests/e2e/attendance-absence.spec.ts`: Amina reports 07:30–11:00 on a phone viewport; the coordinator confirms; both sessions listed; the director home counts them; office on-behalf with required late reason; overlap error in Arabic; RTL screenshots in both fixture schools (V1–V3)
- [x] T047 [P] [US1] Android unit tests `android/app/src/test/java/com/manbitna/app/absence/ReportAbsenceViewModelTest.kt` and `AbsencesViewModelTest.kt` (validation, on-behalf late reason, overlap problem mapping)

### Implementation for User Story 1

- [x] T048 [US1] Domain rules in `crates/domain/src/absence/validate.rs`, `state.rs` and `affected.rs`: range and duration (data-model.md `Teacher absence.starts_at`, `Teacher absence.ends_at`), optional reason (data-model.md `Teacher absence.reason`), `on_behalf` and `entered_after_start` derivation and the `late_reason` rule (FR-011), the legal transitions of data-model.md `Teacher absence.status`, and affected-session overlap, making T045 pass
- [x] T049 [US1] Implement `crates/db/src/absences.rs`: report, update while `reported`, confirm (data-model.md `Teacher absence.confirmed_by`, `Teacher absence.confirmed_at`), withdraw (data-model.md `Teacher absence.withdrawn_by`, `Teacher absence.withdrawn_at`, `Teacher absence.withdrawn_reason`), amend with a linked replacement, list with filters, get with its affected sessions (`app.affected_sessions`), writes the `absence.reported`, `absence.confirmed` and `absence.withdrawn` outbox rows (ids only), and provides `report_audience(absence_id)` (coordinator if any, else administrators, plus all directors; research R10), the function 005 calls at delivery to resolve the audience of `absence.reported`; pipelined within the 5-round-trip budget (research R16)
- [x] T050 [US1] Attendance settings page, web, in `crates/app/src/web/office/attendance/settings.rs` and `crates/app/templates/attendance/office/settings.html` (`/s/{slug}/{role}/admin/attendance-settings`): release policy, correction window, cutoff and grace, excuse-conversion roles, mark labels (the fields of data-model.md `Attendance settings`) and the **cover coordinator** designation with a reason when replaced (FR-004); shows the attendance mode with a link to 001's settings. Each field's behaviour is tested in the story that uses it
- [x] T051 [US1] API `getAttendanceSettings` and `updateAttendanceSettings` in `crates/app/src/api/attendance.rs`, over `crates/db/src/attendance_settings.rs`
- [x] T052 [US1] Teacher absence pages in `crates/app/src/web/teacher/attendance/absences.rs` with `crates/app/templates/attendance/teacher/absences.html`, `absence_new.html` and `absence_detail.html`: "غياباتي", report (with the hint not to write health details), detail with the cover state of each affected session, edit while `reported`, withdraw through dialog #35 (`/s/{slug}/teacher/absences…`, web-routes.md "Teacher and substitute")
- [x] T053 [US1] Office absence pages in `crates/app/src/web/office/attendance/absences.rs` with `crates/app/templates/attendance/office/absences.html`, `absence_new.html` and `absence_detail.html`: list (data table #31 on desktop, rows on phones), enter on behalf with the late-reason field, detail with every affected session as a row and its state chip, the confirm htmx fragment returning the affected-sessions list, withdraw, and amend with a dated reason (`/s/{slug}/{role}/absences…`, FR-002, FR-011), and the same pages for the cover coordinator at `/s/{slug}/teacher/cover/absences…` (web-routes.md "Conventions specific to 004")
- [x] T054 [US1] API `listAbsences`, `reportAbsence`, `getAbsence`, `updateAbsence`, `confirmAbsence`, `withdrawAbsence` and `amendAbsence` in `crates/app/src/api/absences.rs` over the same `db::absences` functions, per `contracts/openapi.yaml`
- [x] T055 [US1] Home sections from `getAttendanceToday` in `crates/app/src/api/attendance.rs`: `uncovered_sessions` (director: pending sessions and today's absences with a count badge #25 linking to the desk) and `cover_desk` (administrator, same data), filling the sections that 001 already renders empty in `crates/app/templates/homes/director.html` and `administrator.html` (the ids are in 001's `HomeSection` enum; 004 adds none)
- [x] T056 [P] [US1] Styles for the absence and desk rows in `static/css/components/register.css` (bundled into `static/css/components.css` by `tools/tokens build`; run it and commit the generated file)
- [x] T057 [US1] Add the `absence-*` and `attendance-settings-*` strings (including the "pending confirmation" wording and the health-details hint) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T058 [US1] Audit entries `absence.reported`, `absence.updated` (edit while `reported`, with the field diff), `absence.confirmed`, `absence.withdrawn`, `absence.amended` (with reason) and `attendance_settings.updated` through `crates/db/src/audit.rs` calls in `crates/db/src/absences.rs` and `crates/db/src/attendance_settings.rs` (constitution IV), making the T042 audit assertions pass
- [x] T059 [US1] Android teacher absence screens `ReportAbsenceScreen` and `MyAbsencesScreen` (with detail and withdraw) in `android/app/src/main/java/com/manbitna/app/absence/` using the generated client for `reportAbsence`, `listAbsences`, `getAbsence`, `updateAbsence`, `withdrawAbsence`
- [x] T060 [US1] Android office screens `AbsencesScreen` and `AbsenceDetailScreen` (confirm, amend, on-behalf entry) in `android/app/src/main/java/com/manbitna/app/absence/` using `confirmAbsence`, `amendAbsence`, `reportAbsence`
- [x] T061 [US1] Android `AttendanceSettingsScreen` in `android/app/src/main/java/com/manbitna/app/admin/attendance/` (`getAttendanceSettings`, `updateAttendanceSettings`, coordinator designation) and the `uncovered_sessions` and `cover_desk` home tiles in `android/app/src/main/java/com/manbitna/app/home/`

**Checkpoint**: a teacher or the office reports an absence, the coordinator confirms it, and the
affected sessions and the director's count are right on web and Android (first half of the MVP).

---

## Phase 4: User Story 2 - Cover, cancel or explicitly leave each affected session (Priority: P1)

**Goal**: The cover desk lists every affected session with eligible teachers; assign (including an
external substitute), cancel, or mark "uncovered — decided"; publishing is immediate; the substitute
sees only that session (FR-005–FR-011).

**Independent Test**: quickstart V4–V12 and V30 (cover view); US2 acceptance scenarios 1–5.

### Tests for User Story 2 ⚠️

- [x] T062 [P] [US2] Access tests `tests/access/tests/attendance_cover.rs` (data-model.md `Cover decision.kind`, `Cover decision.note`, `Cover decision.change_reason`, `Cover decision.late`, `Cover decision.supersedes_id`, `Cover assignment.override_flags`, `Cover assignment.override_reason`): suggested versus override versus blocked candidates (V4); assign and publish with `sessions.teacher_id` unchanged and Amina's next week untouched (V5); `override_reason_required` then accepted (V6); an undecided session stays `pending` and counted, "uncovered, decided" needs a note (V7); cancel calls 003 `db::sessions::cancel` with `teacher_absence`, is refused with `session_has_marks` when marks exist, and leaves expected registers (V8); two users yield `cover_conflict` with the current decision (V9); changes need a reason and the earlier substitute loses access at once; removing a substitute is a new decision `uncovered` (with a note) or `cancelled` with a `change_reason`, the old assignment ends with `ended_cause = replaced` and there is no separate removal operation (V10); withdrawing or amending the absence supersedes decisions and reinstates cancelled sessions; the constraint trigger refuses the absent person
- [x] T063 [P] [US2] Access tests `tests/access/tests/attendance_cover_access.rs` (research R17 cases 1–3 and 8, SC-006): an expired substitute and one removed before submitting cannot open the roster; the absent teacher cannot take a covered session's register; a teaching-assignment teacher who is not of record cannot write; a substitute's reach is the covered session only; a teacher without the coordinator designation is refused the desk; other school's ids return 404
- [x] T064 [P] [US2] Access tests `tests/access/tests/attendance_cover_external.rs` (data-model.md `Cover assignment.invitation_id`, `Cover assignment.announcements_grant_id`; V11, V12): the invitation creates a `teacher` membership with `ends_on` the day after the window closes (half-open) and no teaching assignments; the `cover_announcements` grant is scoped to `{group_id}` with `ends_at` set, audited, revoked when the assignment ends, and absent by default
- [x] T065 [P] [US2] Evidence views test `tests/access/tests/attendance_evidence_views.rs` (quickstart V30): the 007 test role reads `absence_evidence_v` and `cover_given_v` and nothing else of 004
- [x] T066 [P] [US2] Domain tests `crates/domain/tests/cover.rs`: eligibility (suggested / needs override / blocked, half-open staff dates and availability windows), reason rules (first decision optional note, change or late decision needs a reason), desk states
- [x] T067 [P] [US2] Playwright `tests/e2e/attendance-cover.spec.ts`: the desk on a phone and a desktop viewport, the options bottom sheet (#36), assign under one minute (SC-004), override and change dialogs, the `cover_conflict` reload with two browser contexts, cancel, "uncovered — decided", the substitute's phone showing the cover session with the badge, RTL screenshots in both schools (V4–V12)
- [x] T068 [P] [US2] Android unit tests `android/app/src/test/java/com/manbitna/app/cover/CoverDeskViewModelTest.kt` and `CoverOptionsViewModelTest.kt` (state grouping, conflict handling, override reason gate)

### Implementation for User Story 2

- [x] T069 [US2] Domain rules in `crates/domain/src/cover/eligibility.rs` and `decision.rs`: candidate classification (research R9), the reason rules and the `late` flag (data-model.md `Cover decision.late`, `Cover decision.change_reason`, FR-011), desk-state derivation, and `expected_decision_id` comparison, making T066 pass
- [x] T070 [US2] Implement `crates/db/src/cover.rs`: the desk (sessions needing a decision on a date, undecided first), options in one query with 003 availability (`db::timetable::free_teachers` where it fits, research R16), `decide` as one CTE (supersede, insert the decision, insert the assignment, audit, outbox `cover.decided`) with `cover_conflict` on a mismatched `expected_decision_id`, history, removal as an ordinary new decision of kind `uncovered` or `cancelled` (no separate operation), `supersede_for_absence` for withdrawn or amended absences (assignments end with `absence_withdrawn` or `absence_amended`), and the `cancelled` path through 003 `db::sessions::cancel` and `reinstate` in the same transaction (research R8); wire `supersede_for_absence` into `crates/db/src/absences.rs`
- [x] T071 [US2] Implement the real `RegisterMarksPort` as `db::registers::has_marks(session_id)` in `crates/db/src/registers.rs` (true when the session's register is submitted, has a non-null draft mark, or is the anchor of an existing `day` register, research R1) and replace 003's always-false stub in `crates/db/src/sessions.rs` (003 T096: the single injection point that `db::sessions::cancel` uses; remove the stub there), so `cancel` refuses with `session_has_marks`
- [x] T072 [US2] Substitute invitation and announcement rights in `crates/db/src/cover.rs`: call 001's invitation function for a teacher membership limited to the cover window (`db::invitations::create` with `starts_on` and `ends_on`, plus setting `persons.email`: both are 001 provisions listed in plan.md "Interfaces"; research R11; data-model.md `Cover assignment.invitation_id`), and create and revoke the `cover_announcements` grant under the cover-desk exception that is already in 001's data model (`Permission grant.granted_by`; data-model.md `Cover assignment.announcements_grant_id`), audited. 004 only uses the exception and edits nothing of 001
- [x] T073 [US2] Extend 003's `db::timetable::needs_teacher` with `absent_uncovered` and `SessionView.cover` in `crates/db/src/timetable/reads.rs` (003 T110), so cover appears in teachers' and the office's timetables with no change in 003's own files (plan.md "004 provides")
- [x] T074 [US2] Cover desk pages in `crates/app/src/web/office/attendance/cover.rs` with `crates/app/templates/attendance/office/cover_desk.html`, `cover_options.html` (the bottom-sheet fragment: free first, "آخرون" behind an override, blocked greyed with the reason, external substitutes with an invite field) and `cover_history.html`; served under `director`, `administrator` and, for the coordinator, `teacher` (`/s/{slug}/teacher/cover`; web-routes.md "Office"): `GET /cover?date=`, `GET`/`POST /cover/sessions/{sessionId}`, `GET …/history`; the override reason, change reason and "السماح بإرسال إعلانات لهذا الفوج" appear when relevant; `cover_conflict` reloads the sheet with the current decision
- [x] T075 [US2] API `getCoverDesk`, `getCoverOptions`, `decideCover` and `getCoverHistory` in `crates/app/src/api/cover.rs` over `db::cover`, per `contracts/openapi.yaml`
- [x] T076 [US2] Show the cover badge inside `next_session` and `registers_due` for a substitute in `crates/app/templates/homes/teacher.html` and the teacher timetable view (data from `app.session_teacher_of_record`, `source = 'cover'`; no new section id), and 001's `cover_desk` section on the teacher home of the designated cover coordinator
- [x] T077 [US2] Add the `cover-*` strings (states, options, override and change reasons, conflict message, announcements checkbox) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T078 [US2] Audit entries `cover.decided`, `cover.changed` (with reason; this includes the removal of a substitute, which is a change), `grant.created` and `grant.revoked` for the cover exception through `crates/db/src/audit.rs` in `crates/db/src/cover.rs`, making the T062 and T064 assertions pass
- [x] T079 [US2] Android `CoverDeskScreen`, `CoverOptionsSheet` and `CoverHistoryScreen` in `android/app/src/main/java/com/manbitna/app/cover/` (`getCoverDesk`, `getCoverOptions`, `decideCover`, `getCoverHistory`; the coordinator reaches them from a teacher membership, through the `cover_desk` tile of the teacher home) and the substitute's cover badge in `android/app/src/main/java/com/manbitna/app/home/`

**Checkpoint**: every affected session ends with a substitute, a cancellation or a documented
uncovered decision; an expired substitute opens nothing (SC-003, SC-006). The roster page itself
arrives with US3.

---

## Phase 5: User Story 3 - Take attendance on a phone (Priority: P1)

**Goal**: The teacher of record (regular or substitute) opens the roster, marks it, uses "mark
remaining present", submits; offline-first on the web island and Android; corrections inside the
window (FR-012–FR-017, FR-020, FR-021).

**Independent Test**: quickstart V13–V18, V20 (teacher side), V32, V33; US3 acceptance scenarios 1–4.

### Tests for User Story 3 ⚠️

- [x] T080 [P] [US3] Record the shared offline scenario `tests/fixtures/attendance/offline-scenario.json` (mark, go offline, submit, replay the request, lose the response, duplicate submit from a second device, correct after the window; research R17), read by the Rust suite, the Playwright spec and the Android instrumented test
- [x] T081 [P] [US3] Domain tests `crates/domain/tests/attendance_sync.rs`: the last-write rule on `min(marked_at, received_at)` with `batch_id` ties (data-model.md `Attendance mark.marked_at`, `Attendance mark.received_at`, `Attendance mark.batch_id`), roster derivation, submit validation, "mark remaining present" touching only unmarked pupils, canonical request hashing, the 3-day offline grace for corrections
- [x] T082 [P] [US3] Access tests `tests/access/tests/attendance_register.rs` (data-model.md `Register.status`, `Register.revision`, `Register.roster_size`, `Register.submitted_batch_id`, `Attendance mark.mark`, `Attendance mark.added_after_submit`): untouched versus in progress versus submitted and no pupil counted absent for either (V14); a plain read creates no row; the first sync calls `app.lock_session(…, false)` and submit `(…, true)` making the session `taught` (anchor session only in daily mode, V13); a roster excludes a pupil enrolled from tomorrow (V19); `session_in_future`; a cancelled session or unsubmitted register appears as an absence nowhere (SC-005, FR-021); a pupil can carry different marks in two sessions (FR-020)
- [x] T083 [P] [US3] Sync protocol tests `tests/access/tests/attendance_sync.rs` (data-model.md `Register sync receipt.request_hash`, `Register sync receipt.response`, `Register sync receipt.batch_id`, `Attendance correction.op_id`; replays `tests/fixtures/attendance/offline-scenario.json`): replay returns the stored response with `replayed: true` and one `register.submitted` audit event (V16); `batch_id_reused` on a different body; stale ops reported in `conflicts`; `roster_incomplete` with the missing pupil (V18); `register_submitted` when the office submitted first, nothing overwritten (V17); `session_cancelled`; a pupil off the roster listed in `rejected`; corrections are compare-and-set with `mark_changed`; `correction_window_closed` beyond the grace
- [x] T084 [P] [US3] Access tests `tests/access/tests/attendance_register_access.rs` (research R17 cases 1, 3, 5, 8): the teacher of record opens and writes; another group's teacher and a teaching-assignment teacher who is not of record cannot write; the absent teacher cannot after cover is published; a substitute who submitted keeps correction access only until the window closes; Amina in her teacher context cannot read her own child's register unless she teaches that group; other school's ids return 404 on web and API
- [x] T085 [P] [US3] Corrections tests `tests/access/tests/attendance_corrections.rs` (data-model.md `Attendance correction.from_mark`, `Attendance correction.to_mark`, `Attendance correction.reason`, `Attendance correction.seq`; V20, V21): a teacher correction inside the window keeps the original with actor, time and reason; refused after the window with `correction_window_closed`; Sidr (1 day) and Nour (same day) differ; `absent → excused` refused for a teacher not in `excuse_conversion_roles` (V21); an `attendance.corrected` audit event per correction
- [x] T086 [P] [US3] Purge test `tests/access/tests/attendance_purge.rs` (data-model.md `Register sync receipt.received_at`): `app.purge_register_syncs()` removes only the current school's receipts older than 30 days, at most 2,000 per call, through `app.begin_job`; `register_syncs_purge` appears in the dispatch table once and no cron trigger was added
- [x] T087 [P] [US3] Playwright `tests/e2e/attendance-register.spec.ts`: a 25-pupil roster on a phone viewport (two absent, one late, "mark remaining present", submit) completes in under 2 minutes (SC-002, V13); untouched and in-progress states (V14); the no-JS form submit and the `roster_incomplete` list; RTL screenshots in both fixture schools
- [x] T088 [P] [US3] Playwright `tests/e2e/attendance-offline.spec.ts` (the `phone` (Chromium) and `webkit` projects, `context.setOffline`; replays `tests/fixtures/attendance/offline-scenario.json`): offline submit shows `saved_local` and "submitted on this phone, not yet received" then `sending` then `sent` with the server time (V15); a dropped response is retried without duplicates (V16); the register opens from the cache with no network in under 1 s; sign-out and the 72-hour purge clear caches and IndexedDB while an unsent batch is never purged silently (V33); Safari's missing Background Sync shows `saved_local` until the next open
- [x] T089 [P] [US3] JS and worker budget test `tests/e2e/budget.spec.ts`: the register page totals at most 30 KB gzip with htmx, `static/js/register.js` at most 6 KB and `static/sw/register.js` at most 3 KB (plan.md Performance Goals)
- [x] T090 [P] [US3] Android unit tests `android/app/src/test/java/com/manbitna/app/attendance/SyncEngineTest.kt` (sealed batches never change, replay with the same `batch_id`, conflict adoption, `register_submitted` turned into proposed corrections, 401 keeps the queue, 403 asks before dropping it, an unsent batch older than 72 h is never purged silently, sign-out purge) and `RegisterViewModelTest.kt` (indicator states, mark-remaining and undo)
- [x] T091 [P] [US3] Android instrumented tests `android/app/src/androidTest/java/com/manbitna/app/attendance/OfflineRegisterTest.kt` (airplane mode, mark, submit, kill the app, restore the network, the queued batch sends through WorkManager and nothing is lost across process death; replays `tests/fixtures/attendance/offline-scenario.json`; V32) and `RegisterScreenTest.kt` (Compose UI in RTL)

### Implementation for User Story 3

- [x] T092 [US3] Domain rules in `crates/domain/src/attendance/merge.rs`, `submit.rs` and `canonical.rs`: the per-pupil last-write merge (research R3), roster derivation and submit validation (every roster pupil has a mark, data-model.md `Attendance mark.mark`), "mark remaining present", the canonical body hash for receipts, the offline-grace rule for corrections, making T081 pass
- [x] T093 [US3] Domain release rule in `crates/domain/src/attendance/release.rs`: policy `on_submission` releases in the submit statement, and which effective marks emit `attendance.visible` (`absent`, `late`, `excused`, and any change on a released register; research R12; data-model.md `Register.released_at`, `Register.release_kind`)
- [x] T094 [US3] Implement in `crates/db/src/registers.rs`: `list_mine` (registers the teacher may take today and the next two teaching days, with cover flags from `app.session_teacher_of_record`) and `get_register` (session, register, access, settings and teacher of record in one query; roster and marks in a second; research R16), creating nothing on read
- [x] T095 [US3] Implement in `crates/db/src/registers.rs` the sync batch for marks and submit: receipt lookup, one CTE that upserts the register (calling `app.lock_session(session_id, false)` on first creation; data-model.md `Register.created_by`, `Register.scope`) and all marks with `unnest` arrays, and on submit the roster check, the submit (calling `app.lock_session(session_id, true)`; data-model.md `Register.submitted_at`, `Register.submitted_by`, `Register.late_reason`), the audit rows, the receipt and the outbox rows in one statement; `register_submitted`, `roster_incomplete`, `session_cancelled`, `batch_id_reused`, replay; at most 5 round trips (research R16)
- [x] T096 [US3] Implement in `crates/db/src/registers.rs` the correction batch (data-model.md `Attendance correction.op_id`, `Attendance correction.batch_id`, `Attendance correction.marked_at`): authorise through `domain::policy`, check the window at `min(marked_at, received_at)` with the 3-day grace, compare-and-set `from_mark`, insert the correction, audit `attendance.corrected`, and write `attendance.visible` when the register is released and the effective mark changed
- [x] T097 [US3] Register the daily job `register_syncs_purge` (02:00 UTC tick) in `crates/worker/src/schedule.rs`, calling `app.purge_register_syncs()` per school through `app.begin_job`, with the wrapper in `crates/db/src/registers.rs` (research R19), making T086 pass
- [x] T098 [US3] Teacher register pages in `crates/app/src/web/teacher/attendance/registers.rs` with `crates/app/templates/attendance/teacher/my_registers.html` and `register.html`: "سجلاتي" (list rows #22, status chips #24, cover badge, sync indicator #39), the register with attendance control #14 and "الباقون حاضرون", read-only after submission unless inside the window, built as real radio inputs in a normal form (web-routes.md "Teacher and substitute")
- [x] T099 [US3] The no-JS and island endpoints in `crates/app/src/web/teacher/attendance/registers.rs`: `POST …/register` (whole register plus `submit`, toast #34 or the Arabic problem listing unmarked pupils), `POST …/register/sync` (JSON `SyncRequest` and `SyncResult`, `Origin` checked), `POST …/register/mark-remaining` and `POST …/register/clear` (the undo), all calling `db::registers`; and `POST /s/{slug}/{role}/sessions/{sessionId}/register/corrections` with the reason dialog #35 in `crates/app/src/web/office/attendance/registers.rs`
- [x] T100 [US3] API `listMyRegisters`, `getRegister`, `syncRegister` and `correctRegister` in `crates/app/src/api/registers.rs` over the same `db::registers` functions, per `contracts/openapi.yaml` (`SyncRequest`, `SyncResult`, `CorrectionRequest`, `CorrectionResult`)
- [x] T101 [US3] Fill the teacher's `registers_due` section ("السجلات المستحقة") from `listMyRegisters` in `crates/app/templates/homes/teacher.html`
- [x] T102 [US3] The offline register island `static/js/register.js` (at most 6 KB gzip, no library): saves each change to IndexedDB (`marks`, `batches`) first, seals and sends batches to the sync route, drives indicator #39 and the mark-remaining undo, applies queued marks over the rendered page when offline, flushes on `online`, `visibilitychange`, a 30 s timer and Background Sync tag `register-flush`, posts corrections queued offline, and shows conflicts and `register_submitted` in banner #33 with a "تصحيح" action; loaded only on register pages and "سجلاتي" (research R3, R5)
- [x] T103 [US3] The service worker dispatcher `static/sw.js` (only `importScripts('/static/sw/register.js')`, registered with scope `/s/`) and the register module `static/sw/register.js` (at most 3 KB gzip): precaches the shell, caches today's and tomorrow's register pages network-first, evicts after 72 hours and on the `signed-out` message (research R5); the island posts `signed-out` from the sign-out handler in `static/js/register.js`
- [x] T104 [P] [US3] Register page, list row and indicator layout in `static/css/components/register.css` (RTL logical properties; one-handed reach; bundled by `tools/tokens build`)
- [x] T105 [US3] Add the `register-*` strings (statuses, "الباقون حاضرون", "submitted on this phone, not yet received", indicator texts, conflict and `roster_incomplete` messages, correction dialog) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T106 [US3] Audit entries `register.submitted` (with counts per mark), `register.submitted_late` and `attendance.corrected` through `crates/db/src/audit.rs` in `crates/db/src/registers.rs` (constitution IV), making the audit assertions of T083 and T085 pass
- [x] T107 [US3] Android local store in `android/app/src/main/java/com/manbitna/app/attendance/local/` (Room database with `local_register`, `local_mark`, `outbox_batch`; one transaction per tap; names and marks only, in app-private storage) and the purge policy: rosters deleted 72 hours after their date, on sign-out and when the membership ends, unsent operations never purged silently (research R4)
- [x] T108 [US3] Android sync engine and workers in `android/app/src/main/java/com/manbitna/app/attendance/sync/`: `SyncEngine` implementing the same protocol as the island (sealed batches, replay, conflicts, proposed corrections), `RegisterSyncWorker` (WorkManager, unique work per session, `CONNECTED`, back-off 30 s to 1 h, expedited on "إرسال السجل", flush on foreground and connectivity change) and `PrefetchWorker` (on open and every 6 hours, `listMyRegisters` for the next two teaching days)
- [x] T109 [US3] Android `MyRegistersScreen`, `RegisterScreen` (with `MbAttendanceControl`, the mark-remaining action and undo, `MbSyncIndicator`) and `CorrectionSheet` in `android/app/src/main/java/com/manbitna/app/attendance/` using `listMyRegisters`, `getRegister`, `syncRegister`, `correctRegister`, and the teacher home `registers_due` tile in `android/app/src/main/java/com/manbitna/app/home/`

**Checkpoint**: on a phone, offline or online, a teacher or substitute completes and submits a
register and is told whether it reached the school; with US1 and US2 this is the P1 MVP.

---

## Phase 6: User Story 4 - Office follows outstanding registers and corrections (Priority: P2)

**Goal**: The office sees expected registers still missing by day, group and teacher, reminds the
teacher, reads any register with its history, and corrects with a dated reason at any time
(FR-017, FR-018, FR-025).

**Independent Test**: quickstart V20 (administrator), V21, V22; US4 acceptance scenarios 1–2.

### Tests for User Story 4 ⚠️

- [x] T110 [P] [US4] Access tests `tests/access/tests/attendance_outstanding.rs` (V22): one of five registers unsubmitted lists exactly that register with its teacher; overdue first; a cancelled session is never listed; the reminder writes `register.reminder` and a second in the same clock hour returns `rate_limited` (data-model.md `Attendance outbox.dedupe_key`); only office roles list and remind; other school's ids return 404
- [x] T111 [P] [US4] Access tests `tests/access/tests/attendance_office_corrections.rs` (data-model.md `Attendance correction.reason`, `Attendance correction.from_mark`, `Register.late_reason`, `Attendance mark.added_after_submit`; V20, V21): an administrator corrects at any time with a reason and both marks stay visible; `absent → excused` follows `Attendance settings.excuse_conversion_roles` and the director always may; late submission by an administrator needs `late_reason` and audits `register.submitted_late`; a pupil added after submission is a correction with `from_mark` null and `added_after_submit`; a stale `from_mark` is `mark_changed`
- [x] T112 [P] [US4] Playwright `tests/e2e/attendance-office.spec.ts`: outstanding with the previous days one tap away, the remind toast, the read-only office register with the correction dialog (reason gate) and history, the director and administrator `registers_due` home section, RTL screenshots in both schools (V20–V22)
- [x] T113 [P] [US4] Android unit tests `android/app/src/test/java/com/manbitna/app/followup/OutstandingRegistersViewModelTest.kt` and `PupilAttendanceViewModelTest.kt`

### Implementation for User Story 4

- [x] T114 [US4] Implement in `crates/db/src/registers.rs`: `outstanding(from, to, group, teacher)` (`app.expected_registers` joined to registers, due times from settings, three round trips), `remind` (writes `register.reminder` with the `dedupe_key` `register.reminder:{session_id}:{yyyymmddhh}` of data-model.md `Attendance outbox.dedupe_key`, so a second reminder for the register in the same clock hour is `rate_limited`), the `totals` of `[from, to)` (expected, and submitted on or before the stamped `Register.due_at`; SC-001), `history` (the submitted marks with every correction), and the administrator paths of the sync and correction functions (late submit with `late_reason`, adding a pupil after submit)
- [x] T115 [US4] Implement `student_attendance` in `crates/db/src/registers.rs`: a pupil's marks over `[from, to)` from `student_attendance_effective` including unreleased registers for the office, with the corrections (actor, time, reason)
- [x] T116 [US4] Office pages in `crates/app/src/web/office/attendance/outstanding.rs` and `registers.rs` with `crates/app/templates/attendance/office/outstanding.html`, `register_office.html` and `pupil_attendance.html`: outstanding by day then group (`?from=&to=&group=&teacher=`), the remind fragment, the read-only register with "تصحيح" per pupil and its history, and `GET /{role}/students/{studentId}/attendance` (web-routes.md "Office")
- [x] T117 [US4] API `listOutstandingRegisters`, `remindRegisterTeacher`, `getRegisterHistory` in `crates/app/src/api/registers.rs` and `getStudentAttendance` in `crates/app/src/api/attendance.rs`, per `contracts/openapi.yaml`
- [x] T118 [US4] The `registers_due` section ("سجلات ناقصة", linking to outstanding) for the director and administrator in `crates/app/templates/homes/director.html` and `administrator.html`: 001's contract already has `registers_due` and the homes use it, so this task fills it from `getAttendanceToday` (it adds no section id and edits no section list)
- [x] T119 [US4] Add the `outstanding-*` and `correction-*` strings (reminder, rate limit, late submission reason, history labels) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T120 [US4] Audit entries `register.reminded` and the office `attendance.corrected` and `register.submitted_late` with reason, in `crates/db/src/registers.rs` through `crates/db/src/audit.rs`, making the T111 audit assertions pass
- [x] T121 [US4] Android `OutstandingRegistersScreen` and `PupilAttendanceScreen` (history with corrections) in `android/app/src/main/java/com/manbitna/app/followup/` (`listOutstandingRegisters`, `remindRegisterTeacher`, `getRegisterHistory`, `getStudentAttendance`), the office read-only register with the correction sheet reusing `android/app/src/main/java/com/manbitna/app/attendance/CorrectionSheet.kt`, and the `registers_due` tile in `android/app/src/main/java/com/manbitna/app/home/`

**Checkpoint**: the office finds the missing registers and corrects records with a trail, on both
clients.

---

## Phase 7: User Story 5 - Families see published attendance (Priority: P2)

**Goal**: Attendance becomes visible to linked guardians and to the student's own account by school
policy; flagged guardians get a notification event; the office can release manually (FR-022, FR-023).

**Independent Test**: quickstart V24, V25; US5 acceptance scenarios 1–2.

### Tests for User Story 5 ⚠️

- [x] T122 [P] [US5] Release tests `tests/access/tests/attendance_release.rs` (data-model.md `Register.released_at`, `Register.release_kind`, `Register.released_by`, `Attendance outbox.kind`; V24): Sidr releases on submission with an `attendance.visible` event for the flagged guardian only; Nour shows nothing until the office releases; a release cannot be undone; a correction on a released register emits an event whenever the effective mark changes, including back to present; a replayed batch or release never notifies twice; the unflagged guardian sees the mark but no event is addressed to them at delivery
- [x] T123 [P] [US5] Family access tests `tests/access/tests/attendance_family_access.rs` (research R17 cases 4–6 and 8; V25, V27): no mark for a child whose link ended, an unlinked sibling, an unreleased register or a cancelled session; no other pupil's mark, reason or teacher; Amina in her guardian context sees only released marks of her child; a student sees only their own; per-session marks for two sessions (Nour) and one entry per day (Sidr, FR-020)
- [x] T124 [P] [US5] Playwright `tests/e2e/attendance-family.spec.ts`: the guardian "الحضور" tab, the student's own attendance, the release queue and the "عُدِّل" flag, RTL screenshots in both schools (V24, V25)
- [x] T125 [P] [US5] Android unit tests `android/app/src/test/java/com/manbitna/app/family/ChildAttendanceViewModelTest.kt` and `android/app/src/test/java/com/manbitna/app/followup/ReleaseQueueViewModelTest.kt`

### Implementation for User Story 5

- [x] T126 [US5] Implement in `crates/db/src/registers.rs`: `release` (manual, data-model.md `Register.released_by`; no undo), `awaiting_release`, and the family reads `child_attendance` (linked children by a current `guardian_links` row through `RelationshipProvider::guardian_can_view_child`) and `my_attendance`, all from `student_attendance_effective` where `released_at IS NOT NULL`, returning the effective mark, the session or day and a `corrected` flag only (research R12); write the `attendance.visible` rows with the dedupe key of data-model.md `Attendance outbox.dedupe_key`
- [x] T127 [US5] Release queue pages in `crates/app/src/web/office/attendance/release.rs` with `crates/app/templates/attendance/office/release.html`: `GET /{role}/registers/release` (counts per mark, "إتاحة للأسر", empty state under `on_submission`) and `POST /{role}/sessions/{sessionId}/register/release`
- [x] T128 [US5] Family pages in `crates/app/src/web/family/attendance/child.rs` and `mine.rs` with `crates/app/templates/attendance/family/child_attendance.html` and `my_attendance.html`: the "الحضور" tab of 001's child page (403 when not linked now) and `GET /s/{slug}/student/attendance`; and the `my_attendance` student home section in `crates/app/templates/homes/student.html`
- [x] T129 [US5] API `listAwaitingRelease`, `releaseRegister` in `crates/app/src/api/registers.rs` and `getChildAttendance`, `getMyAttendance` in `crates/app/src/api/attendance.rs`, per `contracts/openapi.yaml`
- [x] T130 [US5] Add the `family-attendance-*` and `release-*` strings (the "عُدِّل" flag, empty states, release confirmation) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T131 [US5] Audit entry `register.released` (kind and actor) in `crates/db/src/registers.rs` through `crates/db/src/audit.rs`, making the T122 audit assertions pass
- [x] T132 [US5] Android `ChildAttendanceScreen` and `MyAttendanceScreen` in `android/app/src/main/java/com/manbitna/app/family/` (`getChildAttendance`, `getMyAttendance`) and `ReleaseQueueScreen` in `android/app/src/main/java/com/manbitna/app/followup/` (`listAwaitingRelease`, `releaseRegister`), plus the child page tab and the student home tile in `android/app/src/main/java/com/manbitna/app/home/family/`

**Checkpoint**: families see exactly what the school released, nothing else; notification events
wait in the outbox for 005 to deliver.

---

## Phase 8: User Story 6 - Reach the family by phone about an absence (Priority: P2)

**Goal**: From an absence entry the office reaches an authorised guardian in two taps; the call is
recorded as a contact event separate from any acknowledgement; no app needed on the family side
(FR-024).

**Independent Test**: quickstart V26; US6 acceptance scenarios 1–2.

### Tests for User Story 6 ⚠️

- [x] T133 [P] [US6] Access tests `tests/access/tests/attendance_contact.rs` (data-model.md `Family contact attempt.guardian_id`, `Family contact attempt.contact_number_id`, `Family contact attempt.outcome`, `Family contact attempt.purpose`, `Family contact attempt.attendance_mark_id`, `Family contact attempt.note`; V26, research R17 case 7): the call operation without `contact_visibility` is refused and returns no number; with it the response carries a `tel:` URI only; the attempt stores a number reference, never digits; a guardian without a current link is `guardian_link_ended`; the outcome is set once; the same client-generated id logs once; guardians come in priority order with name and relationship; contact events and 005 acknowledgements never share a table or row; `contact.attempted` is audited without the number; other school's ids return 404
- [x] T134 [P] [US6] Access tests `tests/access/tests/attendance_absent_list.rs`: the absent-pupils list returns only effective marks of absent, late and excused from submitted registers of non-cancelled sessions, with the follow-up status; office roles only
- [x] T135 [P] [US6] Playwright `tests/e2e/attendance-contact.spec.ts`: from the absent list to the call in two taps with name and relationship above the call button, the beacon logging on tap, the no-JS "سجّل اتصالًا" form, the unverified badge, the outcome recorded, `tel:` numbers inside `<bdi>`, RTL screenshots in both schools (V26)
- [x] T136 [P] [US6] Android unit tests `android/app/src/test/java/com/manbitna/app/followup/AbsentPupilsViewModelTest.kt` and `CallSheetViewModelTest.kt` (the attempt is logged before the dialer opens; permission refusal)

### Implementation for User Story 6

- [x] T137 [US6] Implement `crates/db/src/contact.rs`: `absent_pupils(date, group)` over `student_attendance_effective` with the latest attempt, `contact_options` (guardians from 002 `db::relationships::guardians_of` in priority order with unverified flags), `start_attempt` (insert checking the current `guardian_links` row on the attempt date; the `tel:` URI built from `app.reveal_contact_number`, never stored; data-model.md `Family contact attempt.started_by`, `Family contact attempt.started_at`) and `record_outcome` (once; data-model.md `Family contact attempt.outcome_by`, `Family contact attempt.outcome_at`), audited as `contact.attempted`
- [x] T138 [US6] Office follow-up pages in `crates/app/src/web/office/attendance/absent.rs` and `contact.rs` with `crates/app/templates/attendance/office/absent.html` and `call_sheet.html` (the 002 `MbCallSheet` partial reused in bottom sheet #36): `GET /{role}/attendance/absent?date=&group=`, `GET /{role}/students/{studentId}/contact`, `POST …/contact-attempts` and `POST /{role}/contact-attempts/{attemptId}/outcome`; requires `contact_visibility`
- [x] T139 [US6] API `listAbsentPupils`, `listContactAttempts`, `startContactAttempt` and `recordContactOutcome` in `crates/app/src/api/attendance.rs`, per `contracts/openapi.yaml`
- [x] T140 [US6] The `sendBeacon` handler for the `tel:` link (`data-attempt`) in `static/js/contact.js`, at most 0.5 KB gzip, loaded on the call sheet and the absent list only (web-routes.md "Static files" and research R13 place it in its own island, so the register island keeps its 6 KB budget and its loading rule), with its size counted in the T089 budget test
- [x] T141 [US6] Show contact attempts beside the marks on the pupil's attendance page as a separate kind of event in `crates/app/templates/attendance/office/pupil_attendance.html` and `crates/db/src/registers.rs` (`student_attendance` never joins notice acknowledgements; US6 scenario 2)
- [x] T142 [US6] Add the `contact-*` strings (call sheet, outcomes, unverified badge, permission refusal) to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T143 [US6] Android `AbsentPupilsScreen` and `CallSheet` in `android/app/src/main/java/com/manbitna/app/followup/`, reusing 002's `ui/MbCallSheet.kt` (`listAbsentPupils`, `listContactAttempts`, `startContactAttempt`, `recordContactOutcome`; the attempt is logged first, then the dialer intent opens; phone numbers as LTR isolates) and the contact events in `PupilAttendanceScreen.kt` of the same folder

**Checkpoint**: an absence leads to a recorded call in two taps, independent of the family's app.

---

## Phase 9: User Story 7 - Daily register or per-session registers (Priority: P3)

**Goal**: Expected-register counts, due times and the register page follow the school's attendance
mode, and a mode change never rewrites past days (FR-019, FR-021).

**Independent Test**: quickstart V23; US7 acceptance scenarios 1–2.

### Tests for User Story 7 ⚠️

- [x] T144 [P] [US7] Access tests `tests/access/tests/attendance_modes.rs` (data-model.md `Attendance mode period.mode`, `Attendance mode period.starts_on`, `Register.scope`; V23): the same timetable shape gives one register per group per day in Sidr (daily, anchored on the first non-cancelled session) and one per session in Nour (per session); a cancelled session expects no register and no pupil is counted absent; changing `schools.attendance_mode` creates a period starting the next school-local day and yesterday keeps its old expectation; a daily register's `due_at` is the cutoff and a per-session register's is the session end plus grace, across Nour's daylight-saving day; the anchor session cancelled before its register row exists moves the anchor, and cancelling the anchor of an existing `day` register is refused with `session_has_marks`
- [x] T145 [P] [US7] Playwright `tests/e2e/attendance-modes.spec.ts`: the register header shows "سجل اليوم" in daily mode and the session in per-session mode; outstanding counts differ between the two fixture schools; the settings page shows the mode with the next-day note; RTL screenshots in both schools (V23)
- [x] T146 [P] [US7] Android unit tests `android/app/src/test/java/com/manbitna/app/attendance/RegisterScopeTest.kt` (prefetch and list rows by scope; the daily register labelled for the day)

### Implementation for User Story 7

- [x] T147 [US7] Verify and wire the mode behaviour that Phase 2 created (`app.mode_on` in T017 and `app.expected_registers` in T026 are complete for both modes; this story adds no SQL): mode-aware `list_mine` and `outstanding` output in `crates/db/src/registers.rs` (the `scope` of each row and the daily register's group-day identity), the rule that an office user may take the register when the daily anchor session has no teacher present (administrators may always write; research R1), and the checks of T144 against both fixture schools, making T144 pass
- [x] T148 [US7] Scope-aware rendering in `crates/app/templates/attendance/teacher/register.html`, `my_registers.html` and `crates/app/templates/attendance/office/outstanding.html` (daily register for the group-day versus the session), and the mode display with the next-day note on `crates/app/templates/attendance/office/settings.html`
- [x] T149 [US7] Add the `register-scope-*` and mode strings to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T150 [US7] Android scope-aware rows and headers in `android/app/src/main/java/com/manbitna/app/attendance/MyRegistersScreen.kt` and `RegisterScreen.kt`, and the mode line in `android/app/src/main/java/com/manbitna/app/admin/attendance/AttendanceSettingsScreen.kt`

**Checkpoint**: both fixture schools give the right expected counts for the same timetable shape.

---

## Phase 10: Polish & Cross-Cutting Concerns

- [x] T151 Budget measurement (research R16, quickstart V31): run the register fetch, a 25-pupil submit and a cover decision against the devserver and the staging Worker through `tests/access/tests/attendance_budget.rs`; assert at most 5 ms CPU and 5 round trips each (hard limit 10 ms, 50 subrequests) and record the results in `specs/004-attendance-and-cover/checklists/performance.md`; fix any statement over budget in `crates/db/src/registers.rs` or `crates/db/src/cover.rs`
- [x] T152 [P] Extend `tools/tokens/src/budget.rs` (009 T081) so the 30 KB page-JS check counts `static/js/register.js`, `static/js/contact.js` and `static/sw/register.js`, and confirm `tests/e2e/budget.spec.ts` passes in CI
- [x] T153 [P] Full RTL screenshot sweep `tests/e2e/attendance-rtl.spec.ts`: every 004 screen in both fixture schools (Sidr Western digits and Maghreb months, Nour Arabic-Indic digits and Mashreq months), long pupil names, phone numbers in `<bdi>`
- [x] T154 [P] Cache and header test `tests/e2e/attendance-headers.spec.ts`: 004 pages answer `Cache-Control: private, no-store`; only the service worker keeps register pages and clears them on sign-out; the CSP of 001 still holds with the island and worker
- [x] T155 Run the Android instrumented offline test and the Compose RTL tests on a device or emulator (`./gradlew test connectedCheck`, quickstart V32) and record the result in `specs/004-attendance-and-cover/checklists/validation.md`; where no SDK exists, record that explicitly
- [x] T156 Arabic-speaking school-user review of the register, cover desk, absence screens, call sheet and family attendance on web and Android in both fixture schools (quickstart V34), notification texts reviewed with 005; findings fixed and recorded in `specs/004-attendance-and-cover/checklists/arabic-review.md`
- [x] T157 Run quickstart V1–V34 and record each result in `specs/004-attendance-and-cover/checklists/validation.md`, re-confirm the Constitution Check items of plan.md, and confirm the access-matrix, isolation and immutability suites and the budget checks are green in CI
- [x] T158 Update the status of feature 004 in `specs/README.md` and the local run notes (the `--with-attendance` seed flag and the offline Playwright projects) in `README.md`

## Phase 11: No mark lost or overwritten (issue 164, 2026-12-29)

- [x] T159 [US3] `from_mark` per op: domain rule, canonical bytes, `sync_batch` without submission on a conflict, API, MCP text (FR-026)
- [x] T160 [US3] Web island and no-JS forms send `from_mark`; the pupils of a refused change are named (FR-026)
- [x] T161 [US3] Web register reopened offline shows the acknowledged marks (FR-027)
- [x] T162 [P] [US3] Android and iPhone `from_mark`, names on conflict, submitted only when the school says so (FR-026)
- [x] T163 [P] [US3] Android and iPhone: a register submitted elsewhere keeps only the marks that differ (FR-030)
- [x] T164 [US3] One range and one `view` for the teacher's registers: list, Home, badge, apps (FR-028)
- [x] T165 [US4] `can.excuse` in the register, choice filtered on the three platforms, its own refusal text (FR-029)
- [x] T166 [US3] Register layout: counters, footer, cancel in the header's menu, compact note button (012 FR-028, 038 FR-052, 040 FR-002)
- [x] T167 [US4] Late rows of Today remind the teacher; the home names an end time only when every session has ended (027 FR-003, FR-008)

## Phase 12: A teacher is absent, one short flow (issue 169, 2026-12-29)

- [x] T168 [US2] Late reason shown when required, on the options page and in `cover-options`; a refused form keeps its values (FR-011)
- [x] T169 [US1] Record from the desk, the list and the teacher's page, whole of today, confirmed on saving, back after a decision (FR-041)
- [x] T170 [US1] Late reason of an absence only when an affected session has started, migration of the check (FR-011)
- [x] T171 [US2] Unconfirmed absence: confirm before any decision form (FR-042)
- [x] T172 [US2] Cancelling from the desk is the direction's, through 038's confirmation (FR-005, 038 FR-048)
- [x] T173 [US1] One absence range formatter; the notice opens the cover desk (FR-043, 005 FR-028)
- [x] T174 [US2] Teachers first, other employees apart (FR-006)
- [x] T175 [P] Android and iPhone: the same flow (FR-011, FR-041 to FR-043)

---

## Amendment 2026-12-29: an unanswered call keeps the family on the list (FR-031)

- [x] T172-1 [US6] `to_call_sql` in `crates/db/src/contact.rs`, used by `absent_pupils` and `crates/db/src/menu.rs`; `concluded` in the JSON and openapi; the entry in the web call sheet and `static/js/contact.js`; tests `attendance_absent_list.rs`
- [x] T172-2 [P] [US6] Android and iPhone call sheet: the saved outcome is confirmed and listed, one block per guardian

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** depends on 001's infrastructure (its Cloudflare module and render script) for T001 and T002, and on the 009 workspace and Android project for the rest. T003 needs the 001 devserver and the 003 fixtures.
- **Phase 2** depends on Phase 1 and on 001, 002 and 003 (below). Within it: tests first, then T016–T018, T019–T022, T023–T026 and T027–T028 in order (each file builds on the previous one's enums and tables), then the crates, then the seed. No story starts before the checkpoint.
- **US1 (Phase 3)** depends on Phase 2 and on the 009 components #22, #24, #25, #31, #33, #35, #40 (web) and their Android equivalents. It is the first half of the MVP.
- **US2** depends on US1 (a confirmed absence is needed to decide). Its roster-opening acceptance checks complete with US3.
- **US3** depends on Phase 2 only (a regular teacher needs no absence); it is independent of US1 and US2, and a substitute's roster access (US2) is exercised once US3 exists. It needs 009 #14, #34, #36 and #39.
- **US4** depends on US3 (registers to list and correct).
- **US5** depends on US3 (submission and the release rule) and on 002's guardian links.
- **US6** depends on US3 (effective marks) and on 002's contact numbers and call sheet; its pupil-page task depends on US4.
- **US7** depends on US3. The mode functions (`app.mode_on`, `app.expected_registers`) are Foundational (T017, T026); the story is the scope-aware UI plus the verification of both modes.
- **Polish** depends on all stories.

### Cross-feature dependencies

- **001** (IDs are 001's): `btree_gist`, `app.begin_request`, `app.begin_job`, `app.active_school_ids` (T017, T023), `permission_grants` and `invitations` (T020), `audit_events` and `crates/db/src/audit.rs` (T022, T027), `crates/domain/src/policy.rs` and the `RelationshipProvider` trait (T024, T060), the problem-details layer (T028), the Worker, the `EMAIL_QUEUE` consumer and the `crates/worker/src/schedule.rs` dispatch table (T030), the access harness (T032), `tools/seed` and `tools/i18n-export` (T014, T015), the role homes and `HomeSection` ids (T045), the generated Android client (T048), the CI workflow (T016), and the infrastructure modules and render script (T004, T008). 004 changes nothing of 001's files. It fills the `HomeSection` ids that 001's enum already has, including `registers_due` (T055, T118), and it uses the `cover_announcements` exception that is already in 001's data model (T072). What 004 needs 001 to provide is listed in plan.md "Interfaces with other features": an invitation function with a membership window and a way to set `persons.email` (T072), grant code that accepts the cover-desk exception, and `registers_due` in the administrator home list.
- **002**: `guardian_links` (priority, `receives_attendance`, dates), `contact_numbers` and `app.reveal_contact_number`, `db::relationships::{guardians_of, guardian_children}`, `RelationshipProvider::{guardian_can_view_child, guardian_receives_attendance}`, the stub `app.student_ids_in_reach` (extended in T026), `students` status, and the `MbCallSheet` partial. 004 gives back `family_contact_attempts` and the cover extension of `app.student_ids_in_reach`; it never writes `guardian_links`.
- **003**: `staff`, `staff_availability`, `groups`, `group_enrolments`, `teaching_assignments`, `sessions`, `app.lock_session`, `app.session_teacher_of_record` (replaced in T022), `app.next_teaching_day`, `db::sessions::{cancel, reinstate}`, the `RegisterMarksPort` stub (implemented in T071), `db::timetable::{free_teachers, teacher_sessions, needs_teacher}` (extended in T073), the teacher side of `RelationshipProvider`, and whole-term session generation (004 never requests it). 004 provides to 003: the view replacement, `has_marks`, the `needs_teacher` extension and the two `lock_session` calls (T095).
- **005** (event contract): 004 creates the queue `EVENTS_QUEUE` (T001, T002) and writes `attendance_outbox` with the six kinds `absence.reported`, `absence.confirmed`, `absence.withdrawn`, `cover.decided`, `register.reminder`, `attendance.visible` and the message `{school_id, outbox_ids[≤25]}` (T031, T034, T036). 005 provides the consumer (entering each school through `app.begin_job`, re-resolving recipients and the `receives_attendance` flag at delivery) and the `attendance-visible` inbox item, and adds `static/sw/push.js` to 004's `static/sw.js` dispatcher (T103). 004 sends no push or email.
- **007**: reads the views `absence_evidence_v` and `cover_given_v` (T022); no 004 object touches pay.
- **009**: components #14 (with a `labels` parameter for the school's mark labels, plan.md "Interfaces"), #22, #24, #25, #31, #33–#40 on the web (009 T049–T053) and `MbAttendanceControl`, `MbSyncIndicator` and the rest on Android (009 T058–T062).

### Within Each User Story

Tests first (they must fail), then domain rules, then db functions, then web and API handlers, then
strings, then audit wiring, then Android screens.

### Parallel Opportunities

- **Setup**: T004, T005, T006 and T007.
- **Foundational tests**: T010, T011, T012, T013, T014, T015; **crates**: T029, T030, T031, T037; **seed**: T039 and T040.
- **Within each story**: the test tasks (all marked [P]); the Android tasks alongside the web ones once the API exists.
- **After Phase 2**: US1 and US3 are independent of each other; after US3, US4, US5 and US6 are independent of each other (US6's pupil-page task follows US4).

## Parallel Example: User Story 3

```text
Tests:    T080, then T081 through T091 together
Server:   T092, T093 → T094 → T095 → T096 → T098, T099, T100, T097
Web:      T102, T103, T104 (after the page and sync endpoint exist)
Android:  T107 → T108 → T109 (after T100)
```

## Implementation Strategy

### MVP First

1. Phase 1 and the budget spike (T003), alongside Phase 2: migrations, crates, fixtures, isolation and immutability suites green.
2. The three P1 stories form the MVP: **US3** first as the smallest demonstrable slice (an offline register on a phone, V13–V18), then **US1** (report and confirm, V1–V3) and **US2** (cover, V4–V12). Demo the morning loop of the pilot day to the founder.

### Incremental Delivery

US4 (outstanding and corrections) → US5 (families) → US6 (phone follow-up) → US7 (modes) → Polish
(budget measurement, Arabic review, quickstart run).

## Notes

- Every task touching school data keeps the isolation and immutability suites green.
- Commit after each task with the feature and requirement, e.g.
  `feat(004): mark remaining present (FR-014)`. Push to `main` (AGENTS.md).
- Fictional data only; no secrets in the repository.
