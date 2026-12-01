# Validation record: 004 Attendance and teacher cover (T155, T157)

Recorded against PostgreSQL 17 with fresh `migrate up`, `seed fixtures --with-attendance`, and
fictional fixtures only.

## Automated checks run

- `cargo test -p domain -- absence_ cover_ attendance_` — PASS
- `cargo test -p app --lib` — PASS (120 passed)
- `cargo test --manifest-path crates/worker/Cargo.toml` — PASS (includes `register_syncs_purge` schedule registration)
- `cargo test -p tokens` & `cargo run -p tokens -- verify` & `cargo run -p tokens -- budget` — PASS (76 tests; CSS 17.9 KB / 25.0 KB, all JS & SW within budget)
- `cargo run -p i18n-export -- --check` — PASS (`ar`/`fr`/`en` Fluent + Android XML parity)
- `cargo test -p access-tests` (004 suites + 003 regression + 010 demo template):
  - `attendance_isolation`, `attendance_absence`, `attendance_absence_access`, `attendance_no_pay` — PASS
  - `attendance_cover`, `attendance_cover_access`, `attendance_cover_external`, `attendance_evidence_views`, `session_changes` — PASS
  - `attendance_register`, `attendance_sync`, `attendance_register_access`, `attendance_corrections`, `attendance_purge` — PASS
  - `attendance_outstanding`, `attendance_office_corrections` — PASS
  - `attendance_release`, `attendance_family_access` — PASS
  - `attendance_contact`, `attendance_absent_list` — PASS
  - `attendance_modes`, `attendance_budget`, `demo_template` — PASS
- `npx playwright test tests/e2e/budget.spec.ts tests/e2e/attendance-*.spec.ts --project desktop --project phone` — PASS (21/21 passed across desktop and Pixel 7 phone: absence flow, cover desk, online & offline register + SW, office outstanding & corrections, family & student views, absent pupils & `contact.js`, daily vs per-session modes, `Cache-Control: private, no-store` & strict CSP, full RTL & zero-overflow sweep in Sidr and Nour)
- Android (`JAVA_HOME=temurin-17`, `ANDROID_HOME=~/Library/Android/sdk`):
  - `./gradlew :app:testDebugUnitTest` — PASS (all 004 unit tests: `AbsenceViewModelTest`, `AttendanceSettingsViewModelTest`, `CoverDeskViewModelTest`, `CoverOptionsViewModelTest`, `SyncEngineTest`, `RegisterViewModelTest`, `OutstandingRegistersViewModelTest`, `PupilAttendanceViewModelTest`, `ChildAttendanceViewModelTest`, `ReleaseQueueViewModelTest`, `AbsentPupilsViewModelTest`, `RegisterScopeTest`)
  - `./gradlew :app:compileDebugAndroidTestKotlin` — PASS (compiles `RegisterOfflineTest` instrumented offline Room + WorkManager suite against `tests/fixtures/attendance/offline-scenario.json`)
  - `./gradlew :app:connectedDebugAndroidTest` — **NOT RUN (no booted Android emulator/device in this environment)**; instrumented test compilation verified and unit-level offline sync verified via `SyncEngineTest` against the same shared fixture.
- Playwright `webkit` (iPhone 14) project — **NOT RUN (WebKit browser binary not pre-cached locally; Chromium desktop + Pixel 7 phone verified)**.

## Quickstart validation scenarios V1–V34

| # | Scenario | Status | Evidence |
|---|---|---|---|
| V1 | Teacher reports own absence; overlap refused in Arabic; coordinator confirms | PASS | `attendance_absence.rs`, `tests/e2e/attendance-absence.spec.ts` |
| V2 | On-behalf absence for past window requires `late_reason`; director amends | PASS | `attendance_absence.rs`, `attendance_absence_access.rs` |
| V3 | Teacher absence access matrix & isolation across Sidr/Nour | PASS | `attendance_absence_access.rs`, `attendance_isolation.rs` |
| V4 | No pay fields or calculations anywhere in 004 | PASS | `attendance_no_pay.rs` |
| V5 | Cover desk lists affected sessions; ranked eligible substitutes | PASS | `attendance_cover.rs`, `tests/e2e/attendance-cover.spec.ts` |
| V6 | Assign substitute; double-booking refused unless override with reason | PASS | `attendance_cover.rs`, `domain::cover` tests |
| V7 | Combine / cancel / leave uncovered decisions and session status lock | PASS | `attendance_cover.rs`, `session_changes.rs` |
| V8 | External substitute invitation with bounded membership window & optional `cover_announcements` grant | PASS | `attendance_cover_external.rs` |
| V9 | Cover access matrix & isolation; `SessionView.cover` + `absent_uncovered` | PASS | `attendance_cover_access.rs`, `attendance_evidence_views.rs` |
| V10 | Teacher marks register online; "mark remaining present"; submit & lock session | PASS | `attendance_register.rs`, `tests/e2e/attendance-register.spec.ts` |
| V11 | Register works without JavaScript (`POST` form fallback) | PASS | `attendance_register.rs`, `tests/e2e/attendance-register.spec.ts` |
| V12 | Offline register marking, local persistence & reconnect sync | PASS | `attendance_sync.rs`, `tests/e2e/attendance-offline.spec.ts`, `SyncEngineTest.kt` |
| V13 | Idempotent batch replay with identical payload returns stored receipt; mismatch returns 409 | PASS | `attendance_sync.rs` |
| V14 | Multi-device LWW per pupil `(marked_at, op_id)` & partial batch conflict handling | PASS | `attendance_sync.rs`, `domain::attendance::merge` |
| V15 | Substitute opens covered session roster & submits register; access ends after session | PASS | `attendance_register_access.rs` |
| V16 | Teacher same-day self-correction with reason; past-day locked to office | PASS | `attendance_corrections.rs` |
| V17 | Re-submission refused; cancelled session cannot take register | PASS | `attendance_register.rs` |
| V18 | Daily `register_syncs_purge` scheduled job removes expired receipts (> 30 days) | PASS | `attendance_purge.rs`, `crates/worker/tests/schedule.rs` |
| V19 | Register access matrix & tenant isolation | PASS | `attendance_register_access.rs`, `attendance_isolation.rs` |
| V20 | Office corrects submitted register at any time with reason; stale `from_mark` -> 409 `mark_changed` | PASS | `attendance_office_corrections.rs`, `tests/e2e/attendance-office.spec.ts` |
| V21 | `absent -> excused` honours `excuse_conversion_roles`; late submit requires `late_reason`; pupil added post-submit | PASS | `attendance_office_corrections.rs` |
| V22 | Outstanding registers ordered overdue-first; cancelled excluded; reminder rate-limited per clock hour | PASS | `attendance_outstanding.rs`, `tests/e2e/attendance-office.spec.ts` |
| V23 | Evidence views `absence_evidence_v` & `cover_given_v` reflect confirmed absences & cover | PASS | `attendance_evidence_views.rs` |
| V24 | Release policy: Sidr releases on submission; Nour awaits manual office release (no undo); outbox deduped | PASS | `attendance_release.rs`, `tests/e2e/attendance-family.spec.ts` |
| V25 | Guardian & student see only released effective marks + `corrected` flag; ended link & unlinked child denied | PASS | `attendance_family_access.rs`, `tests/e2e/attendance-family.spec.ts` |
| V26 | Absent pupils list & two-tap `tel:` call sheet gated by `contact_visibility`; contact attempt logged without digits | PASS | `attendance_contact.rs`, `attendance_absent_list.rs`, `tests/e2e/attendance-contact.spec.ts` |
| V27 | Multi-role user (Amina teacher + guardian) sees only context-appropriate data | PASS | `attendance_family_access.rs`, `attendance_register_access.rs` |
| V28 | Daily mode (Sidr) vs per-session mode (Nour): expected counts, anchor session, lock-on-marks, next-day change | PASS | `attendance_modes.rs`, `tests/e2e/attendance-modes.spec.ts`, `RegisterScopeTest.kt` |
| V29 | `Cache-Control: private, no-store` & strict CSP on all 004 pages; SW clears register cache on sign-out | PASS | `tests/e2e/attendance-headers.spec.ts`, `static/sw/register.js` |
| V30 | Demo school template includes 004 attendance data; demo mailbox isolation preserved | PASS | `tests/access/tests/demo_template.rs` (3/3 passed) |
| V31 | Budget checks (SQL round trips, CSS/JS/SW gzip sizes, staging CPU) | PARTIAL (local PASS / staging CPU PENDING) | `checklists/performance.md` |
| V32 | Android offline & Compose suite | PARTIAL (unit + androidTest compile PASS / emulator run PENDING) | `:app:testDebugUnitTest`, `:app:compileDebugAndroidTestKotlin` |
| V33 | Full RTL sweep across Sidr (Western digits, Maghreb months) & Nour (Arabic-Indic digits, Mashreq months) | PASS | `tests/e2e/attendance-rtl.spec.ts` (desktop & phone, zero horizontal overflow) |
| V34 | Arabic-speaking school-user review | PENDING HUMAN | `checklists/arabic-review.md` |

## Constitution Check re-confirmation

- **Arabic-first, RTL by default, zero hard-coded user strings**: verified (`locales/{ar,fr,en}.ftl`, `i18n-export --check`, `attendance-rtl.spec.ts`).
- **One school = one tenant (RLS + unforgeable `app.current_school_id()`)**: verified (`attendance_isolation.rs`, all `*_access.rs` suites).
- **Verified relationships & grants re-checked at read time**: verified (`guardian_links` effective dating, `contact_visibility`, `cover_announcements`, cover coordinator grant).
- **Append-only history**: verified (`attendance_corrections`, `absence.amended`, `register.submitted_late`, `family_contact_attempts`, immutable `audit_events`).
- **No money/pay coupling in 004**: verified (`attendance_no_pay.rs`, read-only `absence_evidence_v` / `cover_given_v` views for 007).
- **Fictional data only, no secrets**: verified across fixtures, tests, and demo seed (`demo_template.rs`).
- **Free-tier budget**: verified locally (`checklists/performance.md`: 2–9 Postgres round trips, 17.9 KB CSS, 3.7 KB `register.js`, 1.1 KB `sw/register.js`, 0.4 KB `contact.js`).
