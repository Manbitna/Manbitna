# Tasks: Insurance status

**Input**: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md), [contracts/](contracts/README.md), [research.md](research.md), [quickstart.md](quickstart.md)

**Tests**: included; the constitution requires isolation, access, audit and RTL tests.

## Phase 1: Foundational (blocks both stories)

- [x] T001 Create `migrations/0103_insurance.sql` for data-model.md `insurance_marks.{id, school_id, person_id, insured, set_by, set_at}`: tenant RLS, the index, `SELECT, INSERT` only for `manbitna_app` (take the next free number if 0103 is taken)
- [x] T002 [P] Add `Action::ManageInsurance` (director, administrator only) with its policy table rows in `crates/domain/src/policy.rs`
- [x] T003 Create `crates/db/src/insurance.rs` (declared in `crates/db/src/lib.rs`): latest status for person ids, and set in one statement following data-model.md «Rules» (eligible persons only, changed values only, one `insurance.set` audit event each, returns the count)
- [x] T004 [P] Add the strings (column, two filter values, filter label, two actions, result with count) to `locales/ar.ftl` first, then the French and English catalogues
- [x] T005 [P] Add demo marks (insured and not insured among students, teachers, employees) in `tools/seed/src/demo/insurance.rs` and bump the seed version
- [x] T005a Register `insurance_marks` in the tenant table list of `tests/access/src/lib.rs`, seed it for both fixture schools in `tools/seed/src/scheduling/`, and add the `audit-action-insurance-set` label to the catalogues
- [ ] T006 Create `tests/access/tests/insurance.rs` and add `mod insurance;` to `tests/access/tests/main.rs`: other school, teacher, finance officer, guardian, student and operator get nothing and change nothing; insert-only; one audit per change; repeat changes 0; guardian-only person refused

**Checkpoint**: `cargo test -p access-tests --test access -- insurance::` and `-- demo_template::` pass.

## Phase 2: User Story 1 - Mark people as insured (P1)

**Goal**: office sees the status on four lists and sets it, singly or by selection.

**Independent test**: select students and mark them, mark one employee from the row, remove one mark; teacher sees nothing.

- [x] T007 [US1] Add `insured` to the row data of the students query in `crates/db/src/students.rs`, the staff query in `crates/db/src/staff/` and `list_people_with_facets` in `crates/db/src/persons.rs`, without extra round trips
- [x] T008 [US1] Let a list declare several bulk actions posting ids or `all=1`, resolved through the list's own query, in `crates/app/src/web/listing.rs` and `crates/app/templates/components/data-view.html`; show the changed count after redirect
- [x] T009 [P] [US1] Students: column before status, two bulk actions, row menu action and `POST .../students/insurance` in `crates/app/src/web/students/directory.rs`
- [x] T010 [P] [US1] Teachers and employees: the same in `crates/app/src/web/office/staff.rs`, resolving staff period ids to persons
- [x] T011 [P] [US1] People: replace the `address` column with `insurance`, add bulk and row actions in `crates/app/src/web/admin/people.rs`; no status for guardian-only people; keep the form of address field and its «not set» view
- [x] T012 [US1] Show and change the status on the student record and staff record pages (`crates/app/src/web/students/` record handlers, `crates/app/src/web/office/staff.rs` and their templates)
- [x] T013 [US1] Write the additions of contracts/README.md («List rows», «Marking») into the OpenAPI files under `specs/002-student-family-records/contracts/`, `specs/018-school-directories/contracts/` and `specs/001-school-workspace-access/contracts/`
- [x] T014 [US1] Serve `insured` and `POST /m/{membershipId}/{list path}/insurance` in `crates/app/src/api/students/students.rs`, `crates/app/src/api/staff.rs` and `crates/app/src/api/admin/people.rs`
- [x] T015 [US1] Web tests in `crates/app/tests/students_us1.rs` and `crates/app/tests/http.rs`: mark by selection and by `all`, count, hidden for a teacher, People has no form of address column, Arabic RTL render
- [ ] T016 [P] [US1] Android: status on rows, mark actions on selection and on records, in `android/app/src/main/java/com/manbitna/app/students/`, `staff/` and `admin/people/`, with the `android/api` client additions
- [ ] T017 [P] [US1] iPhone: the same in `ios/Manbitna/Pages/Student/`, `Pages/Staff/` and `Pages/Admin/`, with contract tests in `ios/ManbitnaTests/Contract/`

**Checkpoint**: quickstart steps 1 and 5 pass.

## Phase 3: User Story 2 - Filter and print (P1)

**Goal**: narrow any of the four lists by status and print it.

**Independent test**: filter each list both ways, combine with search, print; document matches the screen.

- [x] T018 [US2] Add the `insurance` filter (contracts/README.md «List state») to the queries of T007, ignored without `ManageInsurance`; view counts follow it
- [x] T019 [US2] Offer the filter in `crates/app/src/web/students/directory.rs`, `web/office/staff.rs` and `web/admin/people.rs`, and add the insurance column to the office columns of `printed_rows` in `directory.rs`
- [x] T020 [US2] Accept the filter in the API list and print operations of T014 and in the OpenAPI files of T013
- [ ] T021 [US2] Tests in `crates/app/tests/students_us1.rs` and `tests/access/tests/insurance.rs`: filtered rows, counts and printed rows match; filter name in the document; teacher cannot use the filter
- [ ] T022 [P] [US2] Android: the filter on the four lists, in the files of T016
- [x] T023 [P] [US2] iPhone: the filter on the four lists, in the files of T017

**Checkpoint**: quickstart steps 2 to 4 pass.

## Phase 4: Polish

- [x] T024 [P] Add the filter and field to the student, staff and people list tools and a mark tool in `crates/app/src/mcp/catalog.rs` and `dispatch.rs`, with `crates/app/tests/mcp.rs` and `specs/026-mcp-server/contracts/mcp.md` (FR-011)
- [x] T025 [P] Amend 013 FR-031, 046 FR-024 and FR-025, and `specs/046-data-views/contracts/lists.md`
- [ ] T026 Run `cargo test`, `cargo run -p tokens -- parity` and every step of `quickstart.md` on web, Android and iPhone; record results in `specs/049-insurance-status/checklists/validation.md`, list the Arabic copy for school review, update the status row in `specs/README.md`

## Dependencies

- T001 before T003; T002 and T003 before every story task; T004 before screens.
- US2 builds on T007 and T013/T014 from US1.
- T016 and T017 need T013 and T014.
- T009, T010, T011 need T008.

## Parallel

- US1: T009, T010, T011 together; then T016 with T017.
- US2: T022 with T023.

## Strategy

MVP is Phase 1 plus US1 on the web (mark and see). It does not ship alone: US2 gives the printed
list, and the repo's parity rule needs Android and iPhone in the same change.
