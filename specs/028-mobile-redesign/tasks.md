# Tasks: Mobile school office redesign

**Input**: [plan.md](plan.md), [spec.md](spec.md), [screens.md](screens.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/README.md), [quickstart.md](quickstart.md)

**Tests**: required by the constitution (tenant isolation, role negatives, RTL).

**Paths**: `A/` = `android/app/src/main/java/com/manbitna/app/`, `AT/` = `android/app/src/test/java/com/manbitna/app/`, `I/` = `ios/Manbitna/`, `IT/` = `ios/ManbitnaTests/`. Strings go in `android/app/src/main/res/values{,-ar,-fr}/strings.xml` and `I/Resources/Localizable.xcstrings`, Arabic first.

**Slices** are one pull request each (plan.md): S0 = Phase 2, S1 = US1 screens, S2 = attendance and scanning (end of US1 and US2), S3 = US3, S4 = US4, S5 = polish.

## Phase 1: Setup

- [ ] T001 Set the `028` row in `specs/README.md` to "In progress" when S0 starts.

## Phase 2: Late scoped scan (S0, blocks US2)

**Goal**: FR-012 and FR-013 on the server, so web and apps share one rule.

- [ ] T002 Add the failing table tests for the decision in `data-model.md` "Scoped scan decision" (inside window, 30 minutes exactly and 30 minutes and 1 second after, daily cutoff, not hand-markable, submitted, cancelled, before opening) in `crates/domain/src/attendance/check_in.rs`.
- [ ] T003 Implement the decision in `crates/domain/src/attendance/check_in.rs` with a constant `ARRIVAL_ALERT_LEEWAY` of 30 minutes; leave `scan_open` and entrance `resolve` unchanged.
- [ ] T004 Add a scoped check beside `SessionContext::card_scan_open` in `crates/db/src/registers.rs` that takes whether the actor may still mark by hand (office: not submitted; teacher of record or cover: also `now < window_end`). Use it for `can_scan_cards` and for `session_scan` (web class scanner, `crates/db/src/check_in.rs`). Leave `card_scan_open` unchanged: confirmed entrance choices rely on it.
- [ ] T005 In `record` in `crates/db/src/check_in.rs`, use the scoped check for `Kind::Session` only; `Kind::Entrance` keeps `card_scan_open`. Keep the mark and attempt but write `attendance.arrived` only when the decision says so.
- [ ] T006 Add access tests for every row of the quickstart.md late-scan table, including the other-school, ended-cover and `card_scanning`-only refusals, in `tests/access/tests/check_in.rs`; in `tests/access/tests/entrance_scan.rs` confirm that both a plain entrance scan and a confirmed choice on an ended, still-editable register return `closed` or no match.
- [ ] T007 Show the late context on the web scan control and scan page for office and teacher (`crates/app/src/web/office/attendance/registers.rs`, `crates/app/src/web/teacher/attendance/registers.rs`, `crates/app/src/web/office/scan.rs`), with strings in `locales/ar.ftl`, `fr.ftl`, `en.ftl`.
- [ ] T008 [P] Update the `/check-ins` description in `specs/004-attendance-and-cover/contracts/openapi.yaml`, then run `ios/ManbitnaAPI/sync-contracts.sh`.

**Checkpoint**: `cargo test -p domain check_in` and `cargo test -p access-tests --test access -- check_in::` pass.

## Phase 3: US1 — Find the right class and finish attendance (P1) 🎯

**Goal**: FR-001–008, FR-022. **Independent test**: spec.md User Story 1, no camera.

### Shell and navigation (S1)

- [ ] T009 [P] [US1] Test that every drawer entry an office role is authorised for today is reachable from المزيد and that unauthorised ones are absent, in `AT/home/` and `IT/Navigation/`.
- [ ] T010 [US1] Android: give office roles the M01 bar (الرئيسية، الجدول، المسح، الرسائل، المزيد) and replace the drawer with a searchable full-height المزيد built from the existing sections, in `A/home/RoleShell.kt`, `A/home/OfficeNavigation.kt`, new `A/home/MoreScreen.kt`, `A/ui/components/Navigation.kt`. المسح stays hidden until T024.
- [ ] T011 [US1] iPhone: the same in `I/Home/RoleShell.swift`, `I/Navigation/NavSections.swift`, new `I/Home/MoreView.swift`.
- [ ] T012 [US1] Carry an occurrence reference (data-model.md "Occurrence reference": session id, date, origin, day, filters, scroll) so back restores the origin, in `A/home/SchoolNavigation.kt` and `I/Navigation/SchoolNavigation.swift`, with tests in `AT/home/` and `IT/Navigation/`.

### Home, Today, outstanding, week (S1)

- [ ] T013 [P] [US1] Android: Home order and states of M02 in `A/home/OfficeHome.kt`, `A/home/OfficeHomeBlocks.kt`, `A/home/OfficeHomeSections.kt`; if a field is missing from `/home/summary`, add it with its test in `crates/app/src/api/home.rs` and `specs/012-school-styles-redesign/contracts/openapi.yaml`.
- [ ] T014 [P] [US1] iPhone: the same in `I/Pages/OfficeHome/`.
- [ ] T015 [US1] Today and outstanding registers grouped by date, oldest first, with reminder review sheet (teacher, date, time, class, text), success and retry via `…/register/remind`, in `A/followup/` and `I/Pages/OfficeAttendance/`.
- [ ] T016 [US1] Week agenda of M03: seven-day strip, occupied intervals only, one row per occurrence, publication line, closures, planning warnings, one tap to the dated session, in `A/schedule/ScheduleScreens.kt`, `A/schedule/ScheduleViewModel.kt` and `I/Pages/Schedule/`.
- [ ] T017 [US1] Point every dated-lesson link (Home, Today, week, group, pupil timetable, outstanding, search) at the one session screen in `A/home/SchoolNavigation.kt` and `I/Home/SchoolPageRouter.swift`.

### Dated session and register (S2)

- [ ] T018 [P] [US1] Tests for the M04 state mapping (upcoming, open, ended editable, submitted, unavailable) and bulk fill, undo and review in `AT/attendance/` and `IT/Pages/`.
- [ ] T019 [US1] Upcoming state: lesson details from the occurrence plus `GET /groups/{groupId}/roster?on=`, details without names when the roster is refused (research.md R3), in `A/attendance/RegisterScreens.kt`, `A/attendance/RegisterViewModel.kt` and `I/Pages/Register/`.
- [ ] T020 [US1] Open, ended, submitted and unavailable states, four statuses, footer with remaining count, تسجيل الباقين حاضرين, تراجع, review sheet, keeping the 004 offline store and conflict reconciliation, in the same files.

**Checkpoint**: User Story 1 passes on both platforms.

## Phase 4: US2 — Scan at reception or in one class (P1)

**Goal**: FR-009–013 and 027's postponed T038–T042. **Independent test**: spec.md User Story 2. **Needs** Phase 2.

- [ ] T021 [US2] Android: replace `play-services-code-scanner` with CameraX (`camera-camera2`, `camera-lifecycle`, `camera-view`) and `play-services-mlkit-barcode-scanning` in `android/gradle/libs.versions.toml`, `android/app/build.gradle.kts`, add the camera permission in `android/app/src/main/AndroidManifest.xml`; record APK size before and after in `specs/028-mobile-redesign/validation.md`.
- [ ] T022 [P] [US2] Android: continuous scanner view with frame, rear camera by default, camera choice, denial and retry, stop on background, in new `A/checkin/CameraPreview.kt`.
- [ ] T023 [P] [US2] iPhone: same behaviour by extending `ScannerController` out of `I/Pages/CheckIn/CheckInView.swift` into `I/Pages/CheckIn/CameraScanner.swift`; keep the `MANBITNA_SCAN_TEXT` debug hook.
- [ ] T024 [US2] Read `/me/scan-capabilities` and show المسح (office bar and teacher bar) and the class scan action only when allowed, in `A/home/RoleShell.kt`, `A/checkin/CheckInViewModel.kt`, `I/Home/RoleShell.swift`, `I/Pages/CheckIn/CheckInModel.swift`; add the client calls in `android/api/src/main/kotlin/com/manbitna/api/`.
- [ ] T025 [P] [US2] Tests for every row of the M05 table (one, several, daily dedupe, refusal, scoped, duplicate, uncertain result, background) in `AT/checkin/` and `IT/CheckInTests.swift`.
- [ ] T026 [US2] Android entrance and class scanner screens: M05 results, choice sheet, `stale_choice`, recent list, resume, reconcile an unknown result with the same `scan_id`, clear on identity or grant change, in `A/checkin/CheckInScreen.kt`, `A/checkin/CheckInViewModel.kt`.
- [ ] T027 [US2] iPhone: the same in `I/Pages/CheckIn/`.
- [ ] T028 [US2] Entry points: المسح opens entrance mode; open and ended registers open class mode with group, date, time, room and late context, returning with marks intact, in `A/attendance/RegisterScreens.kt`, `I/Pages/Register/RegisterView.swift`.

**Checkpoint**: User Story 2 passes on both platforms with the demo cards.

## Phase 5: US3 — Address an announcement safely (P1)

**Goal**: FR-014–017. **Independent test**: spec.md User Story 3.

- [ ] T029 [P] [US3] Tests: no default audience, category change clears targets, draft restores without broadening, stale digest blocks confirm, single publish, in `AT/inbox/` and `IT/Inbox/`.
- [ ] T030 [P] [US3] Inbox order of M06 (إعلان جديد and folders first, settings under خيارات) in `A/inbox/InboxScreen.kt`, `A/inbox/InboxControls.kt` and `I/Pages/Inbox/InboxPages.swift`.
- [ ] T031 [US3] Composer sheet and recipient picker of M07 (five choices, group recipient types, Arabic-tolerant search, only authorised options from `/inbox/options`) in `A/inbox/ComposeNoticeScreen.kt`, `A/inbox/DraftRecovery.kt` and `I/Pages/Inbox/ComposeViews.swift`, `DraftRecovery.swift`; data-model.md "Audience selection".
- [ ] T032 [US3] Review screen with school, type, labels, unique count, title and body from draft preview; confirm with `audienceDigest`, re-review when stale, keep text on failure, same files. Home's announcement action opens this composer (`A/home/OfficeHomeBlocks.kt`, `I/Pages/OfficeHome/OfficeHomeView.swift`).

## Phase 6: US4 — Find a pupil, programme or balance (P2)

**Goal**: FR-018–021. **Independent test**: spec.md User Story 4.

- [ ] T033 [P] [US4] Groups with counts and search, group page with dated lessons and roster, in `A/groups/` and `I/Pages/Staff/GroupsViews.swift`.
- [ ] T034 [P] [US4] Pupil search and M08 profile (header once, attendance and timetable first, tabs, إدارة with named confirmation for graduation and withdrawal) in `A/students/StudentDirectoryScreen.kt`, `A/students/StudentRecordScreen.kt`, `A/students/StatusSheet.kt` and `I/Pages/Student/`.
- [ ] T035 [P] [US4] Calendar sections and separate programme form of M09 (school days or seven toggles, restore mode, validation) in `A/calendar/` and `I/Pages/Staff/CalendarViews.swift`, with tests in `AT/calendar/` and `IT/Pages/`.
- [ ] T036 [P] [US4] Fee follow-up of M10 (remaining, overdue subset, collected, status plus name filter, distinct empty states) in `A/home/FinanceScreens.kt` and `I/Pages/Tuition/`, with filter tests in `AT/home/` and `IT/Tuition/`.

## Phase 7: Polish (S5)

- [ ] T037 Empty, loading, stale, retry, focus-return and identity-switch behaviour (FR-022) checked screen by screen; fix in place.
- [ ] T038 [P] Remove every simulated control and keep preview-only destinations wired to the existing workflows (FR-023); check demo builds still send only to the demo mailbox.
- [ ] T039 Run `cargo run -p tokens -- parity`, both platforms' test suites and `ios/ManbitnaAPI/sync-contracts.sh --check`.
- [ ] T040 Run the M11 matrix on emulator and simulator (320, 390, 440 widths, large text, screen reader, denied camera, offline, revoked grant) and record results in `specs/028-mobile-redesign/validation.md`, including a second fixture school with other school days, digits and palette (constitution VI). Write the SC-001, SC-002 and SC-004 staff trial script there; mark physical cameras and staff trials as not run.
- [ ] T041 Arabic copy review by an Arabic-speaking school user; record in `specs/028-mobile-redesign/checklists/requirements.md`. Update `specs/README.md` status.

## Dependencies

```text
Phase 2 (S0) ─────────────┐
US1 shell (T009–T017) ────┼─> register states (T018–T020) ─> US2 (T021–T028)
                          ├─> US3 (T029–T032)
                          └─> US4 (T033–T036)
all ─> Polish
```

**Parallel**: Phase 2 with T009–T017; Android and iPhone halves of a task; T033–T036.

## Implementation strategy

MVP is S0 plus US1: the office finds any dated lesson and submits its register on both phones. Then scanning, messages, directories. Each slice merges with parity green.
