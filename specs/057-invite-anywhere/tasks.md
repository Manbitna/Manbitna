# Tasks: Invite from anywhere

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/invite.md](contracts/invite.md)

Tests come first in each story (constitution: school data ships with access tests).

## Phase 1: Setup

- [X] T001 Add demo people in all four account states (account, sent, no email, none) in `tools/seed/src/demo/people.rs` and `families.rs` (FR-022)
- [X] T002 [P] Add the invite strings (states, button, form, bulk summary, undo) to `locales/*.ftl`, Arabic first, and run `cargo run -p i18n-export`

## Phase 2: Foundational

Blocks every story.

- [ ] T003 Write failing access tests in `tests/access/tests/invite_anywhere.rs` and add `mod invite_anywhere;` to `tests/access/tests/main.rs`: other school's person, teacher, finance officer, administrator without role management, guardian address without contacts permission (FR-018, FR-019)
- [X] T004 Add `account_states(person_ids)` to `crates/db/src/invitations.rs` returning the fields of data-model.md `AccountState.state`, `invitation_id`, `queued_until`, `expired_invitation_id`
- [X] T005 In `crates/app/src/people.rs`, make one invite entry point: resend when an invited membership of that role exists, no change on a pending one (data-model.md `Invite.on_sent`, `Invite.on_expired`) (FR-007)
- [ ] T006 In `crates/app/src/people.rs`, refuse permissions that do not apply to the role (data-model.md `Invite.grants`; FR-016) and cover web, API and add-employee callers in `crates/app/tests/invite_anywhere.rs`
- [X] T007 Move the People list `invited` facet to the `account_states` definition, held invitations included, in `crates/db/src/persons.rs`

## Phase 3: User Story 1, invite the person in front of you (P1)

**Test alone**: invite a teacher with an email from the list and from their page; both show sent; undo restores.
Acceptance scenario 3 (no email) needs the form of Phase 4; both phases ship in the first pull request.

- [X] T008 [US1] Write failing page tests for one tap, undo, resend, cancel and hidden controls in `crates/app/tests/invite_anywhere.rs`
- [X] T009 [US1] Write a failing test that cancel, resend and an added email are each recorded with who and when, in `crates/app/tests/invite_anywhere.rs` (FR-020)
- [X] T010 [US1] Create `crates/app/src/web/invite.rs` with `POST {role}/invite` for one tap (contracts/invite.md), the `back` check and the undo toast; register it in `crates/app/src/web/mod.rs` (FR-007, FR-008, FR-018)
- [X] T011 [US1] Create `crates/app/templates/components/invite.html`: state chip, row button, page button and row-menu items (FR-002, FR-006), styles in `static/css/components.css`
- [X] T012 [P] [US1] Teachers and employees lists and page: `crates/app/src/web/office/staff.rs`, `crates/app/templates/office/staff_detail.html` (FR-003, FR-005)
- [X] T013 [P] [US1] Guardians list and page: `crates/app/src/web/students/guardians.rs`, `crates/app/templates/students/guardian_record.html`
- [X] T014 [P] [US1] Guardian rows on the student page, layout C: `crates/app/templates/students/_tab_guardians.html` (FR-004)
- [X] T015 [P] [US1] Student page, the pupil's own invite: `crates/app/src/web/students/record.rs`, `crates/app/templates/students/record.html` (FR-012)
- [X] T016 [P] [US1] People list: replace the `?invite=` link with the row button in `crates/app/src/web/admin/people.rs`

## Phase 4: User Story 2, one short form (P1)

**Test alone**: open empty, type two letters, pick a teacher, send. Depends on Phase 3 for the route.

- [X] T017 [US2] Write failing tests for suggestions, preset role, permissions per role and missing email in `crates/app/tests/invite_anywhere.rs`
- [X] T018 [US2] Add the form, suggestions and permissions routes to `crates/app/src/web/invite.rs`, role preset per data-model.md `Invite.role` (FR-013, FR-015)
- [X] T019 [US2] Add the form to `crates/app/templates/components/invite.html` as a centred `sheet`, not `action-sheet`; extra permissions, dates and photo closed (FR-014 to FR-017)
- [X] T020 [US2] Save a typed email through `people::set_email` and send in one step; say who can where refused (FR-009) in `crates/app/src/web/invite.rs`
- [X] T021 [US2] Replace the People sheet and `POST admin/invitations` with the shared form: `crates/app/src/web/admin/people.rs`, `crates/app/templates/admin/people.html`
- [ ] T022 [US2] Replace the invitation block of add-employee with the shared fields: `crates/app/src/web/office/staff.rs`, `crates/app/templates/office/staff_new.html` (003 FR-022)
- [X] T023 [P] [US2] Offer only applicable permissions on the grants page: `crates/app/src/web/admin/grants.rs`, `crates/app/templates/admin/grants.html`

**Phases 1 to 4, as built**: page tests are in `crates/app/tests/us1.rs` and there is no separate
permissions route (changing the role reloads the form). Open: T003 (only the cross-school case is in the
access suite), T006 (API and add-employee share the check but have no test of their own), T022.

## Phase 5: User Story 3, invite many (P2)

**Test alone**: a mixed selection shows counts and only eligible people are invited.

- [X] T024 [US3] Write failing tests: counts per group, over-quota held, other school excluded, round trips for 50 under 40, in `crates/app/tests/invite_anywhere.rs`
- [X] T025 [US3] Add `create_many` (set-based memberships, invitations, default grants, audit) to `crates/db/src/invitations.rs`
- [X] T026 [US3] Add `enqueue_many` to `EmailQueue` in `crates/app/src/mail.rs`, `send_batch` in `crates/worker/src/adapters.rs`, and the devserver and demo mailbox queues
- [X] T027 [US3] Add bulk invite to `crates/app/src/people.rs`: chunk of 50, data-model.md `Bulk.counts`, quota read once
- [X] T028 [US3] Add bulk summary and send routes to `crates/app/src/web/invite.rs` and the summary to `crates/app/templates/components/invite.html` (FR-010, FR-011)
- [ ] T029 [US3] Add selection and header actions to the teachers, employees, guardians and People lists: `crates/app/src/web/office/staff.rs`, `crates/app/src/web/students/guardians.rs`, `crates/app/src/web/admin/people.rs`

**As built (issue 170)**: the server and web of bulk for guardians: the guardians list (selection and header
action) and the pupils list (row, short list, selection). Page and API tests are in `crates/app/tests/us1.rs`,
the round trips in `tests/access/tests/students_budget.rs`, the demo mailbox in
`crates/app/tests/demo_mailbox.rs`. Open in T029: the teachers, employees and People lists (bulk offers only
the guardian role until then). The pupils list has no header action: its selection bar has "select all".

## Phase 6: Remaining places (US1, FR-001)

No new layout for the four undrawn screens (research R9).

- [X] T030 [US1] Write failing tests for the guardian short list and the student row states in `crates/app/tests/invite_anywhere.rs` (data-model.md `StudentRow.state`; FR-023)
- [X] T031 [P] [US1] Students list, state and invite of guardians, row and bulk: `crates/app/src/web/students/directory.rs`; data-model.md `StudentRow.state`, `StudentRow.to_invite`; short list of guardians when several (FR-023)
- [ ] T032 [P] [US1] Group page: `crates/app/src/web/office/groups.rs`, `crates/app/templates/office/group.html`; student rows per FR-023, selection and header bulk for all guardians in three taps or fewer (SC-004)
- [ ] T033 [P] [US1] Search results: `crates/app/src/web/search.rs`, `crates/app/templates/search/_results.html`, `crates/app/src/spotlight.rs`
- [ ] T034 [P] [US1] New-message recipient picker: `crates/app/src/web/conversations.rs`, `crates/app/templates/conversations/_person.html`
- [ ] T035 [P] [US1] Notice recipient preview: `crates/app/templates/inbox/compose.html`, `crates/app/templates/inbox/status.html` and their handlers in `crates/app/src/web/inbox/`
- [ ] T036 [US1] Add one test per FR-001 place that a person without an account can be invited from it, in `crates/app/tests/invite_anywhere.rs` (SC-003)

## Phase 7: User Story 4, be told who is missing (P3)

**Test alone**: with demo data the home shows both counts and leads to the lists.

- [ ] T037 [US4] Home card with families and staff without an account: `crates/app/src/web/homes.rs`, `crates/app/templates/homes/`
- [ ] T038 [US4] Add the "without an account" filter to the guardians, teachers and employees lists, linked from the home card: `crates/app/src/web/students/guardians.rs`, `crates/app/src/web/office/staff.rs`, `crates/db/src/persons.rs` (FR-024)
- [ ] T039 [US4] Invite from the absence follow-up: `crates/app/src/web/office/attendance/absences.rs`, `contact.rs`

## Phase 8: API and MCP

Before the phone apps.

- [ ] T040 `account` on people, staff, guardian, student and roster responses, and `POST /admin/invitations/bulk` with preview, in `crates/app/src/api/` (contracts/invite.md); tests in `crates/app/tests/invite_anywhere.rs` (FR-021), bulk taking `person_ids`, `student_id` or `group_id`
- [X] T041 Add `admin_invitation_bulk` to `crates/app/src/mcp/catalog.rs` and `body_types.rs` (FR-021)

## Phase 9: Phone apps

A screen ships on both together (017 FR-003). Screens an app does not have are left out; record them here when found.

- [X] T042 [P] Android: shared chip, button, form sheet and undo in `android/app/src/main/java/com/manbitna/app/ui/`; API calls in `android/api/src/main/kotlin/com/manbitna/api/ManbitnaApi.kt`
- [X] T043 [P] iPhone: the same in `ios/Manbitna/Pages/Admin/PeopleViews.swift` and `PeopleModel.swift`, moved to a shared view
- [ ] T044 [P] Android: People, staff, students, guardians and group screens under `android/app/src/main/java/com/manbitna/app/admin/people`, `staff`, `students`, `guardians`, `groups`
- [ ] T045 [P] iPhone: the same screens under `ios/Manbitna/Pages/Admin`, `Staff`, `Student`
- [ ] T046 [P] Android: search, message picker, follow-up, notice recipients and home: `android/app/src/main/java/com/manbitna/app/home/SearchScreen.kt`, `conversations/Write.kt`, `followup/`, `inbox/`
- [ ] T047 [P] iPhone: the same: `ios/Manbitna/Pages/Search`, `Conversations/Write.swift`, `OfficeAttendance`, `Inbox`, `OfficeHome`
- [X] T048 [P] Android and iPhone: offline, invite says it needs a connection and queues nothing, in the shared form of `android/app/src/main/java/com/manbitna/app/ui/` and `ios/Manbitna/Pages/Admin/PeopleViews.swift`
- [X] T049 Add test classes for the form and one tap under `android/app/src/test/` and `ios/ManbitnaTests/`, and run `cargo run -p tokens -- parity`

Phones, as built: the shared piece is `ui/Invite.kt` and `UI/Invite.swift`; People, teacher and
employee lists and records, the guardians list and page, and the guardians and pupil on a student's
page use it. T040 is done except the group roster (`account` and `guardians_account` on the responses, bulk with preview). Left out of
T044 to T047 and still open: group screens, search, message picker, follow-up, notice recipients and
home (their responses carry no account state), student list rows, and bulk. The phone form is opened
for a known person, so it has no type-ahead (FR-014).

## Phase 10: Polish

- [ ] T050 Run `cargo test -p app --features demo --test demo_mailbox` and the access module `demo_template::`
- [ ] T051 Walk `specs/057-invite-anywhere/quickstart.md` on a demo build at 360 px and desktop, dark mode and 200% text
- [ ] T052 Arabic review of the new strings with the founder; mark implemented in `specs/README.md`

## Dependencies

Setup, then Foundational, then US1. US2 needs US1's route. US3 needs US2's sheet. Phase 6 needs US1 and, for bulk on student lists, US3. US4 needs US1. API needs US3; the phone apps need the API.

`[P]` tasks in one phase touch different files and can run together: the five page tasks of US1, the five places of Phase 6, Android beside iPhone.

## Delivery

1. First pull request: Phases 1 to 4 (web one tap and the form).
2. Second: Phases 5 to 7 (bulk and remaining places).
3. Third: Phases 8 to 10 (API, MCP, both apps).
