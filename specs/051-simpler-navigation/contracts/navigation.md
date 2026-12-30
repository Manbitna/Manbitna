# Contract · entries, tabs and rows

The fixture that `nav.rs`, `LayoutTableTest.kt` and `LayoutTableTests.swift` test against, and that `tokens parity` compares. Paths are under `/s/{slug}/{role}/`. Phone pages are `SchoolPage` names; «web only» rows are the parity exceptions (research R10).

Ids are stable. A page that has an id today keeps it, because installed apps open search results by these ids: `staff` stays the teachers and `employees` everyone else. New ids are `closures`, `presence`, `tuition-reconciliation`, `tuition-schedules`, `years`, `programmes`, `rooms`, `tuition-settings`, `inbox-settings` and the entry `admin`. No id is ever given to another page.

## Office

| Entry | Tab | Web path (also owns) | Phone page |
|---|---|---|---|
| home | | `` | Home |
| notification-center | | `notifications` | NotificationCenter (bell on Home) |
| today | today | `office/today` (`office/sessions`, `office/extra-sessions`, `office/scan`, `sessions`, `attendance`) | Today, ExtraSessions |
| | late-registers | `registers/outstanding` (`registers`) | Outstanding |
| | absent | `attendance/absent` | AbsentPupils |
| | cover | `cover`, `absences` | CoverDesk, OfficeAbsences |
| | release | `registers/release` | ReleaseQueue |
| week | timetable | `office/timetables` | Week |
| | activities | `office/activities` | Activities |
| | closures | `office/calendar?tab=exceptions` | Calendar (closures) |
| | changes | `office/timetables/versions` (`office/changes`, `office/publications`) | Timetables, Changes; the publication log is web only |
| students | students | `students` (`office/students`, `office/enrolments`) | Students |
| | guardians | `guardians` | Guardians |
| | behaviour-notes | `behaviour-notes`, director | BehaviourNotes |
| | presence | `presence` | web only |
| groups | | `office/groups` | Groups |
| staff (المعلّمون) | | `office/staff` | Staff |
| paper (المتابعة الورقية, 061 FR-004: schools with a teacher on paper) | sheets | `office/sheets` | Paper |
| employees (الموظفون) | | `admin/employees` | Employees |
| messages | inbox | `inbox` | Inbox |
| | conversations | `conversations`, with the school's opt-in | Conversations |
| | suggestions | `suggestions`, with the box | Suggestions |
| tuition | tuition | `finance/tuition` | Tuition |
| | tuition-reconciliation | `finance/tuition/reconciliation` | web only |
| | tuition-schedules | `finance/tuition/schedules` | web only |
| admin | | `admin` | Admin (new) |

The list of timetable versions moves from under the week in `office/timetables` to its own address, `office/timetables/versions`, which links to the drafts to publish (research R7). On the phones «النسخ والمسوّدات» opens Timetables, with Changes as its second view, and «الأسبوع» opens Week.

## Administration rows

| Group | Row | Web path | Phone page |
|---|---|---|---|
| school | settings | `admin/settings` | Settings |
| | campuses | `admin/campuses` | Campuses |
| | inventory | `office/inventory` | Inventory |
| year | years, programmes, rooms | `office/calendar?tab=years`, `programmes`, `rooms` (`office/rooms`) | Calendar |
| accounts | people | `admin/people` | PeopleAdmin |
| | grants | `admin/grants` | Grants |
| | support | `admin/support` | Support |
| | audit | `admin/audit` | Audit |
| rules | attendance-settings | `admin/attendance-settings` (`admin/settings/extra-session-types`) | AttendanceSettings, ExtraSessionTypes |
| | progress-settings | `office/progress-settings` | web only |
| | tuition-settings | `admin/settings/tuition` | web only |
| | inbox-settings | `inbox/settings` | inbox settings page |

## Other roles

| Role | Entries and tabs |
|---|---|
| teacher | home · week: my-week `schedule`, registers `registers` (`sessions`), my-absences `absences`, cover `cover` (coordinator only) · groups: my-groups `groups` (`students`), my-behaviour-notes `behaviour-notes` · messages |
| finance_officer | home · tuition (as the office) · students `students` · messages |
| guardian | home · attendance `child/{id}/attendance` · week `schedule` · messages |
| student | home · attendance `students/{id}/attendance` · week `schedule` · messages |

Under the person: `me` (teacher), `profile` (student), `/account`, the switcher, sign-out.

## Phone bars

| Role | Bar |
|---|---|
| director, administrator | home, today, scan?, messages, school |
| teacher | home, week, scan?, groups, messages |
| finance_officer | home, tuition?, students?, messages |
| guardian, student, anything else | home, attendance, week, messages |

`?` only when the person may open it. School list, office only: search, then week, students, groups, staff, paper, employees, tuition, then admin.

## Kept answers

- Every web path above, and every path a page of 033 to 048 has, answers as before.
- `…/school`: 200 for the office, 303 to the home for a teacher or a finance officer, 403 for the others.
- `…/admin`: 200 when a row is allowed, else 403.
- The JSON search answers only page ids that existed before this feature, unless the client sends `places=1`. The apps of this feature send it (research R8).
