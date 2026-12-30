# Tasks for 058 · Desktop office records

[Spec](spec.md) · [Approved plan](plan.md) · [Web contract](contracts/office-records-web.md) · [Validation guide](quickstart.md)

## Format

Tasks with `[P]` can run alongside other work once their prerequisites are met. Story labels match the spec. Paths are relative to the repository root.

## Phase 1 · Setup

- [ ] T001 Confirm the six existing route entry points against `specs/058-office-records/contracts/office-records-web.md`. Use the fictional local school and establish baseline behavior for desktop, phone web, existing API clients and report printing. Record results in `specs/058-office-records/quickstart.md`.

## Phase 2 · Shared controls and fixtures

- [ ] T002 Add the scoped desktop layout rules in `static/css/components/students.css` and the affected office and report styles. Reuse shared fields and dropdown behavior. Support the nine approved widths, keep the page within the viewport, and retain accessible rail names, RTL reading order and focus return on Escape (FR-001, FR-003).
- [ ] T003 Add the shared registration, phone verification and contact-order labels and form feedback in `locales/`. Reuse school date and digit formatting and isolate mixed-direction values (FR-001, FR-005, FR-007, FR-010).
- [ ] T004 [P] Identify or create test-only fictional fixtures for two schools, two children with different payers, long and unnamed guardians, missing and unconfirmed numbers, four account states and an empty report period in `tests/e2e/`, `crates/app/tests/` and `tests/access/tests/`. Use existing demo data where it covers the visible states (FR-014, SC-003–005).

## Phase 3 · US1 · Correct a record in place (P1, MVP)

Verify two profiles at 1058 px. Edit and cancel with identical card, label and value-cell positions. Save a correction that needs a reason and check the refreshed record and audit.

- [ ] T005 [US1] Rework `crates/app/src/web/students/record.rs` and `crates/app/templates/students/{_record_header,_tab_overview}.html` for one identity header, contextual lifecycle actions with existing confirmations, and a scoped first contact, group, timetable, progress and account section (FR-002–003, FR-012, FR-014).
- [ ] T006 [US1] Rework `crates/app/src/web/students/guardians.rs` and `crates/app/templates/students/guardian_record.html` to group current phone, verification, call, number change and history. Show scoped linked children and the shared account action. Keep office identity verification separate (FR-006, FR-012, FR-014).
- [ ] T007 [US1] Extend the existing record mutations in `crates/app/src/web/students/{record,guardians}.rs` with allowed inline payloads. Preserve omitted fields and separate guardian email authorization. Reuse the correction and insurance paths. Reject invalid or newly unauthorized changes without exposing restricted values. Keep the existing standalone editors (FR-004–005, FR-014).
- [ ] T008 [US1] Render inline forms in `crates/app/templates/students/{_tab_overview,guardian_record}.html` using app fields in existing value cells. Keep guardian identity read-only. Save and Cancel occupy Edit's slot. Retain the draft on validation failure or reason-confirmation dismissal, discard it on Edit Cancel, and refresh after success (FR-004–005).
- [ ] T009 [US1] Add focused HTTP regressions in `crates/app/tests/{students_us2,students_us3,students_us4_us5}.rs` for scoped payloads, required reasons, revoked writes, preserved hidden fields and phone history. Add profile geometry, confirmation and cancel coverage in `tests/e2e/students/office-records-058.spec.ts` (FR-004–006, FR-014, SC-002).

## Phase 4 · US2 · Reach the right guardian (P1)

Use two children with different payers. Change one link, schedule a future change and reorder contacts. Check both record views, prior balances and the other child.

- [ ] T010 [US2] Update the family tab and guardian child rows in `crates/app/templates/students/{_tab_guardians,guardian_record}.html` and their view builders. Show contact order, relationship, verification, call and eligible invitation. Add inline permission controls with a fixed action area and keyboard support. Render distinct empty and single-contact states (FR-006–008, FR-012).
- [ ] T011 [US2] Expose the existing dated link change from either record via `crates/app/src/web/students/links.rs` and `crates/app/src/links.rs`. Require date and reason, preserve omitted relationship and priority values, refresh the correct authorised view, and leave the current flags visible for a scheduled change (FR-008, FR-014).
- [x] T012 [US2] Extend the reorder path in `crates/app/src/links.rs` and `crates/db/src/links.rs`. Under the student lock, compare the expected ordered active link IDs and require an exact guardian permutation before changes. Replace moved periods atomically. Preserve verification, flags and scheduled boundaries, keep the system history marker, and audit the staff reason with prior and new positions. Maintain the legacy API contract (FR-009, FR-014).
- [ ] T013 [US2] Extend the web handler in `crates/app/src/web/students/links.rs` and the reorder controls in `crates/app/templates/students/_tab_guardians.html`. Strictly parse every submitted ID, preview order with labelled move controls, confirm reason on Save, and restore the original on Cancel. Return a conflict and fresh list when another write wins. Update the overview and call list after success (FR-002, FR-007, FR-009).
- [ ] T014 [US2] Add coverage in `tests/access/tests/{students_links,students_link_access,students_history}.rs`, `crates/app/tests/students_us4_us5.rs` and `tests/e2e/students/links.spec.ts`. Check two-child isolation, future changes, payer rules, same-day history and audit, invalid IDs, same-set and removed-link conflicts, rollback, no-op, blocked writes, draft cancellation and stationary permission controls (FR-008–009, FR-014, SC-002–003).

## Phase 5 · US3 · Find a family or group member (P2)

Search the directory for an unnamed guardian and combine a filter with a selection. On the roster verify that the row names the guardian and that an invitation targets that person.

- [ ] T015 [P] [US3] Update the guardian listing in `crates/app/src/web/students/guardians.rs`. Distinguish identity, number, phone confirmation and account state. Count only known unconfirmed numbers in that view. Preserve search and hide protected contact fields and hints in results, counts and print (FR-010–012, FR-014).
- [x] T016 [P] [US3] Update `crates/app/src/web/office/groups.rs` and `crates/app/templates/office/group.html`. Give the roster available width, show guardian and relationship separately, and retain one add action, teacher, meeting days, capacity and management controls (FR-010).
- [ ] T017 [US3] Wire both lists through `crates/app/templates/components/data-view.html`, `static/css/components/data-view.css` and `static/js/data-view.js`. Group counts, search and filters in RTL order and place column choice and print at the opposite end. Preserve 56 px rows, clearing empty filters, sorting, saved columns, row selection and print scope. Use دعوة and the shared invitation flow, including correct guardian targeting and missing-email collection (FR-011–012, FR-014).
- [ ] T018 [US3] Extend `crates/app/tests/{students_us2,groups_us3}.rs` and `tests/e2e/data-views.spec.ts` to check counts, filters, row height, long mixed-script values, selected and filtered print, four account states, restricted hints and correct invite recipients (FR-010–012, FR-014, SC-004).

## Phase 6 · US4 · Read the current period (P2)

At 1058 × 960 px open an empty-state report and switch periods. Check the three detail tabs, PDF and phone and family views against baseline.

- [ ] T019 [P] [US4] Update `crates/app/src/web/progress.rs` and `crates/app/templates/progress/report.html` for the desktop office summary. Show one current-period result per category with excused and unexcused counts, deductions, goals, notes and expandable recognition and homework. Preserve four tabs, period controls, print parameters and existing comparison outside this summary (FR-013).
- [ ] T020 [P] [US4] Verify report period boundaries, summary empty states, detailed tabs and retained printed comparison in `crates/app/tests/progress.rs` and `tests/e2e/progress-office-058.spec.ts` (FR-013, SC-005).

## Phase 7 · Integration and review

- [ ] T021 Regenerate Fluent exports and component CSS as applicable from `locales/` and `static/css/components/`. Run the targeted commands in `specs/058-office-records/quickstart.md` and the added browser checks. Set the required database environment and record actual runs.
- [ ] T022 Verify the nine widths across all six pages and profile editing geometry. Check phone fallback, keyboard navigation, Arabic copy with a school reviewer, and request budgets with representative roster size in `tests/e2e/students/office-records-058.spec.ts` and `tests/access/tests/students_budget.rs` (FR-001, FR-003–004, SC-001–002).
- [ ] T023 Verify all new surfaces with another school, an unrelated child, a sibling with another payer, expired cover and a revoked contact grant in the applicable access and app tests. Include read, print, search and rejected write paths. Review the final diff and record evidence in `specs/058-office-records/quickstart.md` (FR-014, SC-003–004).

## Dependencies and execution order

- Setup precedes shared work. Shared layout and strings precede the screen changes.
- US1 is the first deliverable. Within it, T007 precedes T008, and T005–T008 precede T009.
- US2 builds on the profile shells. T011 precedes exposing permission Save. T012 precedes T013. Run T014 before accepting the mutation slice.
- T015 and T016 can run independently. T017 follows both. Sequence T015 after profile edits touching the same guardian module, or assign disjoint ownership and integrate before T018.
- US4 can proceed after shared setup independently of the records. T020 can start with test setup before T019 and runs against the completed view.
- Integration follows all four stories. Verify each slice before the final cross-screen pass.

## Implementation strategy

Deliver the two stationary profile edits first, then guardian permissions and ordering. Follow with the directory and roster and the desktop summary. Preserve existing behavior on other surfaces. Keep unrelated audit items with their existing owners.
