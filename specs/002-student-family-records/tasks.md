---

description: "Tasks for 002-student-family-records"
---

# Tasks: Student and Family Records

**Input**: Design documents from `/specs/002-student-family-records/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md)
- Feature 001 Phases 1–2, including the `schools.phone_region` column (001 T018) and the tasks named
  under Dependencies below, and the 009 components cited in [contracts/web-routes.md](contracts/web-routes.md)

**Tests**: Required. The constitution mandates tenant-isolation, access-matrix (including negative
cases), audit-entry and RTL tests for every feature touching school data. Each story lists its fixtures
(test inputs, not implementation) and then its tests first; the tests must fail before the
implementation makes them pass.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US5 from [spec.md](spec.md). Setup, Foundational and Polish tasks carry no story label.
- **Field citations**: "data-model.md `Entity.field`" points at the canonical definition of a constrained
  field. Constraints are not restated unless a task narrows them.
- **"001 T0nn"** and **"003 T0nn"** name tasks of [001 tasks.md](../001-school-workspace-access/tasks.md)
  and [003 tasks.md](../003-staff-groups-timetable/tasks.md); a bare "T0nn" is a task of this file.

## Path Conventions

Repository root as in [plan.md](plan.md) → Project Structure: `crates/`, `migrations/`, `locales/`,
`static/`, `tools/`, `tests/`, `android/`, `infra/`.

- Migration numbers are assigned at implementation: `migrations/NNNN_<name>.sql` takes the next free
  number after the last applied migration.
- The Android SDK is not available in every environment: Android tasks are written and reviewed
  as code, and their Gradle tests run where the SDK exists (quickstart V20).

---

## Phase 1: Setup (Shared Infrastructure)

- [x] T001 Verify the prerequisites of plan.md "002 needs → From 001" and record each as met or open in `specs/002-student-family-records/checklists/prerequisites.md`: the `schools.phone_region` column (001 T018), `persons.name_search` and its `pg_trgm` index (001 T019), `crates/db/src/persons.rs` and `audit_many` (001 T027), the `RelationshipProvider` trait with the plan's method names (001 T060), `app.begin_job` and `app.active_school_ids` (001 T023), the dispatch table in `crates/worker/src/schedule.rs` (001 T030), and, as an open item that does not block 002, the 009 `ui::file_picker` (plan "From 009"; the import page uses plain markup until it exists)
- [x] T002 [P] Create module files `crates/domain/src/students.rs`, `crates/domain/src/phone.rs`, `crates/domain/src/import.rs` and `crates/domain/src/ports.rs`, declared in `crates/domain/src/lib.rs`
- [x] T003 [P] Create module files `crates/db/src/students.rs`, `guardians.rs`, `links.rs`, `numbers.rs`, `status.rs`, `search.rs`, `imports.rs` and `crates/db/src/relationships/mod.rs`, declared in `crates/db/src/lib.rs` (001 T010 creates the crate)
- [x] T004 [P] Create router modules `crates/app/src/web/students/mod.rs` and `crates/app/src/api/students/mod.rs`, mount them in `crates/app/src/lib.rs`, and create the template directory `crates/app/templates/students/`
- [x] T005 [P] Create the architecture test crate `tests/arch/Cargo.toml` with `tests/arch/src/lib.rs` (a source scanner helper) and add it to the workspace `Cargo.toml`
- [x] T006 [P] Create the component stylesheets `static/css/components/students.css` (directory rows, record header, guardian rows, call sheet, verified chip) and `static/css/components/imports.css` (mapping table, preview rows), using only 009 tokens; `tools/tokens build` bundles them into the generated `static/css/components.css`, which is not edited by hand
- [X] T007 [P] Create the Android packages `android/app/src/main/java/com/manbitna/app/students/`, `guardians/`, `imports/` and `family/` with their navigation entries in `android/app/src/main/java/com/manbitna/app/students/StudentsNavGraph.kt`
- [ ] T008 (pending 001 T009: `spikes/worker-hyperdrive/` does not exist yet, and the measurements need a Cloudflare account) Extend the runtime spike `spikes/worker-hyperdrive/` (001 T009) with the two risks of plan.md Risks: one write to a scratch table carrying the `guardian_links` exclusion constraint (`btree_gist`, uuid plus daterange) through Hyperdrive, and a 50-row `unnest` insert plus a set-based update measured for CPU; record the outcome in `specs/002-student-family-records/checklists/spike.md`

---

## Phase 2: Foundational (Blocking Prerequisites)

**CRITICAL**: No user-story work starts before this phase is complete.

### Database

- [x] T009 Create the student tables in `migrations/NNNN_students_guardians.sql` (part 1: enums and students):
  - enums `sex_kind`, `student_status`, `guardian_relationship`, `contact_language` and `verification_document` per the data-model.md "Enumerations" table;
  - `students` with fields per data-model.md `Student.person_id`, `Student.school_number`, `Student.sex`, `Student.date_of_birth`, `Student.adult_learner`, `Student.status`, `Student.status_since`, `Student.created_by`, and its indexes `(school_id, status)` and `(school_id, date_of_birth)`;
  - `student_number_counters` per data-model.md `Student number counter.school_id`, `Student number counter.next_value`, and `app.next_school_number(school_id)` (one `INSERT … ON CONFLICT DO UPDATE … RETURNING`, skipping entered IDs; research R8);
  - RLS with `ENABLE` and `FORCE`, `UNIQUE (school_id, id)` (every table except `student_number_counters`) and composite foreign keys on every table (001 T017–T019 conventions).
- [x] T010 Create `guardians` and `contact_numbers` in `migrations/NNNN_students_guardians.sql` (part 2):
  - `guardians` per data-model.md `Guardian.person_id`, `Guardian.contact_language`, `Guardian.identity_verified_at`, `Guardian.identity_verified_by`, `Guardian.identity_verification_document`, `Guardian.created_by`, with the CHECK that the three verification columns are set together or not at all;
  - `contact_numbers` per data-model.md `Contact number.person_id`, `Contact number.number_e164`, `Contact number.starts_on`, `Contact number.ends_on`, `Contact number.ended_reason`, `Contact number.verified_at`, `Contact number.verified_by`, `Contact number.verification_document`, `Contact number.created_by`, with the `btree_gist` exclusion constraint (one current number per person), `CHECK (ends_on IS NULL OR ends_on >= starts_on)` (a number corrected on the day it was entered is closed as an empty period, data-model.md Conventions), a CHECK that `ended_reason` is present when `ends_on` is, and the index `(school_id, number_e164)`. This migration does not touch `schools`: `schools.phone_region` is created by 001 T018 (plan "002 needs" item 1).
- [x] T011 Create `guardian_links` in `migrations/NNNN_students_guardians.sql` (part 3) per data-model.md `Guardian link.guardian_id`, `Guardian link.student_id`, `Guardian link.relationship`, `Guardian link.priority`, `Guardian link.receives_attendance`, `Guardian link.can_see_charges`, `Guardian link.is_payer`, `Guardian link.starts_on`, `Guardian link.ends_on`, `Guardian link.reason`, `Guardian link.ended_reason`, `Guardian link.verified_at`, `Guardian link.verified_by`, `Guardian link.verification_document`, `Guardian link.created_by`, `Guardian link.ended_by`:
  - the exclusion constraint on `(school_id, guardian_id, student_id, daterange(starts_on, ends_on))` and `CHECK (ends_on IS NULL OR ends_on >= starts_on)`, so a period replaced on the day it began is kept as an empty period (data-model.md Conventions);
  - the deferred constraint trigger that accepts `relationship = 'self'` only when the guardian's person is the student's person (research R12);
  - indexes `(school_id, student_id, starts_on)` and `(school_id, guardian_id)`.
- [x] T012 Create `student_status_changes` and `duplicate_candidates` in `migrations/NNNN_students_guardians.sql` (part 4):
  - `student_status_changes` per data-model.md `Student status change.student_id`, `Student status change.from_status`, `Student status change.to_status`, `Student status change.effective_on`, `Student status change.reason`, `Student status change.changed_by`, with the append-only trigger of 001 T022 and the view `student_enrolment_periods` (research R9);
  - `duplicate_candidates` per data-model.md `Duplicate candidate.student_a_id`, `Duplicate candidate.student_b_id`, `Duplicate candidate.basis`, `Duplicate candidate.detected_via`, `Duplicate candidate.status`, `Duplicate candidate.reason`, `Duplicate candidate.resolved_by`, `Duplicate candidate.resolved_at`, with `CHECK (student_a_id < student_b_id)` and the unique pair.
- [x] T013 Create the access functions in `migrations/NNNN_students_guardians.sql` (part 5): `app.guardian_student_ids(person_id, on_date)` (stable, security invoker), the **stub** `app.student_ids_in_reach(membership_id, on_date)` returning no rows for teachers (003 replaces it), and `app.reveal_contact_number(person_id, on_date)` returning a row only for a holder of an active `contact_visibility` grant (found from `app.current_person_id()` and `app.current_permissions()`, the unforgeable request context of 001 T090; no setting is read) or the person themselves (data-model.md "Database functions")

### Crates and ports

- [x] T014 [P] Implement `crates/domain/src/phone.rs`: normalisation to E.164 (`+CC`, `00CC`, a single leading `0` plus the school's calling code from the region table keyed by `schools.phone_region`; 8–15 digits in all, country code included, matching the `number_e164` CHECK; Arabic-Indic and Western digits via `crates/arabic/src/digits.rs`), display formatting by region for use in an LTR isolate, and last-four masking for audit, all for data-model.md `Contact number.number_e164`; a region missing from the table accepts only `+CC` and `00CC` numbers (001 validates the region as two capital letters only); unit tests for `DZ`, one other region and an unlisted region (research R3). Shared with 003's staff numbers
- [x] T015 [P] Declare the ports in `crates/domain/src/ports.rs`, the one file for ports that cross features (003 adds `RegisterMarksPort` to it and does not recreate it): `EnrolmentPort::list_for_student(student_id) -> Vec<EnrolmentSummary>` (`EnrolmentSummary` declared beside the trait: `id`, `group_id`, `group_label`, `programme_name`, `starts_on`, `ends_on`, `ended_reason`) and `EnrolmentPort::end_enrolments_for_student(student_id, effective_on, reason)`, with a no-op implementation `NoEnrolments` injected in `crates/app/src/lib.rs` until 003 replaces it (plan "Ports 002 calls"; 002 never writes `group_enrolments`)
- [x] T016 [P] Add the 002 actions to `crates/domain/src/policy.rs` (data-model.md "Access rules"): search and list students, student fields by tier (identity, birth and sex, link flags, contact), call, enrol and edit, number change and verification, import, duplicates, guardian search; with a table-driven unit test over every row and role of the matrix, including the teacher "contact needs reach" rule and the finance officer's `tuition` conditions
- [x] T017 [P] Add the 002 audit actions of data-model.md "Audit actions" to `crates/db/src/audit.rs` (`student.*`, `guardian.*`, `guardian_link.*`, `contact_number.*`, `duplicate.resolved`, `import.*`) with redaction helpers that write numbers as `…1234` and emails as `…@domain` and reject a clear number or email in `changes`; unit tests
- [x] T018 Implement the guardian and student methods of `RelationshipProvider` in `crates/db/src/relationships/family.rs` (declared by 001 T060, plan "002 provides"): `guardian_can_view_child`, `guardian_can_see_charges` (payer or `Guardian link.can_see_charges`), `guardian_receives_attendance` (`Guardian link.receives_attendance`), `student_owns_record`; and the db-layer queries `guardian_children(person_id, on)`, `guardians_of(student_id, on)` (priority order, contact only with `contact_visibility`) and `payers_of(student_id, on)` (`Guardian link.is_payer`). Every query evaluates "current on D" as `starts_on <= D AND (ends_on IS NULL OR D < ends_on)` inside the reading SQL with the school-local date as a parameter; a shared surname, address or phone grants nothing. Re-export `family::*` from `crates/db/src/relationships/mod.rs`, so that 003 and 004 call `db::relationships::guardians_of` and `guardian_children`. Wire it in place of `DenyAll` in `crates/app/src/lib.rs`
- [x] T019 [P] Implement the base of `crates/db/src/numbers.rs`: `reveal_number(person_id, on)` calling `app.reveal_contact_number`, and `change_number(person_id, number, reason)` ending the current row and inserting an unverified one in one transaction (data-model.md `Contact number.ends_on`, `Contact number.ended_reason`, `Contact number.starts_on`), shared with 003's staff numbers
- [x] T020 Add the shared vocabulary to `locales/ar.ftl` (source), `locales/fr.ftl` and `locales/en.ftl`: student statuses (data-model.md `Student.status`), relationship words gendered from the student's sex (data-model.md `Guardian link.relationship`, e.g. «الأم»), sex and contact-language labels (data-model.md `Student.sex`, `Guardian.contact_language`), document kinds (data-model.md `Guardian.identity_verification_document`), the verified and «غير موثّق» chips, and the titles of the problem codes listed in `contracts/openapi.yaml`; re-run `cargo run -p i18n-export` to regenerate `android/app/src/main/res/values-ar/strings.xml`
- [X] T021 [P] Add 002's `contracts/openapi.yaml` to the Android API client generation in `android/api/build.gradle.kts` (001 T048) and regenerate

### Access test harness

- [x] T022 [P] Tenant isolation for the new tables in `tests/access/tests/students_isolation.rs` (extends 001 T033): every 002 tenant table returns nothing of the other school, including the same phone number registered in both fixture schools (constitution II; the import tables are added by T077)
- [x] T023 [P] Unset-context suite `tests/access/tests/students_no_context.rs` (extends 001 T034): with no request context (no entry function called), every 002 tenant table returns zero rows and `app.reveal_contact_number` returns none
- [x] T024 [P] Schema constraint tests `tests/access/tests/students_constraints.rs`:
  - overlapping link periods and overlapping number rows are rejected (data-model.md `Guardian link.starts_on`, `Guardian link.ends_on`, `Contact number.starts_on`, `Contact number.ends_on`);
  - an `ends_on` before `starts_on` is rejected, while `ends_on = starts_on` is accepted as an empty period that is never current and overlaps nothing (data-model.md Conventions);
  - the `self` relationship needs the guardian's person to be the student's person (data-model.md `Guardian link.relationship`);
  - the three verification columns are set together (data-model.md `Guardian.identity_verified_at`, `Guardian.identity_verified_by`, `Guardian.identity_verification_document`);
  - a number that is not E.164 is rejected (data-model.md `Contact number.number_e164`);
  - `UPDATE` and `DELETE` on `student_status_changes` fail (data-model.md `Student status change.reason`);
  - a pair with `student_a_id` not smaller than `student_b_id` is rejected (data-model.md `Duplicate candidate.student_a_id`, `Duplicate candidate.student_b_id`);
  - `Student.school_number` is unique per school and accepts only its pattern (data-model.md `Student.school_number`).
- [x] T025 [P] Function tests `tests/access/tests/students_functions.rs`: `app.next_school_number` is atomic under two concurrent callers and skips an entered ID (data-model.md `Student number counter.next_value`); `app.reveal_contact_number` returns no row without `contact_visibility`; `app.guardian_student_ids` follows the half-open predicate on the boundary day
- [x] T026 [P] Test-only fake reach for the teacher cases, in `tests/access/src/fake_reach.rs` (extends the 001 harness, 001 T032): `with_fake_reach(membership_id, student_ids)` replaces `app.student_ids_in_reach` for one test, inside that test's rolled-back transaction, so that a teacher "in reach" can be tested before 003 supplies teaching-assignment reach. It is never part of a migration or of shipped code, and it refuses to install itself once 003's `group_enrolments` table exists: the same assertions then run against 003's real reach and fixtures. Used by T048, T049, T050 and T091 for every teacher-in-reach case

**Checkpoint**: migrations apply cleanly, the isolation and constraint suites are green, and the
relationship queries answer from the school-local date.

---

## Phase 3: User Story 1 - Enrol a student with their guardians (Priority: P1) 🎯 MVP

**Goal**: The administrator creates a student with one or more guardians (new or existing), flags,
priority, a registered number and the desk verification, on web and Android; the record shows what
was entered, in priority order.

**Independent Test**: quickstart V1, V2, V3, V4, V18 (enrolment side) and V5's display of priority.

### Fixtures for User Story 1

- [x] T027 [US1] Extend `tools/seed/src/students.rs` (wired in `tools/seed/src/main.rs`) with the first 002 fixtures of quickstart "Fixture additions", all fictional: the Benali family (فاطمة, كريم, أمين, ليلى; payers as listed), Amina's daughter سلمى, the adult learner عمر, the two students `نور الدين` with the same date of birth, the 20-name SC-003 sample (including `مُحَمَّد أَمِين`, `إيمان` and one with Latin spelling `Mohamed`), and the six filler students `طالب ٠١…٠٦` so that Sidr has 32 active students (2 Benali children, سلمى, عمر, the two `نور الدين`, the 20 sample names, 6 fillers); the two `نور الدين` are left unreviewed, which makes them the pair the review page of T113 lists; مدرسة النور gets at least 12 active students with Arabic-Indic digits, one guardian number equal to a Sidr guardian's number, and an administrator without `contact_visibility`, while Sidr's desk administrator holds it (research R15)

### Tests for User Story 1 ⚠️

- [x] T028 [P] [US1] Access tests `tests/access/tests/students_enrol.rs`:
  - siblings sharing one mother, with the father payer for one child only, are stored exactly as entered (V1; data-model.md `Guardian link.is_payer`, `Guardian link.receives_attendance`, `Guardian link.can_see_charges`, `Guardian link.relationship`, `Guardian link.priority`);
  - a name with diacritics is stored and returned unchanged, and a Latin-only name is accepted (V2, FR-003);
  - the school ID is generated when empty, Arabic-Indic digits are stored as Western, and a taken ID answers `school_number_taken` (data-model.md `Student.school_number`);
  - activating a non-adult student without a guardian answers `guardian_required`, while an adult learner is accepted and gets a `self` guardian who is also payer (V4; data-model.md `Student.adult_learner`, `Guardian link.relationship`);
  - date of birth outside the allowed range is an error and an implausible age is only a warning (data-model.md `Student.date_of_birth`);
  - a number already on another guardian answers 409 `phone_in_use` and is saved only after `confirmations.shared_phone`, each guardian keeping separate links (V3; data-model.md `Contact number.number_e164`);
  - enrolling a **third** `نور الدين` with the seeded date of birth answers 409 `possible_duplicate` listing both seeded students and writes nothing on the first submit; confirming `distinct_from` stores a `distinct` pair per match with the fixed reason `confirmed_distinct_at_enrolment` and `detected_via = enrolment` (V18; data-model.md `Duplicate candidate.status`, `Duplicate candidate.detected_via`, `Duplicate candidate.reason`);
  - a guardian email already used by another person of the school is not stored and the response carries the warning `email_in_use` (research R1);
  - a verified-at-the-desk guardian stores who, when and the document kind, and no field accepts a document number (data-model.md `Guardian.identity_verified_by`, `Guardian.identity_verification_document`, `Guardian link.verified_by`).
- [x] T029 [P] [US1] Audit tests `tests/access/tests/students_enrol_audit.rs`: enrolment writes `student.created`, `guardian.created`, `guardian_link.created`, `contact_number.added`, `guardian.verified` (document kind in `changes`) and `duplicate.resolved`, each with actor and time in the same transaction as the change, and none holds a number or an email in clear text (V19)
- [x] T030 [P] [US1] Write-access matrix `tests/access/tests/students_write_matrix.rs`: director and administrator may enrol and edit; finance officer, teacher, guardian and student are refused (403); entering a number needs `contact_visibility` (an administrator without it can enrol names and links and verify identity and links, but the number step is refused); another school's ids answer 404 (data-model.md "Access rules")
- [x] T031 [P] [US1] Architecture test `tests/arch/tests/sex_usage.rs` (FR-002, research R13): fails if SQL or Rust outside the `i18n` gender arguments, the 003 group filter and the student form reads `students.sex`
- [x] T032 [P] [US1] Playwright `tests/e2e/students/enrol.spec.ts`: the enrolment form in Sidr and Nour (digits, RTL, single column on a phone), diacritics survive a round trip, the conflict banner and its confirmation checkbox, and the no-JavaScript submit works; RTL screenshots of the form and the record (V1–V4, V18)
- [X] T033 [P] [US1] Android unit tests `android/app/src/test/java/com/manbitna/app/students/EnrolStudentViewModelTest.kt` (409 `needs` handling, `confirmations` resend, validation messages)

### Implementation for User Story 1

- [x] T034 [US1] Domain rules in `crates/domain/src/students.rs`: name rule (at least one of Arabic or Latin, stored as entered; `Student.person_id` via `persons`), school-ID pattern and digit folding (data-model.md `Student.school_number`), date-of-birth range and age warning (data-model.md `Student.date_of_birth`), sex required (data-model.md `Student.sex`), the status state diagram and `status_since` (data-model.md `Student.status`, `Student.status_since`, `Student status change.from_status`, `Student status change.to_status`, `Student status change.effective_on`), the guardian-required rule with `leave_without_guardian` (data-model.md `Student.adult_learner`), the link period operations add, change, end and reorder with the half-open rules, the empty same-day period (a period replaced on the day it began, or a pending future period replaced before it starts) and priority renumbering (data-model.md `Guardian link.priority`, `Guardian link.starts_on`, `Guardian link.ends_on`, `Guardian link.reason`, `Guardian link.ended_reason`), the `self` rule, and the duplicate keys; unit tests for every branch (research R2, R7, R9)
- [x] T035 [US1] Implement `crates/db/src/students.rs` and `crates/db/src/guardians.rs`: create a student with guardians in one CTE statement (persons through `db::persons`, student, guardians, `contact_numbers`, links, first `student_status_changes` row with reason `enrolment`), the pre-check for duplicates and shared phones, writing `duplicate_candidates` on confirmation with the fixed reason `confirmed_distinct_at_enrolment`, the `email_in_use` warning, the adult learner's own guardian and `self` link (research R12), the student record query (record, links and numbers in one statement), and `guardian_candidates` (existing guardians and people, such as a teacher; research R1). Cites data-model.md `Guardian.person_id`, `Guardian.contact_language`, `Guardian.created_by`, `Student.created_by`, `Contact number.person_id`, `Contact number.created_by`, `Guardian link.guardian_id`, `Guardian link.student_id`, `Guardian link.created_by`, `Student status change.student_id`, `Student status change.reason`, `Student status change.changed_by`, `Duplicate candidate.basis`, `Duplicate candidate.resolved_by`, `Duplicate candidate.resolved_at`
- [x] T036 [US1] Implement `add` in `crates/db/src/links.rs` (a new period for an existing student, `starts_on` today or earlier only for the first period; data-model.md `Guardian link.starts_on`, `Guardian link.verified_at`, `Guardian link.verification_document`) and map the exclusion-constraint error to problem `link_overlap`
- [x] T037 [US1] Implement `crates/db/src/status.rs`: `change_status` for every arrow of the state diagram, writing the append-only row and updating `students.status` and `status_since` in one transaction, answering `invalid_status_transition`, `status_date_invalid` and `guardian_required` (the endpoint and its screens belong to T110)
- [x] T038 [US1] Web enrolment in `crates/app/src/web/students/enrol.rs` with `crates/app/templates/students/new.html` and `_guardian_fields.html`: `GET`/`POST /s/{slug}/{role}/students` and `GET …/students/new`, with «ابحث قبل الإضافة» first, new or existing guardians, the three flags (receives-attendance on by default), the verification box with the document kind, and the 409 banner (009 #33) with the extra checkbox (009 #10); errors per field (009 #40); phone fields accept Arabic-Indic digits and render numbers in `<bdi dir="ltr">`
- [x] T039 [US1] Student record page in `crates/app/src/web/students/record.rs` with `crates/app/templates/students/record.html`, `_tab_overview.html` and `_tab_guardians.html`: header (009 #21), tabs (009 #18) **نظرة عامة** and **أولياء الأمور** in priority order with the flags for the office (the contact fields and the call action are added by T058), `GET …/students/{studentId}` with `?tab=` through htmx
- [x] T040 [US1] Edit identity fields (`GET`/`POST …/students/{studentId}/edit`) in `crates/app/src/web/students/record.rs` with `crates/app/templates/students/edit.html`; the reason box appears when a field other than a name changes (data-model.md "Audit actions" `student.updated`)
- [x] T041 [US1] Add-guardian sheet (`GET …/students/{studentId}/guardians/add`, `POST …/students/{studentId}/guardians`, fragment `GET …/guardians/add?q=`) in `crates/app/src/web/students/links.rs` with `crates/app/templates/students/_add_guardian_sheet.html`, including «هل هي نفس الشخص؟» for a person who is a teacher
- [x] T042 [US1] API operations `POST /students`, `GET /students/{studentId}`, `PATCH /students/{studentId}`, `GET /students/{studentId}/guardians`, `POST /students/{studentId}/guardians` and `GET /guardian-candidates` in `crates/app/src/api/students/students.rs` and `crates/app/src/api/students/links.rs`, with the `409` `needs` and `matches` shape and the `confirmations` fields of contracts/openapi.yaml; the web and API handlers call the same `db` functions
- [x] T043 [US1] Audit calls for every write of this story through `crates/db/src/audit.rs`, with the redacted `changes`, making T029 pass
- [x] T044 [US1] Fluent strings `students-*` and `guardians-*` for enrolment, the record, conflicts and confirmations in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `cargo run -p i18n-export`
- [X] T045 [US1] Android enrolment screen `android/app/src/main/java/com/manbitna/app/students/EnrolStudentScreen.kt` (search before add, guardian sections, flags, verification, conflict confirmation) and the add-guardian sheet `android/app/src/main/java/com/manbitna/app/guardians/AddGuardianSheet.kt`
- [X] T046 [US1] Android student record `android/app/src/main/java/com/manbitna/app/students/StudentRecordScreen.kt` (overview and guardians tabs) and `android/app/src/main/java/com/manbitna/app/students/EditStudentScreen.kt`

**Checkpoint**: an administrator enrols siblings with the right guardians and flags on either client (MVP).

---

## Phase 4: User Story 2 - Find a student and reach the right guardian (Priority: P1)

**Goal**: Search by Arabic name, Latin spelling, school ID or guardian phone within the searcher's
reach; open the record; two taps to a call with the guardian's name and relationship shown first; no
contact data without the permission; families see only their own children.

**Independent Test**: quickstart V6, V7, V8, V9, V17.

### Fixtures for User Story 2

- [x] T047 [US2] Extend `tools/seed/src/students.rs` with the SC-003 sample (20 names with diacritics and the `أ/إ/آ/ا`, `ة/ه`, `ى/ي` variants, a Latin spelling such as `Mohamed`), the two unrelated guardians who share one family number, 003's second teacher (not Amina, a session at 08:00) without `contact_visibility`, and the Nour guardian whose number equals a Sidr guardian's (quickstart "Fixture additions")

### Tests for User Story 2 ⚠️

- [x] T048 [P] [US2] Search tests `tests/access/tests/students_search.rs` (V6, V17):
  - the 20-name sample is found without diacritics on the first page, with the letter variants, by Latin spelling, by school ID, by guardian name and by the last four or more digits of a number (SC-003; data-model.md `Student.school_number`, `Contact number.number_e164`);
  - each hit carries `matched_via`, and guardian numbers are searched only for a caller holding `contact_visibility`;
  - a teacher finds only students in reach (supplied by the test-only fake reach of T026 until 003 exists) and a guardian never reaches the endpoint;
  - cursor paging is stable over the three sort keys, page size 25 and at most 100;
  - nothing from the other school matches, even for a number shared across schools;
  - archived students are absent by default (data-model.md `Student.status`).
- [x] T049 [P] [US2] Read-access matrix `tests/access/tests/students_read_matrix.rs` (V8): every row of data-model.md "Access rules" for the six roles, including field tiers (date of birth and sex absent for teacher and finance officer; link flags absent for teacher), the `contact` key absent and never `null` without the grant, a teacher with the grant but no reach seeing nothing (reach from the fake of T026 until 003 exists), 404 for another school and 403 for a same-school id outside reach, the per-role boundaries of FR-020, no number or email anywhere in the HTML or JSON for a caller without the grant, and no audit event written by any read (research R6)
- [x] T050 [P] [US2] Family and negative-case suite `tests/access/tests/students_family_isolation.rs` (V9, SC-005, FR-020; constitution III; teacher reach through the fake of T026 until 003 exists): unrelated child, sibling under another payer (كريم refused ليلى), link ended yesterday, link not yet started, shared surname or phone granting nothing, guardian seeing a co-guardian, the other school, Amina in her teacher context (no reach to سلمى) and her guardian context (only سلمى), `guardian_can_see_charges` false for فاطمة on أمين, and a withdrawn child shown with history only
- [x] T051 [P] [US2] Test `tests/access/tests/students_people_email.rs` that 001's `GET /admin/people` omits `email` for guardian persons unless the viewer holds `contact_visibility` (plan "002 needs" item 4; data-model.md `Guardian.person_id`)
- [x] T052 [P] [US2] Playwright `tests/e2e/students/directory.spec.ts`: search as you type, the status and attention filters, rows below 600 px, the empty state, and RTL screenshots of the directory and the record in both fixture schools (V6, V17)
- [x] T053 [P] [US2] Playwright `tests/e2e/students/call-sheet.spec.ts`: from the record, two taps reach the call sheet and the `tel:+E164` link; the name and relationship appear before dialling; the no-JavaScript `:target` fallback works; the unverified chip shows; an administrator without `contact_visibility` gets no markup for the action (V7, SC-004)
- [X] T054 [P] [US2] Android tests `android/app/src/test/java/com/manbitna/app/students/StudentDirectoryViewModelTest.kt` and Compose test `android/app/src/androidTest/java/com/manbitna/app/students/CallSheetTest.kt` (the dial intent is `ACTION_DIAL`, with no `CALL_PHONE` permission)

### Implementation for User Story 2

- [x] T055 [US2] Implement `crates/db/src/search.rs`: one statement matching students and their linked guardians' names and numbers with `matched_via`, the prefix-first ordering and the cursor, the attention flags (`no_guardian`, `no_phone`, `unverified_phone`, `unverified_link`, `no_payer`; the five values of `Attention`), restriction to reach through `app.student_ids_in_reach` for teachers, and `GET /guardians`-style guardian-first search (research R5)
- [x] T056 [US2] Extend the record query in `crates/db/src/students.rs` to return the `contact` object only through `app.reveal_contact_number` and the caller's grant and reach, and the tiered fields of the access matrix (data-model.md `Student.date_of_birth`, `Student.sex`)
- [x] T057 [US2] Directory in `crates/app/src/web/students/directory.rs` with `crates/app/templates/students/index.html` and `_rows.html`: `GET …/students?q=&status=&attention=&cursor=` as a plain GET form enhanced with `hx-trigger="input changed delay:250ms"`, the status segmented filter (009 #13), the attention filter for the office, rows with the primary guardian and «عبر: الأم فاطمة», rows (009 #22) below 600 px
- [x] T058 [US2] Call sheet partial `crates/app/templates/students/_call_sheet.html` (a `<dialog class="sheet">`, 009 #36; name and relationship, number in `<bdi dir="ltr">`, verified chip, one `<a href="tel:+E164">` button, to which the including template can add attributes such as 004's `data-attempt`) and its wiring into `_tab_guardians.html`; contact markup is not emitted without the grant; styles in `static/css/components/students.css`. Reused by 004
- [x] T059 [US2] Guardian search page `GET …/guardians` in `crates/app/src/web/students/guardians.rs` with `crates/app/templates/students/guardians_index.html` (name; number with `contact_visibility`; number of children)
- [x] T060 [US2] Family and student views: the profile partial of 001's `GET /s/{slug}/guardian/child/{studentId}` (001 owns the route and its handler; 002 supplies `_child_profile.html` and the refusal and «غير مسجّل» chip logic, with history only for a withdrawn child), the child chooser data from `guardian_children` (with status), and `GET /s/{slug}/student/profile` (no guardian information) in `crates/app/src/web/family.rs` (001 T060) with `crates/app/templates/students/_child_profile.html`
- [x] T061 [US2] Fill 001's `enrolment_queue` home section for administrator and director (applicants and students needing attention, 20 at most) and the guardian home's `children` section in `crates/app/templates/homes/administrator.html`, `director.html` and `guardian.html`, from `crates/db/src/search.rs` (queue) and `guardian_children` of T018 (children)
- [x] T062 [US2] Make 001's `GET /admin/people` omit `email` for guardian persons unless the viewer holds `contact_visibility`, in `crates/app/src/api/admin/people.rs`, `crates/app/src/web/admin/people.rs` and `crates/app/templates/admin/people.html` (FR-012), making T051 pass
- [x] T063 [US2] API operations `GET /students`, `GET /guardians`, `GET /children/{studentId}` and `GET /me/student` in `crates/app/src/api/students/students.rs`, `crates/app/src/api/students/guardians.rs` and `crates/app/src/api/family.rs`; the contact data of the record is the call action's input; fill `ChildSummary.status` and `ChildSummary.is_payer`, which 001's contract already declares (plan "002 needs" item 6; 002 edits no file of 001)
- [x] T064 [US2] Fluent strings for search, attention filters, the call sheet, family views and the queue in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `cargo run -p i18n-export`
- [X] T065 [US2] Android directory `android/app/src/main/java/com/manbitna/app/students/StudentDirectoryScreen.kt` and call sheet `android/app/src/main/java/com/manbitna/app/students/CallSheet.kt` using `ACTION_DIAL`, with the shared composable `android/app/src/main/java/com/manbitna/app/ui/MbCallSheet.kt` for reuse by 004 (it takes an `onBeforeDial` callback, so 004 can log the attempt before the dialler opens)
- [X] T066 [US2] Android guardian list `android/app/src/main/java/com/manbitna/app/guardians/GuardianListScreen.kt`
- [X] T067 [US2] Android family views `android/app/src/main/java/com/manbitna/app/family/ChildProfileScreen.kt` (child profile and the student's own profile), the 001 child chooser fed by `guardian_children` in `android/app/src/main/java/com/manbitna/app/home/family/`, and the office home sections in `android/app/src/main/java/com/manbitna/app/home/`

**Checkpoint**: the office finds a child by any spelling and calls the right guardian in two taps;
no family sees another family's names or numbers.

---

## Phase 5: User Story 3 - Import an existing roster from a spreadsheet (Priority: P2)

**Goal**: Upload, map, preview, review flagged rows and confirm a CSV or XLSX roster; nothing is created
before confirmation; every import is recorded; no request exceeds the CPU budget.

**Independent Test**: quickstart V10, V11, V12 and V20 (import part).

### Fixtures for User Story 3

- [x] T068 [US3] Create the import fixtures in `tools/seed/fixtures/`: `roster-sample.csv` (12 rows: one duplicate student, one guardian shared by two rows, one invalid date, one ambiguous date), `roster-sample-semicolon.csv`, `roster-sample-windows-1256.csv`, `roster-sample.xlsx`, and `roster-sample.canonical.json` (the canonical rows both parsers must yield; research R10, R15)

### Tests for User Story 3 ⚠️

- [x] T069 [P] [US3] Access tests `tests/access/tests/students_import.rs` (V10–V12):
  - the preview flags both duplicate rows, proposes linking the shared guardian once, marks the invalid date as an error and the ambiguous date as needing review, and creates nothing (data-model.md `Import row.status`, `Import row.issues`, `Import row.proposal`, `Import row.student_dob`, `Import row.guardian_phones`, `Import row.student_name_key`);
  - cancelling at the preview leaves no student or guardian and erases the payload and every derived key: `input`, `student_name_key`, `guardian_name_keys`, `student_dob` and `guardian_phones` are NULL or empty (data-model.md `Import batch.status`, `Import row.input`, `Import row.student_name_key`, `Import row.guardian_name_keys`, `Import row.student_dob`, `Import row.guardian_phones`, `Import batch.payload_purged_at`);
  - a created student is `enrolled` from `enrolled_on` (blank means today, a future date is `enrolled_on_invalid`) with the reason `import`; a row marked adult learner gets the learner's own guardian and `self` link and needs no guardian slot; any other row without a guardian is `no_guardian`; an email already used by another person is the warning `email_in_use`; a flagged `possible_duplicate` row created by decision stores a `distinct` pair with `detected_via = import`;
  - confirmation is refused with `import_unresolved` while a flagged row has no decision, and errors need `skip_errors` (data-model.md `Import row.decision`, `Import batch.skip_errors`);
  - re-running an apply chunk creates nothing twice and a batch left `applying` resumes from another session (data-model.md `Import row.outcome`, `Import row.applied_at`, `Import row.student_id`);
  - the counts, actor, dates and file name are recorded (data-model.md `Import batch.file_name`, `Import batch.source_format`, `Import batch.date_format`, `Import batch.students_created`, `Import batch.guardians_created`, `Import batch.guardians_linked`, `Import batch.links_created`, `Import batch.rows_skipped`, `Import batch.rows_failed`, `Import batch.confirmed_by`, `Import batch.confirmed_at`, `Import batch.completed_at`);
  - a second open batch is refused with `import_open_exists`, and more than 2,000 rows with `import_too_large` (data-model.md `Import batch.rows_expected`);
  - a guardian links by phone only when the names are compatible, a shared phone alone never links, and matching never crosses schools;
  - without `contact_visibility` the phone column is ignored and nothing of it is stored; finance officer and teacher are refused.
- [x] T070 [P] [US3] Audit tests `tests/access/tests/students_import_audit.rs`: `import.started`, `import.confirmed`, `import.completed` and `import.cancelled` carry counts in `changes`; records created by an import also get `student.created` and `guardian.created` carrying the `import_batch_id`; no number or email in clear text (V19)
- [x] T071 [P] [US3] Test `tests/access/tests/students_import_purge.rs`: `app.purge_stale_imports()` cancels batches unconfirmed for 7 days, erases `input`, the name keys, `student_dob` and `guardian_phones` of ended batches, handles at most 50 batches per call, touches only the school entered through `app.begin_job`, and the job `import_purge` is present in the dispatch table of `crates/worker/src/schedule.rs` and runs in the 02:00 UTC tick (research R10)
- [X] T072 [P] [US3] Parser parity tests: Playwright `tests/e2e/students/import-parser.spec.ts` feeds every file of `tools/seed/fixtures/roster-sample*` through `static/js/import.js` and compares with `roster-sample.canonical.json`; Android `android/app/src/test/java/com/manbitna/app/imports/CanonicalRowsParityTest.kt` does the same for `CsvReader` and `XlsxReader` (research R15)
- [x] T073 [P] [US3] Playwright `tests/e2e/students/import.spec.ts`: mapping with header suggestions, preview filters, decisions, the confirm dialog with counts, closing the tab halfway and resuming, and RTL screenshots of the import preview in both fixture schools (V10–V12, V22)
- [X] T074 [P] [US3] Android unit tests `android/app/src/test/java/com/manbitna/app/imports/ImportWizardViewModelTest.kt` (chunking in 50 rows, resume, mapping suggestions)

### Implementation for User Story 3

- [x] T075 [US3] Create `migrations/NNNN_student_imports.sql` (part 1: enums and tables): enums `import_status`, `import_source`, `import_date_format`, `import_row_status`, `import_decision`, `import_outcome`; `import_batches` per data-model.md `Import batch.file_name`, `Import batch.source_format`, `Import batch.date_format`, `Import batch.rows_expected`, `Import batch.status`, `Import batch.skip_errors`, `Import batch.rows_ready`, `Import batch.rows_needs_review`, `Import batch.rows_error`, `Import batch.students_created`, `Import batch.guardians_created`, `Import batch.guardians_linked`, `Import batch.links_created`, `Import batch.rows_skipped`, `Import batch.rows_failed`, `Import batch.created_by`, `Import batch.confirmed_by`, `Import batch.confirmed_at`, `Import batch.completed_at`, `Import batch.payload_purged_at`, with the partial unique index allowing one open batch per school; `import_rows` per data-model.md `Import row.batch_id`, `Import row.row_no`, `Import row.chunk_index`, `Import row.input`, `Import row.student_name_key`, `Import row.guardian_name_keys`, `Import row.student_dob`, `Import row.guardian_phones`, `Import row.status`, `Import row.issues`, `Import row.proposal`, `Import row.decision`, `Import row.outcome`, `Import row.student_id`, `Import row.applied_at`; RLS, `FORCE` and composite keys as in T009
- [x] T076 [US3] Add to the same migration file (part 2) the set-based functions `app.analyse_import(batch_id)` (matches students per research R7, guardians by number with the name-compatibility rule, duplicates inside the file; writes `status`, `issues` and `proposal` with the issue codes of data-model.md `Import row.issues`), `app.apply_import_chunk(batch_id, limit)` (`FOR UPDATE SKIP LOCKED`, `gen_random_uuid()`, audit events written set-based in the same statement, counts returned; creates students as `enrolled` with the reason `import`, guardians with `persons.name_search` taken from `Import row.guardian_name_keys`, the learner's own guardian and `self` link for an adult-learner row, and a `distinct` pair for a flagged duplicate created by decision; data-model.md `Import row.outcome`) and the security-definer `app.purge_stale_imports()` (entered through `app.begin_job`; 7-day cancel, `input`, the name keys, `student_dob` and `guardian_phones` erased, at most 50 batches)
- [x] T077 [US3] Add the import tables to the isolation and no-context suites `tests/access/tests/students_isolation.rs` and `tests/access/tests/students_no_context.rs`, including that staged payload of one school is invisible to the other
- [x] T078 [P] [US3] Implement `crates/domain/src/import.rs`: canonical row validation (`{student, guardians ≤ 3}` as text), date parsing for the formats of data-model.md `Import batch.date_format` (`auto` refuses ambiguous dates and flags `dob_serial` for numeric cells), sex and relationship parsing, Arabic-Indic digits, E.164 numbers through `crates/domain/src/phone.rs`, the name keys, for the student and for each guardian slot (data-model.md `Import row.student_name_key`, `Import row.guardian_name_keys`), `enrolled_on` parsing and the issue codes with severities, including `enrolled_on_invalid` and `email_in_use`; unit tests
- [x] T079 [US3] Implement `crates/db/src/imports.rs`: create a batch (one open per school), idempotent chunk upload as one `unnest` statement replacing rows with the same `row_no`, analyse, rows with filter and cursor, decisions, confirm (refusal rules), apply chunk, cancel (erasing `input` in the same transaction) and history
- [x] T080 [US3] API operations `GET`/`POST /student-imports`, `GET /student-imports/{batchId}`, `PUT …/chunks/{chunkIndex}`, `POST …/analyse`, `GET …/rows`, `POST …/decisions`, `POST …/confirm`, `POST …/apply`, `POST …/cancel` in `crates/app/src/api/students/imports.rs`, validating and normalising each row in Rust and never parsing a file
- [x] T081 [US3] Browser island `static/js/import.js` (at most 6 KB compressed): reads the file locally, CSV in UTF-8 with BOM or Windows-1256, delimiter detection, XLSX first sheet through `DecompressionStream`, header-synonym suggestions in Arabic, French and English confirmed by the user, mapping remembered in `localStorage` as a convenience only, 50-row chunk upload and the apply loop
- [x] T082 [US3] Web import pages in `crates/app/src/web/students/import.rs` with `crates/app/templates/students/import_index.html`, `import_batch.html` and `_import_rows.html`: history of batches, the file picker as plain markup, a `<label>` with `<input type="file" accept=".csv,.xlsx">` styled with 009 tokens (009's component contract has no `ui::file_picker`; swap to it when 009 adds it, and list it as a need from 009), the mapping step (009 #8, #13), the preview (009 #31, rows below 600 px) with decision selectors, the confirm dialog (009 #35), the progress and «متابعة», and the island JSON endpoints `POST …/students/import/batches`, `PUT …/chunks/{n}`, `POST …/analyse`, `POST …/apply`
- [x] T083 [US3] Register the daily job `import_purge` in the dispatch table of `crates/worker/src/schedule.rs` (02:00 UTC tick of the single `*/10 * * * *` trigger), listing schools with `app.active_school_ids()` and entering each through `app.begin_job`
- [x] T084 [US3] Confirm that 002 adds no cron trigger and no queue: check `infra/modules/cloudflare/` and the rendered `wrangler.jsonc` (`tools/deploy/render-wrangler.sh`) still hold only the `*/10 * * * *` trigger and the 001 queue, and record "no infrastructure change" in `specs/002-student-family-records/checklists/prerequisites.md`; if a change turns out to be needed, add it to `infra/modules/cloudflare/` and the render script, never by hand in the console
- [x] T085 [US3] Fluent strings `import-*` (steps, statuses, issue codes with their Arabic wording, proposals, confirm and progress text) in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `cargo run -p i18n-export`
- [X] T086 [US3] Android import: `android/app/src/main/java/com/manbitna/app/imports/ImportWizardScreen.kt` (document picker, mapping, upload, preview, confirm, apply), `android/app/src/main/java/com/manbitna/app/imports/CsvReader.kt`, `XlsxReader.kt` (`java.util.zip` and `XmlPullParser`) and `android/app/src/main/java/com/manbitna/app/imports/ImportHistoryScreen.kt`

**Checkpoint**: the founding school's sample roster imports with its duplicates and errors reviewed,
and the import is on record (the real roster waits for T121).

---

## Phase 6: User Story 4 - Keep family relationships correct over time (Priority: P2)

**Goal**: Change, end and reorder guardian links with an effective date and reason; change a guardian's
number and verify at the desk; access follows the current links; a readable history.

**Independent Test**: quickstart V5, V13, V14, V15.

### Fixtures for User Story 4

- [x] T087 [US4] Extend `tools/seed/src/students.rs` with the link fixtures 004 relies on: كريم's link to أمين with `receives_attendance` off, and one former guardian whose link ended last month (quickstart "Fixture additions")

### Tests for User Story 4 ⚠️

- [x] T088 [P] [US4] Access tests `tests/access/tests/students_links.rs`:
  - a change from a future date ends the current period and inserts the next; a pending future period is replaced; a period changed on the day it began is kept as an empty period; a past date answers `effective_date_in_past` (V14; data-model.md `Guardian link.starts_on`, `Guardian link.ends_on`, `Guardian link.reason`, `Guardian link.ended_reason`, `Guardian link.ended_by`);
  - `payers_of(أمين, today)` is كريم and `payers_of(أمين, that date)` is فاطمة (data-model.md `Guardian link.is_payer`);
  - the flags are independent: attendance off while still payer (data-model.md `Guardian link.receives_attendance`, `Guardian link.can_see_charges`);
  - the verification stamp is copied to the next period unless the relationship or payer flag changed (data-model.md `Guardian link.verified_at`, `Guardian link.verified_by`, `Guardian link.verification_document`);
  - reorder renumbers the current links 1..n and the record, the call list and `GET …/guardians` show the new order (V5; data-model.md `Guardian link.priority`);
  - ending the last current link of an enrolled minor answers 409 `last_guardian` until `confirmations.leave_without_guardian`, and the child appears under `no_guardian`;
  - a reason of fewer than 3 characters is refused;
  - each change, end and reorder writes `guardian_link.changed`, `guardian_link.ended` or `guardian_link.reordered` with actor, time and reason (V19).
- [x] T089 [P] [US4] Access-follows-links tests `tests/access/tests/students_link_access.rs` (V13): a link ended today removes the child from that guardian's chooser and profile on the very next request (half-open boundary), a link starting tomorrow gives nothing today, earlier charges stay with the earlier payer, and the history shows who, when and why (data-model.md `Guardian link.ends_on`)
- [x] T090 [P] [US4] Number and verification tests `tests/access/tests/students_numbers.rs` (V15):
  - changing a number keeps the old row in history and starts the new one unverified (data-model.md `Contact number.ends_on`, `Contact number.ended_reason`, `Contact number.verified_at`);
  - a number corrected on the day it was entered leaves one empty row in the history;
  - desk verification stamps who, when and the document kind for the identity, the number and the chosen links, and writes one audit event; an administrator without `contact_visibility` can stamp identity and links but a request to stamp the number answers 403 (data-model.md `Contact number.verified_by`, `Contact number.verification_document`, `Guardian.identity_verified_at`, `Guardian link.verified_by`);
  - an unparseable number answers `phone_invalid` and a shared one `phone_in_use` until confirmed;
  - changing or verifying needs `contact_visibility`;
  - `contact_number.added` and `contact_number.changed` show only the last four digits;
  - no endpoint accepts a document number.
- [x] T091 [P] [US4] History tests `tests/access/tests/students_history.rs`: the history endpoint lists status changes, link periods, number changes and verifications newest first, paged by cursor, equals the underlying rows, and omits the flags and numbers for a teacher (FR-019)
- [x] T092 [P] [US4] Playwright `tests/e2e/students/links.spec.ts`: the change dialog (009 #35) with the effect line «من 1 سبتمبر: الأم دافعة», the end dialog and its last-guardian warning, the number and verify dialogs, and RTL screenshots in both schools (V13–V15)
- [X] T093 [P] [US4] Android unit tests `android/app/src/test/java/com/manbitna/app/students/LinkSheetsViewModelTest.kt` and `android/app/src/test/java/com/manbitna/app/guardians/NumberSheetViewModelTest.kt`

### Implementation for User Story 4

- [x] T094 [US4] Extend `crates/db/src/links.rs` with `change_from`, `end_at` and `reorder` (one statement then audit; research R2), copying the verification stamp per rule, closing a period replaced on its first day as an empty period, and answering `last_guardian` until `confirmations.leave_without_guardian` (the `no_guardian` attention flag is T055's)
- [x] T095 [US4] Extend `crates/db/src/numbers.rs` and `crates/db/src/guardians.rs`: change number with the shared-phone check, and `verify` stamping identity, the chosen links and, only for a caller holding `contact_visibility`, the current number in one statement (research R4), plus guardian correction (name, language, email)
- [x] T096 [US4] Implement the history query in `crates/db/src/students.rs`: status changes, link periods, number changes and verifications (and groups from `EnrolmentPort::list_for_student`), newest first with a cursor
- [x] T097 [US4] Web link operations in `crates/app/src/web/students/links.rs` with `crates/app/templates/students/_link_change_dialog.html` and `_link_end_dialog.html`: `POST …/students/{studentId}/guardians/{guardianId}/change` (date picker 009 #9 not before today, reason, the effect line), `…/end` and `…/guardians/reorder` (up and down buttons)
- [x] T098 [US4] Guardian record in `crates/app/src/web/students/guardians.rs` with `crates/app/templates/students/guardian_record.html`: details (009 #30), children with relationship and flags, the number and its history, the shared-number notice, the link to 001's invitation page; `GET`/`POST …/guardians/{guardianId}`, `POST …/number` and `POST …/verify` (radio 009 #11 for the document kind, ticks for what it covers; the number tick appears only with `contact_visibility`)
- [x] T099 [US4] History tab `GET …/students/{studentId}/history` in `crates/app/src/web/students/record.rs` with `crates/app/templates/students/_tab_history.html`
- [x] T100 [US4] API operations `POST /students/{studentId}/guardians/{guardianId}/change`, `…/end`, `POST /students/{studentId}/guardians/reorder`, `GET /guardians/{guardianId}`, `PATCH /guardians/{guardianId}`, `POST …/number`, `POST …/verify` and `GET /students/{studentId}/history` in `crates/app/src/api/students/links.rs`, `crates/app/src/api/students/guardians.rs` and `crates/app/src/api/students/students.rs`
- [x] T101 [US4] Audit calls for every write of this story (`guardian_link.*`, `contact_number.*`, `guardian.verified`, `guardian.updated`) through `crates/db/src/audit.rs`, making T088 and T090 pass
- [x] T102 [US4] Fluent strings for link changes, the effect line, number change, verification, history events and problem messages in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `cargo run -p i18n-export`
- [X] T103 [US4] Android link sheets `android/app/src/main/java/com/manbitna/app/students/LinkSheets.kt` (change, end, reorder), history tab `android/app/src/main/java/com/manbitna/app/students/HistoryTab.kt`, and guardian screens `android/app/src/main/java/com/manbitna/app/guardians/GuardianRecordScreen.kt`, `NumberSheet.kt` and `VerifySheet.kt`

**Checkpoint**: a link ends, a payer changes from a date and a number is verified, with history and
effect on access visible on both clients.

---

## Phase 7: User Story 5 - Transfer, withdraw and re-enrol without losing history (Priority: P2)

**Goal**: Activate, withdraw, graduate and re-enrol on the same record; archived students leave
rosters and work lists but keep authorised history; transfers are 003's action called from the
Groups tab; reviewed duplicates are resolved without a merge.

**Independent Test**: quickstart V16, V18 (review page), V23.

### Fixtures for User Story 5

- [x] T104 [US5] Extend `tools/seed/src/students.rs` with the withdrawn student `هدى` and her status history, and an applicant without a guardian (quickstart "Fixture additions"); the duplicate pair is the unreviewed `نور الدين` pair already seeded by T027

### Tests for User Story 5 ⚠️

- [x] T105 [P] [US5] Access tests `tests/access/tests/students_lifecycle.rs` (V16):
  - every arrow of the state diagram works and any other answers `invalid_status_transition`; a future date or a date before the previous change answers `status_date_invalid` (data-model.md `Student status change.to_status`, `Student status change.effective_on`, `Student status change.reason`, `Student.status_since`);
  - a withdrawal calls `EnrolmentPort::end_enrolments_for_student` in the same transaction (checked with a recording fake) and writes no `group_enrolments` row;
  - an archived student is absent from the default directory and current work lists but present under the archived filter, and the guardian still reads their history but nothing current (data-model.md `Student.status`);
  - re-enrolment reuses the record, school ID and guardians, needs a guardian unless adult, and the history lists both changes and a new enrolment period (data-model.md `Student.school_number`, `Student.adult_learner`);
  - a student in two groups at once (a recording fake of the port) shows both on the Groups tab and remains one `students` row (FR-004);
  - `student.status_changed` carries actor and reason; a mistaken change is corrected by a new row.
- [x] T106 [P] [US5] Duplicate review tests `tests/access/tests/students_duplicates.rs` (V18): the seeded `نور الدين` pair is listed, and unreviewed pairs are computed and exclude reviewed ones; "ليسا الشخص نفسه" stores `distinct` and stops the flag; "نسخة مكررة" archives the extra record through a status change with the reason «duplicate» and stores `duplicate_archived` (data-model.md `Duplicate candidate.status`, `Duplicate candidate.basis`, `Duplicate candidate.reason`, `Duplicate candidate.resolved_by`); `duplicate.resolved` is audited; no merge exists
- [x] T107 [P] [US5] Architecture test `tests/arch/tests/no_group_enrolments_write.rs`: no SQL or Rust of 002 inserts, updates or deletes `group_enrolments` (plan "Ports 002 calls")
- [x] T108 [P] [US5] Playwright `tests/e2e/students/lifecycle.spec.ts`: the status dialog (009 #35) with date and reason, search-before-add finds an archived student and offers «إعادة تسجيل», the Groups tab, the duplicates page, and RTL screenshots (V16, V18)
- [X] T109 [P] [US5] Android unit tests `android/app/src/test/java/com/manbitna/app/students/StatusSheetViewModelTest.kt` and `android/app/src/test/java/com/manbitna/app/students/DuplicatesViewModelTest.kt`

### Implementation for User Story 5

- [x] T110 [US5] Status change endpoints: web `POST …/students/{studentId}/status` in `crates/app/src/web/students/record.rs` (returns the record header and guardians panel fragments) and API `POST /students/{studentId}/status` in `crates/app/src/api/students/students.rs`, calling `db::status::change_status` (T037) and, for a withdrawal, `EnrolmentPort::end_enrolments_for_student` in the same transaction; audit `student.status_changed` through `crates/db/src/audit.rs`
- [x] T111 [US5] Archive and re-enrol behaviour in `crates/db/src/search.rs` and `crates/db/src/students.rs`: the status filter (current, archived, all), the enrolment periods from the view `student_enrolment_periods`, and re-enrolment on the same `students` row
- [x] T112 [US5] Groups tab `crates/app/templates/students/_tab_groups.html` fed by `EnrolmentPort::list_for_student`, with the transfer action linking to 003's `…/office/enrolments/transfer` (002 writes no membership); the enrolment form's «إعادة تسجيل» action for archived hits in `crates/app/templates/students/new.html`
- [x] T113 [US5] Duplicates review in `crates/app/src/web/students/duplicates.rs` with `crates/app/templates/students/duplicates.html`: `GET …/students/duplicates` (pairs side by side) and `POST …/students/duplicates/resolve`
- [x] T114 [US5] API operations `GET /student-duplicates` and `POST /student-duplicates/resolve` in `crates/app/src/api/students/duplicates.rs`, and the duplicates repository functions in `crates/db/src/students.rs` (computed pairs; `distinct` and `duplicate_archived` rows)
- [x] T115 [US5] Fluent strings for status changes, archived and re-enrol wording gendered by sex, the Groups tab and duplicates in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `cargo run -p i18n-export`
- [X] T116 [US5] Android `android/app/src/main/java/com/manbitna/app/students/StatusSheet.kt` (activate, withdraw, graduate, re-enrol), the Groups tab in `android/app/src/main/java/com/manbitna/app/students/StudentRecordScreen.kt`, and `android/app/src/main/java/com/manbitna/app/students/DuplicatesScreen.kt`

**Checkpoint**: a student is withdrawn, archived and re-enrolled on the same record with the full
history intact; 003's transfer is reachable from the record.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T117 [P] (local budget test `tests/access/tests/students_budget.rs` and `checklists/performance.md` done; Worker CPU per request on staging pending Cloudflare staging observability) Budget test `tests/access/tests/students_budget.rs`: statements per endpoint at most those of plan.md "Performance Goals" (directory 4, record 5, enrol 6, change/end/verify 5, chunk upload 5, analyse 5, apply 6, child profile 4) and no subrequest other than the database; record CPU per request on staging, including a 50-row import chunk, in `specs/002-student-family-records/checklists/performance.md` (V21)
- [X] T118 [P] JS budget check `tests/e2e/students/js-budget.spec.ts`: `static/js/import.js` at most 6 KB compressed beside htmx, loaded on the import pages only
- [X] T119 [P] Fluent completeness test in `tools/i18n-export/src/main.rs` (lint) and `tests/e2e/students/no-hardcoded-strings.spec.ts`: every `students-*`, `guardians-*` and `import-*` key exists in `ar.ftl`, `fr.ftl` and `en.ftl`, and no user-facing string is hard-coded in `crates/app/templates/students/`
- [X] T120 [P] Consolidated matrix review: confirm `tests/access/tests/students_*.rs` cover every row of data-model.md "Access rules", the boundaries of FR-020 and every negative case named in plan.md Constitution Check III; add any missing case to the file that owns it
- [ ] T121 Record the retention decision and the Law 18-07 transfer-authorisation decision of research R13 in `specs/002-student-family-records/checklists/legal-gate.md`; until it exists no real roster is imported and no real student or guardian record is created (fictional fixtures only)
- [X] T122 Run quickstart V1–V23 (web and, where the SDK exists, Android V20) and record the results in `specs/002-student-family-records/checklists/validation.md`
- [ ] T123 Arabic-speaking staff review of the directory, the record, the call sheet, the enrolment form and the import preview in both fixture schools on web and Android (V22), with findings fixed and recorded in `specs/002-student-family-records/checklists/arabic-review.md`
- [ ] T124 Reconcile the founding school's full roster and guardian links with the school's appointed person before any invitation is sent (SC-001), after T121, and record the outcome in `specs/002-student-family-records/checklists/validation.md`
- [X] T125 Update `specs/README.md` (status of 002) and the local-run section of `README.md` (seed fixtures and the 002 test commands)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** (Setup) starts after 001 Phase 1 (workspace and crates, 001 T010) and, for the spike,
  001 T009.
- **Phase 2** (Foundational) depends on Phase 1 and blocks every story. The migration tasks run in
  order (one file); the crate tasks are parallel once the migration is written.
- **US1 (Phase 3)** depends on Phase 2. It is the MVP.
- **US2** depends on Phase 2 and on US1's record page (the call sheet is wired into it) and fixtures.
- **US3** depends on Phase 2 and on US1's creation functions (guardian and student inserts it
  reuses). It does not depend on US2.
- **US4** depends on US1 (links) and, for the history tab, on US2's record contact handling.
- **US5** depends on US1 (`db::status`) and US2 (directory status filter); the Groups tab depends on
  003 only through the no-op port until 003 lands.
- **Polish** depends on all stories.

### Dependencies on feature 001 (must be done first)

| 001 task | Needed for |
|---|---|
| T010, T013, T014, T015 | workspace crates, `tools/migrate`, `tools/seed`, `tools/i18n-export` that this feature extends |
| T017, T018, T019 | `btree_gist`, `pg_trgm` and the `schools.phone_region` column, `persons` and `persons.name_search` (the foundational migration) |
| T020, T021, T022, T023 | `permission_grants` (`contact_visibility`), `auth_sessions`, the append-only audit trigger, `app.begin_request`, `app.begin_job`, `app.active_school_ids` |
| T024, T025, T026 | `domain::policy`, `crates/arabic` normalisation and digits, `crates/i18n` |
| T027, T028, T030 | `db::context`, `db::audit`, `db::persons`, `audit_many`, the app auth extractors, the Worker and `crates/worker/src/schedule.rs` |
| T032, T033, T034 | the access harness and the isolation suites this feature extends |
| T044, T045 | `GET /admin/people` (email rule) and the role homes with the `enrolment_queue` and `children` sections |
| T048, T049, T050 | the Android API client, session store and staff homes |
| T054–T058 | the settings API and page (`phone_region` is already in 001's `SchoolSettings` contract; a form field for it is optional) |
| T060, T061, T063 | the `RelationshipProvider` trait (002 implements it), the family homes and `GET /children` (002 supplies the data) |

The `RelationshipProvider` trait in `crates/domain/src/policy.rs` already carries the method names T018 implements.

### Dependencies on feature 003 (ports and replacements)

- **002 calls, 003 implements**: `EnrolmentPort::list_for_student` and
  `EnrolmentPort::end_enrolments_for_student` (declared in T015 in `crates/domain/src/ports.rs`, no-op
  until 003 replaces it with `db::groups::enrolments_for_student` and `db::groups::end_enrolments_for_student`).
  003 adds its own ports to the same file.
- **003 replaces**: the stub `app.student_ids_in_reach` of T013 (teacher reach), and adds
  `group_enrolments` referencing `students (school_id, id)`; it also supplies `teacher_reaches_group` and
  `teacher_reaches_student` of the trait. Until then a teacher sees no students (the stub), so
  every teacher-in-reach assertion of T048, T049, T050 and T091 runs against the test-only fake reach function of T026 (never part of a migration or shipped code); once 003's migration is applied the same assertions run against 003's real reach and fixtures.
- **003 supplies**: the transfer action (`POST /group-enrolments/transfer`) linked from T112,
  and rosters that also require `students.status = 'enrolled'`.
- **003 depends on 002** for staff phone numbers (`db::numbers::change_number`, `domain::phone`,
  `app.reveal_contact_number`).
- Features 004 and 006 read `guardians_of`, `payers_of` and the call sheet (T058); they
  never write `guardian_links`.

### Within Each User Story

Fixtures, then tests (they must fail), then domain rules, then db, then web and API handlers, then
audit wiring, Fluent strings, and Android screens.

### Parallel Opportunities

- **Setup skeletons**: the skeleton tasks of Phase 1.
- **Foundational crates and tests**: T014, T015, T016, T017 and the
  `[P]` access-test tasks, once the migration tasks are done.
- **Within each story**: every `[P]` test task; the Android tasks alongside the web ones once the API
  exists; US3 and US4 can proceed in parallel after US1.

## Parallel Example: User Story 1

```text
Fixtures: T027
Tests:    T028, T029, T030, T031, T032, T033 together
Server:   T034 → T035, T036, T037 → T038, T039, T040, T041, T042 → T043
Android:  T045, T046 (after T042)
```

## Implementation Strategy

### MVP First

1. Phases 1–2: skeletons, migrations, relationships, access harness green.
2. US1 and US2 (both P1): enrol with guardians, find, call. Validate V1–V9 and V17. This is the MVP:
   the office has its directory and can reach a family. Demo to the founder with fictional data only.

### Incremental Delivery

US3 (import) and US4 (relationships over time) next, in either order, then US5 (lifecycle, duplicates)
→ Polish. The real roster import (SC-001) waits for T121.

## Notes

- Every task touching school data keeps the isolation suites green.
- Commit after each task with the feature and requirement, e.g.
  `feat(002): link a sibling to an existing guardian (FR-006)`. Push to `main` (AGENTS.md).
- Migration numbers are assigned when the migration is written, after the last applied one.


## Amendment · One-step office creation

- [x] T240 [US1] Update creation and search contracts and implement permission-checked, transactional invitation and replay handling (FR-021–FR-023).
- [x] T242 [US1] Connect desktop and responsive web directory actions, inline search, and invitation controls (FR-021–FR-023).
- [x] T244 [US1] Connect matching Android and iPhone directory actions and forms to the contract (FR-021–FR-023).
- [x] T246 [US1] Verify tenant, privilege, retry and delivery behavior, then run native parity and web/mobile form checks (FR-021–FR-023).

## Amendment · Groups where the office works, one record per parent (2026-12-29)

- [x] T250 Compare Arabic and Latin spellings apart at enrolment, in the review list and in the import (FR-027): `migrations/0127`, `crates/db/src/students.rs`; `students_duplicates.rs`, `students_import.rs`
- [x] T251 Group at enrolment, approval, re-enrolment, from the record and for a selection; filter «بلا مجموعة» (FR-024, 003 FR-010a): server and web
- [x] T252 Group column of the import; names of created pupils, list of an import, rows left out as CSV (FR-024, FR-031): `migrations/0128`
- [x] T253 Offer the existing guardian with their children in suggestions and number matches (FR-025)
- [x] T254 Merge a duplicate guardian (FR-026)
- [x] T255 New payer or explicit "nobody" when the only payer leaves (FR-028)
- [x] T256 Approve and decline from the applicants' list; Home opens it (FR-029)
- [x] T257 Overview with the first guardian; wording of the two verifications; unverified guardians on the presence page (FR-030)
- [x] T258 Queue of unverified guardians (FR-032)
- [x] T259 Android and iPhone screens for T251 to T258
