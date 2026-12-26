---
description: "Tasks for operator access to a school"
---

# Tasks: Operator Access to a School

**Input**: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md), [contracts/](contracts/), [research.md](research.md), [quickstart.md](quickstart.md)

Phases follow the delivery order of plan.md, so the console (User Story 4) comes before the
access itself. Every new SQL function is revoked from `PUBLIC` and, when the app calls it, listed in
`APP_CALLABLE_FUNCTIONS` in the same task.

## Phase 1: Console layout and diagnostics (US4, FR-018, FR-021)

**Independent test**: with no access, the console shows the staff app's layout, and one school's
page shows its delivery and job figures with no person's data.

- [x] T001 [US4] Move the console to the app shell (side rail, bottom bar, page header, account button with sign-out) in `crates/app/templates/ops/base.html` and `crates/app/src/web/ops.rs`; keep the ink colour
- [x] T002 [US4] Lay the school page out as cards with a back button in `crates/app/templates/ops/school.html`; fit `schools.html`, `usage.html`, `provision.html` and `people.html` to the new shell
- [x] T003 [US4] Add `app.operator_school_health(school_id)` (counts only; data-model.md; past accesses join the page with the access table, phase 5) in `migrations/0108_operator_school_health.sql` and `crates/db/src/operator.rs`
- [x] T004 [US4] Show the health card on the school page; keys in `locales/{ar,fr,en}.ftl`; test in `crates/app/tests/us6_us7.rs`

## Phase 2: Database foundation (blocks US1–US3)

**Independent test**: `cargo test -p access-tests --test access -- operator_access::`.

- [x] T005 Add role value `support` in `migrations/0109_support_role.sql` (alone: a new enum value cannot be used in the same transaction)
- [x] T006 Create `operator_accesses`, `operator_entry_tickets`, `operator_access_notices`; add `auth_sessions.operator_access_id`, `audit_events.operator_access_id`, the context columns, and the changed constraints (data-model.md `operator_accesses.level`, `operator_accesses.reason`, `operator_accesses.ended_at`, `operator_entry_tickets.expires_at`, `operator_access_notices.kind`, `auth_sessions.operator_access_id`) in `migrations/0110_operator_access.sql`
- [x] T007 Audit trigger that records the operator (research R3) in `migrations/0110_operator_access.sql`
- [x] T008 `app.begin_request` with the bound-session branch, the `support.request` event and read-only (research R1, R4) in `migrations/0111_operator_request.sql`
- [x] T009 `app.open_operator_access`, `app.end_operator_access`, `app.operator_access_members`, `app.create_entry_ticket`, `app.redeem_entry_ticket`, `app.my_operator_accesses` (contracts/database.md) in `migrations/0112_operator_access_functions.sql`
- [x] T010 Rust side: `crates/db/src/operator_access.rs`, the `support` role in `crates/domain/src/policy.rs`, the access facts on `Actor` in `crates/db/src/context.rs`
- [x] T011 Classify every `'director'` comparison in `migrations/` and `crates/db/src`: "is the caller one" reads the context, "who are they" keeps excluding `support`; fix the first kind
- [x] T012 Keep `support` memberships out of the people directory, search, audiences, totals and last-manager counts in `crates/db/src`, send them no notice, email or push (FR-013), and refuse, under an access, giving a platform operator's account a membership, permission or sign-in address (FR-010)
- [x] T013 Access tests 1–7 of quickstart.md in `tests/access/tests/operator_access.rs` and `mod operator_access;` in `tests/access/tests/main.rs`

## Phase 3: Open access and work (US1)

**Independent test**: open `act`, correct a pupil's group, end; the change is audited under the operator and the next request is refused.

- [x] T014 [US1] Fresh code, level, reason and confirm on the school page in `crates/app/src/web/ops.rs` and `crates/app/templates/ops/school.html` (dialog; bottom sheet on narrow)
- [x] T015 [US1] Ticket post from the console and `POST /support/enter`, `POST /support/leave` on the school address in `crates/app/src/web/support_entry.rs` (contracts/http.md)
- [x] T016 [US1] Support bar on every page under a bound session; refuse `/account`, the school switcher, push registration and assistant connections in `crates/app/src/auth.rs` and `crates/app/templates/layouts/app.html`
- [x] T017 [US1] Pass method and path to `begin_request` from `crates/app/src/auth.rs` and the other callers of `db::context`
- [x] T018 [US1] Route walk: every `GET` page and API route per role under a bound session, in `crates/app/tests/operator_access.rs`; guard each page that writes while read (web walked; API `GET` answers compared with the member's own)

## Phase 4: Impersonate any member (US2)

**Independent test**: enter as a teacher and submit a register; it shows the teacher, the audit trail shows the operator.

- [x] T019 [US2] Person picker (views by role, search, table) in `crates/app/templates/ops/access.html` and `crates/app/src/web/ops.rs`
- [x] T020 [US2] Members with no account, invited members and members of two schools: tests in `tests/access/tests/operator_access.rs`, fixes where they fail
- [x] T021 [US2] Audit trail shows "Manbitna support as <member>" in `crates/db/src/audit_trail.rs` and its page

## Phase 5: The school is told and can stop it (US3)

**Independent test**: open an access, find the notices in the demo mailbox, end it as the director, see the operator refused.

- [x] T022 [US3] Drain `operator_access_notices` to email and notification centre, ignoring preferences and first under quota, in `crates/app/src/` with a demo mailbox implementation (`crates/app/tests/demo_mailbox.rs`)
- [x] T023 [US3] Access list and end button for managers in `crates/app/src/web/admin/support.rs` and `crates/app/templates/admin/support.html`; home notice with end button
- [x] T024 [US3] Tell the other managers when an operator changes a sign-in address or a manager's permissions (FR-014)

## Phase 6: Remove support grants (FR-001)

- [x] T025 Revoke open grants, drop `app.begin_operator_request` (`app.support_operators` stays: the history names operators through it), revoke writes on `support_grants` in `migrations/0113_remove_support_grants.sql`
- [x] T026 Remove grant creation from `crates/app/src/{support.rs,web/admin/support.rs,api/admin/support.rs,mcp/catalog.rs}`, `crates/db/src/support.rs` and `crates/domain/src/policy.rs`; the API answers `410` and keeps history
- [x] T027 Remove `/ops/schools/{id}/people` and rewrite `tests/access/tests/support.rs` and the US7 tests in `crates/app/tests/us6_us7.rs`

## Phase 7: Android and iPhone

**Independent test**: the operator signs in on each app, enters a school as a member, and is refused after the end.

- [x] T028 `GET /api/v1/operator/accesses`, members, sessions and the `support` context field in `crates/app/src/api/operator.rs`
- [X] T029 [P] Android: school list, person picker, support bar, no stored data or offline queue under a bound session, grant screens removed, in `android/app/src/main/java/com/manbitna/app/`
- [X] T030 [P] iPhone: the same in `ios/Manbitna/`
- [X] T031 `cargo run -p tokens -- parity`

## Phase 8: Privacy, texts, demo data

- [X] T032 Privacy policy version 5 (FR-019; 032 took version 4) in `crates/app/src/web/privacy.rs` and `locales/`
- [X] T033 Correct product texts that promise only certain people see something (`suggestions-privacy` and the rest found by search) in `locales/`
- [x] T034 Past accesses in `tools/seed/src/demo/`; `demo_template::` passes
- [X] T035 Note the replaced rules in specs 008 and 026 and in `infra/README.md`
- [X] T036 Run the quickstart and remove the Sync Impact Report from `.specify/memory/constitution.md`
  (by hand: opened on the web, entered and ended on Android and iPhone; the register submit, the
  unread message, the salary print and ending from the director's notice rest on automated tests)

## Dependencies

Phase 1 is independent. Phase 2 blocks 3, 4 and 5. Phase 6 needs 3 and 5, so no school loses
support before the replacement works. Phase 7 needs 2 and 6. Phases 3 to 8 ship together.

## Implementation strategy

First increment: Phase 1, shippable alone. Second: Phases 2 and 3, usable by the founder on the web
in a test school. Nothing after Phase 2 ships to a real school before T032.
