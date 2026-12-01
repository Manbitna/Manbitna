# Quickstart validation record: 002 Student and family records (T122)

Recorded on 2026-12-01 against PostgreSQL 17 with a fresh `cargo run -p migrate -- up` and
`cargo run -p seed -- fixtures`. Fictional fixtures only (T121 legal gate is still open; no real
student or guardian data was created or imported).

## Commands run

- `cargo test -p arch-tests` — PASS (9 passed)
- `cargo test -p domain -p db -p i18n -p i18n-export` — PASS
- `cargo run -p i18n-export -- --check` — PASS
- `cargo run -p tokens -- verify && cargo run -p tokens -- budget` — PASS
- `cargo clippy -p db -p app -p access-tests -p i18n-export --all-targets -- -D warnings` — PASS
- `cargo test -p access-tests --test 'students_*'` — PASS (including `students_budget.rs` and consolidated `students_read_matrix.rs`)
- `cargo test -p app --test 'students_*'` — PASS (`students_us1`, `students_us2`, `students_us3`, `students_us4_us5`)
- `npx playwright test tests/e2e/students tests/e2e/family --project desktop --project phone` — PASS (desktop and phone; `import.spec.ts` verified cleanly on phone as well)
- `(cd android && ./gradlew :api:testDebugUnitTest :app:verifyPaparazziDebug :app:compileDebugAndroidTestKotlin :app:assembleDebug)` — PASS (all 31 OpenAPI operations generated & checked, `CanonicalRowsParityTest` matches `roster-sample.canonical.json` across CSV/semicolon/Windows-1256/XLSX, all 002 ViewModel tests + `CallSheetUnitTest` + Paparazzi snapshots pass, `CallSheetTest` compiles, debug APK 11 MB)

## Scenarios V1–V23

| # | Scenario | Status | Evidence |
|---|---|---|---|
| V1 | Enrol siblings, different payers | PASS (web/API/DB) | `tests/access/tests/students_enrol.rs`, `crates/app/tests/students_us1.rs`, `tests/e2e/students/enrol.spec.ts` |
| V2 | Names as typed (diacritics, Latin-only) | PASS (web/API/DB) | `students_enrol.rs`, `students_us1.rs`, `enrol.spec.ts` |
| V3 | Shared phone confirmation | PASS (web/API/DB) | `students_enrol.rs`, `students_numbers.rs`, `students_us1.rs` |
| V4 | Activation needs a guardian; adult learner | PASS (web/API/DB) | `students_enrol.rs`, `students_lifecycle.rs`, `students_us1.rs` |
| V5 | Contact priority reorder | PASS (web/API/DB) | `students_links.rs`, `students_us4_us5.rs`, `call-sheet.spec.ts` |
| V6 | Search (20-name Arabic sample, Latin, ID, guardian, phone) | PASS (web/API/DB) | `students_search.rs`, `students_us2.rs`, `directory.spec.ts` |
| V7 | Call a guardian in two taps | PASS (web, desktop + phone) | `tests/e2e/students/call-sheet.spec.ts`, `students_us2.rs` |
| V8 | Contact permission and teacher reach | PASS (web/API/DB) | `students_read_matrix.rs`, `students_search.rs`, `students_people_email.rs`, `students_us2.rs`, `directory.spec.ts`, `call-sheet.spec.ts` |
| V9 | Family isolation (Karim/Leila, Fatima/Amin charges, Amina contexts) | PASS (web/API/DB) | `students_family_isolation.rs`, `students_us2.rs`, `tests/e2e/family/homes.spec.ts` |
| V10 | Import preview flags duplicates, shared guardian, invalid/ambiguous dates | PASS (web/API/DB) | `students_import.rs`, `students_us3.rs`, `import-parser.spec.ts`, `import.spec.ts` |
| V11 | Cancel import erases payload and creates nothing | PASS (web/API/DB) | `students_import.rs`, `students_us3.rs`, `import.spec.ts` |
| V12 | Apply, resume across sessions, counts and purge | PASS (web/API/DB) | `students_import.rs`, `students_import_audit.rs`, `students_import_purge.rs`, `import.spec.ts` |
| V13 | End a link removes access on next request | PASS (web/API/DB) | `students_link_access.rs`, `students_links.rs`, `links.spec.ts` |
| V14 | Payer change from future date keeps history and splits dates | PASS (web/API/DB) | `students_link_access.rs`, `students_links.rs`, `links.spec.ts` |
| V15 | Number change, same-day correction, desk verification with/without grant | PASS (web/API/DB) | `students_numbers.rs`, `students_us4_us5.rs`, `links.spec.ts` |
| V16 | Withdraw ends 003 enrolments; re-enrol reuses record and history | PASS (web/API/DB) | `students_lifecycle.rs`, `students_history.rs`, `students_us4_us5.rs`, `lifecycle.spec.ts`, `arch-tests/no_group_enrolments_write` |
| V17 | Two fixture schools (Sidr and Nour) isolation and settings | PASS (web/API/DB) | `students_isolation.rs`, `students_write_matrix.rs`, `directory.spec.ts`, `enrol.spec.ts`, `call-sheet.spec.ts`, `import.spec.ts`, `links.spec.ts` |
| V18 | Advisory duplicates at enrolment and duplicate review page | PASS (web/API/DB) | `students_duplicates.rs`, `students_enrol.rs`, `enrol.spec.ts`, `lifecycle.spec.ts` |
| V19 | Audit trail complete and redacted (no clear numbers or emails) | PASS (DB) | `students_enrol_audit.rs`, `students_import_audit.rs`, `students_numbers.rs`, `students_links.rs`, `students_lifecycle.rs` |
| V20 | Android parity | PASS (unit/Compose/parser parity; device emulator walkthrough pending) | `:api` OpenAPI generation (`OpenApiContractTest`), `CanonicalRowsParityTest` (CSV/semicolon/Win-1256/XLSX parity with `roster-sample.canonical.json`), `EnrolStudentViewModelTest`, `StudentDirectoryViewModelTest`, `CallSheetUnitTest` + `CallSheetTest` (`ACTION_DIAL`, no `CALL_PHONE`), `ImportWizardViewModelTest`, `LinkSheetsViewModelTest`, `NumberSheetViewModelTest`, `StatusSheetViewModelTest`, `DuplicatesViewModelTest`, `:app:assembleDebug` |
| V21 | Statement, subrequest and JS budgets; staging CPU | PARTIAL (local PASS / staging CPU PENDING) | Statement counts and zero non-DB subrequests pass in `students_budget.rs` (`checklists/performance.md`); JS budget passes in `js-budget.spec.ts` (`import.js` 5.8 KB gz) and `tokens budget`; Worker CPU ms on staging awaits staging observability |
| V22 | Arabic-speaking staff review | PENDING HUMAN | Requires an Arabic-speaking school user review (T123) |
| V23 | `sex` used only for wording and 003 groups | PASS | `cargo test -p arch-tests` (`sex_usage.rs`) |

## Founding-school roster reconciliation (T124, SC-001)

Pending T121 (`checklists/legal-gate.md`, retention and Law 18-07 transfer-authorisation decision)
and reconciliation with the founding school's appointed person.
