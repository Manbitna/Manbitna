# Tasks: Mobile school office redesign

**Input**: [plan.md](plan.md), [spec.md](spec.md), [screens.md](screens.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/README.md), [quickstart.md](quickstart.md)

**Tests**: required by the constitution (tenant isolation, role negatives, RTL).

**Paths**: `A/` = `android/app/src/main/java/com/manbitna/app/`, `AT/` = `android/app/src/test/java/com/manbitna/app/`, `I/` = `ios/Manbitna/`, `IT/` = `ios/ManbitnaTests/`. Strings go in `android/app/src/main/res/values{,-ar,-fr}/strings.xml` and `I/Resources/Localizable.xcstrings`, Arabic first.

**Slices** are groups of commits in the one pull request #56 (plan.md): S0 = Phase 2, S1 = T009–T022, S2 = register states, comparison and scanning (T023, T024 and US2), S3 = US3, S4 = US4, S5 = polish. T049 onwards were added with design v2 and name their slice.

## Phase 1: Setup

- [X] T001 Set the `028` row in `specs/README.md` to "In progress" when S0 starts.

## Phase 2: Late scoped scan (S0, blocks US2)

**Goal**: FR-012 and FR-013 on the server, so web and apps share one rule.

- [X] T002 Add the failing table tests for the decision in `data-model.md` "Scoped scan decision" (inside window, 30 minutes exactly and 30 minutes and 1 second after, daily cutoff, not hand-markable, submitted, cancelled, before opening) in `crates/domain/src/attendance/check_in.rs`.
- [X] T003 Implement the decision in `crates/domain/src/attendance/check_in.rs` with a constant `ARRIVAL_ALERT_LEEWAY` of 30 minutes; leave `scan_open` and entrance `resolve` unchanged.
- [X] T004 Add a scoped check beside `SessionContext::card_scan_open` in `crates/db/src/registers.rs` that takes whether the actor may still mark by hand (office: not submitted; teacher of record or cover: also `now < window_end`). Use it for `can_scan_cards` and for `session_scan` (web class scanner, `crates/db/src/check_in.rs`). Leave `card_scan_open` unchanged: confirmed entrance choices rely on it.
- [X] T005 In `record` in `crates/db/src/check_in.rs`, use the scoped check for `Kind::Session` only; `Kind::Entrance` keeps `card_scan_open`. Keep the mark and attempt but write `attendance.arrived` only when the decision says so.
- [X] T006 Add access tests for every row of the quickstart.md late-scan table, including the other-school, ended-cover and `card_scanning`-only refusals, in `tests/access/tests/check_in.rs`; in `tests/access/tests/entrance_scan.rs` confirm that both a plain entrance scan and a confirmed choice on an ended, still-editable register return `closed` or no match.
- [X] T007 Show the late context on the web scan control and scan page for office and teacher (`crates/app/src/web/office/attendance/registers.rs`, `crates/app/src/web/teacher/attendance/registers.rs`, `crates/app/src/web/office/scan.rs`), with strings in `locales/ar.ftl`, `fr.ftl`, `en.ftl`.
- [X] T008 [P] Update the `/check-ins` description in `specs/004-attendance-and-cover/contracts/openapi.yaml`, then run `ios/ManbitnaAPI/sync-contracts.sh`.

**Checkpoint**: `cargo test -p domain check_in` and `cargo test -p access-tests --test access -- check_in::` pass.

## Phase 3: US1 — Find the right class and finish attendance (P1) 🎯

**Goal**: FR-001–008, FR-022. **Independent test**: spec.md User Story 1, no camera.

### Shell and navigation (S1)

- [ ] T009 [US1] Capture the 24 screens of design v2 (`design/mockups/028-mobile-redesign/screens.pdf`), plus any state the gallery omits, at 390 width into `specs/028-mobile-redesign/reference/`, named by screen and state; this is the comparison set for FR-024.
- [ ] T010 [US1] Android: build the shared components of plan.md "Design and navigation reference" to the prototype's geometry in `A/ui/components/`, on school palette tokens, and add them to the showcase.
- [ ] T011 [US1] iPhone: the same components in `I/UI/Components/`.
- [X] T012 [P] [US1] Test that every drawer entry an office role is authorised for today is reachable from المزيد and that unauthorised ones are absent, in `AT/home/` and `IT/Navigation/`.
- [X] T013 [US1] Android: give office roles the M01 bar (الرئيسية، الجدول، المسح، الرسائل، المزيد) and replace the drawer with a searchable full-height المزيد built from the existing sections, in `A/home/RoleShell.kt`, `A/home/OfficeNavigation.kt`, new `A/home/MoreScreen.kt`, `A/ui/components/Navigation.kt`. المسح stays hidden until T028. Order and rows of المزيد, bar visibility and stack behaviour follow the prototype.
- [X] T014 [US1] iPhone: the same in `I/Home/RoleShell.swift`, `I/Navigation/NavSections.swift`, new `I/Home/MoreView.swift`.
- [ ] T015 [US1] Carry an occurrence reference (data-model.md "Occurrence reference": session id, date, origin, day, filters, scroll) so back restores the origin, in `A/home/SchoolNavigation.kt` and `I/Navigation/SchoolNavigation.swift`, with tests in `AT/home/` and `IT/Navigation/`.

### Home, Today, outstanding, week (S1)

- [ ] T016 [P] [US1] Android: Home order and states of M02 in `A/home/OfficeHome.kt`, `A/home/OfficeHomeBlocks.kt`, `A/home/OfficeHomeSections.kt`; if a field is missing from `/home/summary`, add it with its test in `crates/app/src/api/home.rs` and `specs/012-school-styles-redesign/contracts/openapi.yaml`. Includes the الغائبون اليوم sheet and the header user action.
- [ ] T017 [P] [US1] iPhone: the same in `I/Pages/OfficeHome/`.
- [X] T018 [US1] Today and outstanding registers grouped by date, oldest first, with reminder review sheet (teacher, date, time, class, text), success and retry via `…/register/remind`, in `A/followup/` and `I/Pages/OfficeAttendance/`.
- [X] T019 [US1] Week agenda of M03: seven-day strip, occupied intervals only, one row per occurrence, publication line, closures, planning warnings, one tap to the dated session, in `A/schedule/ScheduleScreens.kt`, `A/schedule/ScheduleViewModel.kt` and `I/Pages/Schedule/`. Includes the planning warnings sheet.
- [X] T020 [US1] Point every dated-lesson link (Home, Today, week, group, pupil timetable, outstanding, search) at the one session screen in `A/home/SchoolNavigation.kt` and `I/Home/SchoolPageRouter.swift`.

### Dated session, upcoming state (S1)

- [ ] T021 [P] [US1] Tests for the M04 state mapping (upcoming, open, ended editable, submitted, unavailable) and bulk fill, undo and review in `AT/attendance/` and `IT/Pages/`.
- [X] T022 [US1] Upcoming state: lesson details from the occurrence plus `GET /groups/{groupId}/roster?on=`, details without names when the roster is refused (research.md R3), in `A/attendance/RegisterScreens.kt`, `A/attendance/RegisterViewModel.kt` and `I/Pages/Register/`.

### Dated session and register (S2)

- [ ] T023 [US1] Open, ended, submitted and unavailable states, four statuses, footer with remaining count, تسجيل الباقين حاضرين, تراجع, review sheet, keeping the 004 offline store and conflict reconciliation, in the same files.
- [ ] T024 [US1] Compare US1 screens on both apps with `reference/`, fix differences, record accepted ones in `specs/028-mobile-redesign/validation.md` (SC-006).

**Checkpoint**: User Story 1 passes on both platforms.

## Phase 4: US2 — Scan at reception or in one class (P1)

**Goal**: FR-009–013 and 027's postponed T038–T042. **Independent test**: spec.md User Story 2. **Needs** Phase 2.

- [X] T025 [US2] Android: replace `play-services-code-scanner` with CameraX (`camera-camera2`, `camera-lifecycle`, `camera-view`) and `play-services-mlkit-barcode-scanning` in `android/gradle/libs.versions.toml`, `android/app/build.gradle.kts`, add the camera permission in `android/app/src/main/AndroidManifest.xml`; record APK size before and after in `specs/028-mobile-redesign/validation.md`. (Android done)
- [X] T026 [P] [US2] Android: continuous scanner view with frame, rear camera by default, camera choice, denial and retry, stop on background, in new `A/checkin/CameraPreview.kt`. (Android done)
- [ ] T027 [P] [US2] iPhone: same behaviour by extending `ScannerController` out of `I/Pages/CheckIn/CheckInView.swift` into `I/Pages/CheckIn/CameraScanner.swift`; keep the `MANBITNA_SCAN_TEXT` debug hook. (iPhone done: `CameraScanner.swift`, continuous, rear first, switch, stops off-screen and in the background; debug hook kept.)
- [X] T028 [US2] Read `/me/scan-capabilities` and show المسح (office bar and teacher bar) and the class scan action only when allowed, in `A/home/RoleShell.kt`, `A/checkin/CheckInViewModel.kt`, `I/Home/RoleShell.swift`, `I/Pages/CheckIn/CheckInModel.swift`; add the client calls in `android/api/src/main/kotlin/com/manbitna/api/`. (Android done)
- [ ] T029 [P] [US2] Tests for every row of the M05 table (one, several, daily dedupe, refusal, scoped, duplicate, uncertain result, background) in `AT/checkin/` and `IT/CheckInTests.swift`. (Android partial: view-model tests for one, several, pick, dismiss, stale choice, lost answer, revoked grant and the late wording; no camera-level or scoped-card tests) (iPhone done, few tests: one, several and cancel, stale, refusal, lost grant, scoped, repeat, unknown result, background, late boundary, undo.)
- [X] T030 [US2] Android entrance and class scanner screens: M05 results, choice sheet, `stale_choice`, recent list, resume, reconcile an unknown result with the same `scan_id`, clear on identity or grant change, in `A/checkin/CheckInScreen.kt`, `A/checkin/CheckInViewModel.kt`. (Android done)
- [ ] T031 [US2] iPhone: the same in `I/Pages/CheckIn/`. (iPhone done: entrance and class screens, M05 results, choice sheet, stale_choice, recent list, same-`scan_id` retry, clear on background. Accepted and choice screens seen only through unit tests: the simulator has no camera and no valid card.)
- [X] T032 [US2] Entry points: المسح opens entrance mode; open and ended registers open class mode with group, date, time, room and late context, returning with marks intact, in `A/attendance/RegisterScreens.kt`, `I/Pages/Register/RegisterView.swift`. (Android done)
- [ ] T033 [US2] The same comparison for the scanner and late-register screens (SC-006).

**Checkpoint**: User Story 2 passes on both platforms with the demo cards.

## Phase 5: US3 — Address an announcement safely (P1)

**Goal**: FR-014–017. **Independent test**: spec.md User Story 3.

- [ ] T034 [P] [US3] Tests: no default audience, category change clears targets, draft restores without broadening, stale digest blocks confirm, single publish, in `AT/inbox/` and `IT/Inbox/`. (Android partial: tests for no default audience and the normaliser only) (iPhone: recipient selection test only)
- [X] T035 [P] [US3] Inbox order of M06 (إعلان جديد and folders first, settings under خيارات) in `A/inbox/InboxScreen.kt`, `A/inbox/InboxControls.kt` and `I/Pages/Inbox/InboxPages.swift`. Includes the message reader sheet and the private conversations row. (Android done) (iPhone done, except the reader sheet: a notice still opens as a page) (iPhone done wave C: notice opens as a sheet)
- [X] T036 [US3] Composer sheet and recipient picker of M07 (five choices, group recipient types, Arabic-tolerant search, only authorised options from `/inbox/options`) in `A/inbox/ComposeNoticeScreen.kt`, `A/inbox/DraftRecovery.kt` and `I/Pages/Inbox/ComposeViews.swift`, `DraftRecovery.swift`; data-model.md "Audience selection". (Android done) (iPhone done wave C: composer opens as a sheet)
- [X] T037 [US3] Review screen with school, type, labels, unique count, title and body from draft preview; confirm with `audienceDigest`, re-review when stale, keep text on failure, same files. Home's announcement action opens this composer (`A/home/OfficeHomeBlocks.kt`, `I/Pages/OfficeHome/OfficeHomeView.swift`). (Android done) (iPhone done wave C: review sheet kept (visibility not photographed))
- [ ] T038 [US3] The same comparison for messages, composer, picker and review (SC-006).

## Phase 6: US4 — Find a pupil, programme or balance (P2)

**Goal**: FR-018–021. **Independent test**: spec.md User Story 4.

- [X] T039 [P] [US4] Groups with counts and search, group page with dated lessons and roster, in `A/groups/` and `I/Pages/Staff/GroupsViews.swift`. (Android done) (iPhone done, without the teacher name on the list row: the list read has none)
- [X] T040 [P] [US4] Pupil search and M08 profile (header once, attendance and timetable first, tabs, إدارة with named confirmation for graduation and withdrawal) in `A/students/StudentDirectoryScreen.kt`, `A/students/StudentRecordScreen.kt`, `A/students/StatusSheet.kt` and `I/Pages/Student/`. Includes the pupil timetable and attendance sheets. (Android done) (iPhone done; تقدّم الطالب left out, E01) (iPhone done wave C: pupil list in a card, label inside field, overflow menu)
- [X] T041 [P] [US4] Calendar sections and separate programme form of M09 (school days or seven toggles, restore mode, validation) in `A/calendar/` and `I/Pages/Staff/CalendarViews.swift`, with tests in `AT/calendar/` and `IT/Pages/`. (Android done) (iPhone done, create only: the school has no programme update)
- [X] T042 [P] [US4] Fee follow-up of M10 (remaining, overdue subset, collected, status plus name filter, distinct empty states) in `A/home/FinanceScreens.kt` and `I/Pages/Tuition/`, with filter tests in `AT/home/` and `IT/Tuition/`. (Android done)
- [ ] T043 [US4] The same comparison for المزيد, groups, pupils, calendar, programmes and fees (SC-006, SC-009).

## Phase 7: Polish (S5)

- [ ] T044 Empty, loading, stale, retry, focus-return and identity-switch behaviour (FR-022) checked screen by screen; fix in place.
- [ ] T045 [P] Remove every simulated control and keep preview-only destinations wired to the existing workflows (FR-023); check demo builds still send only to the demo mailbox.
- [ ] T046 Run `cargo run -p tokens -- parity`, both platforms' test suites and `ios/ManbitnaAPI/sync-contracts.sh --check`.
- [ ] T047 Run the M11 matrix (SC-007) on emulator and simulator (320, 390, 440 widths, large text, screen reader, denied camera, offline, revoked grant) and record results in `specs/028-mobile-redesign/validation.md`, including a second fixture school with other school days, digits and palette (constitution VI). Write the SC-001, SC-002 and SC-004 staff trial script there; mark physical cameras and staff trials as not run.
- [ ] T048 Arabic copy review by an Arabic-speaking school user; record in `specs/028-mobile-redesign/checklists/requirements.md`. Update `specs/README.md` status.

## Phase 8: Design v2 additions

### S0

- [X] T049 Add `arrival_alert_until` to the register read and the class scan session (research.md R2), with tests, in `crates/db/src/registers.rs`, `crates/db/src/check_in.rs` and the 004 contract; web wording (T007) uses it.

### S1

- [X] T050 [US1] Add `marked` and `total` per session to today, only for actors who may read the register, with role-negative tests (research.md R7), in `crates/app/src/api/` and the 004 contract.
- [X] T051 [P] [US1] Android Home of FR-025: date and time in the band, amber overdue row, live classes with progress tags, completion meter counting submitted registers, links to absent pupils, groups and pupils. Coverage and enrolment rows appear in amber only when not zero. (Built except progress tags, waiting on T050, and the entrance action, waiting on T028.) (Android done)
- [ ] T052 [P] [US1] iPhone: the same as T051. (Built except progress tags, waiting on T050, and the entrance action, waiting on T028.) (iPhone done: progress tags from `marked`/`total`, entrance action in the band.)
- [X] T053 [P] [US1] المزيد of FR-028 on both apps: people search row first, sections by task, صندوق الاقتراحات beside الرسائل, query and scroll restored on back.
- [X] T054 [US1] Retire the Home attendance bar, timeline, group tiles and last announcement: rows H02 and H04–H07 in `specs/017-ios-app/contracts/parity.md`, with unused components left in the showcase. `cargo run -p tokens -- parity` passes.

### S2

- [X] T055 [US2] Register footer of FR-026 (remaining count, progress, undo that never removes a later scan) and the FR-027 late wording driven by `arrival_alert_until`, both apps. (Android done)

### S3

- [X] T056 [US5] Messages: صندوق الاقتراحات entry that keeps the current folder, no counts or excerpts outside the box, both apps. (Android done)
- [X] T057 [US5] Restyle the 030 director queue, detail and decision sheet to FR-029 and FR-030, keeping author views, in `A/suggestions/` and `I/Pages/Suggestions/`. (Android done)
- [X] T058 [US5] Tests for SC-008: no suggestion data through More, Messages, search, badges or notifications, per role and after switching school. (iPhone: More placement test only) (iPhone done wave C: SuggestionBoxExposureTests) (Android done)

### S4

- [X] T059 [US4] Fee statement of FR-031 opened from a fee row, using the existing payer statement read, return filters kept, both apps. (Android done) (iPhone done)
- [ ] T060 [P] [US4] One Arabic normaliser per app for More, pupil, group and fee search (FR-028), with a test. (Android partial: More and group search use it; pupil and fee search are server side) (iPhone done: More, pickers, groups, select; pupil and fee text is matched by the school)

### M12 · Account (FR-032, added 2026-12-21)

- [X] T061 [US4] Android حسابي menu of FR-032: one card of rows (بياناتي, اللغة, المظهر, تفضيلات التنبيهات, الأجهزة المتصلة) and تسجيل الخروج; no second heading, no Save button. Language and appearance pages save on tap. بياناتي read only from `/me`. Devices page from `GET /auth/sessions` with sign out everywhere. Robolectric tests for the rows and the save-on-tap pages.
- [X] T062 [US4] iPhone: the same as T061, built from the existing `AccountView` pieces (preferences, sessions, sign out). Unit or UI test for the rows and navigation. (Built and unit tested; not yet checked signed in on the simulator.)
- [X] T063 Parity: P05 and P11 rows of `specs/017-ios-app/contracts/parity.md` name the new pages; `cargo run -p tokens -- parity` passes.

- [X] T064 FR-033 on Android: Messages segment row as the only header; الإعلانات and صندوق الاقتراحات get the التواصل filter row (chips, settings, create); المحادثات الخاصة as a chip; «من يمكنه إرسال اقتراح» on its own page; the 031 partner preview removed. Robolectric test for the chips and the absence of the old headings and links.
- [X] T065 iPhone: the same as T064.
- [X] T066 FR-034 inbox settings page on both apps, with a test for adding and refusing age groups.
## Dependencies

```text
Phase 2 (S0) ─────────────┐
US1 shell (T009–T020) ────┼─> register states (T021–T023) ─> US2 (T025–T032)
                          ├─> US3 (T034–T037)
                          └─> US4 (T039–T042)
all ─> Polish
```

**Parallel**: Phase 2 with T012–T020; Android and iPhone halves of a task; T039–T042.

## Implementation strategy

MVP is S0 plus US1: the office finds any dated lesson and submits its register on both phones. Then scanning, messages, directories. Each slice is pushed to the pull request with parity green.

## Phase: pull behaviour and kept screens (FR-035 to FR-037)

- [x] T067 [P] Android: stretch the hero band on overscroll, keeping pull to refresh (FR-035)
- [x] T068 [P] iPhone: the same (FR-035)
- [x] T069 [P] Android: keep loaded screen state across navigation and tabs, reload after own writes, with tests (FR-036)
- [x] T070 [P] iPhone: the same (FR-036)
- [x] T071 [P] Android: pull to refresh on every data screen (FR-037)
- [x] T072 [P] iPhone: the same (FR-037)
- [x] T073 Check both apps on emulator and simulator: pull each hero, open a child and go back, switch tabs. Checked: office home on both; iPhone child-then-back and the other hero pages were not opened

## Phase: one title, in the top bar (FR-038)

- [x] T074 [P] Android: drop body headings that repeat the top bar; on-behalf title for a named teacher (FR-038)
- [x] T075 [P] iPhone: standing names in the bar, record names through `mbPageTitle`, body headings removed (FR-038)
- [ ] T076 Check both apps on emulator and simulator: group, guardian, pupil, teacher, absence and import pages
- [x] T077 [P] Both apps: scan and notifications as icon buttons in the office home band (FR-025)

## Phase: refused camera and failed loads (FR-010, FR-039, issue 165)

- [X] T078 [P] Android: settings button and manual way after a refusal, no ready text (FR-010); no counts before an answer and retry on every failed load (FR-039), with tests
- [x] T079 [P] iPhone: the same
