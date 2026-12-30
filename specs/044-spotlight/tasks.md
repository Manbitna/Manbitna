# Tasks: Spotlight, stage 1

## Server
- [x] T001 Domain: tokens, scoring, tiers, ordering and task registry in `crates/domain/src/spotlight.rs`, with the two-class fixture tests (FR-007, FR-010, SC-007 without Use)
- [x] T002 Domain: spelling suggestion and attached preposition, with tests (FR-007, FR-008)
- [x] T003 Fluent task titles and synonyms in `locales/{ar,en,fr}.ftl` (FR-006)
- [x] T004 App: candidates, permissions and targets in `crates/app/src/spotlight.rs` (FR-005, FR-019)
- [x] T005 API `GET /spotlight` and contract test (FR-021)
- [x] T006 Access tests: two schools, unrelated child, sibling payer, expired cover, dual role, finance without attendance (SC-004)
- [x] T007 Director MCP tool over the same endpoint (FR-021)
- [x] T008 Demo data for two same first names and a pending register, if the template lacks them (FR-022)

## Web
- [x] T009 Palette dialog, partial and `static/js/spotlight.js`: ⌘/Ctrl K, arrows, Enter, Tab, Escape, focus restore, no-JavaScript fallback (FR-001–004)
- [x] T010 Web tests: RTL render, states, JavaScript budget (FR-003)

## Android and iPhone
- [x] T011 Android: Spotlight screen, Home field, new target screens, context reset (FR-001–004, FR-019)
- [x] T012 iPhone: the same (017 FR-003)
- [x] T013 Parity check, unit tests, screenshots on both

## Close
- [x] T014 `specs/README.md` status, quickstart walk, review, pull request

---

# Tasks: stage 2 (typed dates, amounts and audiences)

One pull request. Plan: [Stage 2](plan.md#stage-2-typed-dates-amounts-and-audiences).

## First, alone (blocks every track)
- [x] T015 Every new Fluent key (task titles, synonyms, date and recipient words, part labels and problems, register suggestion) in `locales/{ar,en,fr}.ftl`, and the generated app strings (FR-006, FR-009)
- [x] T016 Contract fixtures for `parts`, the new screens and query keys, under `specs/044-spotlight/contracts/`, and the `Part`, `parts` and `valid_until` types in `crates/app/src/spotlight.rs`, returned empty, so track W compiles without track S (FR-021)

Then four tracks run in parallel: S, W, A, I. Each owns its own files; inside a track, top to bottom.

## Track S: server
Files: `crates/domain/src/spotlight_values.rs`, `crates/domain/src/spotlight.rs`, `crates/app/src/spotlight.rs`, `crates/app/src/api/`, `crates/app/src/mcp/`, `crates/db/src/spotlight.rs`, `tests/access/`, `tools/seed/`.

- [x] T017 [S] Dates: words, explicit formats, both digit sets, school timezone, invalid, conflicting and year-boundary cases, with tests (FR-013)
- [x] T018 [S] Amounts: payment word required, minor units 0/2/3, separators, currency words, record-number collision, with tests (FR-015)
- [x] T019 [S] Audiences: recipient words, group-name year match, pupil messages, with tests (FR-017)
- [x] T020 [S] App: parts and problems, `validUntil`, no dropped value (FR-009, FR-013)
- [x] T021 [S] App: dated lesson rows (daily and per-session attendance), timetables, lesson change, cover, teacher absence, each behind its destination's permission (FR-005, FR-014, FR-019)
- [x] T022 [S] App: amount targets with one row per payer; group, year and pupil message targets (FR-016, FR-017)
- [x] T023 [S] API, contract test and director MCP output (FR-021)
- [x] T024 [S] Access tests: other teacher's lesson, finance with a date, teacher with an amount, teacher's groups only, other school, revoked grant; asking writes no row (SC-004, SC-006)
- [x] T025 [S] Demo data for yesterday's two lessons with one submitted, two payers and two third-year groups, where the template lacks them (FR-022)

## Track W: web
Files: `crates/app/src/web/` (not `spotlight.rs` outside it), `templates/`, `static/js/`.

- [x] T026 [W] Palette: parts as editable chips with choices and problems, stale-answer refetch, keyboard and screen-reader support (FR-003, FR-009)
- [x] T027 [W] Register: `?student=&mark=absent` highlights and suggests, writes nothing, also on a submitted register (FR-014, FR-018)
- [x] T028 [W] Date prefill on timetables, lesson change, cover options and absence form (FR-013)
- [ ] T029 [W] Payment form opened with an amount: check the filled preview, `no-store`, and that a double submit records one payment (FR-016, FR-020, SC-006)
- [x] T030 [W] `GET inbox/compose` without a draft, prefilled groups and recipients; first save creates it (FR-017, FR-018)
- [x] T031 [W] Web tests: RTL chips, highlight writes nothing, compose creates no draft on open, JavaScript budget (SC-006)

## Track A: Android
Files: `android/`.

- [x] T032 [A] Spotlight screen: parts as chips with choices and problems, stale-answer refetch, new target routes (FR-009, FR-021)
- [x] T033 [A] Register highlight and suggestion, no mark on open (FR-014)
- [x] T034 [A] Date prefill on timetables, change sheet, cover options and absence report (FR-013)
- [x] T035 [A] Payment form initial amount; composer initial selection, not dirty until edited (FR-016, FR-017, FR-018)
- [x] T036 [A] Unit tests and screenshots

## Track I: iPhone
Files: `ios/`.

- [x] T037 [I] The same as T032 (017 FR-003)
- [x] T038 [I] The same as T033
- [x] T039 [I] The same as T034
- [x] T040 [I] The same as T035
- [x] T041 [I] Unit tests and screenshots

## Close (after all tracks)
- [ ] T042 `cargo run -p tokens -- parity`, same top row and values on all clients for stories 2–4 (SC-002, SC-005), timing check (SC-003)
- [ ] T043 `specs/README.md` status, quickstart walk, Arabic copy review, pull request

## Fixes
- [x] T044 [I] Scrolling the results reopened the keyboard and lost the field: field outside the scroll view,
  a drag closes the keyboard; regression test `SpotlightKeyboardTests` (FR-003)

## Amendment 2026-12-23: combined roles and phone surface
Plan: "Amendment 2026-12-23". US6 is the phone surface; FR-023 the combined roles. Order: server, measure,
then the three clients (parallel, different folders). No migration.

### Server (blocks the clients)
- [X] T045 [US6] `merge` of several role answers (tier, active role first, FR-011 limits after merging, idle
  order, duplicate pages) with unit tests in `crates/domain/src/spotlight.rs`
- [X] T046 [US6] `roles=all` and `as`, rows with `membershipId`, `roleLabel`, `subject`, in
  `crates/app/src/spotlight.rs` and `crates/app/src/api/home.rs`; contract in
  `specs/044-spotlight/contracts/openapi.yaml`
- [X] T047 [US6] Access tests in `tests/access/tests/spotlight.rs`: every combined row is permitted by one
  role alone, nothing from a second school, foreign `as` is 404, no `roles` answers as before (SC-004)
- [X] T048 Measure CPU and subrequests for a three-role member; over budget means one request per role
  from the client, and the plan changes first
- [X] T049 [US6] Fictional teacher-who-is-a-guardian in `tools/seed/src/demo/`, if none exists

### Web
- [X] T050 [P] [US6] `roles=all`, role labels, best-hit actions, narrow sheet with tiles, task chip, the field below and a
  close button, pull-down and outside tap close, in `crates/app/src/web/search.rs`,
  `crates/app/templates/search/`, `static/js/spotlight.js`, `static/css/components/navigation.css`

### iPhone
- [X] T051 [P] [US6] No navigation or tab bar, field above the keyboard with a close button, tiles,
  best-hit actions and «المزيد», task chip, pull-down and outside tap, in `ios/Manbitna/Pages/Search/`
  and `ios/Manbitna/Navigation/`
- [X] T052 [US6] `roles=all`, labels, switch context before opening another role's row, unit tests in
  `ios/ManbitnaTests/Navigation/GlobalSearchTests.swift`

### Android
- [X] T053 [P] [US6] The same surface as T051 (a drag closes the keyboard) in `android/app/src/main/java/com/manbitna/app/home/`
- [X] T054 [US6] The same switching as T052, with unit tests (017 FR-003)

### Parity (FR-002, 017 FR-003)
- [X] T056 [US6] The close button always closes, the field's own button clears the words (web, iPhone, Android); Android pull-to-close
  works on empty and loading states and after the keyboard is hidden with Back; Android screen tests in
  `android/app/src/test/java/com/manbitna/app/home/SpotlightRolesTest.kt`

- [X] T057 Borders follow DESIGN.md on Android and iPhone: cards and tiles use line, secondary buttons and
  search entries line-strong, stone stays for inputs

- [X] T058 Phone suggestion tiles put the icon beside the words, so more of the list shows (founder, 2026-12-23)
- [X] T059 Phone best hit: the divider comes after its actions, not between the name and them

- [X] T060 [US6] «عرض الكل» expands in place; phones show no back row, the chosen chip steps back (founder, 2026-12-23)
- [X] T061 [US6] With no query, up to eight entries, so a list follows the four tiles (FR-011)

### Close
- [ ] T055 `cargo run -p tokens -- parity`, quickstart 2026-12-23 walk (SC-008), Arabic copy review

### Rows without a screen (FR-053, issue 165)
- [X] T062 [P] Android: drop page rows, tiles and actions with no allowed route; `inbox-settings` and the family `attendance` open their pages, with tests in `SpotlightRolesTest.kt`
- [x] T063 [P] iPhone: the same, with tests in `GlobalSearchTests.swift`

### Family tasks (FR-005, FR-011, issue 168)
- [x] T064 «كشف الحساب» for payers and «مراسلة المدرسة» for guardians, child names instead of «ابني», no page row beside a task of the same destination
- [ ] T065 [P] Android and iPhone: open the `statement` and `enquiry` targets
- [x] T065 [P] Android and iPhone: open the `statement` and `enquiry` targets
