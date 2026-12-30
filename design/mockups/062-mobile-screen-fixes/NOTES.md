# 062 · Mobile screen fixes (mockup notes)

Status: approved by founder in Plannotator (2026-12-30); amends existing specs (`009`, `038`, `046`, `048`, `050`, `057`) rather than creating a new `062` spec.

Mockups in `index.html` cover the four screens reviewed by the founder (Sections 1 to 4) plus the systemic UI traps found during the full non-demo walkdown of iOS and Android (Sections 5 to 9). All names, emails, phone numbers, and group labels in the mockups are fictional.

## Decided, founder, round 1 (2026-12-30)

1. Push unavailable on this device: keep the push switches editable (so preferences still apply on other devices) under the top info banner.
2. Adult learner self-link (`الطالب نفسه`) on the `الأسرة` tab: hide `اطلب الحضور` on self-links.
3. Applicant (`بانتظار التسجيل`) on the `نبذة` tab: hide both `الرسوم` and the student's `دعوة للدخول` until enrolled.
4. Pending enrolment list: use `.danger` (red outline and text) for `رفض`, and the single-row `بحث` + four icons bar from mockup 056 at normal text sizes.
5. Walk down the whole non-demo app and add Current vs Proposed mockups for every other similar trap found.

## Screens drawn

1. Notification preferences (`تفضيلات التنبيهات`): current iOS, proposed iPhone, proposed Android. Switches in the proposed frames are interactive to test optimistic toggling and single-switch rollback with 0px shift.
2. Student record, Family tab (`الأسرة`): current iOS, proposed iPhone, proposed Android with overflow menu card below.
3. Student record, Overview tab (`نبذة`): current iOS applicant, proposed iPhone applicant, proposed Android enrolled.
4. Students list, Pending enrolment (`الطلاب` · `بانتظار التسجيل`): current iOS, proposed iPhone, proposed Android.
5. Guardian and Staff records (`ملف وليّ الأمر` و`ملف المعلّم`): current iOS guardian, proposed iPhone guardian, proposed Android staff.
6. Stacked sheet and dialog footers (`InviteSheet` and `CallSheet`): current iOS `InviteSheet`, proposed iPhone `InviteSheet`, proposed Android `CallSheet`.
7. Stacked school-coloured blocks and narrow Home buttons (`الرئيسية`): current iOS Guardian Home, proposed iPhone Guardian Home, proposed Android Finance Home.
8. Layout-jumping spinners and freezes (`SignIn` and `NoticeView`): current iOS `SignIn`, proposed iPhone `SignIn`, proposed Android `NoticeView`.
9. Crowded queue rows and Android Material3 drift (`غيابات اليوم` and `إعدادات المدرسة`): current Android `SchoolSettings`, proposed iPhone `AbsentPupils`, proposed Android `SchoolSettings`.

## Bugs found (Sections 1 to 4)

### 1. Notification preferences
Files: `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`, `ios/Manbitna/UI/Components/Choices.swift`, `ios/Manbitna/Pages/Inbox/OptionalAlerts.swift`, `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt`, `android/app/src/main/java/com/manbitna/app/ui/components/Choices.kt`.

- Layout jump and full freeze on every toggle: `InboxFeedback` inserts `MbSpinner()` above the card while `actions.busy` is true, pushing the whole card down and snapping it back up. Both apps disable all 24 switches during every save. Proposed fix: update the tapped switch optimistically, queue API writes quietly, and revert only that switch with a floating error toast above the bottom bar on failure (0px card shift).
- Disabled-OFF switch disappears: `MbSwitch` uses `colors.line` (`#ECE4D6`) for the track and `colors.bg` (`#F6F2EA`) for the thumb on both platforms. OFF-enabled uses dark `colors.stone` instead of `colors.lineStrong` with a white thumb as in mockup 050.
- Missing table structure on iOS: `channelSwitches` renders a bare `Grid` with no `الفئة` column heading, no hairline dividers, and row 10 (`طلبات الحضور العاجلة`) separated from the other mandatory rows.
- Push-unavailable line clipped at bottom: plain body text sits below all 12 rows and touches the bottom bar on iOS. Move it to a top `MbBanner(kind: .info)` with bottom scroll padding and drop the redundant 037 "turn off optional alerts" button on iOS.

### 2. Student record, Family tab
Files: `ios/Manbitna/Pages/Student/StudentRecordPage.swift`, `android/app/src/main/java/com/manbitna/app/students/StudentRecordScreen.kt`.

- Stacked full-width buttons in guardian cards: both apps stack `WriteButton`, `InviteRecordAction`, and the `اتصال` / `اطلب الحضور` row vertically (and iOS misses bottom padding under `InviteRecordAction`). Proposed fix: one equal-width `MbButtonRow`, with overflow (`مراسلة`, `دعوة للدخول`, reorder, edit, end link) in `⋮`.
- Primary add button under the green hero on iOS: `+ إضافة وليّ أمر` uses `.primary` instead of Android's `.tinted`.

### 3. Student record, Overview tab
Files: `ios/Manbitna/Pages/Student/StudentRecordPage.swift`, `ios/Manbitna/Pages/Directories/Insurance.swift`, `ios/Manbitna/UI/Invite.swift`, `ios/Manbitna/Pages/Tuition/TuitionViews.swift`, `android/app/src/main/java/com/manbitna/app/students/StudentRecordScreen.kt`, `android/app/src/main/java/com/manbitna/app/home/Insurance.kt`.

- Double horizontal padding (`32pt/dp`) on `MbSectionHeader` (`وليّ الأمر`, `الرسوم`).
- Oversized bare `MbEmptyState` for empty guardian. Replace with a compact card.
- Floating uncarded `InsuranceRow` and `InviteRecordAction`. Move both inside the `البيانات` card as hairline-separated labeled rows.
- Red 404 banner under `الرسوم`: `GET /api/v1/m/{membershipId}/tuition/students/{studentId}` exists in `crates/app/src/api/tuition.rs:41` and is mounted in `crates/app/src/api/mod.rs:95`, so the 404 likely came from an older deployed server or applicant handling. Hide `الرسوم` and student `دعوة للدخول` while status is `applicant`.

### 4. Students list, Pending enrolment
Files: `ios/Manbitna/UI/Components/Content.swift`, `ios/Manbitna/UI/Components/DataView.swift`, `ios/Manbitna/Pages/Student/StudentDirectoryPage.swift`, `android/app/src/main/java/com/manbitna/app/ui/components/Content.kt`, `android/app/src/main/java/com/manbitna/app/ui/components/DataView.kt`.

- `MbListRow` places `below` inside the text column beside `trailing`, floating `⋮` vertically and shortening `قبول` / `رفض` by 48pt. Move `below` underneath across the full row width.
- `MbViewTabs` 64pt opaque fade clips `يحتاجون متابعة` mid-word. Narrow to 30pt with 34pt scroll inset.
- 55-char search placeholder truncates and four icons drop onto an uneven second row. Match mockup 056 with single-row `بحث` + four icons at normal text sizes.

## Systemic bugs found in full non-demo walkdown (Sections 5 to 9)

### 5. Guardian & Staff records
- Stacked `WriteButton` + `InviteRecordAction` + action pair/insurance: `ios/Manbitna/Pages/Student/GuardianPages.swift:237-251`, `android/.../guardians/GuardianRecordScreen.kt:123-142`, `ios/Manbitna/Pages/Staff/StaffViews.swift:438-445`, `android/.../staff/StaffScreens.kt:460-470`.
- Async `WriteButton` renders 0pt until loaded, causing a vertical jump when it pops in (`ios/Manbitna/Pages/Conversations/Write.swift:59-61`).
- Uncarded `MbListRow`s on sand ground: `GuardianPages.swift:259-269,300-320`, `GuardianRecordScreen.kt:148-198`, `GroupsViews.swift:278-286,322-331`, `ActivityViews.swift:373-381,520-548`, `InventoryViews.swift:290-292`, `FamilyProfileViews.swift:109-111`, `PupilAttendanceView.swift:79-95`, `OfficeFollowupViews.swift:84-130`, `AbsencePageViews.swift:159-166`.
- Double-padded `MbSectionHeader` outside Student: `StaffScreens.kt:482`, `OfficeHomeView.swift:478`, `ActivityViews.swift:205,233,242`, `SupervisionViews.swift:158`, `InventoryViews.swift:289`, `FinanceScreens.kt:607-608`, `TuitionViews.swift:41,106`, `FamilyAttendanceView.swift:68`, `CoverScreens.kt:83,123,156,166`, `ExtraSessionFormScreen.kt:155,306`, `ExtraFormView.swift:120-137`, `CheckInScreen.kt:190,307`, `SuggestionsViews.swift:232,247`, `SuggestionsScreen.kt:320,339`, `PresenceCommon.kt:99` (all Android Presence screens), `EnrolStudentScreen.kt:126,198,200,310`, `ImportWizardScreen.kt:158`, `MergeGuardianSheet.kt:185,191`, `NoteDetailScreen.kt:437`.

### 6. Stacked sheet & dialog footers
- `InviteSheet`: `ios/Manbitna/UI/Invite.swift:307-321` stacks narrow `خيارات أكثر`, `إرسال الدعوة`, `إلغاء`; `android/.../ui/Invite.kt:213-224` omits Cancel.
- `StudentCallSheet` / `MbCallSheet`: `StudentCallSheet.swift:163-190`, `MbCallSheet.kt:106-127`.
- `PresenceCallSheet` / `CallOutcomeSheet`: `OfficeTrackingView.swift:256-283`, `OfficeTrackingScreen.kt:214-224` (4 stacked buttons).
- `NextSteps` sheet: `ActivityViews.swift:690,715`, `ActivitiesScreen.kt:253-265`.
- `UnsentSignOutDialog`: `UnsentSignOutDialog.swift:63-68` (3 stacked wide buttons).
- `AbsenceDetail`: `AbsencePageViews.swift:105-108,151,174`, `AbsenceScreens.kt:92,100,114-116`.
- `CheckInView`: `CheckInView.swift:198-207`, `CheckInScreen.kt:224-228`.
- `InventoryItem`: `InventoryViews.swift:280-287`, `InventoryScreen.kt:340-361`.
- `SuggestionDetail` & single-button sheets: `SuggestionsViews.swift:164-167,200-204,249-260`, `SuggestionsScreen.kt:290-308,330-346,369-376`.
- `CreatePollSheet` & `DirectReportsSheet`: `ConversationsViews.swift:1546-1554`, `DirectMessages.swift:161-175`.
- `MbDialog`, `MbFilterFooter`, `MbColumnsPicker`: raw `HStack`/`Row` instead of `MbButtonRow`/`MbSheetButtons`.
- Other sheets missing Cancel: `EndStaffSheet`, `StaffEditSheet`, `WindowSheet`, `NumberSheet` (Android), `CreateGrantSheet` (Android), `CreateTimetableForm`, `CalendarScreens` forms, `SlotEditorSheet`, `GroupRosterList` end sheet.

### 7. Stacked school-coloured blocks & lone narrow Home buttons
- Guardian Home stacks solid `.primary` `إبلاغ عن غياب` directly under the green hero: `FamilyHomeView.swift:82-86`, `AbsenceNoticesViews.swift:45`, `FamilyHomeScreens.kt:479-486`, `AbsenceNoticesScreens.kt:79-82`.
- Finance Officer Home stacks solid `.primary` `تسجيل دفعة` directly under the green hero: `OfficeHomeView.swift:43-58,473-476`, `OfficeHome.kt:449-456`.
- Lone narrow buttons on Home cards (iOS): `FamilyHomeView.swift:415-419`, `OfficeHomeView.swift:166-171`, `GuardianCards.swift:69-74`, `ChildItems.swift:92-100`.
- Also lone narrow buttons across forms: `FamilyHomeView.swift:276-278`, `RecordPaymentView` (`TuitionViews.swift:525`), `SchoolSettingsViews.swift:109-118`, `SearchViews.swift:175`, `MbNotice` (`Messages.swift:180-189`, `Messages.kt:225-240`), `EndedRoleNotice` (`RegisterCommon.swift:226`, `OfflineScreens.kt:142`), `ExtraSessionPanel.swift:25`, `ConversationsListView` (`ConversationsViews.swift:175`), `NoteDetailView.swift:320`.

### 8. Layout-jumping spinners & freezes
- `SignIn` stacks Submit + Resend and inserts a duplicate spinner row below the form: `SignInView.swift:28-34,89-94`, `SignInScreens.kt:99-111,162-177`.
- `InboxFeedback` inserts a top spinner and freezes controls across `InboxSettings`, `ComposeNotice`, `NoticeView`, `FamilyNoteView` (double spinners), `Enquiry`, `ThreadConversation`, `AssignSheet`, `NoticeStatus`, `NewThreadForm`, and `DraftsList`.
- Shared loading flag spins all guardian Call buttons together: `OfficeFollowupViews.swift:95-105`.
- Shared `model.loading` spins Save during logo upload/remove: `SchoolSettingsViews.swift:90,110,114`.
- Full-screen pointer-drop freeze on save: `SettingsScreens.kt:122` (`awaitTouchesAndDropThem()`).
- Blank loading states (no skeleton): `PaperPages.swift:113,456,529`, `PaperMemo.swift:98`, `PaperScreen.kt:195,429`.
- Raw `CircularProgressIndicator` instead of `MbSkeleton`: `FamilyHomeScreen.kt:72`, `SchoolWorkScreens.kt:648`, `SettingsScreens.kt:142`, `FollowupScreens.kt:85,152`, `AttendanceSettingsScreen.kt:94`.
- `HistoryTab.kt:61-63` and `CalendarScreens.kt:119` flash `MbEmptyState` before load completes.

### 9. Crowded queue rows & Android raw Material3 drift
- Crowded `MbDataRow` (`chip != nil && button != nil`) affected by the same `MbListRow` bug: `CoverDeskList`, `AbsentPupilsList`, `OfficeAbsenceList`, `ExtraListView` (both platforms).
- Android raw Material3 drift instead of Waha `Mb*` components: `SettingsScreens.kt` (`SchoolSettings` & `Campuses`), `ContextScreens.kt`, `PeopleScreen.kt`, `MembershipsAndAccountScreens.kt`, `AttendanceSettingsScreen.kt:107-124`, `FirstLoginPushPrompt.kt:55-69`.

## Additional non-visual & parity traps (no mockup frame needed)

Track these for `/speckit-specify` alongside the visual fixes:

- `OfficeTodayView`: iOS uses a custom view while Android uses `MbDataView` (4 views, filters, print, bulk select, row-menu Cancel).
- `StudentRecordPage` Groups tab: iOS omits the `Transfer` action present on Android (`StudentRecordPage.swift:473` vs `StudentRecordScreen.kt:570`).
- `StudentProgress`: two stacked `MbHeaderBand`s (`StudentProgressPage.swift:113,138`, `StudentProgressScreen.kt:123,139`) and full teardown on tab switch (`key(vm.tab)` / `.id(path)`).
- Stale or missing `.mbLoad(id:)` keys: `EditStudentPage.swift:31` (Void overload always reports `ok = true`), `StaffViews.swift:458`, `GroupsViews.swift:210`, `ChangesViews.swift:58`.
- `DatedLessons.swift:85`: nested `MbIconButton` inside `MbListRow` without `trailingIsAction: true` breaks VoiceOver focus.
- `MbListRow` shared bugs: double trailing gap when `onTap != nil && trailingIsAction` (`Content.swift:175-227`), zero press highlight on `dataRow`, and `.isButton` trait set even when `onOpen == nil` (`DataView.swift:525`, `DataView.kt:555`).
- `MbSegmented` on Android (`Choices.kt:298-348`): hardcodes `maxLines = 1` and never stacks at 200% text.
- `MbRecordPage` on Android (`RecordPage.kt:78-109`): missing `MbNoStretch` and `barHeight == 0` on initial pin check.
- `OfficeHome.kt:324-330`: `absenteeList` hardcodes amber `Late` chip even for `absent` rows.
- `PaperMemoScreen.kt:99-119`: omits `MbFieldKind.Number` on four numeric fields.
- `ConversationsScreen.kt:853,2137`: 32dp and 36dp buttons under the 48dp minimum touch target.
- `DirectMessages.swift:153`: `post.body` passed to `MbListRow.secondary` truncates reviewed private messages at 2 lines.
- `QueueView.swift:232-242` / `QueueScreen.kt:132-139`: single-row action failure wipes the entire `MbDataView` into `.failed`.
- `NotificationCenterView.swift:62-71`: missing `busy` guard on "read all".
- `PeopleViews.swift:136-148` / `PeopleScreen.kt:128-145`: Invite button still renders for `"ended"` memberships.
- `StaffViews.swift:441`: gates `InviteRecordAction` on `endsOn == nil` instead of `endedReason == null` (hides invite for future scheduled end dates).
- Long `searchLabel`s truncated on phones: `students-directory-search-label`, `students-directory-search-label-contact`, `guardians-directory-search-label-contact`, `groups-search-or-teacher`, `presence-search` (FR), `cover-search` (FR).
- Android `MbButton` with `Modifier.fillMaxWidth()` without `MbButtonSize.Wide` renders at 44dp height instead of 52dp across attendance/cover/absence/extra-session screens.
- `InboxSettingsViews.swift:133` uses `.secondary` for Save while Android uses `Primary`.

## Open questions (round 2)

6. Split implementation or ship as one spec? Recommended: one spec (`062-mobile-screen-fixes`) implemented in 3 small PRs: (a) shared components (`MbSwitch`, `MbListRow`, `MbDataView`, `MbDialog`, `MbRecordPage`, `MbSegmented`, `MbFilterFooter`, `MbColumnsPicker`, `WriteButton`), (b) top screens (Notification prefs, Student/Guardian/Staff records, Pending enrolment, SignIn, Home), and (c) remaining app sheets, Material3 migration on Android, and parity fixes.
7. Migrate iOS `OfficeTodayView` to Android's `MbDataView` in this wave or keep it as a separate task? Recommended: separate task after the 3 PRs above, so UI fixes ship fast without changing Today workflows.

## Spec impact when implementing

- Amends 001 (SignIn, ContextChooser, People), 002 (Student/Guardian records & directory), 003 (Staff/Groups/Calendar/Timetable), 004 (Attendance/Cover/Follow-up), 005 (Inbox/Preferences), 006 (Tuition/Finance Home), 009 (shared `Mb*` components), 017 (iOS/Android parity), 030 (Suggestions), 031 (Conversations), 038 (Presence), 040 (Behaviour), 046 (DataView), 047 (Activities), 050 (Optimistic notification toggles), and 057 (InviteSheet).
- Requires `cargo run -p tokens -- parity` and relevant app unit/UI tests on both platforms.
- No new school data, demo seed, push events, or MCP changes are required.
