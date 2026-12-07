# Validation pass: every built screen against the demo school (T084)

**Date** 2026-12-06. **Build** `Manbitna-Demo` (Debug), iPhone 17 simulator, iOS 26.4. **Server** the demo devserver
(`ios/scripts/devserver.sh demo <port>`, a fresh demo database per run). **Language** Arabic (RTL); the busiest pages
again at the largest accessibility text size and in dark mode. Each persona entered through the demo entrance and
opened every page it can reach by ordinary navigation (throwaway XCUITest drivers; screenshots kept outside the
repository). No request failed with 4xx or 5xx, except the expected `403` of a role that may not open a page.

Result: `ok`; `fixed` (fixed in this change); `not reachable (expected)` (hidden for that role, as on Android and
refused by the server); `not verified` (with the reason).

## Office: director, administrator, finance officer

| Persona | Page (parity #) | Result | Notes |
|---|---|---|---|
| director | Home (P10) | ok | Greeting, office shortcuts grouped as on Android, sections. |
| director | Account, sessions (P11) | ok | One iOS session; the demo session's `device_label` "web" is named by its client, as on the web. |
| director | Inbox, compose (P13) | ok | List, drafts, new draft (compose form). |
| director | Office threads (P15) | ok | |
| director | PeopleAdmin, search (P16) | ok | |
| director | MembershipManage (P16) | ok | Opened from "إنهاء الدور" after search. |
| director | Settings, palette (P17) | ok | Palette preview; saving Nour recolours header, logo mark and Home band at once, no restart; restored to Sidr. |
| director | Campuses (P17) | ok | |
| director | Grants (P18) | fixed | Holders on later people pages read "unknown" (the people list is paged by 30); empty-state icon `shield` does not exist. |
| director | Support (P18) | fixed | Empty-state icon `shield` does not exist (blank circle). |
| director | Audit (P19) | ok | |
| director | Students, StudentRecord (P20) | ok | |
| director | Enrol, EditStudent, Duplicates (P21) | fixed | No page name on any of them (empty nav title); Android's top bar names them. Added the Android title as a heading. Duplicates: empty state ok (server: no pairs). |
| director | Guardians, GuardianRecord (P22) | ok | |
| director | Import, ImportHistory (P23) | fixed | Same missing page name (Android `import-title`, `import-history-title`). Not imported a file. |
| director | Staff, StaffDetail (P26) | fixed | "رقم الهاتف" twice (section header + field label of the same string). Removed the header. Forwarded finding (OwnStaff) fixed by the same change. |
| director | Groups, GroupDetail (P28) | ok | |
| director | Timetables, Timetable, editor, slot sheet (P29) | fixed (shared) | Date field of the new-timetable form had no button trait (VoiceOver/XCUITest saw only "اختر تاريخًا"); fixed in `MbDatePicker`. Created a draft, editor and add-slot sheet shown. |
| director | Calendar, Changes (P30) | ok | |
| director | Today (P31) | ok | |
| director | OfficeAbsences, OfficeAbsence, PickAbsentTeacher, ReportTeacherAbsence (P33) | ok | Reported and confirmed absences, both detail states. |
| director | CoverDesk, CoverOptions, CoverHistory (P34) | ok | Desk empty today (correct sentence); options and history opened from the absence's sessions. |
| director | AttendanceSettings (P35) | ok | |
| director | Outstanding, ReleaseQueue (P36) | ok | Empty states. |
| director | AbsentPupils, CallGuardian (P40) | ok | Call sheet with both guardians. The simulator has no dialler, so the app says so and asks no outcome. That matches `FollowupCallModel.dialerFailed`, its unit test and FR-028 (no call, no outcome). The outcome question appears only after a real dial, which this pass could not check. |
| director | Large text (home, students) | fixed (shared) | `MbSchoolHeader` at accessibility sizes squeezed the school name to nothing (logo and actions spread across the row). At accessibility sizes the actions now take their own row; the name and role are readable. Only home and students were captured large: later Home links were not reached by the driver at that size (driver limit, not an app fault). |
| director | Dark mode (home, students, today, absence, timetable, settings, staff) | ok | Via the app's own appearance setting (Account → داكن). `XCUIDevice.appearance` did not take effect in the simulator. |
| administrator | Home, Inbox, office threads, compose, Today, absences (all 4 pages), cover desk/options/history, absent pupils/call, outstanding, release queue, students/record/enrol/edit/duplicates/import/history, guardians/record, staff/detail, groups/detail, timetables/editor, calendar, changes, attendance settings, account | ok | Same results and fixes as the director. |
| administrator | PeopleAdmin, MembershipManage, Settings, Campuses, Grants, Audit, Support (P16–P19) | not reachable (expected) | The demo administrator has no `manage_roles` (server answers 403 on `/admin/people`), so the links are hidden as on Android. |
| finance | Home (P10) | ok | Inbox, Students, My staff record; due instalments and receipts sections show the "not in this version" sentences. |
| finance | Inbox (P13) | ok | |
| finance | Students, StudentRecord (P20) | ok | Reachable with `tuition`. |
| finance | OwnStaff (P27) | fixed | Duplicate "رقم الهاتف" (same Staff fix). |
| finance | Account (P11) | ok | |

## Teacher, demo entrance and demo bar

| Persona | Page (parity #) | Result | Notes |
|---|---|---|---|
| (signed out) | Demo entrance and role picker (P06) | fixed | The intro sentence under the title lost its dots/top half (`اهلها`, `الخاصه`, `عيره`) whenever the list was scrolled a few points: it was sliding under the fixed `MbTopBar`, whose opaque background cut the line right below the title. Not a font problem (Plex Arabic 400 renders every dot when the line is not covered; reproduced with 8 small scroll steps, `demo-entrance-step-*.png`). Android has no fixed bar: the title is the first item of the `LazyColumn` (`statusBarsPadding`). Now the same on iOS, and the scroll view is clipped below the status bar. `demo-entrance-after-fix.png`, `demo-entrance-roles-after-fix.png`. Language switch, fictional-data warning, "you have a copy" banner, 7 personas: ok. |
| teacher | Demo bar on the shell | ok | Label, warning, change role, menu (mailbox, start over). |
| teacher | Demo bar at Accessibility XXXL | fixed | The bar grew to ~⅓ of the screen (the role button wrapped on two lines, school name truncated) above every screen. The bar now stops growing at `accessibility1` (`.dynamicTypeSize(...accessibility1)` on the bar only; role sheet, dialog and school screens keep full size). `teacher-home-large-after-fix.png`. |
| teacher → director → guardian → student | Change role ×3 (demo bar) | ok | Each switch lands on that persona's home with the right header (`demo-role-*-after-fix.png`). |
| director | Send a notice, then demo mailbox (P12) | ok | Published to all guardians (76 recipients); the mailbox lists the `inbox_email` to لينا عمراني (`demo-mailbox-after-fix.png`). An earlier empty mailbox was a driver problem (the keyboard hid Preview/Publish, so nothing was published), not the app. Confirmed with curl on the same devserver: mailbox `[]` before; draft → preview (`recipientCount` 76) → publish (201) → `GET /demo/mailbox` returns 1 `inbox_email` within 5 s. |
| director | Compose (keyboard) | other owner (Inbox) | On the compose form the keyboard stays up after typing the body and covers Save/Preview/Publish; dragging the page does not dismiss it (no `scrollDismissesKeyboard`, no Done). The person has to scroll with the keyboard open to reach Publish. Suggest `.scrollDismissesKeyboard(.interactively)` on `InboxPage`'s scroll view (`Pages/Inbox/`). |
| director | Start over (P06/demo bar) | ok | Confirmation dialog (destructive, cancel) → back on the director home of a new copy (`demo-start-over-confirm-after-fix.png`, `demo-start-over-done-after-fix.png`); the next mailbox only had messages of the new copy. |
| teacher | Home (P10) | ok | Greeting, 5 shortcuts, next sessions with chevrons. Light, dark, XXXL. |
| teacher | Registers (P37) | ok | Last 7 days with status chips; after sending, the row reads "أُرسل". Dark ok. At XXXL the list loads; rows are tall but readable. |
| teacher | Register: mark all, send (P37) | ok | Untouched 3 Dec register: "الباقون حاضرون" marks 11/11, undo offered, sync line "saved on this phone, not yet at school", then "إرسال السجل" → "استلمت المدرسة السجل النهائي الساعة 20:27", read-only rows with "تصحيح". No duplicate or lost mark seen (11 present before and after; server register `submitted`). |
| teacher | Register read-only (today, submitted) (P37) | ok | `can.correct` true for today's register; correction buttons shown. |
| teacher | Register of a session that has not started (P37) | ok | Opening a 7 Dec session from Home's "next session" shows `problem-session-in-future` with retry in the task frame, as Android `RegisterLoading`. |
| teacher | Register at XXXL (P37) | ok (note) | Band (overline, title, chips) fills most of the first screen; the roster starts after one scroll; sticky bar stays readable. No clipping found. |
| teacher | Correction (P38) | ok | Opened from today's register; names the pupil, current mark chip, the three other marks, required reason, save. Not saved (would change demo data needlessly). Nav bar has no title (Android shows it as a sheet with the pupil name as heading; same content). |
| teacher | PupilAttendance (P39) | ok | GroupDetail → StudentRecord → "سجل حضور الطالب": dated rows with mark chips (dark). |
| teacher | Students/StudentRecord as teacher (P20) | other owner (Student) | Not linked from the teacher home (same as Android); reached from GroupDetail. Record overview, tabs and the attendance button render; no errors. |
| teacher | Groups, GroupDetail (P28) | other owner (Staff) — ok | Three groups with "16 من 20" chips; member list. No errors. |
| teacher | OwnStaff (P27) | other owner (Staff) — ok | Note: the label "رقم الهاتف" appears twice (a section caption and the field label right below it), `teacher-own-staff.png`. Compare with Android `StaffScreens.kt`. |
| teacher | ReportMyAbsence, MyAbsences, MyAbsence (P32) | other owner (AbsenceCover) — ok | Form defaults (full day, today), list with statuses, detail with affected sessions (covered / cancelled). Not submitted in this pass. |
| teacher | Inbox list, notice, compose (P13) | ok | Threads, alert preferences, drafts (teacher may compose), received/sent/archive, "no notices" empty state; compose offers group recipients only (no office audience), matching the server. No received notice in a fresh teacher copy, so the notice page itself was not opened as teacher. |
| teacher | Account (P11) | ok | Email, language, appearance (system/light/dark), sign out. Setting "dark" here switches the whole app to dark (used for the dark pass). |
| (any) | Dark mode via the simulator | not verified | `XCUIDevice.shared.appearance = .dark` (the `AppLaunch.dark` hook) and `xcrun simctl ui <udid> appearance dark` both left the app light on this headless iOS 26.4 simulator (status bar stayed dark-on-light), although the app follows `colorScheme` when the appearance is "system". The dark pass used the person's own appearance choice instead. Whoever writes the UI journeys should check whether `AppLaunch(dark: true)` really yields dark screens on this runtime. |
| (any) | Shell header at XXXL | other owner (Home/UI) | `MbSchoolHeader` at Accessibility XXXL truncates the school name to "مدرس..." / "مدرسة النور الـ..." and the role line to "المعلّمة...", and spreads the icons over two lines (`teacher-registers-large.png`, `teacher-register-large-after-fix.png`). Consider letting the name wrap to two lines or dropping the role line at accessibility sizes. |

## Family: guardian and student

| Persona | Page (parity #) | Result | Notes |
|---|---|---|---|
| guardian | Shell: header, logo, school+role, unread badge (P03/P10) | ok | School mark/logo, "مدرسة النور النموذجية · وليّة الأمر · لينا عمراني" always visible; badge hidden at 0 unread. |
| guardian | Context switcher sheet | ok | `guardian-context-switcher`: current membership ticked, Account, Sign out. |
| guardian | Home: band + child switcher, today card, week strip, tiles, notice, next sessions, call (P10) | ok | `guardian-home*`. Call tile shown (school phone known). |
| guardian | FamilyAttendance (P24) | fixed | Shell nav bar ("الحضور" + back) sat above the band, so the title repeated and a back appeared on a bottom-bar tab. Hidden as on Android (`FamilyPages.swift`). Child switch works (`guardian-attendance-child2`). |
| guardian | FamilyWeek (P25) | fixed | Same nav bar fix. Child choice follows from Attendance. |
| guardian | FamilyProfiles / ChildProfile (P41) | ok | Rows + chip; profile details, groups. Added `family.child` identifier. |
| guardian | Enquiry (P14) | fixed | Two back bars (shell + InboxPage) → hidden shell bar for all inbox pages (`InboxPageHost`). |
| guardian | Inbox list (P13) | fixed | List had no title or back while the shell bar showed none either → now `InboxPage(title: inbox-title, onBack:)` like Android `InboxPage(R.string.inbox_title, …, back)`. Added `inbox.notice` identifier. |
| guardian | Notice → acknowledge → history | fixed | Acknowledge works ("تم تأكيد الاطّلاع"). Private-reply child picker legend was "التصفية حسب الطفل" (filter); now `android-enquiry-about` "بخصوص أي من الأبناء؟". |
| guardian | Private threads → FamilyThread (P15) | ok | `guardian-threads*`, `guardian-thread*`. Added `inbox.thread` identifier. |
| guardian | Alert preferences | ok | `guardian-inbox-preferences*`. |
| guardian | Account: sessions, appearance, sign out | fixed | Session title showed raw "web" → app now names app sessions by their app ("تطبيق آيفون") like `web/account.rs::session_view`; subtitle is only "آخر استخدام: …". See server finding below. |
| guardian | Appearance light/dark/system | ok | Switching persists ("تم حفظ التفضيلات."). |
| guardian | Large text (XXXL): home, attendance, inbox, notice | other owner | Content wraps, but the shell chrome (demo bar + school header + bottom bar) takes ~60% of the screen; school name/role truncate ("مدرسة ت…", "وليّة الأ…"), demo bar title truncates, bottom-bar labels break mid-word ("الرئيسي/ة", "الأسبو/ع"). Coordinator owns T076: `guardian-home-large*`, `guardian-attendance-large*`, `guardian-inbox-large*`, `guardian-notice-large*`, `demo-change-role` (largest-text run). |
| guardian | Dark: home, attendance, week, inbox, notice | ok | `*-dark`. First dark run rendered light: NOT an app bug — a headless simulator ignores `XCUIDevice.appearance` and `simctl ui appearance dark` (iOS Settings itself stays light: `probe-settings-with-sim-dark.png`). Theme logic (`appearance == .system` → follows `colorScheme`) is correct. The dark pass now sets the person's Appearance to "داكن" and resets to "حسب الجهاز" at the end. Note for T034/journeys: `AppLaunch.dark` does not work on headless sims. |
| student | Shell + context switcher | ok | `student-context-switcher*`. |
| student | Home (P10) | fixed | Today's strip cell cut "غائب بعذر" to "غائب ب…". Android's strip uses `mark_excused_short` ("بعذر"); iOS used the school's full label. Strip now shows the catalog short word where the school kept its default label, keeps a renamed label (004 FR-013) — `FamilyAttendance.stripWords`, both strips. `student-home-after-fix`. |
| student | FamilyAttendance / FamilyWeek (P24/P25) | fixed | Same nav-bar fix as guardian; no child switcher (own name shown). |
| student | OwnStudentProfile (P41) | ok | `student-own-profile*`. |
| student | Enquiry | fixed | Inbox bar fix. |
| student | Inbox list | ok | Empty state "لا توجد إعلانات هنا" (demo student has no notices: open/ack not reachable, expected). |
| student | Threads, alert preferences | ok | Empty threads state + "استفسار خاص إلى الإدارة" form. |
| student | Account, appearance, sign out | fixed | Same session-label fix (`student-account-3-after-fix`). Sign out returns to the demo entrance (`student-signed-out-after-fix`). |

## Server findings

- Fixed (010, 001 FR-010a): `/demo/enter`, `/demo/role` and `/demo/start-over` stored the browser label "web" as the
  device name of an iPhone or Android session; they now store none (`crates/app/tests/demo.rs`).

## Open after this pass

- **Largest text (T076):** the school header, the demo bar and the bottom bar of the shell take most of the screen;
  bottom-bar labels break inside a word. The header and the demo bar are improved here; the bottom bar is T076.
- **Dark mode in UI tests:** a headless simulator ignores `XCUIDevice.appearance` and `simctl ui appearance`; the
  journeys (T075) set dark through the person's Appearance setting instead.
- **Not verified on the simulator:** the call outcome after a real dial (no dialler; unit tests cover it, D-checks on a
  device), saving a correction and submitting an absence (screens opened, not submitted), opening a received notice as
  teacher or student (a fresh copy has none), the accessibility audit (T075, T077).
