# Tasks: Announced absence

**Input**: [spec.md](spec.md), [plan.md](plan.md), [data-model.md](data-model.md), [contracts/](contracts/)

## Phase 1: Foundational

- [x] T001 `migrations/0138_pupil_absence_notices.sql`: table, view, reader and writer policies, erasure guard, `app.verified_child_ids`, `app.announced_absent`; both functions in `APP_CALLABLE_FUNCTIONS`, the table in the tenant lists and in both fixture schools (FR-006, FR-012, FR-013)
- [x] T002 Days, change and cancel rules in `crates/domain/src/pupil_absence.rs` (FR-001, FR-004, FR-005)
- [x] T003 Actions and the verified guardian check in `crates/domain/src/policy.rs` and `crates/db/src/relationships/family.rs` (FR-012)
- [x] T004 `crates/db/src/pupil_absences.rs`: reports, versions, overlap, audit without the reason (FR-002, FR-003, FR-006)
- [x] T005 Strings in `locales/`, demo reports in `tools/seed/src/demo/pupil_absences.rs` (FR-015)
- [x] T006 Contract, and the amendments of 004, 005, 012, 026, 032, 037 and 041

## Phase 2: User story 1, 4 and 6 - Guardian (P1)

- [x] T007 JSON API in `crates/app/src/api/pupil_absences.rs`
- [x] T008 Web page and its entries on Home, the child's page and the attendance page
- [ ] T009 Android: button, section, sheet, change, cancel
- [ ] T010 iPhone: the same (017 FR-003)

## Phase 3: User story 2 - Register (P1)

- [x] T011 `announced` on the roster, in the sync answer and in both register pages, without a new round trip (FR-007)
- [x] T012 "Mark remaining present" skips announced pupils on the web, with and without script (FR-008)
- [ ] T013 Android and iPhone: the flag, offline too, and the skip

## Phase 4: User story 3 and 5 - Office (P1)

- [x] T014 `to_call_sql`, the list's label and its announced view, the menu count (FR-009)
- [x] T015 Home line on the web and `announcedAbsences` in the summary (FR-010)
- [x] T016 Office record, change and cancel on the web (FR-005)
- [ ] T017 Android and iPhone: the view, the Home line, the office sheet

## Phase 5: Notifications and assistant

- [x] T018 `migrations/0139_pupil_absence_alerts.sql`, the three events, the center entry and the links (FR-011)
- [ ] T019 Android and iPhone: the center entry and the push open the pupil's reports
- [x] T020 MCP tools without the reason (FR-016)

## Phase 6: Privacy and polish

- [x] T021 Daily erasure of old reasons `pupil_absence.retention` (FR-017)
- [x] T022 The refused-request log leaves these bodies out (FR-013)
- [x] T023 Tests: `tests/access/tests/pupil_absence_notices.rs`, `crates/app/tests/mcp.rs`, `demo_mailbox.rs`
- [ ] T024 Arabic review by a school user; the 90 days confirmed with the Law 18-07 review
