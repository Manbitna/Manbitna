# Tasks: Simpler navigation

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/navigation.md](contracts/navigation.md) ("the contract" below), [contracts/openapi.yaml](contracts/openapi.yaml), [quickstart.md](quickstart.md), [mockups](../../design/mockups/049-simpler-navigation/)

Tests are included: the constitution asks for access tests, and FR-020 and FR-027 are checks in themselves. Write a phase's tests first and see them fail. Tick a task only when its check passes. `[P]` means other files and no wait on an unfinished task.

New words go to `locales/ar.ftl`, `fr.ftl` and `en.ftl` in the task that shows them, Arabic first.

**Order**: User Story 2 comes before User Story 1, although both are P1, because the short menu needs «إدارة المدرسة» to exist. Stories 4 and 5 have a web part and a phone part: the phone parts are in Phase 7, because the parity check ties the phone web, Android and iPhone together (research R11).

| Pull request | Phases | Milestone of the plan |
|---|---|---|
| 1 | 1 and 2 | Places and tabs |
| 2 | 3 | «إدارة المدرسة» |
| 3 | 4, 5 and 6 | The new web menu |
| 4 | 7 | Phones |
| 5 | 8 | Close |

## Phase 1: Setup

- [ ] T001 Record today's reachable addresses and page ids for every role, with every grant and with none, as the fixture `crates/app/tests/fixtures/menu_addresses_049.txt`, taken from `nav::items`, `nav::school_sections`, `daily_ops_tabs`, both admin tab functions and the inbox tabs before anything moves (FR-021, SC-003)
- [ ] T002 [P] Ask the founding school whether «الجرد» and «الأنشطة» are opened most weeks, and write the answer in `design/mockups/049-simpler-navigation/NOTES.md`. It must be known before Phase 4 merges (spec, Assumptions)

## Phase 2: Foundational · places and tabs on the web

**Goal**: every page has its tab. The old menu stays. Blocks every story.

### Tests

- [x] T003 Unit tests in `crates/app/src/nav.rs`: entries, tabs and rows per role equal the contract, with all grants and none; the order of FR-001 and FR-002; a path has one place, the scanner excepted; no id of the T001 fixture changed or names another page; the first allowed tab opens; `mark` finds entry and tab for lists, records and forms (FR-003, FR-004, FR-007, FR-013, FR-027)
- [ ] T004 [P] In `crates/app/tests/navigation_us1.rs`: someone who teaches and works in the office is listed under «المعلّمون» and not under «الموظفون» (FR-012); every address of the T001 fixture answers as before for its role, and no tab links to an address that answers 403 (FR-021, FR-025)

### Implementation

- [x] T005 The `ENTRIES` table and its types in `crates/app/src/nav.rs`, beside the old tables, following data-model.md `Entry` (`Entry.id`, `Entry.roles`, `Entry.foot`, `Entry.count`, `Entry.tabs`), data-model.md `Tab` (`Tab.path`, `Tab.also`, `Tab.action`, `Tab.roles`, `Tab.count`) and the administration rows, with the entry and tab names in the three catalogs
- [x] T006 `Shell::tabs()` and `Shell::within(id)` in `crates/app/src/page.rs`, with the runtime facts of data-model.md "Rules" (suggestion box, group chat, scanner, cover coordination), and `crates/app/templates/layouts/_place_tabs.html`, which prints nothing for a single tab (research R2)
- [x] T007 Merge the lists of `crates/app/src/web/office/today.rs` and `sessions.rs` into one handler at both addresses, titled «اليوم»: the session search's filters and 31 days, the recent entrances only when the range is today, the scanner button, the holiday banners and «الحصص الإضافية» as a link in the views row. Update `templates/office/today.html`, delete `sessions.html`, keep `office/sessions/week` answering (FR-009, research R3)
- [x] T008 Replace `daily_ops_tabs` in `crates/app/src/web/office/mod.rs` and its callers (`attendance/{outstanding,contact,cover,absences,release,settings}.rs`, `changes.rs`, `extra_sessions.rs`) with the place tabs, including `templates/components/queue_page.html` and `templates/extra_sessions/list.html`
- [x] T009 «الغيابات والتعويض» in `crates/app/src/web/office/attendance/{cover,absences}.rs`: one tab, a views row linking «تحتاج قرارًا» and «الغيابات», opening on the first; addresses, printing and 004's rules unchanged (FR-011, research R4)
- [x] T010 In `crates/app/src/web/office/calendar.rs` and `templates/office/calendar.html`, show the closures alone under the tab «العطل والإغلاق» with `within("closures")`; the other three sections keep their tabs until T021
- [x] T011 Move the list of timetable versions and its «إعداد جدول» sheet from the week to `office/timetables/versions` in `web/office/timetable.rs` and `templates/office/timetables.html`, with links to the drafts and the publication log; forms keep their addresses (research R7)
- [x] T012 [P] Place tabs on the pages that have none: `templates/students/index.html`, the guardian list, `templates/behaviour/feed.html`, the presence request list (`web/presence/lists.rs`), `templates/activities/list.html` and `templates/finance/_frame.html`, ordered as the contract
- [ ] T013 [P] A group's row «الطلاب، الجدول، متابعة الحفظ» on `templates/office/group.html`, `templates/schedule/subject_week.html` and `templates/progress/roster.html`; `office/groups?pick=week` opens the plain list and its message goes (FR-009, research R8)
- [x] T014 No second tab row: the versions of `templates/schedule/subject_week.html`, the period of `templates/progress/roster.html` and the inbox folders become a views row (`views_row` in `components/navigation.html`), which works without JavaScript (FR-014, research R7)
- [x] T015 «الرسائل» from 600 px: the place tabs «الإعلانات، التواصل، صندوق الاقتراحات», and the inbox's received, sent, drafts and private threads as its views row, in `web/inbox.rs`, `templates/inbox/{list,drafts,threads}.html`, `templates/conversations/workspace.html` and `templates/suggestions/box.html`. Below 600 px nothing changes: `Shell::message_tabs` and its row in `templates/layouts/app.html` stay as they are, and the place tabs are hidden there, until T043
- [ ] T016 Update `tests/e2e/redesign/{home-today,office-tasks,shell,session-links,week-overview}.spec.ts`, `tests/e2e/data-views.spec.ts`, `tests/e2e/demo/data-views-046.spec.ts` and `tests/access/tests/{data_views_records,redesign_pages,schedule,usability_015_office}.rs` for the merged and moved lists

**Checkpoint**: T003 and T004 pass. Every page of the contract shows its tab, late registers included. The old menu still works. Pull request 1.

## Phase 3: User Story 2 · Setup and permissions have one home (P1)

**Goal**: «إدارة المدرسة» holds the yearly and rare pages.

**Independent test**: as the demo director, open the 14 rows and come back; as an administrator without role management, see only the permitted rows.

- [ ] T017 [P] [US2] Tests in `crates/app/tests/navigation_us1.rs`: rows of `…/admin` for a director, an administrator with and without `manage_roles`, and one without `tuition`; no empty group; 403 for a teacher, a finance officer, a guardian and a student; a director of the second school sees only their own (FR-003, FR-008, FR-025)
- [x] T018 [US2] `GET /s/{slug}/{role}/admin` in `crates/app/src/web/admin/home.rs` and `templates/admin/home.html`, from the administration rows of `nav.rs`: four cards of rows with an optional hint, one column on narrow screens (FR-008, research R5)
- [x] T019 [US2] Remove `crates/app/src/web/admin/nav.rs` and `settings.rs::admin_tabs` with their use in `templates/admin/{people,grants,support,campuses,settings}.html` and `templates/finance/settings.html`; each page, the audit log included, gets a back arrow to `…/admin`, or to the fee page for a finance officer
- [x] T020 [P] [US2] The same back arrow on `templates/office/inventory.html`, `templates/attendance/office/settings.html`, `web/progress/office.rs`, the extra-session types and `templates/inbox/settings.html`
- [x] T021 [US2] In `nav.rs`, add the entry `admin` («إدارة المدرسة») to the old menu's «الإدارة» section and to the School list, in this same change, as a web-only id in `tools/tokens/src/parity.rs` until T042, and leave it out of the JSON search, whose installed apps do not know it. Then `office/calendar?tab=years`, `programmes` and `rooms` each show one section with its own title, a back arrow and no tabs, in `web/office/calendar.rs`; notices after a save return to the same section. Test in `crates/app/tests/navigation_us1.rs`: from the old menu, the years, programmes, rooms, closures, people, grants, support, audit, campuses and fee settings are each at most two clicks away (research R11)
- [ ] T022 [US2] Update `tests/e2e/demo/actions-people-013.spec.ts`, `tests/e2e/redesign/office-tasks.spec.ts` and the admin specs for the back arrows and the split calendar

**Checkpoint**: «إدارة المدرسة» opens at its address. The old menu has an entry for it, and nothing lost its way in. Pull request 2.

## Phase 4: User Story 1 · The office finds its work in a short menu (P1)

**Goal**: 11 entries on computers, with counts.

**Independent test**: the demo director at 1440 × 900 sees every entry without scrolling and opens each page of the contract from the entry it names.

### Tests

- [x] T023 [P] [US1] `tests/access/tests/menu_counts.rs`, with `mod menu_counts;` in `tests/access/tests/main.rs`: each figure equals the rows of its list (late registers, «للاتصال», sessions without a teacher today, notifications, behaviour notes, messages, a teacher's registers); second school, ended membership and withdrawn absence count for nothing; suggestions never count; an administrator gets no `behaviourNotes`, a teacher no `today` and no `notifications`, a guardian only `messages` (FR-015, FR-016)
- [ ] T024 [P] [US1] In `tests/e2e/auth/navigation.spec.ts` and `tests/e2e/redesign/shell.spec.ts`: 11 entries in order without headings or fold; all visible at 1440 × 900 with the long school name of the mockup; current entry on lists and records; keyboard, 200% text, short window, no JavaScript, axe; each page of the contract opens in at most two clicks for each role (FR-001, FR-004, FR-005, FR-026, SC-001, SC-002)

### Implementation

- [x] T025 [US1] `crates/db/src/menu.rs`: one statement for data-model.md `Menu counts.today.lateRegisters`, `Menu counts.today.absentToCall`, `Menu counts.today.uncovered` and `Menu counts.myRegisters`, sharing its predicates with `homes.rs`, `contact.rs` and `registers.rs` instead of copying them (research R6)
- [x] T026 [US1] `crates/app/src/api/menu_counts.rs`: `GET /api/v1/m/{membershipId}/menu/counts` as `contracts/openapi.yaml`, with data-model.md `Menu counts.notifications`, `Menu counts.behaviourNotes` and `Menu counts.messages` from their existing reads; a figure the person may not have is absent
- [x] T027 [US1] `crates/app/src/web/menu_counts.rs`: the HTML twin at `/s/{slug}/{role}/menu/counts`, filling the badges of the menu, the bar and the tabs in one answer, each with hidden words for screen readers. It replaces `web/messages_badge.rs` and the test in `crates/app/tests/conversations.rs`. Add the `shortcut:` comment of research R6
- [x] T028 [US1] The web menu from `ENTRIES`: `side_nav` in `templates/components/navigation.html` without headings or fold, `templates/layouts/_app_nav.html`, the foot entry above the person, `static/css/components/navigation.css`. Search and person stay in place while the entries scroll, and the school name wraps (FR-001, FR-005)
- [x] T029 [US1] Take the counts of the web menu out of the page: `side_nav` no longer prints the behaviour and notification counts of `page.rs`, and the notifications button of `templates/homes/director.html` hides from 600 px. The School list, the phone home and `Shell::with_notification_badge` keep theirs until T043 and T044
- [x] T030 [US1] «رواتب المعلّمين» leaves every menu, tab and search result; its address keeps answering (FR-010)
- [x] T031 [P] [US1] The gallery at `/design/components/navigation` (`crates/app/src/design/ui_pages.rs`, `templates/design/components/navigation.html`) and `tests/e2e/design/components-navigation.spec.ts` for the new menu

**Checkpoint**: the office menu is complete. It ships with Phases 5 and 6.

## Phase 5: User Story 4 · Four entries for the other roles, on computers (P2)

**Goal**: teacher, finance officer, guardian and student see the entries of FR-002.

**Independent test**: sign in as each on a computer and compare with FR-002.

- [x] T032 [P] [US4] Tests in `crates/app/tests/navigation_us1.rs`: entries of each role; a teacher with and without cover coordination; a finance officer without `tuition`; a person who is both teacher and guardian sees the menu of the current role (FR-002, FR-003)
- [x] T033 [US4] The teacher's «جدولي»: tabs الأسبوع، السجلات، غياباتي, and التعويض for a coordinator, on `templates/schedule/week.html`, the pages of `web/teacher/attendance/` and `web/office/attendance/cover.rs`; «مجموعاتي» with «ملاحظاتي» in `web/teacher/groups.rs` and `templates/behaviour/feed.html` (FR-007)
- [x] T034 [US4] The guardian's and student's «الحضور» entry on computers. For a guardian it opens the selected child, with the child switcher where it is today
- [x] T035 [US4] «بياناتي» in the menu under the person (`context_switcher` in `templates/components/navigation.html`, `Switcher` in `page.rs`): `me` for a teacher, `profile` for a student (FR-006)
- [x] T036 [US4] The teacher's home still opens a due register in one click (`web/home.rs`, checked in `tests/e2e/attendance-register.spec.ts`)

**Checkpoint**: every role has its new menu on computers.

## Phase 6: User Story 5 · Nobody gets lost on the first day, on computers (P2)

**Goal**: old addresses, old names and a short note.

**Independent test**: open every address of T001 as each role; dismiss the note and reload; search the old names.

- [x] T037 [P] [US5] Tests in `tests/access/tests/spotlight.rs`: each old name of FR-009 and FR-023 offers its new page; no result answers 403; the JSON search without `places=1` returns only page ids of the T001 fixture, each for the page it had
- [x] T038 [US5] Search pages from the tabs and administration rows of `nav.rs` in `crates/app/src/spotlight.rs`, with the old names in the existing `spotlight-alias-page-{id}` of the three catalogs, and new page ids in the JSON answer only with `places=1`, added to `specs/044-spotlight/contracts/openapi.yaml` (FR-023, research R8)
- [x] T039 [US5] The note on Home: a hidden block in `templates/homes/{director,teacher,guardian}.html` and the finance and student homes, shown and dismissed by `static/js/ui.js` with the key of data-model.md "On the device", until a fixed date set in this change; below the urgent items; for guardians and students from 600 px only, and for the other roles below 600 px only from Phase 7 (FR-022, research R9)
- [x] T040 [US5] Texts that name an old entry: `return-*`, `extra-draft-banner`, `demo-try-*`, empty states and the quick tasks of `web/home.rs`, found by searching the three catalogs for each old name of `contracts/navigation.md` (FR-024)

- [ ] T041 [US5] Before pull request 3 merges, an Arabic-speaking school user reviews every new name, hint and note, recorded in `specs/049-simpler-navigation/checklists/arabic-review.md` (constitution I)

**Checkpoint**: quickstart "By hand", computer rows. T002 and T041 are done. Pull request 3.

## Phase 7: User Story 3 · The phone shows the same map (P1), with the phone parts of Stories 4 and 5

**Goal**: phone web, Android and iPhone switch together.

**Independent test**: the demo director's bar and «المدرسة» on Android, iPhone and a 390-wide browser list the same entries under the web's names.

### Shared fixture

- [ ] T042 [US3] `tools/tokens/src/parity.rs`: compare entries, tabs, administration rows and bars of `nav.rs` with the Android and iPhone tables, with the six web-only exceptions of research R10 by name, and unit tests with a wrong order, a missing tab and an unknown page (FR-020)

### Phone web

- [ ] T043 [US3] `phone_bar` and the School list from `ENTRIES` in `crates/app/src/nav.rs`; `templates/school/hub.html` and `web/school_hub.rs` as a flat list with a line per entry, without favourites, sections or filter; delete `static/js/school.js`; `…/school` answers 200 for the office, 303 to the home for a teacher and a finance officer and 403 for the others, tested in `crates/app/tests/navigation_us1.rs`; counts of the bar and the list come from T027; the place tabs replace `Shell::message_tabs` (FR-017, FR-018)
- [ ] T044 [US3] The bell in the greeting of the office home at phone widths in `templates/homes/director.html` and `static/css/components/home.css`, replacing the notifications row (FR-019)
- [ ] T045 [US3] Delete `DEFS`, `Section`, `SCHOOL`, `favourite_ids`, `message_segments` and the fold from `nav.rs`, and their words from the catalogs. Update `tests/e2e/school-page.spec.ts` and `tests/e2e/notification-center.spec.ts`

### Android

- [ ] T046 [P] [US3] `RoleLayout.kt` and `SchoolSections.kt` in `android/app/src/main/java/com/manbitna/app/home/` as the contract's tables, with `LayoutTableTest.kt`, `SchoolSectionsTest.kt` and `OfficeNavigationTest.kt`; `drawerOwner` marks the right tab; the tablet side sheet shows the same flat entries (FR-004, FR-017, FR-018)
- [ ] T047 [US3] `PlaceTabs.kt` with `MbTabs`, shown on the pages of an entry in `SchoolWorkScreens.kt`, `RoleShell.kt` and `MessagesSegments.kt`; one row only, the selected tab scrolled into view (FR-014)
- [ ] T048 [US3] `SchoolHubScreen.kt` as the flat list, and `AdminScreen.kt` with the new `SchoolPage.Admin` in `SchoolNavigation.kt`; `calendar/CalendarScreens.kt` opens one section at a time (FR-008, FR-018)
- [ ] T049 [US3] A choice of one day on «الحصص» in `schedule/TodayList.kt`, with the date the API already takes (FR-009, research R3)
- [ ] T050 [US3] Counts from `getMenuCounts` in `api/OfficeApi.kt`, shown on the bar, the School list and the tabs; the bell in the greeting of `OfficeHome.kt`; the notifications row goes (FR-015, FR-019)
- [ ] T051 [US4] The teacher's bar with «جدولي» (الأسبوع، السجلات، غياباتي، التعويض for a coordinator) and «مجموعاتي»; the finance officer's four entries; a saved School root falls back to Home; «بياناتي» under the picture (FR-002, FR-006, FR-017)
- [ ] T052 [US5] The note on Home for the office, teachers and the finance officer, never for guardians and students; search sends `places=1` and opens the new page ids, unknown ids still falling back as today; notifications and deep links open the same record, checked in `SchoolBackWalkTest.kt` (FR-021, FR-022, FR-023)

### iPhone

- [ ] T053 [P] [US3] `ios/Manbitna/Navigation/{RoleLayout,NavSections,SchoolNavigation}.swift` as T046, with `LayoutTableTests.swift`, `SchoolSectionsTests.swift` and `SchoolNavigationTests.swift` in `ios/ManbitnaTests/Navigation/`
- [ ] T054 [US3] `ios/Manbitna/Home/PlaceTabs.swift` with `MbTabs`, used by `Home/{RoleShell,MessagesHubView,SchoolPageRouter}.swift`, as T047
- [ ] T055 [US3] `Home/SchoolHubView.swift` as the flat list, a new `Pages/Admin/AdminHomeView.swift`, and the calendar one section at a time, as T048
- [ ] T056 [US3] The day choice in `Pages/OfficeAttendance/OfficeTodayView.swift`, as T049
- [ ] T057 [US3] Counts and the bell in `Home/RoleShell.swift` and `Pages/OfficeHome/OfficeHomeView.swift`, as T050
- [ ] T058 [US4] The teacher's and finance officer's bars and «بياناتي», as T051
- [ ] T059 [US5] The note, the search ids and the deep links, as T052

### Check

- [ ] T060 [US3] `cargo run -p tokens -- parity` passes, and the phone rows of quickstart "By hand" are done by an Arabic-speaking school user, who also reviews the words that are new on the phones, on Android, iPhone and a 390-wide browser, with a long name, 200% text and dark mode ; each page of the contract opens in at most three taps for each role (SC-002, SC-005, `DESIGN.md` "Phone screens")

**Checkpoint**: one table, three clients. Pull request 4.

## Phase 8: Polish and close

- [ ] T061 [P] Measure `menu/counts` (CPU, round trips) and the time to usable of «اليوم» on staging against before, run `cargo run -p tokens -- budget`, and write the figures in `specs/049-simpler-navigation/quickstart.md` (SC-006)
- [ ] T062 [P] `DESIGN.md` "Navigation" section, and an "Amended by 049" note beside each requirement of the spec's amendment table in specs 012, 018, 027, 033, 040, 041 and 047, and in `specs/033-mobile-school-hub/contracts/layouts.md`
- [ ] T063 The moderated test with 10 school staff, recorded in `specs/049-simpler-navigation/checklists/usability.md` (SC-004), and the founding school's answer a month after release (SC-007)
- [ ] T064 Remove the note on Home from the three clients 30 days after release, and set the status in `specs/README.md`

## Dependencies

```text
Phase 1 → Phase 2 → Phase 3 (US2) → Phase 4 (US1) → Phase 5 (US4 web) → Phase 6 (US5 web) → Phase 7 (US3 + phones) → Phase 8
```

- Phase 3 needs the table of T005 only, so it can start beside T007 to T015.
- T021 needs T010. T029 needs T027. T043 and T045 need T042, and T045 waits for every reader of the old tables.
- Phases 5 and 6 can run beside each other after T028.
- In Phase 7 the Android and iPhone tasks run beside each other after T042.
- T002 and T041 block the merge of pull request 3, not its work.
- T060 blocks the merge of pull request 4.

## Parallel examples

- **Phase 2**: T012 and T013 beside T007, once T006 is done.
- **Phase 4**: T023 and T024 together; T031 beside T025 to T027.
- **Phase 7**: T043 to T045 (phone web), T046 to T052 (Android) and T053 to T059 (iPhone) as three lines of work.

## Implementation strategy

The smallest release that answers the complaint is pull requests 1 to 3: the short menu on computers. Pull requests 1 and 2 already help on their own, since late registers get a tab and setup gets a page. Pull request 4 should follow soon after 3, because until then computers and phones differ. If it is late, hold 3.
