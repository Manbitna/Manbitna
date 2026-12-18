# Research · 033 mobile school hub

Read on 2026-12-17 from `android/app/src/main/java/com/manbitna/app/home/` (`SchoolNavigation.kt`, `OfficeNavigation.kt`, `RoleShell.kt`, `MoreScreen.kt`, `OfficeHome.kt`) and `ios/Manbitna/{Navigation,Home}/` (`NavSections.swift`, `RoleShell.swift`, `MoreView.swift`).

## R1 · No server change

Decision: client only. Rooms already carry `unreadCount` and `muted` ([031 openapi](../031-school-conversations/contracts/openapi.yaml)), the inbox already returns `unreadCount`, and `SchoolAccess.allows` already gates every page. Alternatives: a server-side combined unread endpoint (rejected: FR-014, and two cheap reads fit the client).

## R2 · What exists today, and what changes

| Today (Android, iOS the same unless noted) | After 033 |
|---|---|
| Office bar: Home, Week, Scan, Messages, **More** (`officeTabs`; `DRAWER_ROLES` = director, administrator, finance_officer) | Same bar, last slot becomes **المدرسة** |
| `MoreScreen`: people search, a service filter, three task groups (today, community, admin) as flat lists | Six domain sections that expand in place, favourites row, one search |
| Teacher bar: Home, Registers, Scan, Messages (+ Conversations and Suggestions tabs when room) | Teacher bar gains المدرسة; Messages absorbs Conversations and Suggestions |
| Guardian and student bar: Home, Attendance, Week, Messages (+ Conversations, Suggestions) | Same four; Messages absorbs the other two; no School tab |
| Messages = `Inbox` page; `Conversations` and `Suggestions` are separate pages and, for non-office roles, extra tabs | `Inbox` stays the Messages tab and gains a segment row shared with `Conversations` and `Suggestions` |
| Badge = inbox unread only | Inbox unread + unread of unmuted rooms; never suggestions |
| iOS: Suggestions is reached from Messages and More, not the bar; Android drawer lists it | Segment of Messages on both |

Decision: reuse `SchoolPage`, `SchoolRoute`, `SchoolAccess.allows`, `SchoolNavigation.jump/push` and `drawerOwner` unchanged. New code is a layout table, a section table, a `MessagesHub` page, and re-pointed bars. The only new `SchoolPage` is `School` (replaces `More`). The Android tablet side sheet (`OfficeDrawerSheet`, shown at 840 dp and wider) stays, built from the same section table.

## R3 · Page-to-section audit

Every `SchoolPage` a person can reach today is placed once. Pages that are never entered from a list (records and forms) stay with their owner via `drawerOwner`.

| Section (Fluent key) | Pages |
|---|---|
| community `nav-section-community` | Students, Guardians, Groups, Staff, OwnStaff, Inventory |
| planning `nav-section-planning` (new key) | Week, Timetables, Calendar, Changes, CoverDesk, OfficeAbsences, MyAbsences, ReportMyAbsence |
| attendance `nav-section-attendance` (new key) | Today, Outstanding, AbsentPupils, ReleaseQueue, Registers, Scan, AttendanceSettings |
| learning `nav-section-learning` (new key) | none on phones yet (029 is web first); the section is hidden while empty and appears with its pages |
| finance `nav-section-finance` (new key) | Tuition |
| administration `nav-section-admin` | PeopleAdmin, Employees, Settings, Campuses, Grants, Audit, Support |
| Outside the sections | Home, Account (foot of the School tab), Search (top of the School tab), DemoMailbox (inside Account), Messages hub and its three pages, family pages (Statement, FamilyAttendance, FamilyWeek, FamilyProfiles, ChildProfile, OwnStudentProfile) which live on Home |

Gaps found against the spec: the spec had no administration section (added; it holds today's `nav-section-admin` pages), and `Inventory`, `OfficeAbsences`, `CoverDesk` and `Employees` were unplaced (placed above). A test enforces that every page `moreSections`/`NavSections.directory` offers today is placed in exactly one section or listed as an exception.

## R4 · Layout table (FR-019), real roles

| Role | Layout | Bar (right to left) | Favourites |
|---|---|---|---|
| director, administrator | Hub | Home, Week, Scan*, Messages, School | Students, Outstanding, Tuition*, Messages |
| teacher | Hub | Home, Registers, Scan*, Messages, School | none |
| finance_officer | Hub | Home, Messages, School (Week and Scan are not allowed) | Tuition, Students, Search |
| guardian, student | Simple | Home, Attendance, Week, Messages | none |
| operator and unknown | Simple | as guardian, pages gated by `allows` | none |

\* only when `SchoolAccess` allows it. Decision: finance_officer stays Hub (code today gives it the drawer, More, students and search), which departs from the earlier sketch that treated the accountant as Simple; 028 FR-002 forbids dropping an authorised destination.

## R5 · Messages hub

Decision (amended during implementation): no new page. The existing `Inbox` page is the Messages hub (the bar, badge, notification links and `restore` already key on it), and a segment row is shown on `Inbox`, `Conversations` and `Suggestions`; segments switch with `navigator.top`. Original idea, rejected: a `Messages` root page with a segment row built from `SchoolAccess`: الإعلانات (`Inbox`, always), المحادثات (`Conversations`, when `allows` and the school has enabled chat), الاقتراحات (`Suggestions`, when `suggestionBox`). One segment hides the segment row. Each segment reuses its current screen unchanged. Alternatives: three separate tabs (rejected: the bar is full), one merged feed (rejected: FR-017, announcements and chat keep separate rules).

Badge: `inbox.unreadCount + sum(unreadCount of rooms where !muted)`, recomputed on each page change like the current inbox count, from the same two reads the segments make. Suggestions are never counted or searched (030 FR-007).

## R6 · Deep links and notifications

Links keep opening `Inbox`, `Conversations`, `ConversationDetail` and `Suggestions` as today. Because the segment row sits on those pages, no re-routing is needed; one test per link kind confirms the segment row shows.

## R7 · State

Expanded sections, favourites row and search text are UI state, saved with the existing `SchoolNavigation.save/restore` scope (cleared on role, school or session change, as drafts are). No new storage.

## R8 · Parity

`cargo run -p tokens -- parity` compares school pages and components. The School tab, Messages hub and section list ship on both platforms with the same Fluent keys; the layout and section tables are mirrored 1:1 and compared by a shared fixture (`contracts/layouts.md`).
