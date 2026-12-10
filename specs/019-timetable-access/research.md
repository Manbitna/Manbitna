# Research: Timetables where you look for them

**Feature**: [spec.md](spec.md) · **Plan**: [plan.md](plan.md) · **Date**: 2026-12-09

Each section gives the decision, why, and what else was considered. File references are to the
code as of `main` at 5520791c, which includes 018.

## R1. Published weeks read existing session queries

**Decision**: Read published weeks from the materialised `sessions` through the reads that already
exist in `crates/db/src/timetable/reads.rs`:

| Subject | Read |
|---|---|
| Group | `office_sessions(.., Filter { group_id })` |
| Teacher (staff) | `office_sessions(.., Filter { teacher_id })` (teacher of record, so cover is included and marked by `SessionView.cover`) |
| Room | `office_sessions(.., Filter { room_id })` |
| Student | `family_week(.., Reach::Office \| Reach::Teacher \| Reach::Guardian \| Reach::Student, ..)` |
| Own week (teacher) | `teacher_sessions` (unchanged) |

`family_week` gains `Reach::Teacher`: its `reach` CTE adds the same condition as
`relationships::teacher::reaches_student` (staff stint, teaching assignment and enrolment all
covering `today`, student `enrolled`). The read stays one query and answers `None` when the reach
fails, as it already does for guardians and students.

Every subject week drops `is_holiday()` rows from the cells and shows holidays and closures as day
shading from the calendar read (R3), the way the teacher and family pages already do.
`office_sessions` keeps returning them for the office's sessions list.

**Why**: These reads already carry the changed marks, cover, status and the usual values, and they
respect row-level security. A week is at most ~60 rows, well under the existing `LIMIT 500`.

**Alternatives**: One new generic `subject_sessions` query. It would duplicate `COLUMNS`/`FROM` and
the reach logic for no gain.

## R2. Access: one new action, one widened, existing relationship checks

**Decision** (`crates/domain/src/policy.rs`):

- New `Action::ViewGroupSchedule` on `Resource::Group`: director and administrator allowed;
  teacher deferred to `RelationshipCheck::TeacherReachesGroup`; others denied.
- `Action::ViewChildSchedule` on `Resource::Student` gains a teacher arm deferred to
  `RelationshipCheck::TeacherReachesStudent`. The action has no caller outside `policy.rs` today
  (checked with grep), so widening it changes no existing page.
- Teacher (staff) and room weeks use the existing `Action::ViewSchedule` (office only).
- A teacher's own week stays on `Action::ViewOwnSchedule`.

The relationship checks run at **today** (`db::timetable::today`), whatever week is viewed: the
reach is "currently teaches", as the spec's Assumptions now say. Cover never grants reach (004's
cover reach is for the covered session's register only).

**Uniform refusal (FR-012)**: On the web, every subject timetable route answers a refused subject
and an unknown subject with the same not-found page (`ProblemCode::NotFound`). `groups::load`
distinguishes `NotFound` and `Forbidden`; the new routes map both to `NotFound`. In the JSON API,
both answer `403 forbidden`, which is what `/students/{id}/sessions` already does for non-office
roles; the new group endpoint follows it.

**Alternatives**: A separate `ViewStudentSchedule` action. Rejected because `ViewChildSchedule`
already means "a student's schedule" and is unused; a second action for the same thing would
drift. Checking reach for the viewed week instead of today: rejected, because it would let a
teacher who left a group still browse its pupils' past weeks, which constitution III forbids.

## R3. Calendar shading must follow the subject

**Problem**: `week_calendar` decides which programmes' holidays and closures shade a day. Its
`office` branch ignores the `group` argument (`$3 = 'office' OR EXISTS (...)`), so the office would
see every programme's partial closure on any group's, teacher's, student's or room's week. The
`Teacher` viewer scopes to the viewer's own groups, and `Family` returns nothing unless the
role is guardian or student, so a teacher viewing a pupil would get wrong or empty shading.

**Decision**: Add `CalendarViewer::Subject(Subject)`, allowed only for office roles and, for group
and student subjects, teachers. `week_calendar` does not check reach itself, so every caller
decides reach first (the policy decision for a group, `family_week` answering `None` for a
student) and answers not found before reading the calendar. The `/calendar/week` endpoint runs
the same policy check as the subject's sessions. Guardians and students keep the existing
`CalendarViewer::Family`.
The `visible` CTE gains one branch per subject:

- group: the group's programme;
- student: the programmes of the student's groups on each day (enrolment covering the day);
- teacher: the programmes of groups the staff member is assigned to on the day, or holds a session
  for (teacher of record);
- room: the programmes of groups with a non-withdrawn session in the room on the day.

School-wide exceptions (`programme_id IS NULL`) shade every subject. The existing viewers are
unchanged.

**Alternatives**: Filter exceptions in Rust after an office-wide read. Rejected: the programme
membership per day is a join the query already does well, and it would cost a second read for
students.

## R4. Draft view reuses the editor's `governing` projection

**Decision**: Move the projection that `build_list` in `crates/app/src/web/office/timetable.rs`
does for the current week into a shared function in `crates/app/src/timetable.rs`:

1. Read the versions (`versions::list`) and the slots of every version that governs a day of the
   week (`slots::list_many`), as today.
2. For a draft view, insert the chosen draft into the version rows as if it were published from
   its planned start, then call `governing(rows, date)` for each of the seven days. A special
   period draft (Ramadan, exams) therefore lies over the regular timetable only on its dates, and
   a regular draft replaces the regular timetable from its start.
3. Keep the slots of the governing version for the day's weekday, inside the slot's term, not on a
   holiday that covers its programme (same filter as the editor).
4. Narrow to the subject: `slot.group_id`, `slot.teacher_id`, `slot.room_id`, or for a student the
   groups they are enrolled in on that date.

The page labels the draft with its name and planned start (FR-013). If the draft starts after the
viewed week, the page opens on the draft's first week. The switch lists every open draft (003
allows one regular draft, enforced by `timetables_one_draft_regular`, plus any number of special
drafts), regular first.

Projected draft cells have no session id, status or changes; they render as plain slots with a
"draft" chip on the page header, not on each cell.

**Alternatives**: Ignore dates and lay the draft's weekly slots on any week. Rejected: wrong for
special drafts and for weeks that straddle a planned start.

## R5. Where each timetable lives (web)

**Decision**: A subject's timetable is a sub-page of the subject's page, with a "الجدول" link in the
subject page's header band (013 header actions) and a back link to the subject:

| Subject | Subject page (exists) | Timetable |
|---|---|---|
| Group (office) | `/s/{slug}/{role}/office/groups/{id}` | `…/office/groups/{id}/timetable` |
| Teacher (office) | `/s/{slug}/{role}/office/staff/{id}` | `…/office/staff/{id}/timetable` |
| Student (office, teacher) | `/s/{slug}/{role}/students/{id}` | `…/students/{id}/timetable` |
| Room (office) | rooms tab of `…/office/calendar` | `…/office/rooms/{id}` (new GET; the room page is its timetable) |
| Group (teacher) | `/s/{slug}/teacher/groups/{id}` | same page, now the group's full week |
| Child (guardian) | `/s/{slug}/guardian/child/{id}/schedule` | same, with a child switcher |

`/office/rooms/{id}` already accepts `POST` (rename) in `web/office/calendar.rs`; the room page is
added as `get(room_page)` on that same `.route()`, so no second router registers the path. One
address per room.
Query parameters: `week` (ISO date in the week), `day` (phone day switcher), and `version` (a
draft id, office only; for anyone else it is ignored).

The office "timetable" navigation item keeps opening `office/timetables` (FR-004). Guardians get a
navigation item ("جدول الأبناء", key `nav-children-timetable`) that opens `/guardian/schedule`.
That address is already served by the role-generic `/s/{slug}/{role}/schedule` handler in
`web/teacher/schedule.rs`, which dispatches on the role (teacher, student); it gains a guardian arm
that redirects to the first authorised child's week. A teacher on a pupil's week keeps
"my groups" active in the navigation (the students item is hidden from teachers).

**Alternatives**: A tab inside each subject page (`?tab=timetable`). Rejected: group, staff and
student pages have different layouts and htmx fragments; a sub-page reuses one week template and
gives each timetable a shareable address.

## R6. Teacher group page shows the group, not only the viewer's sessions

**Decision**: `/teacher/groups/{id}` reads the group's sessions (R1, group subject) after
`ViewGroupSchedule`, instead of `teacher_sessions` filtered by group. A cell links to its register
only when the viewer is the session's teacher of record (`SessionView.teacher_id` is one of the
viewer's staff ids, read once per page). The roster names link to `…/teacher/students/{id}/timetable`.

**Why**: A co-taught group showed only the viewer's own sessions, so "the group's week" was wrong;
and linking every cell to a register the teacher cannot open is a dead end.

## R7. Links between subjects inside a week (FR-002)

**Decision**: `crate::schedule::week_grid` takes, instead of one `href` closure, a closure that
returns the cell's primary link (register, session change, or none) and its subject links (group,
teacher, room), each `Option<String>`. The page computes what the viewer may open **once**:

- office: every group, teacher and room;
- teacher: the groups they teach today (one `groups::list` with `taught_by_person`); never teacher
  or room links (rooms live under `office/calendar`, which teachers do not open);
- guardian, student: none.

Names without a link are plain text. Existing callers (`web/family/schedule.rs`,
`web/teacher/schedule.rs`, `web/teacher/groups.rs`) pass their current primary link and the subject
links their viewer is allowed. The template `components/week_grid.html` renders the subject names
as small links under the time; the cell itself stays a link only when it has a primary link.

**Why**: Checking reach per cell would cost one query per session and break the 10 ms CPU and 50
subrequest budget.

## R8. Native apps

**Decision**:

- API (contract in `specs/003-staff-groups-timetable/contracts/openapi.yaml`, copied to
  `ios/ManbitnaAPI/Sources/Scheduling003/openapi.yaml` and regenerated):
  - new `GET /m/{membershipId}/groups/{groupId}/sessions?from&to` (office, teacher with reach);
  - `GET /m/{membershipId}/students/{studentId}/sessions` accepts teachers with reach;
  - office teacher and room weeks use the existing `GET /sessions?teacher_id|room_id`;
  - new `GET /m/{membershipId}/timetables/{timetableId}/projection?from&to&group_id|teacher_id|room_id|student_id`
    (office, `ViewDraftTimetable`): the draft cells of R4;
  - new `GET /m/{membershipId}/calendar/week?from&to&group_id|teacher_id|room_id|student_id`: the
    subject's day shading from R3, with the same access as the subject's sessions. The session
    responses keep their shape (a JSON array), so existing clients are untouched.
- Android (hand-written `SchedulingApi.kt`, `FakeSchedulingApi.kt`): methods for the two new
  endpoints and the teacher path; a `SubjectWeekScreen` reusing `SessionWeekTable` and
  `WeekNavigator`; entries on the group detail, staff detail, student record and room rows; the
  guardian week gets a child switcher.
- iPhone (`ios/Manbitna/Pages/Staff/{Groups,Staff,Calendar}Views.swift`,
  `Pages/Student/StudentRecordPage.swift`, `Pages/Family/FamilyWeekView.swift`): the same screen
  on `UI/Components/WeekTable.swift`, the same entries and switcher. Each of those pages exists
  on iPhone today, so parity adds no new parent page.

**Why**: The office already reads `/sessions` with these filters; adding only what is missing
keeps the contract small.

## R9. Demo data

**Decision**: `tools/seed/src/demo/timetable.rs` adds an open **special period draft** (an exam
week a few weeks after the visit) built from the published timetable, with one group moved to
another day and one room change, so the draft switch shows a difference. A special draft leaves
the single regular-draft slot (`timetables_one_draft_regular`) free for the existing editor and
timetables-page tests (`tests/e2e/timetable/{index,editor}.spec.ts`) and for 010's things to try,
and it exercises R4's layering of a period over the regular timetable. The timetables page then
lists one scheduled period in the demo; 013 US5's demo check is updated to expect it. The demo already has: rooms shared by several groups (28 slots over a few
rooms), students in both a full-time group and the Qur'an circle (`groups.rs`), a cover session
last week (`attendance.rs`), and the guardian persona with two enrolled children
(`personas.rs`). No new table, so the template coverage test needs no new entry; its draft count
assertion, if any, is updated.

## R10. Sequencing

Implementation builds on 018 (school directories), merged on `main` in 5520791c. Both touch
`crates/app/src/web/office/{staff,groups}.rs`, `crates/app/src/nav.rs`, the Android staff screens
and `SchedulingApi.kt`; 019's branch `worktree/019-timetable-access` starts from that commit.
