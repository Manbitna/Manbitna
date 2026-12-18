# Contract · layouts, sections, Messages segments

The fixture both platforms test against (`android/.../home/LayoutTableTest.kt`, `ios/ManbitnaTests/Navigation/LayoutTableTests.swift` read the same expectations; the page names are the `SchoolPage` names).

## Layouts

| Role | Kind | Bar | Favourites |
|---|---|---|---|
| director, administrator | Hub | Home, Week, Scan?, Messages, School | Students, Outstanding, Tuition?, Messages |
| teacher | Hub | Home, Registers, Scan?, Messages, School | none |
| finance_officer | Hub | Home, Messages, School | Tuition, Students, Search |
| guardian, student | Simple | Home, FamilyAttendance, FamilyWeek, Messages | none |
| anything else | Simple | as guardian | none |

`?` = only if `SchoolAccess.allows`. Tuition is only a favourite with the tuition grant.

## Sections (order on the School tab)

1. community: Students, Guardians, Groups, Staff, OwnStaff, Inventory
2. planning: Week, Timetables, Calendar, Changes, CoverDesk, OfficeAbsences, MyAbsences, ReportMyAbsence
3. attendance: Today, Outstanding, AbsentPupils, ReleaseQueue, Registers, Scan, AttendanceSettings
4. learning: (empty on phones until 029 lands)
5. finance: Tuition
6. administration: PeopleAdmin, Employees, Settings, Campuses, Grants, Audit, Support

Within a section keep the order above; drop pages `allows` refuses; drop an empty section. Bar pages (Week, Registers, Scan) stay in their section too, so the School tab still lists them.

## Messages segments

| Segment | Page | Shown when |
|---|---|---|
| الإعلانات | Inbox | `allows(Inbox)` |
| المحادثات | Conversations | `allows(Conversations)` and the school enabled chat |
| الاقتراحات | Suggestions | `allows(Suggestions)` and `suggestionBox` |

One segment: no segment row. The row is shown on the Inbox, Conversations and Suggestions pages; Inbox is the Messages tab.

## Strings

New Fluent and Android/iOS string keys: `nav-school`, `nav-section-planning`, `nav-section-attendance`, `nav-section-learning`, `nav-section-finance`, `school-favourites`, `messages-segment-announcements`, `messages-segment-chats`, `messages-segment-suggestions`. Existing: `nav-section-community`, `nav-section-admin`, `nav-messages`, `more-*` keys are reused or retired with the More screen.
