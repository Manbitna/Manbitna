# Tasks: 017 Native iPhone app

**Input** [Specification](spec.md), [plan](plan.md), [research](research.md),
[data model](data-model.md), [contracts](contracts/) and [acceptance guide](quickstart.md).

**Tests** The constitution requires tenant, relationship, offline and RTL tests, so each story
writes its tests before its implementation. V1–V10 and D1–D8 point to the checks in the
acceptance guide; P01–P41 and C01–C04 to rows of the [parity contract](contracts/parity.md).

**Porting rule** Each iPhone screen ports the Android screen named in its parity row: same blocks,
order, rules and Fluent keys, built with the `Mb*` components and the generated API client. Never
add a rule on the phone that the server does not enforce, and never relax one (FR-002).

**Migrations** Ask for the migration number range before T044 (`docs/SESSIONS.md`). The 017 change
adds no table, function or school data, so no demo template rows and no `APP_CALLABLE_FUNCTIONS`
change.

## Phase 1 — Setup

- [x] T001 Write the "Apple developer account" runbook in `infra/README.md` under "Things no provider can manage": membership, team ID, App IDs `com.manbitna.app` and `com.manbitna.app.demo` with Push Notifications and Associated Domains, the APNs authentication key, development certificates, test devices and rotation. Add the `INBOX_APNS_TEAM_ID`, `INBOX_APNS_KEY_ID`, `INBOX_APNS_PRIVATE_KEY`, `INBOX_APNS_TOPIC`, `INBOX_APNS_HOST` and `IOS_APP_IDS` rows to the "School inbox delivery" table (research R19).
- [x] T002 Create `ios/Manbitna.xcodeproj` with Xcode 16 synchronized folders and targets `Manbitna`, `ManbitnaTests`, `ManbitnaUITests` (iOS 17, iPhone only, Swift 6 language mode), schemes `Manbitna` and `Manbitna-Demo`, and `ios/Config/Base.xcconfig`, `Debug.xcconfig`, `Release.xcconfig`, `Demo.xcconfig` holding the bundle id, `MANBITNA_API_URL` and the `DEMO` compilation condition (research R1, R2, R15).
- [x] T003 [P] Add `ios/Manbitna/Info.plist` (fonts, `BGTaskSchedulerPermittedIdentifiers`, local networking for the devserver only), `ios/Manbitna/Manbitna.entitlements` (`aps-environment`, `applinks:manbitna.com`, `applinks:staging.manbitna.com`, `applinks:*.manbitna.com`) and `ios/Manbitna/PrivacyInfo.xcprivacy` declaring only `UserDefaults` and file-timestamp reasons (research R8, R13).
- [x] T004 [P] Create the Swift package `ios/ManbitnaAPI/Package.swift` with `swift-openapi-generator` as a build plugin, `swift-openapi-runtime` and `swift-openapi-urlsession`; one target per contract (`Workspace001`, `Students002`, `Scheduling003`, `Attendance004`, `Inbox005`, `Demo010`) with its `openapi-generator-config.yaml`; and `ios/ManbitnaAPI/sync-contracts.sh` (copy, and `--check` for CI) (research R3).
- [x] T005 [P] Ignore Xcode outputs (`DerivedData`, `xcuserdata`, `*.xcresult`) in `.gitignore`.
- [x] T006 Add an `ios` job on `macos-15` to `.github/workflows/ci.yml` that runs `ios/ManbitnaAPI/sync-contracts.sh --check` and builds the `Manbitna` scheme for the simulator (research R17).

## Phase 2 — Foundations

**Purpose** Shared sources, API access, session, language, navigation and the test harness. No
story starts before this phase is done.

### Shared sources (three clients, one source)

- [x] T007 [P] Add `tools/tokens/src/gen_swift.rs` writing `ios/Manbitna/UI/Theme/Tokens.swift` (palettes, Waha and Daftar, light and dark, spacing, radii, motion, type scale, touch target) and copying the Android TTFs to `ios/Manbitna/Resources/Fonts/`; wire it into `tools/tokens/src/outputs.rs` and `main.rs` `build`, and make `tools/tokens/src/check.rs` `verify` fail on a stale `Tokens.swift` or a font that differs from Android's byte for byte (research R9, C02).
- [x] T008 [P] Extend `tools/tokens/src/gen_icons.rs` to write `ios/Manbitna/Resources/Icons.xcassets` (SVG image sets, vector data preserved, `language-direction` on mirrored icons) and check freshness in `check.rs` (research R9).
- [x] T009 [P] Add the iOS directory `ios/Manbitna/UI/Components/` to `tools/tokens/src/parity.rs`, expecting the same `Mb*` symbol names as Android for every component in `specs/009-design-system/contracts/components.md`, with a unit test (C01).
- [x] T010 [P] Add the iOS target to `tools/i18n-export/src/main.rs`: write `ios/Manbitna/Resources/Localizable.xcstrings` from `locales/{ar,fr,en}.ftl` (`%N$@`, `$count` as `%N$lld` with plural variations, `$gender` as suffixed keys), same lint, `--check` covering both outputs; unit tests for placeholders, the six Arabic plural categories and gender keys (research R10, C03).
- [x] T011 Run `cargo run -q -p tokens -- build` and `cargo run -q -p i18n-export`, commit the generated Swift, fonts, icons and string catalog, and add the `tokens verify` and `i18n-export --check` steps to the `ios` CI job (`.github/workflows/ci.yml`).

### API contracts and client

- [x] T012 Compare each operation the Android app calls through hand-written clients (`android/app/src/main/java/com/manbitna/app/api/AttendanceApi.kt`, `SchedulingApi.kt`, `SchoolClients.kt`) with `specs/{001,002,003,004,005,010}-*/contracts/openapi.yaml` and correct every contract that lags the server, contract first (research R3). List each correction in the commit message.
- [x] T013 Build the transport in `ios/Manbitna/App/APIClient.swift`: base URL from `MANBITNA_API_URL`, a bearer middleware reading `data-model.md` `Session.token`, Problem decoding to localized messages (port `android/.../ui/UserMessages.kt`), and distinct outcomes for outage or timeout, `401`, `403` and refusal (015 FR-030).
- [x] T014 Add the contract test harness `ios/ManbitnaTests/Contract/ContractHarness.swift` (demo devserver on `MANBITNA_PORT`, demo sign-in helper) and `ios/ManbitnaTests/Contract/ContractTests.swift` calling one read per generated module; extend it in each story for the operations that story uses (research R16).

### Session, language and look

- [x] T015 Implement `ios/Manbitna/Auth/SessionStore.swift` for `data-model.md` `Session.token`, `Session.expiresAt` and `Session.accountId` (Keychain `AfterFirstUnlockThisDeviceOnly`) and the reinstall wipe driven by `data-model.md` `Preferences.installMarker`; unit tests in `ios/ManbitnaTests/Auth/SessionStoreTests.swift` (research R4, FR-007).
- [x] T016 Implement the effective language in `ios/Manbitna/App/Language.swift`: string lookup in that language's `.lproj`, `locale` and `layoutDirection` in the SwiftUI environment, and the window's `semanticContentAttribute` so navigation bars, sheets and the back swipe mirror in Arabic (research R10, FR-025, 015 FR-037).
- [x] T017 [P] Port `android/.../ui/SchoolDigits.kt` and `SchoolDates.kt` to `ios/Manbitna/UI/SchoolDigits.swift` and `SchoolDates.swift` with the Android test cases in `ios/ManbitnaTests/UI/SchoolFormatTests.swift` (research R11).
- [x] T018 [P] Implement `ios/Manbitna/UI/Theme/Theme.swift`: the school's palette and style from `Tokens.swift`, light, dark and system appearance from `data-model.md` `Preferences.appearance`, bundled fonts with Dynamic Type scaling (FR-026, FR-027).
- [x] T019 [P] Port components 1–21 of `specs/009-design-system/contracts/components.md` (`MbButton` … `MbSideNavigation`; the side navigation is the phone drawer) from `android/.../ui/components/` to `ios/Manbitna/UI/Components/`, with VoiceOver labels and 44-point targets (C01, FR-026).
- [x] T020 [P] Port components 22–41 (`MbListRow` … `MbFilePicker`, including `MbSyncIndicator`, `MbBottomSheet`, `MbDataTable`, `MbPrintableDocument`) to `ios/Manbitna/UI/Components/`, plus the week table (`WeekTable.kt`, `WeekGrid.kt`) used by 013 timetables (C01).

### Navigation, sign-in and context

- [x] T021 Port `android/.../home/SchoolNavigation.kt` to `ios/Manbitna/Navigation/SchoolNavigation.swift` (`SchoolPage`, `SchoolRoute`, `SchoolAccess`, scope and restore validation) driving a `NavigationStack`, saved as `data-model.md` `NavigationSnapshot.scope` and `NavigationSnapshot.stack` in `SceneStorage`; port the Android navigation unit cases to `ios/ManbitnaTests/Navigation/SchoolNavigationTests.swift`, including that no page is reachable for the operator role (research R14, parity contract, FR-004).
- [x] T022 [P] Extend `tools/tokens/src/parity.rs` to compare the `SchoolPage` cases of `android/app/src/main/java/com/manbitna/app/home/SchoolNavigation.kt` with `ios/Manbitna/Navigation/SchoolNavigation.swift` and fail on any difference, and add the rule "a feature that adds an Android screen adds its iPhone screen in the same change" to the non-negotiables in `AGENTS.md` (FR-003).
- [x] T023 Build sign-in with email code and resend (P01) in `ios/Manbitna/Auth/SignInView.swift` and `SignInModel.swift` (001; 015 FR-008).
- [x] T024 Implement `ios/Manbitna/Context/VerifiedContextStore.swift` for `data-model.md` `VerifiedContext.accountId`, `VerifiedContext.schoolId`, `VerifiedContext.membershipId`, `VerifiedContext.role`, `VerifiedContext.permissions`, `VerifiedContext.school`, `VerifiedContext.verifiedAt` and `VerifiedContext.homeSnapshot` (72-hour eligibility, never beyond what the school confirmed), with unit tests in `ios/ManbitnaTests/Context/VerifiedContextTests.swift` (research R5, FR-010).
- [x] T025 Build the school and role chooser (P03) and the outage, expired sign-in and denied screens (P04) in `ios/Manbitna/Context/`, remembering `data-model.md` `Preferences.lastContext`, keeping the current school and role always visible and every change explicit (FR-008, 015 FR-030).
- [x] T026 Build the role shell, the empty role homes rendered from `VerifiedContext.homeSnapshot` before the network answers, Account with sessions and sign out everywhere (P11) and Appearance (P05) in `ios/Manbitna/Home/` and `ios/Manbitna/Account/` (P10; 012 homes; 015 FR-016, FR-017).
- [x] T027 Build the demo entrance and role picker (P06) in `ios/Manbitna/Demo/` under the `DEMO` compilation condition, so UI tests can enter the demo school (010 US1).

### Test harness and CI

- [x] T028 Add `ios/ManbitnaUITests/Support/` helpers: launch against the demo devserver, switch language, set the largest accessibility text size, run `performAccessibilityAudit()`, assert right-to-left order of a row's elements, and simulate loss of connection by stopping the devserver (research R16).
- [x] T029 Extend the `ios` job in `.github/workflows/ci.yml`: build the devserver with `--features demo`, start it, wait until it serves, run unit, contract and UI tests on the `Manbitna-Demo` scheme, build the `Release` configuration and fail when the unsigned `.app` exceeds 15 MB (research R17, FR-032).
- [x] T030 Add the fixtures pass: `ios/ManbitnaTests/Contract/ContractHarness.swift` and `ios/ManbitnaUITests/Support/` sign in to a non-demo devserver seeded with `cargo run -q -p seed -- fixtures --with-attendance`, reading the one-time code from `/dev/outbox` as `tests/e2e/auth/support.ts` does, as people of both fixture schools (Sidr and Nour); add a `Fixtures` test plan and run it in the `ios` CI job next to the demo pass (constitution VI).
- [x] T031 [P] Add `ios/scripts/lint.sh`, run by the `ios` CI job: fail on literal user-facing text in `Text(`, `Button(`, `Label(`, `.navigationTitle(` and `.alert(` outside previews and the generated catalog (FR-024), on `print(` in `ios/Manbitna/`, and on `privacy: .public` in `Logger` interpolations (FR-012).
- [x] T103 Filter iOS CI jobs on pull requests and pushes using all changed files; keep contract tests for server changes and run all checks if the comparison fails (research R17).

**Checkpoint** The app signs in, picks a school and role, shows the role shell in the school's look,
in Arabic RTL, and CI runs everything above.

## Phase 3 — US1 A teacher takes the register, even offline (P1) 🎯 MVP

**Goal** A teacher signs in and takes registers online and offline; marks reach the school once.

**Independent test** V1, V2, V2b and V3 on the simulator; D5 on a device.

- [x] T032 [P] [US1] Write `ios/ManbitnaTests/Offline/RegisterStoreTests.swift`: one atomic write per tap, roster clock, unsent clock with send-or-discard, ended membership, two accounts on one phone, explicit sign-out, file protection and backup exclusion (FR-013–FR-015, research R5).
- [x] T033 [P] [US1] Write `ios/ManbitnaTests/Offline/SyncEngineTests.swift` against a stub transport: sealing, retry with the same body and `batchId`, uncertain response, receipt removes the batch, `401` moves work to needs-sign-in, the same account resumes with a new token, another account cannot (FR-014, research R4, 004 R3).
- [x] T034 [P] [US1] Write `ios/ManbitnaUITests/RegisterTests.swift` for V1, V2 (20 repetitions), V2b and V3, including the RTL order and accessibility audit of the register screen (SC-003); V1 and V3 also run in the `Fixtures` plan for a teacher of each fixture school.
- [x] T035 [US1] Implement the `RegisterStore` actor in `ios/Manbitna/Offline/RegisterStore.swift` for `data-model.md` `OfflineRegister.sessionId`, `OfflineRegister.date`, `OfflineRegister.roster`, `OfflineRegister.marks`, `OfflineRegister.sealedBatches`, `OfflineRegister.openBatch`, `OfflineRegister.state` and `OfflineRegister.oldestUnsentAt`, under `Application Support/offline/<account>/<school>/<membership>/` (research R5).
- [x] T036 [US1] Implement `ios/Manbitna/Offline/SyncEngine.swift`: the 004 R3 `register/sync` protocol through the generated `Attendance004` client, sending when the app becomes active and when `NWPathMonitor` reports a usable path (research R6).
- [x] T037 [US1] Register a `BGAppRefreshTask` in `ios/Manbitna/App/BackgroundRefresh.swift` that sends pending batches and prefetches `GET /registers/mine` and each register view (research R5, R6).
- [x] T038 [US1] Build the teacher home block for today's sessions, Registers and Register (P37) in `ios/Manbitna/Attendance/` from `android/.../attendance/RegisterScreens.kt`: one-handed mark control, live progress, send, indicator states, needs-sign-in banner and the send-or-discard prompt (FR-013, 015 FR-024, FR-025).
- [x] T039 [US1] Build Correction (P38) and PupilAttendance (P39) in `ios/Manbitna/Attendance/` (004 US4, 015 FR-036).
- [x] T040 [US1] Implement sign-out in `ios/Manbitna/Account/SignOut.swift`: name the unsent registers and offer to send or discard them, then remove `Session`, the owner's `VerifiedContext` and rosters, and the device registration (research R4, FR-007).
- [x] T041 [US1] Extend `ios/ManbitnaTests/Contract/ContractTests.swift` to every attendance operation US1 uses.

**Checkpoint** US1 is demonstrable alone in the demo build: the MVP.

## Phase 4 — US2 A family reads notices and follows their children (P1)

**Goal** Notifications, links, inbox and the family screens.

**Independent test** V4, V5 and V2c on the simulator; D1–D4 on a device.

### Server

- [x] T042 [US2] Amend `specs/005-school-inbox/contracts/openapi.yaml` with the `apns` registration variant and `specs/005-school-inbox/contracts/delivery.md` with APNs delivery, as written in `contracts/push-and-links.md` (contract first).
- [x] T043 [P] [US2] Write the server tests: `apns` registration validation and refusal on a demo server in `crates/app/tests/inbox.rs`, cross-school and other-membership isolation of `apns` registrations in `tests/access/tests/inbox_access.rs`, and APNs responses (success, expired destination, provider-token refresh, retry) against a stub in `crates/worker/tests/inbox_push.test.mjs`.
- [x] T044 [US2] Add the migration widening `data-model.md` `DeviceRegistration.kind` to include `apns`, `valid_apns_token` for `data-model.md` `DeviceRegistration.destination` in `crates/app/src/inbox/delivery.rs`, and the `apns` variant in the request parsing of `crates/app/src/api/inbox.rs`; a demo server keeps accepting only `demo`.
- [x] T045 [US2] Add the APNs sender: `sendInboxApns` in `crates/worker/src/push.js` (ES256 JWT cached at most 50 minutes, headers, body, response mapping) and the `apns` destination with `INBOX_APNS_*` settings in `crates/worker/src/push.rs` (contracts/push-and-links.md §2, research R7).
- [ ] T046 [US2] Run the APNs spike on staging (D1) with a development iPhone and record the result in `specs/017-ios-app/checklists/device.md`. If staging cannot reach APNs over HTTP/2, stop the push tasks and amend research R7 to the FCM relay before continuing.
- [x] T047 [US2] Serve `/.well-known/apple-app-site-association` from `crates/app/src/web/well_known.rs` with `IOS_APP_IDS` read in `crates/worker/src/runtime.rs` and `crates/devserver/src/main.rs`; add only that exact path to the public list in `crates/app/src/school_host.rs`; tests for unset, set, apex and school host, and other `/.well-known/` paths still refused on school hosts (contracts/push-and-links.md §3).
- [x] T048 [US2] Forward `IOS_APP_IDS` explicitly in the `wrangler secret bulk` step of `.github/workflows/deploy.yml` (not in the demo job); `INBOX_APNS_*` already pass through the `INBOX_` filter (research R19).
- [x] T049 [US2] Declare `INBOX_APNS_TEAM_ID`, `INBOX_APNS_KEY_ID`, `INBOX_APNS_TOPIC`, `INBOX_APNS_HOST` and `IOS_APP_IDS` in `environment_variables`, and `INBOX_APNS_PRIVATE_KEY` in `environment_secrets`, of the `github` module in `infra/envs/staging/main.tf` and `infra/envs/production/main.tf`, with inputs in their `variables.tf` and the secret value passed from a CI secret in `.github/workflows/infra.yml` like `email_api_key`; the demo environment gets none (research R19, constitution: infrastructure as code).

### App

- [x] T050 [P] [US2] Write `ios/ManbitnaUITests/FamilyInboxTests.swift` for V4, V5 and V2c (V4 and V5 also in the `Fixtures` plan, in both schools), and unit tests in `ios/ManbitnaTests/Inbox/PushRegistrationTests.swift` (renewal after a day, changed token, failure retry, removal at sign-out) and `ios/ManbitnaTests/App/LinkRouterTests.swift` (host to school, unknown path to Safari, invitation not consumed).
- [x] T051 [US2] Implement `ios/Manbitna/Inbox/PushRegistrations.swift` for `data-model.md` `PushRegistration.registrationId`, `PushRegistration.tokenHash` and `PushRegistration.registeredAt`: ask for permission when the inbox is first opened or notifications are turned on, register kind `apns`, renew and remove (research R7, FR-016).
- [x] T052 [US2] Handle notifications in `ios/Manbitna/App/NotificationRouter.swift`: read `path`, switch school and role explicitly (asking first when a task is in progress), re-check access through the API and show "no longer available" when refused (FR-017, FR-011).
- [x] T053 [US2] Route universal links in `ios/Manbitna/App/LinkRouter.swift` for `/i/*` and `/inbox/open/*` on the apex, staging and school hosts (014), through sign-in when needed, and hand other URLs to Safari (FR-009).
- [x] T054 [US2] Build Inbox, notice, acknowledge, status, history, compose, inbox settings and notification preferences with the refusal explanation and system settings link (P13) in `ios/Manbitna/Inbox/` from `android/.../inbox/` (005; 015 FR-026, FR-040; FR-019, FR-020).
- [x] T055 [US2] Implement durable notice drafts in `ios/Manbitna/Inbox/DraftRecovery.swift` for `data-model.md` `NoticeDraft.content`, `NoticeDraft.noticeId`, `NoticeDraft.revision`, `NoticeDraft.dirty` and `NoticeDraft.savedAt` (research R14).
- [x] T056 [US2] Build Enquiry and FamilyThread (P14) and Office threads (P15) in `ios/Manbitna/Inbox/`.
- [x] T057 [US2] Build the family home with the child switcher, FamilyAttendance and FamilyWeek (P41), FamilyProfiles and ChildProfile (P24) and OwnStudentProfile (P25) in `ios/Manbitna/Family/` from `android/.../home/family/` and `family/` (015 FR-004, FR-023, FR-033, FR-035).
- [x] T058 [US2] Extend the contract tests to every inbox and family operation US2 uses.

## Phase 5 — US3 Office staff and the director run the school from an iPhone (P2)

**Goal** Every remaining parity row.

**Independent test** V6–V8 and the parity contract walked row by row in both fixture schools.

- [x] T059 [P] [US3] Write `ios/ManbitnaUITests/OfficeTests.swift` for V6, V7 and V8, and `ios/ManbitnaTests/Imports/CanonicalRowsParityTests.swift` reading the fixtures of `android/app/src/test/java/com/manbitna/app/imports/CanonicalRowsParityTest.kt` and `tests/e2e/students/import-parser.spec.ts` (SC-001, FR-022).
- [x] T060 [P] [US3] Write `ios/ManbitnaUITests/AccessNegativeTests.swift` in the `Fixtures` plan: a guardian sees nothing of an unrelated child, nor of a sibling's charges under another payer; a substitute whose cover window has ended loses the register and cover pages; a person of Sidr sees nothing of Nour; an ended membership loses its pages and unsent work asks to send or discard; a notification and an inbox link to content whose access ended show "no longer available" (constitution III, FR-010, FR-011, SC-004).
- [x] T061 [P] [US3] Build PeopleAdmin and MembershipManage (P16), Settings and Campuses with palette and style preview (P17), Grants and Support (P18) and Audit (P19) in `ios/Manbitna/Admin/` from `android/.../admin/`.
- [x] T062 [P] [US3] Build Students, StudentRecord, Enrol, EditStudent and Duplicates (P20, P21) in `ios/Manbitna/Students/` from `android/.../students/`.
- [x] T063 [P] [US3] Build Guardians and GuardianRecord with link, verify and number sheets (P22) in `ios/Manbitna/Guardians/` from `android/.../guardians/`.
- [x] T064 [P] [US3] Port `CsvReader.kt` and `XlsxReader.kt` to `ios/Manbitna/Imports/CsvReader.swift` and `XlsxReader.swift` (ZIP central directory with `Compression`, `XMLParser`), and build Import and ImportHistory (P23) with `fileImporter` in `ios/Manbitna/Imports/` (research R12).
- [x] T065 [P] [US3] Build Staff, StaffDetail and OwnStaff (P26, P27) and Groups and GroupDetail (P28) in `ios/Manbitna/Staff/` and `ios/Manbitna/Groups/`.
- [x] T066 [P] [US3] Build Timetables and Timetable with the seven-day week table, phone day switcher and editor (P29), Calendar and Changes (P30) and Today (P31) in `ios/Manbitna/Timetable/`, `Calendar/` and `Changes/` (013; 015 FR-005, FR-033).
- [x] T067 [P] [US3] Build ReportMyAbsence, MyAbsences and MyAbsence (P32) and OfficeAbsences, OfficeAbsence, PickAbsentTeacher and ReportTeacherAbsence (P33) in `ios/Manbitna/Absence/` (004 US1; 015 FR-013, FR-029).
- [x] T068 [P] [US3] Build CoverDesk, CoverOptions and CoverHistory for office and verified coordinators (P34) in `ios/Manbitna/Cover/` (004 US2; 015 FR-027).
- [x] T069 [P] [US3] Build AttendanceSettings (P35) and Outstanding and ReleaseQueue (P36) in `ios/Manbitna/Attendance/` (004 US4, US5, US7).
- [x] T070 [P] [US3] Build AbsentPupils and CallGuardian (P40) in `ios/Manbitna/Followup/`: open `tel:` through `openURL`, then ask for the explicit outcome when the app becomes active, as one contact attempt (FR-021, 015 FR-028).
- [ ] T071 [US3] Extend the contract tests to every operation US3 uses, and mark P16–P40 done in `contracts/parity.md`.

## Phase 6 — US4 Anyone can try the demo school on an iPhone (P2)

**Goal** The full demo experience in the demo build, with nothing sent out.

**Independent test** V9.

- [x] T072 [P] [US4] Write `ios/ManbitnaUITests/DemoTests.swift` for V9: change role three times, send a notice, find it in the mailbox, start over.
- [x] T073 [US4] Build the demo bar (change role, demo mailbox, start over) and DemoMailbox (P12) in `ios/Manbitna/Demo/` from `android/.../demo/` (010 US1, US4).
- [x] T074 [US4] Make the `DEMO` build register only `demo` devices and compile out the APNs registration path in `ios/Manbitna/Inbox/PushRegistrations.swift`; confirm `cargo test -p app --features demo --test demo_mailbox` still passes (FR-030, SC-008).

## Phase 7 — US5 Everyone can use it (P2)

**Goal** Arabic RTL, the largest text size, VoiceOver, dark mode and French on every main screen.

**Independent test** V10 and D6.

- [x] T075 [P] [US5] Write `ios/ManbitnaUITests/AccessibilityTests.swift` for V10: sign-in, register, guardian home and inbox in Arabic at the largest accessibility size in dark mode, then in French; accessibility audit, RTL and LTR order, mirrored back swipe and navigation bar.
- [x] T076 [US5] Fix every finding of T075 in the affected screens and components under `ios/Manbitna/` (clipping, missing labels, targets under 44 points, unisolated mixed-direction values) (FR-025, FR-026).
- [ ] T077 [US5] Run the accessibility audit and RTL check in every UI test file of Phases 3–6 and fix findings (FR-026, SC-006).

## Phase 8 — Polish and release gates

- [ ] T078 Walk every row of `contracts/parity.md` (P01–P41, C01–C04) in both fixture schools and tick it, or record a web-only reason for both phone clients (SC-001, FR-001).
- [ ] T079 Run D1b–D8 on the reference iPhone and staging and record the results in `specs/017-ios-app/checklists/device.md` (SC-003, SC-005–SC-007).
- [ ] T080 [P] Write `ios/ManbitnaUITests/LaunchTests.swift` timing cold launch until today's first register is hittable (with `XCTApplicationLaunchMetric` alongside), run it on the reference iPhone, and record it with the Release `.app` size in `specs/017-ios-app/checklists/performance.md` (FR-031, FR-032, D7).
- [ ] T081 [P] Create `specs/017-ios-app/checklists/arabic-review.md` for the Arabic-speaking school users' review of the iPhone wording and first-use journeys, and the SC-002 session with founding-school teachers on fictional data.
- [x] T082 [P] Update `specs/README.md` with 017's status, and annotate `docs/Technical-Brainstorm.md` where it says iOS is deferred.
- [x] T083 [P] Record the Android gaps found while planning (App Links do not list school hosts; `ANDROID_APP_CERT_SHA256` is not forwarded by `deploy.yml`) as follow-ups in `specs/README.md` under 015/014.
- [x] T084a Parity rows for the shell and the home blocks (2026-12-12, 012 FR-055): `contracts/parity.md` `## Shell and home blocks`, checked by `cargo run -p tokens -- parity` (`tools/tokens/src/parity.rs`); each row turns `built` when its Android and iPhone types are named.
- [ ] T085a iPhone office home, search, finance and inventory screens on the 012 and 021 JSON contracts (the parity rows S01 to I04).

## Phase 9 — Gaps found while building (added 2026-12-06)

Found by the build sessions of 2026-12-06; each is a difference from Android or the spec a user can see.

- [x] T084 Run every built screen once against the demo devserver (`ios/scripts/devserver.sh demo <port>`) as each demo persona and fix what breaks (decoding, empty and error states, RTL, large text, navigation); record the pass in `specs/017-ios-app/checklists/validation.md`. Do this before writing the UI journeys.
- [x] T085 [P] Decode problem-detail extras in `ios/Manbitna/App/APIClient.swift` `APIProblem` once, for every area: `needs` and `matches` (002 conflicts; then delete the private client in `ios/Manbitna/Pages/Student/StudentService.swift`), `clashes` and `can_override` (003; show clash lines inside the slot sheet in `ios/Manbitna/Pages/Staff/`).
- [x] T086 [P] Add the school's phone number, weekend days, person name and form of address to `data-model.md` `VerifiedContext.school` and `ios/Manbitna/Context/VerifiedContextStore.swift`, then: "call the school" on the family home (Android `home/family/SchoolContact.kt`), offline header names, and rest-day shading and absence date pickers that no longer fetch the context or assume Friday and Saturday.
- [x] T087 [P] Rebuild the Android family-home blocks (greeting band, latest notice card, next sessions) in `ios/Manbitna/Home/RoleHomeView.swift` from `android/.../home/family/FamilyHomeScreen(s).kt`.
- [x] T088 [P] Add the Fluent strings `inbox-no-longer-available` and `inbox-push-still-in-inbox` (FR-019) to `locales/{ar,fr,en}.ftl` (Arabic first), regenerate with `cargo run -q -p i18n-export`, and use them in `ios/Manbitna/Pages/Inbox/InboxLinkGate.swift` and `SettingsViews.swift`.
- [x] T089 [P] Open inbox links and notification taps inside the shell's navigation stack instead of the full-screen cover (`ios/Manbitna/Pages/Inbox/InboxWiring.swift`, `ios/Manbitna/Home/RoleShell.swift`).
- [x] T090 [P] Account sessions list (015 FR-016): the API lists no sessions, so Account shows only this device. Amend 001 (contract and server) with a session list, then show it in `ios/Manbitna/Account/AccountView.swift` (Android shares the gap).
- [x] T091 [P] Wire the Messages unread badge in the bottom bar (`ios/Manbitna/Home/RoleShell.swift`) and load the school logo instead of the mark in the header.
- [x] T092 [P] Add accessibility identifiers used by the UI tests (`register-row`, `register-submit`, `register-mark-remaining`, `register-sync`, `register-progress`, `register-correct`, `correction-save`) and the session-expiry hook V2b needs (revoke the session from the test through the devserver).

## Phase 10 — UX audit findings (added 2026-12-12)

Closes the iPhone findings of the 2026-12-12 audit (spec FR-034 to FR-042). Android closes its own with the
same page names (parity rows P42 to P49). `[x]` only when built, tested and walked.

- [x] T093 Amend the 017 spec, tasks and parity rows (P42 to P49); add `operationId` to the 006 contract and the `Tuition006` module to `ios/ManbitnaAPI` (`Package.swift`, `sync-contracts.sh`).
- [x] T094 [US3] Finance (P42 to P45, FR-034): `ios/Manbitna/Pages/Tuition/` follow-up list, charge, payer account, record payment, reverse payment; `SchoolAccess` cases for `tuition`; contract tests against the demo devserver.
- [x] T095 [US3] Guardian statement (P46, FR-035): `ios/Manbitna/Pages/Tuition/StatementPage.swift`, the home action only for a payer, 404 as "no statement".
- [x] T096 [US3] Home blocks (FR-036): decisions, marks, timeline, group tiles, announcement, contracts, fees, quick actions in `ios/Manbitna/Home/` from the shared home contract; 5-minute refresh; finance-only home.
- [x] T097 [US3] Navigation (FR-037): sectioned full-height drawer and global search (P48).
- [x] T098 [US3] Teacher home (FR-038): next-session card and week-day selector.
- [x] T099 [US3] Inventory (P47), the printable student and staff directories (018 bearer print API, system print sheet, first batch of 100 rows) and notice read-tracking (home notice line opens the notice and its read list, 005 FR-021) are built (FR-039). Not built: the print's "next batch" cursor.
- [x] T100 [P] Registers list order and dates, week views start day, check-in explanation, empty isolate (FR-040).
- [ ] T101 [US5] (audit-clean walks in dark, landscape and at the largest text on the SE class for every role; VoiceOver pass, Reduce Motion and a device run still open) Accessibility, Dynamic Type, Reduce Motion, contrast, landscape, SE class, Dark Mode in every role (FR-041); run T077, T078 and tick the T071 rows.
- [x] T102 [P] Performance numbers in `checklists/performance.md` (FR-042, T080).

## Dependencies

```text
Setup (T001–T006) → Foundations (T007–T031) → US1 (T032–T041) ─┬→ US2 (T042–T058)
                                                               ├→ US3 (T059–T071)
                                                               ├→ US4 (T072–T074, needs T054 for "send a notice")
                                                               └→ US5 (T075–T077, after the screens it audits)
                                                                  → Polish (T078–T083)
```

- US1 depends only on the foundations. US2 and US3 depend on the foundations and reuse US1's
  sign-out (T040); they do not depend on each other.
- Inside US2: T042 → T044 → T045 → T046 gates T051–T052 on a device; T047 → T053; the family and
  inbox screens (T054–T057) can be built against the demo devserver before the spike.
- T001 (Apple membership) gates T046 and every device check, not simulator work.

## Parallel examples

- Foundations: T007, T008, T009 and T010 (different tools), then T022 and T031; T017, T018, T019 and T020 (different
  files) once T011 has committed the generated sources.
- US1: T032, T033 and T034 together, then T035 and T036 in order.
- US2: T043 and T050 together; server (T044–T049) and app screens (T054–T057) in parallel.
- US3: T061–T070 each own a folder and run in parallel.

## Implementation strategy

**Handoff (2026-12-06).** Phases 1–2 and most of 3–5 are built; see `specs/README.md` (017 status) and
`ios/README.md`. Remaining, in order: T069–T070 (office attendance, calls), T073 (demo bar), T061
(administration), T084 (run every screen), Phase 9, then the UI tests (T034, T050, T059, T060, T072,
T075–T077), T041/T058/T071 (contract tests), and the release gates. T046 and device checks need the
Apple Developer membership.

1. **M1, MVP**: Setup, Foundations and US1. Demonstrate a teacher's register online and offline in
   the demo build; this is the founding school's pilot scorecard journey on iPhone.
2. **M2**: US2 and US4. Families get notices and notifications; the demo is complete.
3. **M3**: US3 and US5, then Polish. Full parity, accessibility across all screens and the release
   gates. Store distribution waits for its own spec.
