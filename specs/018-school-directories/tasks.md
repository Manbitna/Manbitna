# Tasks: School directories

## Phase 1 — Setup

- [x] T001 Index the spec in `specs/README.md` and identify existing profile permissions.

## Phase 2 — User Story 1

- [x] T002 [US1] Add `staff.teaching` ([data model](data-model.md)) and filter directory queries,
  summaries and global search in `crates/db/src/staff/`, `crates/db/src/summaries.rs` and
  `crates/app/src/web/search.rs`. Cover the split with fixtures in `tools/seed/src/scheduling/staff.rs` and `tools/seed/src/demo/people.rs`.
- [x] T003 [US1] Add web Teachers and Administration Employees navigation, forms and list handling
  in `crates/app/src/nav.rs`, `crates/app/src/web/office/staff.rs` and `crates/app/templates/office`.
- [x] T004 [US1] Implement the optional API filter and creation flag in `crates/app/src/api/staff.rs`,
  the 003 OpenAPI copies, `android/app/`, `ios/Manbitna/` and the shared `locales/`.

## Phase 3 — User Story 2

- [x] T005 [US2] Point the group roster and attendance names to their profiles from
  `crates/app/src/web/office/groups.rs`, `crates/app/src/web/office/attendance/` and their templates.

## Phase 4 — User Story 3

- [x] T006 [US3] Add the shared RTL document and audited office print handlers to
  `crates/app/src/web/students/directory.rs`, `crates/app/src/web/office/staff.rs`,
  `crates/app/templates/`, `static/css/print.css`, `static/js/` and `locales/`.

## Phase 5 — Verification

- [x] T007 Cover classification, second-school isolation, links and printing in
  `tests/access/tests/staff.rs` and `tests/e2e/`. Run the available checks in the current environment.

## Phase 6 — Apps

- [x] T008 [US3] Add `GET /students/print` and `GET /staff/print` (bearer, `text/html`) in
  `crates/app/src/api/students/students.rs` and `crates/app/src/api/staff.rs`, sharing the web
  batch builders; contract in `contracts/openapi.yaml`; tests in `crates/app/tests/home_api.rs` (FR-007).
- [ ] T009 [US3] Android and iPhone print actions on the student, teacher and employee directories:
  fetch the document with the bearer and open the platform print or share sheet (FR-007).

## Phase 7 — Branded print preview (FR-008–FR-009)

- [ ] T010 [US3] Add school-branded document presentation and signed-in navigation to directory
  previews, preserving the existing audited bearer and web print flows.
- [ ] T011 [US3] Verify school logo and fallback, RTL, print-only chrome suppression and existing
  directory access and pagination behavior.
