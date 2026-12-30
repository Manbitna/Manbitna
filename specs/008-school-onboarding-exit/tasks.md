# Tasks: School Onboarding

**Input**: [spec.md](spec.md), [plan.md](plan.md)

## Phase 1: User Story 1 - Create a school and invite its director (P1)

- [X] T001 [US1] Access tests first: `tests/access/tests/operator_school_setup.rs` (FR-002, FR-003, FR-005, FR-006, FR-007, FR-008)
- [X] T002 [US1] Migration `migrations/0060_operator_school_setup.sql`: create, resend, read, activation on accept; revoke from PUBLIC, grant to `manbitna_app`; add to `APP_CALLABLE_FUNCTIONS`
- [X] T003 [US1] `db::operator` wrappers for the three functions
- [X] T004 [US1] Localized strings in `locales/{ar,fr,en}.ftl` (and regenerated Android strings if the export requires it) (FR-009)
- [X] T005 [US1] Web: `/ops/schools/new` form and create, school page invitation state and send-again, schools list action, sending through the existing invitation mail path (FR-001, FR-004, FR-005)
- [X] T006 [US1] App tests `crates/app/tests/operator_school_setup.rs`, including demo mailbox delivery (FR-004)
- [X] T007 [US1] Docs: operator console section of `infra/README.md` or the relevant runbook explains how to create a school

## Phase 2: User Story 2 - Bring the school's existing data (P1)

- [X] T008 [US2] Confirm feature 002's import is reachable for a new school's director (test in T006 or an existing import test); no new code (FR-010)

## Phase 3: Polish

- [X] T009 Full `cargo test` for touched crates, clippy, `git diff --check`

## Notes

- Activation is a narrow trigger on accepting the platform's first director invitation;
  `app.accept_invitation` is unchanged.
- Create reuses name-search normalization, director default grants and one campus. No new tables.
- Invitation mail uses `app.begin_invitation_job`, which admits a provisioning school only for its
  first director invitation; other jobs still reject provisioning schools. Branded mail, school-host
  link, quota and queue unchanged.
- Demo builds expose `/ops`; D005 lets the demo mailbox store the first invitation.
- Verified: `cargo test -p app -p db -p access-tests -p i18n` 815 passed (DB required, none
  skipped); `--features demo` setup and mailbox tests passed; clippy reports nothing in changed
  files; `cargo run -p i18n-export -- --check` and `git diff --check` pass.

## Open

- Two simultaneous "send new link" submits racing an acceptance are not covered by a test.
- Demo copy registration happens on first mailbox store; an interruption before it leaves the
  copy unregistered (startup guard fails closed).

## Amendment 2026-12-29: setup checklist (FR-011 to FR-013)

- [x] T010 Setup flags in `crates/db/src/setup.rs`, `crates/app/src/setup.rs`, the Home block `homes/_setup.html` and `setup` in `HomeSummary` (012 openapi); tests `home_api.rs`, `office_home_attention.rs` (FR-011)
- [x] T011 One "missing" component used by the group, extra session, fee schedule, fee generation and timetable forms; page tests (FR-012)
- [x] T012 Migration `0141`: weekend of a new school (FR-013)
- [ ] T013 [and] [ios] The checklist and the missing prerequisites on the phones (FR-011, FR-012)
