# Tasks: Spotlight, stage 1

## Server
- [x] T001 Domain: tokens, scoring, tiers, ordering and task registry in `crates/domain/src/spotlight.rs`, with the two-class fixture tests (FR-007, FR-010, SC-007 without Use)
- [x] T002 Domain: spelling suggestion and attached preposition, with tests (FR-007, FR-008)
- [x] T003 Fluent task titles and synonyms in `locales/{ar,en,fr}.ftl` (FR-006)
- [x] T004 App: candidates, permissions and targets in `crates/app/src/spotlight.rs` (FR-005, FR-019)
- [ ] T005 API `GET /spotlight` and contract test (FR-021)
- [x] T006 Access tests: two schools, unrelated child, sibling payer, expired cover, dual role, finance without attendance (SC-004)
- [x] T007 Director MCP tool over the same endpoint (FR-021)
- [ ] T008 Demo data for two same first names and a pending register, if the template lacks them (FR-022)

## Web
- [x] T009 Palette dialog, partial and `static/js/spotlight.js`: ⌘/Ctrl K, arrows, Enter, Tab, Escape, focus restore, no-JavaScript fallback (FR-001–004)
- [ ] T010 Web tests: RTL render, states, JavaScript budget (FR-003)

## Android and iPhone
- [x] T011 Android: Spotlight screen, Home field, new target screens, context reset (FR-001–004, FR-019)
- [ ] T012 iPhone: the same (017 FR-003)
- [ ] T013 Parity check, unit tests, screenshots on both

## Close
- [ ] T014 `specs/README.md` status, quickstart walk, review, pull request
