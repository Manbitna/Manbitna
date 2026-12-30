# Contract: iPhone and Android parity

The source of truth is the Android app at the time 017 is built:
`android/app/src/main/java/com/manbitna/app/home/SchoolNavigation.kt` (`SchoolPage` and
`SchoolAccess.allows`) plus the screens outside a school. Pages are dispatched to their screens in
`home/SchoolWorkScreens.kt` and `MainActivity.kt`; the "Android source" column names the screen
files. The iPhone app ports `SchoolPage`,
`SchoolRoute` and `SchoolAccess` unchanged, so access rules are identical by construction; a unit
test runs the same role and permission cases as Android.

Each row is done when the iPhone screen exists, is reachable by ordinary navigation for exactly
the listed roles, passes its acceptance check in both fixture schools, and passes the accessibility
audit and RTL check (research R16). A row may be marked web-only only with a reason recorded here.

Roles: **D** director, **A** administrator, **F** finance officer, **T** teacher, **T\*** teacher who
is a verified cover coordinator, **G** guardian, **S** student. "office" = D, A. Permissions in
brackets.

## Outside a school

| # | Function | Android source | Who | Acceptance check |
|---|---|---|---|---|
| P01 | Sign in with email code, resend code | `auth/SignInScreens.kt` | everyone | 001 sign-in; 015 FR-008 resend neutrality |
| P02 | Accept invitation from link | `inbox/InboxLinkGate.kt`, App Links `/i/` | invitee | 001 invitation; not consumed by opening (014) |
| P03 | Choose school and role | `context/ContextScreens.kt` | multi-role | 001 explicit switch, current school and role visible |
| P04 | Offline and outage screens | `context/OfflineScreens.kt`, `OfflineWork.kt` | everyone | 015 FR-030 outage vs expired vs denied |
| P05 | Appearance (light, dark, system), its own page under حسابي, saved on tap | `account/AccountScreens.kt` `AccountAppearancePage` | everyone | 009 dark mode, 028 FR-032 |
| P06 | Demo entrance and role picker | `demo/DemoScreens.kt` | demo build | 010 US1 |

## In a school (`SchoolPage`)

| # | Page | Who | Android source | Acceptance check |
|---|---|---|---|---|
| P10 | Home | everyone | `home/RoleHomeScreen.kt`, `home/family/` | 012 role homes; 015 FR-039 |
| P11 | Account menu (028 M12): بياناتي, اللغة, المظهر, تفضيلات التنبيهات, الأجهزة المتصلة (sessions, sign out everywhere), sign out | everyone | `account/AccountScreens.kt` | 015 FR-016, FR-017, 028 FR-032 |
| P12 | DemoMailbox | demo build | `demo/` | 010 US4 |
| P13 | Inbox, notice, acknowledge, status, history, compose, settings, notification preferences | all school roles | `inbox/*` | 005 US1–US6; 015 FR-026, FR-040 |
| P14 | Enquiry, FamilyThread | G, S | `inbox/EnquiryScreen.kt`, `ThreadScreen.kt` | 005 private reply and enquiry |
| P15 | Office threads | office | `inbox/OfficeThreadsScreen.kt` | 005 follow-up |
| P16 | PeopleAdmin, MembershipManage | office [manage_roles] | `admin/people/`, `admin/memberships/` | 001 roles; 013 one people directory |
| P17 | Settings, Campuses | office [manage_roles] | `admin/settings/` | 001/012 settings, palette and style preview; 015 FR-011, FR-022 |
| P18 | Grants, Support | office [manage_roles] | `admin/grants/`, `admin/support/` | 001 support grants; 015 FR-020 |
| P19 | Audit | office [manage_roles] | `admin/audit/AuditScreen.kt` | constitution IV |
| P20 | Students, StudentRecord | office, T, F [tuition] | `students/StudentDirectoryScreen.kt`, `StudentRecordScreen.kt` | 002 directory and Arabic search |
| P21 | Enrol, EditStudent, Duplicates | office | `students/*` | 002 US1, US4 |
| P22 | Guardians, GuardianRecord (link, verify, numbers) | office | `guardians/*` | 002 US4 |
| P23 | Import, ImportHistory | office | `imports/*` | 002 US3; research R12 parity |
| P24 | FamilyProfiles, ChildProfile | G | `family/ChildProfileScreen.kt` | 002 family view; 015 FR-035 |
| P25 | OwnStudentProfile | S | `students/` | 002 |
| P26 | Staff, StaffDetail | office | `staff/StaffScreens.kt` | 003 |
| P27 | OwnStaff | T, F | `staff/StaffScreens.kt` | 003 |
| P28 | Groups, GroupDetail | office, T | `groups/GroupsScreens.kt` | 003 |
| P29 | Timetables, Timetable (view and edit) | office | `timetable/*`, `schedule/WeekTimetable.kt` | 003; 013 seven-day week with day switcher; 015 FR-033 |
| P30 | Calendar, Changes | office | `calendar/`, `changes/` | 003 |
| P31 | Today | office | `home/SchoolWorkScreens.kt` | 004 office today |
| P32 | ReportMyAbsence, MyAbsences, MyAbsence | T | `absence/*` | 004 US1; 015 FR-013 |
| P33 | OfficeAbsences, OfficeAbsence, PickAbsentTeacher, ReportTeacherAbsence | office, T\* (office absences) | `absence/*` | 004 US1; 015 FR-029 |
| P34 | CoverDesk, CoverOptions, CoverHistory | office, T\* | `cover/*` | 004 US2; 015 FR-027 |
| P35 | AttendanceSettings | office | `admin/attendance/` | 004 US7 modes |
| P36 | Outstanding, ReleaseQueue | office | `attendance/`, `home/AttendanceHomeTiles.kt` | 004 US4, US5 |
| P37 | Registers, Register (offline) | T (Registers); office, T (Register) | `attendance/*` | 004 US3; 015 FR-001, FR-024, FR-025, FR-031; data model offline file |
| P38 | Correction | office, T | `attendance/RegisterScreens.kt` | 004 US4; 015 FR-036 |
| P39 | PupilAttendance | office, T | `attendance/` | 004 |
| P40 | AbsentPupils, CallGuardian | office; CallGuardian needs [contact_visibility] | `followup/*`, `students/CallSheet.kt`, `ui/MbCallSheet.kt` | 004 US6; 015 FR-028 |
| P41 | FamilyAttendance, FamilyWeek | G, S | `family/FamilyAttendanceScreens.kt`, `home/family/FamilyWeek.kt` | 004 US5; 015 FR-004, FR-033 |

### Added by the UX audit of 2026-12-12 (spec FR-034 to FR-040)

Page names are the same on Android (`SchoolPage`), checked by `cargo run -p tokens -- parity`. Receipts
stay deferred: the 006 API has none.

| # | Page | Who | Android source | Acceptance check |
|---|---|---|---|---|
| P42 | Tuition (follow-up list, figures, filters) | D, A, F with `tuition` | `tuition/` | 006 FR-014, US5 |
| P43 | TuitionCharge (detail, adjustments listed) | D, A, F with `tuition` | `tuition/` | 006 FR-004 |
| P44 | TuitionPayer (account, payments, credit) | D, A, F with `tuition` | `tuition/` | 006 FR-007, FR-010 |
| P45 | RecordPayment, ReversePayment | D, A, F with `tuition` | `tuition/` | 006 FR-006, FR-007, FR-010 |
| P46 | Statement (guardian's own payer account) | G (payer) | `family/` | 006 FR-012, FR-013 |
| P47 | Inventory (list, add, edit, move, retire) | D, A | `inventory/` | 021 FR-001 to FR-008 |
| P48 | Search (students, families, staff) | role-dependent | `search/` | 012 research R10 |
| P49 | Directory print (web printable page through the share sheet), notice read-tracking | D, A | `students/`, `inbox/` | 018 FR-004; 005 FR-021 |

### iPhone status, P16 to P40 (T071)

A row is **done** only when all four checks of the rule at the top hold. The table records each one as it was
verified, so a row is ticked by the task that completes its last check and never earlier.

- **Built and walked**: the screen exists and was opened with each role that may reach it in the demo school, and
  hidden or refused for the others (`checklists/validation.md`, T084). `yes` means every listed role was walked.
- **Contract-tested**: every generated operation the screen calls is read or written in `ios/ManbitnaTests/Contract/`
  (`ContractTests`, demo devserver; `ContractFixturesTests`, fixtures devserver), T041, T058 and T071.
- **Fixture schools** (T078) and **Accessibility and RTL** (T077): not run yet, so `pending`.

| # | Built and walked | Contract-tested operations | Fixture schools | Accessibility and RTL | Done |
|---|---|---|---|---|---|
| P16 | yes (director; administrator without `manage_roles` is refused, as on Android) | `listPeople`, `createPerson`, `setPersonEmail`, `createInvitation`, `resendInvitation`, `revokeInvitation`, `endMembership`, `endMembershipSessions` | pending (T078) | pending (T077) | no |
| P17 | yes (director) | `getBrandingCatalog`, `getSchoolSettings`, `updateSchoolSettings`, `uploadSchoolLogo`, `deleteSchoolLogo`, `listCampuses`, `createCampus`, `archiveCampus` | pending (T078) | pending (T077) | no |
| P18 | yes (director) | `listGrants`, `createGrant`, `revokeGrant`, `listSupportGrants`, `createSupportGrant`, `revokeSupportGrant` (support grants need the fixture operator) | pending (T078) | pending (T077) | no |
| P19 | yes (director) | `listAuditEvents` | pending (T078) | pending (T077) | no |
| P20 | yes (director, finance officer with `tuition`; teacher through a group) | `listStudents`, `getStudent`, `createStudent`, `updateStudent`, `changeStudentStatus`, `listStudentHistory` | pending (T078) | pending (T077) | no |
| P21 | yes (director) | `createStudent`, `updateStudent`, `listStudentDuplicates`, `resolveStudentDuplicate` | pending (T078) | pending (T077) | no |
| P22 | yes (director) | `attachGuardian` (with the `phone_in_use` 409), `changeGuardianLink`, `endGuardianLink`, `reorderGuardianLinks`, `listGuardians`, `getGuardian`, `listGuardianCandidates`, `changeGuardianNumber`, `verifyGuardian` | pending (T078) | pending (T077) | no |
| P23 | yes (director; no file imported in T084, the sample roster runs in the contract test) | `createStudentImport`, `putStudentImportChunk`, `analyseStudentImport`, `listStudentImportRows`, `decideStudentImportRows`, `confirmStudentImport`, `applyStudentImport`, `getStudentImport`, `listStudentImports`, `cancelStudentImport` | pending (T078) | pending (T077) | no |
| P24 | yes (guardian) | `listChildren`, `getChildProfile` (T058, also in a fixture school) | pending (T078) | pending (T077) | no |
| P25 | yes (student) | `getMyStudentProfile` (T058) | pending (T078) | pending (T077) | no |
| P26 | yes (director) | `listStaff`, `getStaff`, `createStaff`, `replaceStaffAvailability`, `endStaff` | pending (T078) | pending (T077) | no |
| P27 | yes (teacher, finance officer) | `getMyStaff` | pending (T078) | pending (T077) | no |
| P28 | yes (director, teacher) | `listGroups`, `getGroup`, `listGroupTeachers`, `listGroupEnrolments`, `getGroupRoster`, `addStudentToGroup`, `transferStudent` | pending (T078) | pending (T077) | no |
| P29 | yes (director) | `listTimetables`, `getTimetable`, `createTimetable`, `addTimetableSlot`, `updateTimetableSlot`, `removeTimetableSlot`, `checkTimetable`, `previewTimetablePublish`, `publishTimetable`, `getPublication` | pending (T078) | pending (T077) | no |
| P30 | yes (director) | `listAcademicYears`, `createAcademicYear`, `createTerm`, `listProgrammes`, `createProgramme`, `listRooms`, `createRoom`, `archiveRoom`, `listCalendarExceptions`, `draftCalendarException`, `listSessions`, `listSessionChanges`, `draftSessionChange`, `discardSessionChange`, `previewChangesPublish`, `publishChanges` | pending (T078) | pending (T077) | no |
| P31 | yes (director, administrator) | `getToday` (demo and both fixture schools) | pending (T078) | pending (T077) | no |
| P32 | yes (teacher; no absence submitted in T084) | `reportAbsence`, `listAbsences`, `getAbsence`, `withdrawAbsence`, `getMyStaff` | pending (T078) | pending (T077) | no |
| P33 | partly (director, administrator; T\* cover coordinator not walked) | `reportAbsence` (on behalf), `listAbsences`, `confirmAbsence`, `listStaff`, `getStaff` | pending (T078) | pending (T077) | no |
| P34 | partly (director, administrator; T\* not walked) | `getCoverDesk`, `getCoverOptions`, `decideCover`, `getCoverHistory` | pending (T078) | pending (T077) | no |
| P35 | yes (director) | `getAttendanceSettings`, `updateAttendanceSettings` | pending (T078) | pending (T077) | no |
| P36 | yes (director, administrator; empty states only) | `listOutstandingRegisters`, `remindRegisterTeacher`, `listAwaitingRelease`, `releaseRegister` | pending (T078) | pending (T077) | no |
| P37 | partly (teacher; office taking a register not walked) | `listMyRegisters`, `getRegister`, `syncRegister` (marks, replay, submit) | pending (T078) | pending (T077) | no |
| P38 | yes (teacher; correction opened, not saved in T084) | `correctRegister` | pending (T078) | pending (T077) | no |
| P39 | yes (teacher) | `getStudentAttendance` | pending (T078) | pending (T077) | no |
| P40 | yes (director; the call outcome after a real dial needs a device, D-checks) | `listAbsentPupils`, `getStudent`, `listContactAttempts`, `startContactAttempt`, `recordContactOutcome` | pending (T078) | pending (T077) | no |

## Shell and home blocks

The screens above are not the whole app: the 2026-12-12 audit found both apps showed a link menu where the web
shows the office home. Each row here is a piece of the shell or a block of a home, with the server contract that
feeds it (`NNN:identifier` must appear in that feature's `contracts/openapi.yaml`) and the types that draw it.
`cargo run -p tokens -- parity` fails when a contract identifier is missing, when a row is `built` and a named
type is not found on either app, or when only one app names its type. The session that builds a block fills in
its two types and sets `built` in the same change (012 FR-055).

Contract identifiers: `012:` is the home summary and search, `021:` the inventory, `006:` tuition, `030:` the
suggestion box.

| # | Block | Contract | Android type | iPhone type | Status |
|---|---|---|---|---|---|
| S01 | Navigation model: the same entries, tabs and administration rows as the web's table of places (051 FR-020), phone bottom bar of five at most (012 FR-017) | — | `OfficeDrawerSheet`, `places`, `adminGroups`, `barPages` | `SchoolSections, RoleLayout, MbNavigationRail` | built |
| S02 | Header band: school identity, greeting, date, quick actions (012 FR-021) | `012:quickActions` | `OfficeHomeScreen` | `OfficeHomeView` | built |
| S03 | Back pattern: a pushed screen offers back, the arrow mirrors in RTL | — | `SchoolBackHandler`, `MbTopBar` | `MbTaskScaffold` | built |
| H01 | Decision block with count, detail, action and the filled first row (FR-044, FR-045) | `012:decisions` | `MbDecisionList` | `OfficeHomeView` | built |
| H02 | Calm state (FR-045); the teacher reminder is on the outstanding registers screen (028 FR-025) | `012:remindSessionId`, `004:remindRegisterTeacher` | `MbDecisionList`, `OfficeHomeScreen` | `OfficeHomeModel` | built |
| H03 | Information lines: notice reach, contracts ending (FR-045) | `012:info` | `MbInfoLine` | `OfficeHomeView` | built |
| H08 | Fee figures and recent payments, finance blocks only for a finance officer (FR-053) | `012:fees` | `MbFeesBlock` | `OfficeHomeView` | built |
| Q01 | Spotlight over records, tasks and pages (044 FR-021) | `044:spotlight` | `SearchScreen` | `SpotlightView` | built |
| F01 | Finance follow-up list of who has not paid (006 FR-014) | `006:tuition/charges:` | `FeeFollowUpList` | `TuitionFollowUpList` | built |
| F02 | Desk payment (006 FR-006) | `006:tuition/payments:` | `RecordPaymentScreen` | `RecordPaymentView` | built |
| F03 | Guardian statement (006 FR-012) | `006:/statement:` | `StatementScreen` | `TuitionAccountView` | built |
| I01 | Inventory list with filters (021 FR-004) | `021:listInventory` | `InventoryScreen` | `InventoryListView` | built |
| I02 | Inventory item with history (021 FR-007) | `021:getInventoryItem` | `InventoryScreen` | `InventoryItemView` | built |
| I03 | Inventory add sheet, batch of up to 50 (021 FR-003) | `021:addInventoryItems`, `021:getInventoryOptions` | `InventoryScreen` | `InventoryFormView` | built |
| I04 | Inventory change, move, retire and restore (021 FR-005, FR-006) | `021:updateInventoryItem`, `021:retireInventoryItem`, `021:restoreInventoryItem` | `InventoryScreen` | `InventoryItemView` | built |
| U01 | Suggestion box: send and own entries, or the director's queue (030 FR-002 to FR-005) | `030:getSuggestionAccess`, `030:sendSuggestion`, `030:listSuggestions` | `SuggestionsScreen` | `SuggestionsView` | built |
| U02 | One suggestion: dated answers, review, decision, correction (030 FR-004, FR-006) | `030:getSuggestion`, `030:actOnSuggestion` | `SuggestionsScreen` | `SuggestionDetailView` | built |
| U03 | Who may send a suggestion (030 FR-001) | `030:setSuggestionParticipation` | `SuggestionsScreen` | `SuggestionsView` | built |
| V01 | School conversations list, filters and Arabic search (031 FR-004, FR-005, FR-007) | `031:listConversations`, `031:searchConversations`, `031:getConversationOptions` | `ConversationsListScreen` | `ConversationsListView` | built |
| V02 | Notice discussions and group rooms: posts, quotes, official answers, polls, votes, mute (031 FR-001 to FR-005, FR-009) | `031:getConversationChanges`, `031:createConversationPost`, `031:voteOnConversationPost`, `031:updateConversationParticipation` | `ConversationDetailScreen` | `ConversationDetailView` | built |
| V03 | Moderation, reporting, corrections and school opt-in settings (031 FR-006, FR-011) | `031:reportConversationPost`, `031:performConversationAction`, `031:updateConversationSettings` | `ConversationDetailScreen` | `ConversationDetailView` | built |
| V04 | Private messages: one chat list, the create list (person, group, notice, discussion), write from a person's page, reports and reviewed access (054 FR-001, FR-014, FR-022, FR-024, FR-025) | `031:listConversations`, `031:getConversationOptions` | `ConversationsListScreen` | `ConversationsListView` | built |
| N01 | Direction notification center and Home entry (041 FR-003, FR-006–008) | `041:listNotificationCenter`, `041:openNotificationCenterAlert`, `012:notificationUnreadBadge` | `NotificationCenterScreen`, `OfficeHomeContent` | `NotificationCenterView`, `OfficeHomeView` | built |
| A01 | Activities list, new and edit, publish, discard and print (047 FR-001 to FR-008, FR-016) | `047:listActivities`, `047:createActivity`, `047:getActivityOptions`, `047:printActivities`, `047:getActivity`, `047:updateActivity`, `047:discardActivity`, `047:publishActivity`, `047:printActivity` | `ActivitiesScreen` | `ActivitiesListView`, `ActivityPageView` | built |
| A02 | Families: invite, remind, answer for one child, office record (047 FR-009 to FR-015) | `047:inviteActivityFamilies`, `047:remindActivityFamilies`, `047:recordActivityAnswer`, `047:listFamilyActivities`, `047:answerFamilyActivity` | `ActivitiesScreen`, `FamilyActivityCards` | `ActivityAnswerView`, `FamilyActivityCards` | built |
| A03 | Supervisors: ask, reply, record, the list once accepted (047 FR-017, FR-018) | `047:askActivitySupervisors`, `047:replyAsSupervisor`, `047:recordSupervisorReply`, `047:listSupervisions`, `047:getSupervision` | `SupervisionCards`, `SupervisionPage` | `SupervisionCards`, `SupervisionPage` | built |
| A04 | Next steps and group chats after publishing (047 FR-019 to FR-021) | `047:getActivityNextSteps`, `047:runActivityNextSteps`, `047:createActivityGroup` | `ActivitiesScreen` | `ActivityPageView` | built |
| A05 | Change or cancel a published activity (047 FR-022, FR-023) | `047:cancelActivity`, `047:updateActivity` | `ActivitiesScreen` | `ActivityPageView` | built |
| R01 | Unified sheet reading, stop states, attendance photo review, zoom and fold recovery (060 FR-001 to FR-018) | `060:paperSheetResolve`, `060:paperSheetGet`, `060:paperAttendanceSend` | `AttendancePhotoReviewScreen`, `ReadingStopCard`, `ReadingDoneOverlay` | `AttendancePhotoReviewView`, `ReadingStopCard`, `ReadingDoneOverlay` | built |
| R02 | Check-in pile reading, confirmation queue and sequential save (060 FR-019, FR-020) | `060:paperSheetResolve`, `060:paperAttendanceSend` | `PileQueueScreen`, `PileSentScreen` | `PileQueueView`, `PileSentView` | built |
| R03 | Recitation and start sheet photo reading with handwriting crops beside empty fields (060 US3, FR-008) | `060:paperSheetResolve`, `060:paperSheetSave` | `MemoPhotoReviewScreen` | `MemoPhotoReviewView` | built |
| R04 | Exercises, end-of-term and availability sheet photo reading with handwriting crops beside empty fields (060 US3, FR-008) | `060:paperSheetResolve`, `060:paperSheetSave` | `ExtrasPhotoReviewScreen` | `ExtrasPhotoReviewView` | built |
| P54 | Exercises, end-of-term and availability paper sheet entry (061 US5) | `061:paperSheetGet`, `061:paperSheetSave` | `PaperExtrasScreen` | `PaperExtrasView` | built |
| P55 | End-of-term ready-made choices settings (061 FR-028) | `061:paperChoicesGet`, `061:paperChoicesSet` | `PaperChoicesScreen` | `PaperChoicesView` | built |

## Shared building blocks

| # | Item | Check |
|---|---|---|
| C01 | Every numbered component in `specs/009-design-system/contracts/components.md` exists in `ios/Manbitna/UI/Components/` | `cargo run -p tokens -- verify` (parity, research R9) |
| C02 | `Tokens.swift`, fonts, icons generated from the shared source | `tokens verify` freshness |
| C03 | `Localizable.xcstrings` generated from `locales/*.ftl` | `i18n-export --check` |
| C04 | Waha and Daftar styles, eight palettes, light and dark | 012 US6 on iPhone |

## Later features

A feature that adds an Android screen adds its iPhone screen and a row here in the same change, or
its plan records the gap (spec FR-003). Feature 006 receipts: not built yet; when 006 adds them they are a row
here, rendered from the server's HTML (research R13, spec FR-023).

### 038 guardian presence request

| # | Page | Who | Android source | Acceptance check |
|---|---|---|---|---|
| P50 | PresenceRequest (guardian detail and answers; office tracking, calls, «سُلِّم») | G recipient; D, A | `presence/GuardianRequestScreen.kt`, `presence/OfficeTrackingScreen.kt` | 038 FR-013 to FR-017, FR-021, FR-024, FR-025 |
| P51 | PresenceGroup (group tracking) | D, A | `presence/GroupTrackingScreen.kt` | 038 FR-021, FR-022 |
| P52 | PresenceCompose (urgent and meeting) | D, A | `presence/OfficeComposeScreen.kt` | 038 FR-001 to FR-008 |
| P53 | SessionCancellation (cancel, call the guardians, restore) | D, A, T (own) | `sessioncancel/SessionCancelScreen.kt` | 038 FR-047 to FR-061 |
