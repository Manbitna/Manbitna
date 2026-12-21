# Tasks: Office redesign and student card attendance

**Input**: [plan.md](plan.md), [spec.md](spec.md), [screens.md](screens.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Required by the constitution (tenant isolation, role access with negatives, audit, RTL). Included per story.

**Format**: `- [ ] T### [P?] [US#] Description with path`. `[P]` = different files, no dependency on an unfinished task. Milestones from plan.md: M1, M2, M3 (US1/US2/US4), M4–M6 (US3), M7 (polish).

## Phase 1: Setup

- [x] T001 Confirm `.specify/feature.json` points at `specs/027-office-redesign` and add the `027` row to `specs/README.md` status notes once M1 starts.
- [x] T002 [P] Verify and correct the **verify** items in `research.md` (R2 scroll restore in `static/js/ui.js`, R4 CSRF in `static/js/register.js`, R10 reminder state) and the route table in `contracts/web-routes.md` against `crates/app/src/web/office/`.
- [x] T003 [P] (jsQR 1.4.0, see research R3) Choose the web QR decoder fallback, record its licence next to `static/js/htmx.LICENSE` as `static/js/vendor/qr-decode.LICENSE` (R3).
- [ ] T004 Deferred with the native apps (APK size check belongs to the later native spec).

## Phase 2: Foundational (blocks all stories)

- [x] T005 Add the Waha/Sidr reference tokens and shell geometry from screens.md "Shared layout" (rail 250 px, panels, 46 px controls, status colours, breakpoints 1191/1051/960/740) to `static/css/tokens.css` and `static/css/components.css`; keep other schools' styles intact (constitution VI).
- [x] T006 Reorder the rail in `crates/app/src/nav.rs` `DEFS` to the screens.md order, keep every other authorised entry under its existing section, show school above and operator and role below (FR-002).
- [x] T007 [P] Add the return-context helper (same-school path, ≤ 512 bytes, `ret` param) in `crates/app/src/page.rs` with unit tests for open-redirect rejection (R2).
- [x] T008 Implement `schedule::overdue_registers(date, now)` in `crates/app/src/schedule.rs` with a native test for grace, daily cutoff, cancelled and withdrawn exclusion (FR-003, R10).
- [ ] T009 (partly: strings for views 1, 2, 3, 4 and the nav are in; scanner, decision-table and views 6, 8, 9 come with their tasks) [P] Add Arabic-first Fluent strings for all eleven views, scanner results and decision-table texts to `locales/` (ar, fr, en); no hard-coded strings (FR-001).
- [x] T010 [P] Add `tests/e2e/redesign/shell.spec.ts` covering RTL, focus-to-heading on navigation, keyboard order and 200% zoom for the shell at desktop and 375 px (FR-001, SC-005).

**Checkpoint**: shell, tokens, overdue function and return helper ready.

- [x] T055 Amend `specs/020-qr-self-check-in/spec.md` and `contracts/self-check-in.md` to say 027 extends FR-001, FR-005 and FR-017 (delegated staff, automatic register resolution, web cameras), per AGENTS.md "amend the spec first".

## Phase 3: User Story 1 — Find the next task and open the correct class (P1) 🎯

**Goal** Home, Today, late registers and session search show consistent counts and open one canonical dated session.
**Independent test** US1 scenarios 1–4 on the Tuesday fixture, quickstart 1 and 2.

- [x] T011 (Home is `homes.rs` + `templates/homes/director.html`, not `web/home.rs`) [P] [US1] Rebuild Home per screens.md view 1 in `crates/app/src/web/home.rs` and `crates/app/templates/` home template; fees only with `Tuition` (FR-003, FR-014 entry action placeholder).
- [x] T012 [P] [US1] Rebuild Today as one chronological table with coverage summary and the empty "recent entrances" block in `crates/app/src/web/office/today.rs`, `crates/app/templates/office/today.html` (FR-003, FR-007).
- [x] T013 [US1] Rebuild late registers with range filters, progress, reminder review dialog and "sent" state in `crates/app/src/web/office/attendance/outstanding.rs`, `crates/app/templates/attendance/office/outstanding.html`; reminder never marks or submits (FR-004).
- [x] T014 [US1] Rebuild session search with default today, inclusive 1–31 day range, Arabic-tolerant live search, room and status filters, reset, and the extra-session form in `crates/app/src/web/office/sessions.rs`, `crates/app/templates/office/sessions.html` (FR-005).
- [ ] T015 (partly: Home, Today, late list and search use `ret`; the weekly overview and group week links come with T022/T023) [US1] Make every session link use the canonical `sessions/{sessionId}/register?ret=` route and restore query, selection and scroll on return (FR-007, R2).
- [x] T016 [P] [US1] Add `tests/e2e/redesign/home-today.spec.ts` for counts agreeing across Home/Today/late list and for the last-register all-done state (US1.1, US1.4).
- [x] T017 [P] [US1] Add `tests/access/tests/overdue_registers.rs` (+ `mod` line in `tests/access/tests/main.rs`) for second-school isolation and teacher scope on the counts and reminder recipients (FR-004, Principle III).

## Phase 4: User Story 2 — Take and review attendance (P1)

**Goal** One dated session page and a register that cannot overwrite another operator's work.
**Independent test** US2 scenarios 1–4, quickstart 3.

- [x] T018 [US2] Rebuild the session page state matrix (upcoming, eligible, writable, partial, complete, closed-window, submitted, cancelled) in `crates/app/src/web/office/attendance/registers.rs`, `crates/app/templates/attendance/office/register_office.html` per screens.md view 10 (FR-008, FR-010–012).
- [x] T019 [US2] Mark-remaining fills blanks only; undo reverses the operator's last draft action only; keep 004 offline marking and pending-sync label in `static/js/register.js` and the register service (FR-011).
- [x] T020 [US2] Review step with totals and named exceptions, double-submit and conflict protection; correction dialog with reason and history list (FR-012, FR-013; 004 FR-017).
- [x] T054 [US2] Show scanned or manual origin, operator, local mark time and entrance or class context to authorised readers on the register, keeping teacher, submitter and correction history distinct, in `crates/app/templates/attendance/office/register_office.html` (FR-013).
- [x] T021 [US2] Session management dialog: room change, substitute, cancellation with reason, recheck at confirmation, stale-page refusal showing current state in `crates/app/src/web/office/sessions.rs`, `crates/app/templates/office/session_change_dialog.html` (FR-009).
- [x] T022 [US2] Weekly overview with seven school-ordered days, occupied intervals, interval-overlap detection (partial overlaps) and the selectable simultaneous table in `crates/app/src/web/office/timetable.rs`, `crates/app/templates/office/timetables.html` (FR-006, R11).
- [x] T023 [US2] Group week page with prev/this/next week, no-class-today message, and preserved group and week on return in `crates/app/src/web/office/groups.rs`, `crates/app/templates/office/group.html` (FR-006–008).
- [x] T024 [P] [US2] Add `tests/e2e/redesign/register.spec.ts` for the 13-pupil flow (one absent, one late), undo/refill, review, submit, correct, and another date untouched (SC-002).
- [x] T025 [P] [US2] Extend `tests/access/tests/attendance_corrections.rs` and `attendance_cover_access.rs` for expired cover and stale-page writes on the redesigned routes (US2.4).

## Phase 5: User Story 3 — Scan at the gate or in class (P1)

**Goal** Entrance and scoped scanning on the web with the decision table (native apps deferred).
**Independent test** US3 scenarios 1–5, quickstart 4–11. Server (M4) first; then web.

### Server

- [x] T026 [US3] Migration `migrations/0073_card_scanning.sql`: `ALTER TYPE permission ADD VALUE 'card_scanning'` (data-model.md `permission.card_scanning`); add `Permission::CardScanning` to `crates/domain/src/roles.rs` (`ALL` becomes six), policy block for student/guardian in `crates/domain/src/policy.rs`, grants UI label (FR-015).
- [x] T027 [US3] Migration `migrations/0074_entrance_scans.sql`: `check_in_outcome` values, `check_in_context` enum, `check_in_attempts.context`, relaxed `session_id` rule for entrance (data-model.md `check_in_attempts.session_id`), recent-entrances index, `app.resolve_card_registers` revoked from `PUBLIC` and granted to `manbitna_app` (data-model.md `check_in_attempts.context`, `check_in_attempts.outcome`); add the function to `APP_CALLABLE_FUNCTIONS` in the same change.
- [x] T028 [US3] Pure eligibility and decision logic in `crates/domain/src/attendance/check_in.rs`: new outcomes, authority filter (director/admin, teacher-of-record/cover, grant), window via existing `window`, dedupe by register identity; native tests for every row of the FR-020 table and for both attendance modes (FR-019, FR-020). Rule for `closed` vs `no_session`: when the pupil has no eligible register but has an authorised cancelled or submitted register today, return `closed`; otherwise return `no_session`.
- [x] T029 [US3] (built as one `RESOLVE` query over `app.expected_registers`, not a new SQL function: nothing for `APP_CALLABLE_FUNCTIONS`) `db::check_in::entrance` and `recent_entrances` in `crates/db/src/check_in.rs`: single resolver round trip, revalidate chosen target, one mark and one outbox event under the session lock, `choose` writes one attempt and no mark (R6, R7, FR-022).
- [x] T030 [US3] JSON routes `POST /check-ins/entrance`, `GET /check-ins/recent`, `GET /me/scan-capabilities` in `crates/app/src/api/check_in.rs`; update the OpenAPI contract and regenerate clients (`contracts/entrance-scan.md`, FR-014, FR-023).
- [x] T031 [US3] Per-read recheck of grant, assignment and school switch on entry, scan, choice and recent list; entrance-only operators get no roster, correction, contact or finance access (FR-016).
- [x] T032 [P] [US3] `tests/access/tests/entrance_scan.rs` (+ `mod entrance_scan;` in `tests/access/tests/main.rs`) covering every negative in research R9, including two-device concurrency and second school; run with `cargo test -p access-tests --test access -- entrance_scan::`.
- [x] T033 [P] [US3] Demo data: reception persona (a finance-officer membership holding a `card_scanning` grant, since `Role` has no reception role), overlapping classes, second school, in `tools/seed/src/demo/` and the arrival alert via the demo mailbox only; keep `demo_template.rs` and `demo_mailbox.rs` passing (FR-027, R12).

### Web

- [x] T034 [US3] Entrance and scoped scanner pages, htmx result fragments and recent-entrances fragments per `contracts/web-routes.md` in `crates/app/src/web/office/scan.rs`, `crates/app/templates/office/scan.html`; disabled closed-window button with actual cutoff text on the session page (FR-014, FR-017, FR-021, FR-023).
- [x] T035 [US3] `static/js/scan.js` (camera, rear camera default, picker, stop on exit/background/auth loss, no frame retention, pause while choosing, auto-resume, optional sound; after a timeout retry with the same `scan_id` and show the "confirmation pending" text, FR-018) and lazy `static/js/vendor/qr-decode.js`; `static/css/scan.css` (FR-017, FR-021).
- [x] T036 [P] [US3] Add scanner-page and decoder budget checks to `tests/e2e/budget.spec.ts` (≤ 30 KB base, decoder lazy).
- [x] T037 [P] [US3] (written, not run: needs `npm`/Playwright) `tests/e2e/redesign/scan.spec.ts` with a fake media stream for entrance, ambiguity (dismiss then choose), no-match, offline refusal, duplicate and closed states; assert the result renders within 2 s of recognition with the stream mocked (SC-003).

### Android and iPhone: deferred

T038–T042 (Android and iPhone scanner, capability gating, parity run, native tests) moved out of 027 to a later spec that builds on `contracts/entrance-scan.md`. Task ids stay unused here.

## Phase 6: User Story 4 — Manage the office from familiar pages (P2)

**Goal** Groups, messages and calendar match the contract and keep existing capabilities.
**Independent test** US4 scenarios 1–3.

- [x] T043 [P] [US4] Group roster page: as-of date, search, add, transfer and end-membership dialogs with effective date and review, secondary panel, capacity checks in `crates/app/src/web/office/groups.rs`, `crates/app/templates/office/group.html` (FR-024).
- [x] T044 [P] [US4] Messages: folder navigation, empty states, drafts, audience and recipient-count review before send, settings below in `crates/app/src/web/inbox.rs` and inbox templates; keep 005 audience and privacy rules (FR-025).
- [x] T045 [P] [US4] Calendar tabs (year/terms, closures, programmes, rooms) with contextual add action, field-level date and conflict errors in `crates/app/src/web/office/calendar.rs`, `crates/app/templates/office/calendar.html` (FR-026).
- [x] T046 [P] [US4] E2E for transfer either side of the date, announcement save/reopen/cancel-review, and invalid term range retaining input in `tests/e2e/redesign/office-tasks.spec.ts`.
- [x] T047 [P] [US4] Extend `tests/access/tests/groups.rs`, `inbox_access.rs` and `calendar.rs` with second-school and non-office negatives for the restyled routes.

## Phase 7: Polish and cross-cutting

- [ ] T048 Visual regression snapshots for all eleven views at 1440 px and 375 px in `design/` snapshot tests (SC-005).
- [ ] T049 Accessibility pass: screen-reader announcements for scan results, focus return on dialogs, colour-plus-word status (FR-001).
- [ ] T050 Arabic copy review by an Arabic-speaking school user for new strings; record the sign-off in `checklists/requirements.md`.
- [ ] T051 Run `quickstart.md` scenarios 1–11 on a local build; record scenarios 12–13 (real camera, devices, 200% zoom) as run or not run in `specs/027-office-redesign/validation.md`.
- [ ] T052 Staff trial script for SC-001–003 and SC-005 prepared; no claims of measured results until run.
- [ ] T053 Update `specs/README.md` status line for 027 and remove the removed mock-only controls from any demo build copy (FR-027).

## Dependencies

- Phase 1 → Phase 2 → stories. US1 and US4 need only Phase 2. US2 needs US1 for `ret` and shell. US3 server tasks (T026–T033) need only Phase 2 and can run in parallel with US1/US2; US3 web and apps need T030. T034 session-page button depends on T018.
- T026 must be committed before T027 uses the value (separate migrations).

## Parallel examples

- After Phase 2: T011, T012 (US1) ∥ T026→T029 (US3 server) ∥ T043–T045 (US4).
- After T030: T034–T037 (web).

## Strategy

MVP = Phase 2 + US1 (office navigation and counts, no schema change). Then US3 server and apps, since scanning is the largest, riskiest part and independent. US2 and US4 restyle in parallel. Polish last.

## Phase 8: Foundation for 038–040 (2026-12-20)

Convergence pass for the 2026-12-20 amendment (FR-028 to FR-033, SC-006). Starting point: `crates/app/src/homes.rs` builds `DecisionRow`s (uncovered, registers, enrolment) for the phone's `decisions` block in `/home/summary`, while the web director home (`crates/app/templates/homes/director.html`) shows the band, the hidden late-registers alert (`SHOW_OVERDUE_STRIP`), the day panel, quick tasks and fees. No «يحتاج انتباهك» block exists. Card types come from 038, 039 and 040. Whether the three decision rows become cards of the list is waiting on the founder (Plannotator Inbox); T063 follows that answer.

- [X] T056 Add the card model and ordering in `crates/app/src/homes.rs` beside `DecisionRow`: kind (icon and word key), title, one status line, one action target (modal, sheet or page), urgency, escalated flag and the time the item started needing attention; open urgent presence requests first (escalated before the rest), then newest first; at most five shown with the rest behind «عرض الكل (n)»; unit tests per FR-029, FR-030 (missing)
- [X] T057 Add a card-provider interface that each feature implements (038, 039, 040), called per viewer at read time with the current role, grants and relationships, so no card, count, name or total escapes what the viewer may open, and a card leaves when its provider stops returning it per FR-031, FR-032, FR-033 (missing)
- [X] T058 Render the «يحتاج انتباهك» block first on the web office home in `crates/app/templates/homes/director.html` with a macro in `crates/app/templates/components/home.html` and card styles in `static/css/components.css` (one height, icon with its word, no drawer, «عرض الكل (n)» expanding in place, hidden when empty), inside the `#home-live` refresh per FR-028, FR-029, FR-030 (missing)
- [X] T059 Add an `attention` block to `GET /home/summary` in `crates/app/src/api/home.rs`, `specs/012-school-styles-redesign/contracts/openapi.yaml` and `ios/ManbitnaAPI/Sources/Home012/openapi.yaml`, carrying the same cards in the same order as the web, for 033 FR-020 per FR-033 (missing)
- [X] T060 Add the block title, «عرض الكل (n)» and the card kind words to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl` per FR-001, FR-029 (missing)
- [X] T061 Add `crates/app/tests/office_home_attention.rs` with a test-only provider: order, cap and expand, per-role visibility for director, administrator, teacher and finance officer, a card leaving once handled, and web and JSON agreeing per SC-006, FR-031, FR-032 (missing)
- [ ] T062 Check the block with a screen reader, keyboard, RTL and 200% zoom at 1440 px and 375 px, and record it in `specs/027-office-redesign/validation.md` per FR-001, FR-029 (missing)
- [ ] T063 Apply the founder's answer on the existing decision rows: either turn uncovered, registers and enrolment into card types of the list (keeping `SHOW_OVERDUE_STRIP` for the web), or keep them as their own block under the list, and amend FR-028 to match per FR-028 (partial)
