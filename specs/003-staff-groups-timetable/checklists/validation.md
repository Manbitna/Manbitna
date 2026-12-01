# Validation record: 003 Staff, groups and weekly timetable

**Date**: 2026-12-01  
**Spec**: [spec.md](../spec.md) · **Plan**: [plan.md](../plan.md) · **Quickstart**: [quickstart.md](../quickstart.md)  
**Environment**: PostgreSQL 17 (fresh container), Rust 1.100.1, Playwright Chromium (`desktop`, `phone`, `slow-4g`).

## Setup verification

- `cargo run -q -p migrate -- up` applied 26 migrations cleanly (`0001`–`0028`).
- Second `cargo run -q -p migrate -- up` reported `nothing to apply`.
- `cargo run -q -p seed -- fixtures` loaded Sidr and Nour (schools, 002 students, 003 calendar, staff, groups, timetables and sessions).
- `cargo run -q -p seed -- fixtures --skip scheduling` succeeded on a fresh database (V1 baseline).
- `cargo run -p i18n-export -- --check` passed; `cargo test -p i18n -p i18n-export` passed (21/21).
- `cargo run -p tokens -- verify`, `cargo run -p tokens -- budget`, and `npx stylelint "static/css/**/*.css"` passed.

## Quickstart scenarios (V1–V28)

| # | Scenario | Status | Evidence |
|---|---|---|---|
| V1 | Set up the year | PASS | `seed fixtures --skip scheduling`; `access-tests --test calendar` (6/6); `e2e/timetable/calendar.spec.ts` (desktop + phone) |
| V2 | Holiday leaves no sessions | PASS | `access-tests --test session_changes` (8/8); `e2e/timetable/changes.spec.ts` (desktop + phone) |
| V3 | Staff directory, phone gate, no pay | PASS | `access-tests --test staff` (12/12), `--test no_pay_fields` (4/4); `e2e/timetable/staff.spec.ts` (desktop + phone) |
| V4 | Availability warning | PASS | `access-tests --test timetable_constraints` (8/8); `domain` staff/timetable tests |
| V5 | Staff end date | PASS | `access-tests --test staff`, `--test schedule`; `e2e/timetable/staff.spec.ts` (desktop + phone) |
| V6 | Groups, memberships, transfer, capacity override | PASS | `access-tests --test groups` (15/15); `e2e/timetable/groups.spec.ts` (desktop + phone) |
| V7 | No backdating | PASS | `access-tests --test calendar`, `--test staff`, `--test groups`, `--test reconcile`; `e2e/timetable/groups.spec.ts` |
| V8 | Block double-booking | PASS | `access-tests --test timetable_constraints`; `e2e/timetable/editor.spec.ts`, `grid-island.spec.ts` |
| V9 | Student overlap flagged | PASS | `access-tests --test timetable_constraints`, `--test timetable_preview` (3/3) |
| V10 | Teacher not assigned | PASS | `access-tests --test timetable_constraints`; `e2e/timetable/editor.spec.ts` (assign and continue) |
| V11 | Drafts stay private | PASS | `access-tests --test timetable` (2/2), `--test schedule` (5/5) |
| V12 | Preview, publish, progress, `group_in_use` | PASS | `access-tests --test timetable_preview`, `--test reconcile` (8/8), `--test timetable_jobs` (4/4), `--test groups`; `e2e/timetable/editor.spec.ts` |
| V13 | One-off room change and cancel (< 3 min) | PASS | `access-tests --test session_changes`; `e2e/timetable/changes.spec.ts` (desktop + phone) |
| V14 | Edit from next week, past intact | PASS | `access-tests --test reconcile` |
| V15 | Taught/locked sessions immutable | PASS | `access-tests --test session_changes`, `--test timetable_isolation` (4/4) |
| V16 | Special timetable round trip | PASS | `access-tests --test reconcile` |
| V17 | Special across Europe/Paris DST | PASS | `access-tests --test reconcile` |
| V18 | Teacher, student, guardian views with marks | PASS | `access-tests --test schedule`; `e2e/timetable/schedule.spec.ts` (desktop + phone) |
| V19 | Next session within 5 s on slow 4G | PASS | `e2e/timetable/next-session.spec.ts` (`slow-4g` Pixel 7 profile: 459 ms ≤ 5 s) |
| V20 | Director today & needs-a-teacher | PASS | `access-tests --test schedule`; `e2e/timetable/schedule.spec.ts` (desktop + phone) |
| V21 | Access matrix, negative cases | PASS | `access-tests --test timetable`, `--test teacher_reach` (5/5), `--test schedule`, `--test staff` |
| V22 | Tenant isolation | PASS | `access-tests --test tenant_isolation` (7/7), `--test timetable_isolation` (4/4), `--test no_context` (4/4) |
| V23 | Second school (Nour) | PASS | `e2e/timetable/calendar.spec.ts`, `staff.spec.ts` (Sat–Sun weekend, Arabic-Indic digits, Nour palette/typeface) |
| V24 | Reconcile idempotence & catch-up | PASS | `access-tests --test reconcile`, `--test timetable_jobs`, `--test desired_sessions_diff` (1/1) |
| V25 | Query, row and JS budgets | PASS | `access-tests --test budget` (2/2, normal + `MANBITNA_TEST_DEMO=1`): 14-day reconcile on 200-slot fixture = 300 rows & 4 round trips (≤ 300 / ≤ 5); hot reads = 4 round trips & within R14 row caps; editor JS = 24.3 KB gzip (≤ 30 KB), `timetable-grid.js` = 2.3 KB gzip (≤ 4 KB) |
| V26 | Concurrent editors & stale revision | PASS | `access-tests --test timetable_constraints`, `--test reconcile` |
| V27 | Android parity (device/emulator) | PARTIAL (JVM/APK PASS; device walk PENDING) | All 12 Android build/test tasks (T025, T032, T039, T047, T054, T062, T073, T088, T094, T103, T109, T117) implemented and verified (`./gradlew testDebugUnitTest`: 47/47 pass incl. ViewModel + Robolectric Compose UI tests; `compileDebugAndroidTestKotlin` pass; `assembleRelease` pass at 1.2 MB ≤ 15 MB; phone editor has 5-minute steps with no drag/resize and tablets ≥ 600 dp render read-only `MbWeekGrid`). Live device/emulator walkthrough (T122) awaits a connected Android device or emulator. |
| V28 | Arabic-speaking staff review | PENDING | Blocked on human Arabic-speaking staff review across web & Android (T121) |

## Re-confirmed Constitution Check

| Principle / section | Re-confirmation | Status |
|---|---|---|
| I. Arabic first, RTL | `i18n-export --check` and 21 `i18n` tests green; audit of all 003 templates, handlers and `timetable-grid.js` found zero hard-coded user-facing strings; RTL rendered across Sidr and Nour in Playwright (`ar-DZ`). Human Arabic staff sign-off (T121 / V28) still pending. | ⚠️ Web automated pass; T121 pending |
| II. One school, one tenant | `tenant_isolation`, `timetable_isolation`, `no_context`, `audit_append_only`, `entry_functions` all pass with `MANBITNA_REQUIRE_DB=1`. | ✅ |
| III. Access follows relationships | `timetable`, `teacher_reach`, `schedule`, `staff`, `groups` negative-access suites all pass; staff phone stays behind `contact_visibility`. | ✅ |
| IV. History preserved | Immutability trigger (`session_changes`, `timetable_isolation`), effective-dated forward-only rules (`groups`, `staff`, `reconcile`), and append-only audit (`audit_append_only`) all pass. | ✅ |
| V. Money ledger | `no_pay_fields` (4/4) confirms no pay column, schema field, or page field exists in 003. | ✅ |
| VI. Configured per school | Second fixture school (Nour: Sat–Sun, `Europe/Paris` DST, Arabic-Indic digits) verified in `reconcile` and Playwright. | ✅ |
| VII. Phone-first | Playwright `phone` project (Pixel 7) passes every 003 flow; `slow-4g` next-session renders in 459 ms. | ✅ |
| VIII. Pilot-first simplicity | No new runtime dependency added; `tests/access` reuses workspace `tokens` crate for JS budget measurement. | ✅ |
| Technology constraints & budgets | Local query, row and JS budgets pass in `tests/access/tests/budget.rs` and `tokens budget`; staging Worker CPU ≤ 5 ms measurement (T120) still pending staging run. | ⚠️ Local pass; T120 pending |
| Android parity | OpenAPI endpoints and all 6 Android packages (`calendar`, `staff`, `groups`, `timetable`, `changes`, `schedule`) + read-only tablet `MbWeekGrid` implemented and verified on JVM/Robolectric (47/47 tests, 1.2 MB release APK); live device/emulator walk (T122) awaits a connected device/emulator. | ⚠️ Built & unit/UI-tested; T122 device walk pending |
