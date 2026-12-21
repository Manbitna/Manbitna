# Tasks: School suggestion box

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/openapi.yaml](contracts/openapi.yaml), [quickstart.md](quickstart.md)

Tests are required by the constitution for school data.

## Phase 1: Setup

- [X] T001 Set the 030 row of `specs/README.md` to in progress

## Phase 2: Foundational (blocks every story)

- [X] T002 Create `migrations/0080_suggestions.sql`: the three tables, constraints (`data-model.md` `suggestions.body`, `suggestions.state`, `suggestion_events.state`, `suggestion_events.explanation`, `suggestion_events.correction_reason`, `suggestions.author_role`), column grants and row-level security (FR-004, FR-007)
- [X] T003 [P] `crates/domain/src/suggestions.rs` with unit tests: text rules (`data-model.md` `suggestions.body`, `suggestion_events.explanation`, `suggestion_events.correction_reason`) and the transitions
- [X] T004 [P] `UseSuggestionBox` and `ReviewSuggestions` in `crates/domain/src/policy.rs` with role tests (students refused)
- [X] T005 `crates/db/src/suggestions.rs`: eligibility (research "Who may send and read"), export in `crates/db/src/lib.rs`
- [X] T006 Register the three tables in `tests/access/src/lib.rs` and check `tests/access/tests/tenant_isolation.rs` passes
- [X] T007 `Actor.suggestion_box` in `crates/db/src/context.rs`, nav entry after the inbox in `crates/app/src/nav.rs` with tests (FR-001)
- [X] T008 [P] Arabic, then other catalog copy (find the Fluent files under `crates/i18n`); no string outside the catalog (FR-002, FR-008)

## Phase 3: US1 — Suggest an improvement (P1)

**Test**: a teacher sends from a 320 px screen and sees one dated entry; a second teacher sees nothing.

- [ ] T009 [US1] `tests/access/tests/suggestions.rs` and `mod suggestions;` in `main.rs`: other teacher, teacher-who-is-parent (two lists), expired substitute, payer alone, other school, repeated id, id reused by another author (FR-003, FR-004, FR-007)
- [X] T010 [US1] Send (idempotent), author list and open (moves `data-model.md` `suggestions.seen_version`) in `crates/db/src/suggestions.rs`
- [X] T011 [US1] Author box and detail in `crates/app/src/web/suggestions.rs` and `crates/app/templates/suggestions/` (FR-002 to FR-004), merged in `web/mod.rs`
- [X] T012 [US1] `crates/app/tests/suggestions.rs`: send, invalid input kept, repeat post, RTL page, draft gone after a role change

## Phase 4: US2 — Give a decision (P1)

**Test**: from two received ideas, review one and defer the other with an explanation.

- [ ] T013 [US2] Extend `tests/access/tests/suggestions.rs`: only directors act, authors cannot write events, two directors on one version
- [X] T014 [US2] Director queue (open oldest first, answered newest first), review and decide in `crates/db/src/suggestions.rs` (FR-005, FR-006)
- [X] T015 [US2] Director page, actions, stale and correction handling in `web/suggestions.rs` and `templates/suggestions/`
- [ ] T016 [US2] Extend `crates/app/tests/suggestions.rs`: decision without explanation stays open, correction shows both, read changes nothing, no suggestion text in `audit_events`, load failure offers retry

## Phase 5: US3 — Invite another audience (P2)

**Test**: guardians on, submit with two linked children, guardians off; history readable until the last link ends.

- [X] T017 [US3] Participation read and write with audit and reason (`data-model.md` `suggestion_participation`) in `crates/db/src/suggestions.rs`, action name in `crates/db/src/audit.rs` and the audit page filter
- [X] T018 [US3] Director participation form in `web/suggestions.rs` and template
- [ ] T019 [US3] Extend both test files: staff and guardian switches independent, unverified link, ended link with a saved URL, office staff with the switch off (no entry, not found, no counts)

## Phase 6: API and demo

- [X] T020 `crates/app/src/api/suggestions.rs` to `contracts/openapi.yaml`, merged in `api/mod.rs`; `crates/app/tests/suggestions_api.rs`
- [X] T021 [P] `tools/seed/src/demo/suggestions.rs` (one open, one adopted unseen, one deferred) and the second school in `tools/seed/src/scheduling/calendar.rs`; demo template and erasure tests pass

## Phase 7: Android and iPhone

- [X] T022 [P] Android: client, author box, director queue, participation and navigation in `android/app/src/main/java/com/manbitna/app/suggestions/` (follow `home/InventoryScreen.kt`), with view model tests (draft and send id survive a failed send, cleared on context change)
- [X] T023 [P] iPhone: the same in `ios/Manbitna/Pages/Suggestions/` (follow `Pages/Inventory`), with tests
- [X] T024 Parity rows in `tools/tokens/src/parity.rs`; `cargo run -p tokens -- parity` passes

## Phase 8: Polish

- [ ] T025 Run `quickstart.md`, `cargo test`, the 320 px and keyboard checks; write `checklists/validation.md`, update `specs/README.md` status with what is pending (Arabic review, SC-001 to SC-004, staging CPU)

## Dependencies

T001, then Phase 2 (T002 before T005, T006; T004 before T007). US1, then US2 (needs rows), then US3.
T020 after US3; T021 after T017; Phase 7 after T020. T022 and T023 run in parallel.

## Strategy

MVP is Phase 2 plus US1 and US2. Commit after each phase as `feat(030): … (FR-00x)`.

Remaining mobile push integration and validation are tracked in [037 T059–T061](../037-mobile-push-notifications/tasks.md).
