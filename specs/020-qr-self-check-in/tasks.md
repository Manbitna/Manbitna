# Tasks: QR self check-in for attendance

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/self-check-in.md](contracts/self-check-in.md),
[quickstart.md](quickstart.md)

**Tests**: Included. Constitution II and III require second-school and negative access tests for
any feature that returns school data. SC-003, SC-004 and SC-006 are access and integrity
properties.

**Format**: `- [ ] T### [P?] [US?] Description with file path`. `[P]` means a different file with
no dependency on an unfinished task.

## Phase 1: Setup

- [x] T001 Confirm the worktree branch is based on `main` at 44bcba36 or later. Confirm migration
  `0063` is the latest in `migrations/` and `crates/worker/src/events.rs` still holds 004 events
  for the projector (research R9).
- [ ] T002 [P] Add the 020 keys to `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` and the
  shared mobile strings source. The keys cover the show-code action and screen, the checked-in
  count, the student "check in" action, the confirmation, one message per refusal outcome
  (data-model.md `check_in_attempts.outcome`), "check your phone's time", "scan not available",
  the print page title, card line and filters, the three settings, the arrival notification
  title and body, and `NSCameraUsageDescription`. Arabic is the source text.
- [x] T003 [P] Add `CHECK_IN_SECRET` as a `random_password` with an output in
  `infra/modules/cloudflare/main.tf` and `infra/modules/cloudflare/outputs.tf`. Pass it in
  `infra/envs/*/outputs.tf` and push it as a Worker secret in `.github/workflows/deploy.yml`, next
  to `OTP_PEPPER`. Document it in `infra/README.md` (research R1).
- [ ] T004 [P] Add the dependencies from research R11. Add `qrcode` (no default features, SVG) to
  `crates/app/Cargo.toml`. Add `com.google.zxing:core` and
  `com.google.android.gms:play-services-code-scanner` to `android/gradle/libs.versions.toml` and
  `android/app/build.gradle.kts`.

## Phase 2: Foundational (blocks every story)

- [x] T005 Write `migrations/0064_self_check_in.sql`, following data-model.md:
  - `attendance_settings.self_check_in`, `attendance_settings.arrival_notifications` and
    `attendance_settings.check_in_lead_minutes`.
  - The enum `mark_source` and `attendance_marks.source`, and the `app.attendance_marks_guard`
    rule that `source` only moves from a check-in value to `teacher`.
  - `attendance.arrived` added to `outbox_kind`.
  - The table `check_in_attempts` with every column of data-model.md:
    `check_in_attempts.id`, `check_in_attempts.school_id`, `check_in_attempts.scan_id` (unique per
    school), `check_in_attempts.membership_id`, `check_in_attempts.student_id`,
    `check_in_attempts.session_id` (nullable), `check_in_attempts.register_id` (nullable),
    `check_in_attempts.code_kind` (new enum `check_in_code_kind`, nullable),
    `check_in_attempts.code_step` (phone only), `check_in_attempts.teacher_membership_id` (phone
    only), `check_in_attempts.scanned_at`, `check_in_attempts.received_at` and
    `check_in_attempts.outcome` (new enum `check_in_outcome`), with the two indexes of
    data-model.md.
  - The append-only trigger, `app.enable_tenant_rls('check_in_attempts')`, and the grants.
  - `app.purge_check_in_attempts()` (120 days), revoked from `PUBLIC`.
- [x] T006 [P] Write the code rules as pure functions in
  `crates/domain/src/attendance/check_in.rs`, and export them from
  `crates/domain/src/attendance/mod.rs`:
  - Format and parse `MB1.T` and `MB1.P` codes, with the MAC given as an argument.
  - The step of a time.
  - The check-in window from session start, end, lead minutes, submission and cancellation.
  - The freshness rules 1 to 4 of research R2.
  - The outcome precedence.
  - Unit tests with fixed vectors in `crates/domain/tests/check_in.rs`. The Android and iPhone
    generators reuse these vectors.
- [x] T007 [P] Add `OutboxKind::AttendanceArrived` with payload `{register_id, student_id}` and the
  dedupe key `attendance.arrived:<register>:<student>` in `crates/domain/src/events.rs`, with tests in
  `crates/domain/tests/attendance_events.rs` (data-model.md `outbox_kind`).
- [x] T008 Derive the keys in `crates/app/src/check_in.rs` (`K_phone` and `K_print` of research R1,
  using `code::hmac_sha256`). Read `CHECK_IN_SECRET` in `crates/app/src/services.rs`,
  `crates/worker/src/runtime.rs` and `crates/devserver/src/main.rs`; the devserver and tests use a
  fixed fictional value. Unit tests: one key per school, session and teacher; different kinds give
  different keys.
- [x] T009 Read and write the three new settings (data-model.md
  `attendance_settings.self_check_in`, `attendance_settings.arrival_notifications`,
  `attendance_settings.check_in_lead_minutes`):
  - The db layer in `crates/db/src/attendance_settings.rs`.
  - The API in `crates/app/src/api/attendance.rs` (`…/admin/attendance-settings`).
  - The web settings form in `crates/app/src/web/office/attendance/settings.rs` and its template.
  - The audit is `attendance_settings.updated`.
  - Add the fields to `specs/004-attendance-and-cover/contracts/openapi.yaml`.
- [x] T009a [P] Add the same three settings to the mobile attendance settings screens:
  - Android: `android/app/src/main/java/com/manbitna/app/admin/attendance/AttendanceSettingsScreen.kt`
    (and its `AttendanceSettingsViewModel`), with the models in
    `android/app/src/main/java/com/manbitna/app/api/AttendanceModels.kt`.
  - iPhone: `ios/Manbitna/Pages/OfficeAttendance/OfficeSettingsView.swift`,
    `OfficeAttendanceModels.swift` and `OfficeAttendanceService.swift`.
  - Both apps in the same change; `cargo run -p tokens -- parity` passes.
- [x] T010 Add `source` to the mark reads (data-model.md `attendance_marks.source`) in
  `crates/db/src/registers.rs` and the register API response in `crates/app/src/api/registers.rs`.
  Add it to the contract in `specs/004-attendance-and-cover/contracts/openapi.yaml`. Copy the
  contract to `ios/ManbitnaAPI/Sources/Attendance004/openapi.yaml`, regenerate the iPhone client,
  and update the models in `android/app/src/main/java/com/manbitna/app/api/AttendanceModels.kt` (calls in
  `AttendanceApi.kt`).

**Checkpoint**: migration applied, settings editable, marks carry a source. No visible change for
teachers or students.

## Phase 3: User Story 1 - The teacher shows the session's code (P1)

**Goal**: the teacher of record shows a changing code for an open register on Android and iPhone.

**Independent test**: as a teacher of record, show the code and check that it changes every 10
seconds. Check that it is refused to a non-teacher, to an expired substitute, on a submitted
register and on a cancelled session.

- [x] T011 [P] [US1] Access tests in `tests/access/tests/check_in.rs`. The register read returns
  `check_in` only to the teacher of record:
  - Regular teacher: yes. Current substitute: yes. Expired substitute: no. Another teacher: no.
  - Office: no key. Second school: uniform 404.
  - Self check-in off: absent. Cancelled session: absent. Submitted register: absent.
- [x] T012 [US1] Add the `check_in` object (contracts/self-check-in.md) to the register read in
  `crates/app/src/api/registers.rs`. It contains `phone_key` for the caller's membership, the
  window from `crates/domain/src/attendance/check_in.rs`, and `server_time`. In daily mode it is
  for the day's anchor session (research R4). Update the contract and both clients as in T010.
- [x] T013 [P] [US1] Write the Android code generator and its tests:
  - `android/app/src/main/java/com/manbitna/app/attendance/CheckInCode.kt` builds the `MB1.T` text
    from the stored key, the corrected clock and the step.
  - It draws the QR with ZXing.
  - Unit tests with the T006 vectors.
- [x] T014 [P] [US1] Write the iPhone code generator and its tests:
  - `ios/Manbitna/Pages/Register/CheckInCode.swift` builds the same text and draws it with Core
    Image.
  - XCTest with the T006 vectors.
- [x] T015 [US1] Store `check_in` with the offline register:
  - Android: a Room migration in
    `android/app/src/main/java/com/manbitna/app/attendance/local/RegisterMigrations.kt`, plus the
    entity and JSON.
  - iPhone: the field in `ios/Manbitna/Pages/Register/OfflineWork.swift` and the register store.
  - Keep a server-time offset from the last successful response's `Date` header on both apps
    (research R7).
  Built: Done without a Room migration: both stores already keep the register view as JSON, so the key travels with it. The clock offset is `check_in.server_time` minus the time the view was received.
- [x] T016 [US1] Build the Android show-code screen in
  `android/app/src/main/java/com/manbitna/app/attendance/ShowCodeScreen.kt`, opened from
  `RegisterScreens.kt`:
  - Full-width QR with the group and time.
  - A checked-in count that re-reads the register every 10 s while online and shows the 004 sync
    indicator while offline.
  - A hide action.
  - "Check your phone's time" when the offset is unknown and the clock looks wrong.
  - Wire it in `RegisterViewModel.kt`.
  Built: The offset is always known when a key is present, so there is no "check your phone's time" message.
- [x] T017 [US1] Build the iPhone show-code screen in
  `ios/Manbitna/Pages/Register/ShowCodeView.swift`, opened from `RegisterView.swift`, with the same
  behaviour as T016 and wired in `RegisterModel.swift`.
- [x] T018 [US1] Add the show-code screen to the parity list. `cargo run -p tokens -- parity`
  passes.
  Built: The code is a state of the register page on both phones, not a new `SchoolPage`; `tokens parity` passes.

**Checkpoint**: a teacher can show a code on both phones, online or offline.

## Phase 4: User Story 2 - A student checks in by scanning (P1)

**Goal**: a student with an account scans and gets a self-recorded "present".

**Independent test**: scan as a student on the roster (accepted) and again (already recorded).
Scan as a student of another group (not on roster), with a stale code (expired), with a code from
another school (invalid), and offline then reconnected (accepted).

**Before building** (found while building US1):

- Freshness compares the code's step with `scanned_at`, so the student app needs the server-time
  offset of research R7; the student never receives `check_in.server_time`.
- The scan runs as a student: read the insert policies on `registers`, `attendance_marks`,
  `check_in_attempts` and `attendance_outbox` before choosing plain SQL or one function.
- "Teacher of record at the code's step time" needs cover start and end times; the current view only
  shows the cover that is still open.

- [x] T019 [P] [US2] Extend the access matrix in `tests/access/tests/check_in.rs` for
  `POST …/check-ins`:
  - Allowed: a student on the roster. Refused with the uniform 404: teacher, guardian and office
    roles.
  - Outcomes: student not on the roster, student of school B with school A's phone and printed
    codes, code of an expired substitute at a later step (`not_in_charge`), stale step (`expired`),
    `scanned_at` in the future, after the grace time, check-in off (`disabled`), submitted
    register and cancelled session (`closed`).
  - Replay of the same `scan_id`: same outcome, no second row. Same `scan_id` with another body:
    422.
  Done in `tests/access/tests/check_in.rs` against the HTTP endpoint.
- [x] T020 [US2] Implement the scan transaction in `crates/db/src/check_in.rs`:
  1. Read the session with its group, date, window inputs and the teacher of record at the code's
     step.
  2. Check the roster at the session date.
  3. Insert the register in progress if missing (research R4), through the same creation path as
     the 004 sync in `crates/db/src/registers.rs`, so `due_at` comes from the settings in force as
     for any register; `created_by` is the student's membership.
  4. Write the mark under the scan rule of research R5 (data-model.md `attendance_marks.source`).
  5. Insert the log row, setting data-model.md `check_in_attempts.outcome` from the domain rules
     of T006, `check_in_attempts.code_kind` and `check_in_attempts.code_step` from the parsed code
     (NULL when unreadable), `check_in_attempts.teacher_membership_id` for phone codes,
     `check_in_attempts.session_id` and `check_in_attempts.register_id` only when found, and
     `check_in_attempts.scanned_at` from the request. Idempotency on
     `check_in_attempts.scan_id`: a replay returns the stored outcome.
  6. Insert the `attendance.arrived` outbox row when an accepted scan meets
     `attendance_settings.arrival_notifications`.
  Statement behaviour is covered through the T019 endpoint tests; the `<= 6` round-trip budget is asserted in `tests/access/tests/attendance_budget.rs`.

  Keep it to at most 6 queries. Add db tests against the fixture schools.
- [x] T021 [US2] Add the endpoint `POST /api/v1/m/{membershipId}/check-ins` in
  `crates/app/src/api/check_in.rs` and register it in `crates/app/src/api/mod.rs`:
  - Student membership only.
  - Verify the MAC with the keys of T008.
  - Apply the domain rules of T006 and call T020.
  - Enqueue the outbox ids after commit, as the 004 handlers do.
  - Return the contract's outcomes.
  Deviation: `app.lock_session` refuses students, so `app.lock_session_for_check_in` was added (0064). A teacher-cleared mark has source `teacher` and the source guard forbids phone/print rewrites, so the insert is a plain `ON CONFLICT DO NOTHING`.

  Add it to `specs/004-attendance-and-cover/contracts/openapi.yaml` and regenerate both clients.
- [x] T022 [P] [US2] Build the Android student check-in:
  - Scanning through the Google code scanner, in
    `android/app/src/main/java/com/manbitna/app/checkin/CheckInScreen.kt` and
    `CheckInViewModel.kt`.
  - The confirmation, and one message per outcome.
  - A queue of scans with `scan_id` and the corrected `scanned_at`, sent by WorkManager on
    reconnect and dropped with a message after the grace time, in `checkin/CheckInQueue.kt`.
  - "Scan not available" without Play services.
  - A "check in" action on the student home in
    `android/app/src/main/java/com/manbitna/app/home/`.
  The student home opens the scan screen as a state of the home page, so no new `SchoolPage`. The queue is in SharedPreferences, sent by one WorkManager job.
- [x] T023 [P] [US2] Build the iPhone student check-in:
  - Scanning through AVFoundation, in `ios/Manbitna/Pages/CheckIn/CheckInView.swift` and
    `CheckInModel.swift`.
  - The same outcomes and queue as T022, in `CheckInQueue.swift`, using background sending as in
    017.
  - The home action in `ios/Manbitna/Home/RoleHomeView.swift`.
  - `NSCameraUsageDescription` in `ios/Manbitna/Info.plist`.
  - A test hook that injects scanned text for UI tests.
  The student home presents the scan screen as a cover, so no new `SchoolPage`. `MANBITNA_SCAN_TEXT` (debug builds) stands in for the camera. The camera reason is in Arabic only. Not run against a real camera.
- [ ] T024 [US2] Write the UI journeys:
  - Android `connectedDebugAndroidTest`: student scans (with the code text injected), the
    confirmation shows, and the refusal "already recorded" appears.
  - XCUITest: the same journey.
  - Add the check-in screen to the parity list.

  Not done: no Android emulator on the build machine, and the XCUITest journey is not written (it needs a signed code from the devserver). The view models have unit tests on both platforms. The parity-list item does not apply: the scan screen is a state of the student home, not a `SchoolPage`.

**Checkpoint**: MVP. Teachers show, students scan, marks fill in.

## Phase 5: User Story 3 - The teacher keeps control of the register (P1)

**Goal**: a scan never beats the teacher; the teacher sees and changes scanned marks.

**Independent test**: with three scanned pupils, change one to absent, mark the rest and submit.
History shows the scan and the change. A teacher's offline absent mark beats a scan that arrived
first.

- [x] T025 [P] [US3] Write db tests for the apply rule in the db crate's register tests:
  - A teacher op beats a self-recorded mark regardless of `marked_at` and `received_at`.
  - A scan on a teacher-cleared pupil writes nothing (`already_taken`).
  - A scan on a scan-cleared pupil fills it.
  - "Mark remaining present" skips scanned pupils.
  - Submission still needs the teacher's submit.
  - An unsubmitted register with scans counts no absence (004 FR-021).
- [x] T026 [US3] Change the sync apply in `crates/db/src/registers.rs` per research R5. When the
  stored row's data-model.md `attendance_marks.source` is not `teacher`, apply the teacher op
  without the time comparison and set `source = 'teacher'`. Between teacher ops the 004 rule is
  unchanged. All existing 004 sync tests must stay green.
- [ ] T027 [US3] Add `check_ins` (contracts/self-check-in.md) to the register history read, for
  directors and administrators, in `crates/db/src/registers.rs` and
  `crates/app/src/api/registers.rs`. Show it in the web history
  (`crates/app/src/web/office/attendance/registers.rs` and its template). Update the contract and
  both clients.
- [ ] T028 [P] [US3] Android: show a "scanned" mark on self-recorded pupils (phone or printed) in
  `RegisterScreens.kt`, and the check-ins in the history screen.
- [ ] T029 [P] [US3] iPhone: the same in `RegisterView.swift` and `CorrectionView.swift`.

**Checkpoint**: the register stays the teacher's.

## Phase 6: User Story 5 - The office prints the session codes (P2)

**Goal**: administrators print fixed per-session codes.

**Independent test**: print today's codes. A printed card is accepted in its window, refused
outside it, refused for another group, and refused after the session is cancelled.

- [ ] T030 [P] [US5] Write the tests:
  - Access cases for the print page in `tests/access/tests/check_in.rs`: allowed for director and
    administrator; refused for teacher, guardian and student; uniform refusal from school B; the
    audit record is written.
  - E2E for the print page in `tests/e2e/attendance-check-in-codes.spec.ts` at desktop width, RTL.
- [ ] T031 [US5] Build the print page:
  - The route `…/office/check-in-codes` (contracts/self-check-in.md) in
    `crates/app/src/web/office/attendance/check_in_codes.rs`, registered in
    `crates/app/src/web/office/attendance/mod.rs`, on the 018 print layout
    (`crates/app/src/web/directory_print.rs`).
  - One card per expected register (per session, or per group-day in daily mode, research R4),
    with the `MB1.P` code drawn as SVG by `qrcode` through `crates/app/src/check_in.rs`.
  - Filters: date range (at most 7 days) and group.
  - The audit record `check_in_codes.printed`.
  - The template `crates/app/templates/office/check_in_codes.html`.
  - A link from the office registers page.
- [ ] T032 [US5] Accept `MB1.P` codes in the scan path of T020 and T021 with `code_kind = print`.
  They are checked against the window and the grace time, with no freshness rule. The mark gets
  `source = 'check_in_print'`.

## Phase 7: User Story 4 - Guardians are told their child arrived (P2)

**Goal**: flagged guardians get an "arrived" notification at the scan, unless the school turned it
off.

**Blocked by**: 005 T053 and T054 (the attendance projector, `specs/005-school-inbox/tasks.md`).
Build or merge those first; they are not repeated here. T020 already writes the event, so the
events queue the Worker keeps until the projector exists will start delivering once it does.

- [x] T033 [US4] Extend 005's attendance projector (from 005 T054, in
  `crates/app/src/inbox/attendance.rs` and `crates/db/src/inbox/attendance.rs`) to project
  `attendance.arrived` into an `'attendance'` notice. Use the localised arrival title and body of
  T002, a discreet lock-screen text (005 FR-010) and no release check. `dispatch_scope.sql`
  already limits delivery to current, verified, flagged guardian links.
  The audience and facts queries already covered the kind; only the notice text was missing.
- [ ] T034 [P] [US4] Tests in `tests/access/tests/inbox_attendance.rs` (from 005 T053):
  - The flagged linked guardian gets the notice and the unflagged one does not.
  - An ended link gets nothing.
  - A replayed scan sends one notice.
  - Under `office_review` the arrival is still sent.
  - With `arrival_notifications` off, no event and no notice.
- [ ] T035 [US4] Demo mailbox: extend `crates/app/tests/demo_mailbox.rs` so that a demo scan's
  arrival notice lands in the visitor's mailbox and nothing is sent out (005 FR-027).
- [ ] T036 [US4] Add the `attendance.arrived` row to the event table in
  `specs/004-attendance-and-cover/research.md` R12 (004 FR-023 was already amended with the spec).

## Phase 8: Polish and cross-cutting

- [x] T037 Seed the demo per research R13 in `tools/seed/src/demo/attendance.rs`:
  - A check-in session today.
  - Three demo students with accounts, two of them already scanned (data-model.md
    `attendance_marks.source`).
  - A flagged guardian.
  - Two `check_in_attempts` rows.

  The session today comes from the demo timetable: a copy leaves the sessions that have not ended without a register. Three log rows (two accepted, one expired), one per scanned mark. The classmates' accounts are not personas.

  `tests/access/tests/demo_template.rs` must pass.
- [x] T038 Register `purge_check_in_attempts` in the cron dispatch table in
  `crates/app/src/jobs.rs`, next to `purge_register_syncs`. Test it in `crates/app/tests/jobs.rs`.
  Deviation: folded into the `register_syncs_purge` job (one query for both, no extra round trip per school); tested in `tests/access/tests/check_in.rs`.
- [ ] T039 [P] Budget: add a scan request and the print page (one school day, ~40 cards) to
  `tests/access/tests/attendance_budget.rs`, within 10 ms CPU and at most 6 queries per scan.

  The scan half is done (round trips, in `attendance_budget.rs`); the print page is not built yet.
- [ ] T040 [P] Record the Arabic review of the refusal messages, the arrival notification and the
  print card in `specs/020-qr-self-check-in/checklists/arabic-review.md` (constitution I).
- [ ] T041 Run [quickstart.md](quickstart.md) end to end. Record the results in
  `specs/020-qr-self-check-in/checklists/validation.md`, with the measured timings:
  - SC-001: 20 demo students with accounts checked in within 3 minutes of showing the code.
  - SC-002: one check-in from opening the app to the confirmation, on a low-to-mid-range phone,
    under 10 seconds.
  - SC-007: a full school day's codes printed in under 1 minute.

  Add a 020 status note to `specs/README.md`.

## Dependencies

- Phase 1, then Phase 2, then the stories.
- US1 and US2 can run in parallel after Phase 2. To test US2 end to end you need codes, which
  come from US1 or from the T006 vectors.
- US3 needs US2's scan path (T020).
- US5 needs T020 and T021 (T032 extends them).
- US4 needs T020 and **005 T053 and T054**.
- Polish needs all the stories it measures. T037 can start after T005.

## Parallel examples

- After T005: T006, T007, T009, T009a and T010 together (different crates or files).
- US1: T013 (Android) and T014 (iPhone) together, then T016 and T017 together.
- US2: T022 (Android) and T023 (iPhone) together once T021's contract is in.
- US3: T028 and T029 together after T026.

## Implementation strategy

- **MVP**: Phases 1 to 4 (teacher shows, student scans). This already removes the teacher's
  marking for students with accounts.
- **Then**: US3 (apply rule), which must land before the feature is turned on for a real school,
  because without it a scan can beat a teacher's offline mark.
- **Then**: US5 (printing), then US4 once 005's projector is in, then polish.
- Each phase ends with Android and iPhone together and `tokens parity` passing.
