# Validation record

Use the [acceptance walkthrough](../quickstart.md) for reproduction. A successful response or a
visible local mark alone is not proof of receipt. All local checks use fictional schools and an
isolated PostgreSQL 17 database. No production service or human account is used.

| Area | Evidence |
|---|---|
| Web register | The phone scenarios in `tests/e2e/attendance-offline.spec.ts` exercise incomplete submissions, replay, final counts and corrections. `crates/app/tests/register_web_contract.rs` distinguishes JSON errors from HTML form navigation at the apex and school host. |
| Family visibility | `family_home_distinguishes_no_class_unpublished_and_hidden_attendance` in `crates/app/tests/us1.rs` checks a child on a day without a class, then with a class but no released mark, then with attendance access removed. |
| Accounts and administration | Rust suites `us1`, `us2`, `us4_us5`, `us6_us7`; access suite `settings`. These cover resend privacy, archive reason and audit attribution, support paging and grant revocation. Phone browser scenarios cover partial-day time entry, account controls, error recovery and finance grants. |
| Standalone tour | At 390 px the receipt button is inside the viewport and opens `REC-001`. `tests/e2e/demo/try.spec.ts` also checks the school demo only offers its sample rosters. |
| School office and notices | `tests/access/tests/usability_015_office.rs` and `inbox_receive.rs` check refusal, permission, deduplication and receipt history in PostgreSQL. `tests/e2e/inbox/notice.spec.ts` checks the sender sees “opened” before the recipient explicitly acknowledges, including sign-in from an email link with JavaScript off. |
| Web layouts | `tests/e2e/usability/` exercises keyboard focus, readable labels at 200%, tablet directory actions and overlapping lessons across 390, 600, 768, 1024 and 1280 px. The real demo’s reopened register showed 16 marked for 16 roster rows, and both office tabs opened the intended destination. |
| Android device | On an API 35 emulator with an English system locale, a fresh demo opened in Arabic. A fictional teacher marked one pupil absent in airplane mode, force-stopped the app, reopened Registers and recovered 1/11 marked. Rotating at 200% retained that count. In an independent query scoped to that single school and register, the school went from zero marks offline to one absent in an open draft after reconnect, then exactly one absent and ten present after explicit submission. The teacher could open Report my absence with the keyboard; a guardian could select the second child and open a private enquiry. `SchoolWorkNavigationTest` exercised Back and restoration, and `OfflineRegisterTest` reopened Room and checked that a second account could not display or send the first account’s marks. |
| Android correction | The reopened register showed 11 marked and no unmarked section. Correcting the absent pupil showed their name and original mark with no replacement selected. An empty submission showed both field errors. After choosing “late” and entering a reason, PostgreSQL still held the original absence plus one `absent → late` correction with actor, reason and timestamp. |
| Visual references | Compared 58 desktop and phone references in the Linux Playwright image used by CI. The guardian’s enlarged action is the only web reference changed. The 200% Android attendance reference was regenerated for the new two-column action layout; thresholds were not relaxed. |
| Shared-phone upgrades | `RegisterStoreMigrationDeviceTest` checks the real Room upgrade. Pending v1 marks and sealed requests, including unknown bodies, survive without being assigned to a new account. `DraftDeliveryTest` and `SubstituteEligibilityTest` cover owner-bound replay, draft receipts, final submission and online-only substitute rosters. |
| School-clock administration | The director’s Android support form was opened from Home; it showed separate local dates, times and the school zone. No access was granted during the walkthrough. `SupportWindowTest` and `CreateSupportGrantFormTest` cover daylight-saving gaps and folds, an unavailable service and preserving entered values after a refusal. |

The Rust workspace passed 739 checks apart from the separately run PostgreSQL suite below.
Product and demo Workers both linked for `wasm32-unknown-unknown`. The Android app passed
262 JVM/render tests, the API module passed 7, and 20 instrumented tests passed on API 35.
The register passed 10 Chromium phone scenarios and 6 authenticated HTTPS WebKit scenarios;
2 worker-inspection scenarios run only in Chromium. The broader product and demo browser runs
had local timeouts; the affected journeys passed when rerun serially on fresh fixtures.
Fluent export, generated CSS, component parity, stylelint and the existing byte budgets passed.

An Arabic-speaking pilot-school wording/usability review and a physical-handset check are
separate from automated browser, emulator and rendering checks; no such review is implied here.

The full PostgreSQL access run passed 429 checks. The remaining calendar reconciliation test
also failed, unchanged, on the `main` baseline (`bfc289d`). It requires four days between the
start of a term and the next Europe/Paris clock change; the fixture term starts on March 25,
2027, three days before the March 28 change. No scheduling behavior or test threshold was
changed to hide that result.

The hosted GitHub Actions jobs did not start because of the repository’s billing/spending limit;
the checks above ran locally. No CI approval, merge or deployment is implied.
