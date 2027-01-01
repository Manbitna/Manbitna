# Feature Specification: Timetables where you look for them

**Feature Branch**: `019-timetable-access`

**Created**: 2026-12-09

**Status**: Ready for implementation

**Input**: Finding the timetable of a class, a teacher or a student does not feel natural today.
Make every timetable easy to reach for teachers, parents and students, and for the director and
office.

## Context

Today, in the web app:

- A teacher has their own week ("جدولي") and the week of each group they teach.
- A student has their own week in the navigation. A guardian reaches each child's week from the family home only.
- The office and the director have no week for one group, one teacher, one student or one room.
  The "timetable" item opens the page used to prepare and publish timetables, which answers "what
  am I publishing", not "when does this group meet". The sessions list is a filtered list, not a
  week. Group, staff, student and room pages show no week.

This feature makes the week of a subject reachable from that subject's own page. It changes where
timetables are found and who can open them, not how they are drawn: every week uses 013's
seven-day table (one-day view with a day switcher on phones), and publishing rules stay as in 003.

**Depends on**: 003 (timetable data and publishing), 004 (cover sessions), 013 (week table),
017 (iPhone parity), 018 (teacher and employee profiles, profile links; merged in 5520791c).

## Clarifications

### Session 2026-12-09

- Q: Where does the office find the timetable of a group, a teacher, a student or a room? → A: On
  that subject's own page (group, teacher, student, room), not through a separate picker.
- Q: Which weeks may a teacher open besides their own? → A: The groups they teach and the pupils of
  those groups. No colleague's or room's week.
- Q: What does the office see while a new timetable is being prepared? → A: The published
  timetable by default, with a switch to show the open draft for the same subject. Teachers,
  students and guardians only ever see published timetables.
- Q: What changes for families? → A: A guardian with several children switches child inside the
  timetable page.
- Q (planning): Which draft does the office switch to when several are open? → A: Any open draft:
  the regular draft and any special period drafts are listed by name (FR-013).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The office sees a group's, a teacher's, a student's or a room's week from its page (Priority: P1)

The director or an office user opens a group, a teacher, a student or a room the way they already
do (directory, roster, search, profile link). That page has a "Timetable" section or tab showing
the subject's week as a table. From any session in that week they can jump to the other subjects
it involves: its group, its teacher, its room.

**Why this priority**: The office answers "when does this class meet", "where is this teacher on
Tuesday" and "is room 3 free" all day. Today none of these has a direct answer.

**Independent Test**: In the demo, as the director, open a group, a teacher, a student and a room
from their usual lists; each shows its week in one selection. From a session in the group's week,
open its teacher's week, then its room's week.

**Acceptance Scenarios**:

1. **Given** a published timetable, **When** the director opens a group's page and its timetable,
   **Then** the week shows only that group's sessions, with teacher and room on each.
2. **Given** a teacher who also covers a session this week (004), **When** the office opens the
   teacher's timetable, **Then** the cover session appears, marked as cover.
3. **Given** a student in two groups, **When** the office opens the student's timetable, **Then**
   both groups' sessions appear, and a time overlap between them is visibly marked.
4. **Given** a room, **When** the office opens its timetable, **Then** the week shows every session
   held there, by group and teacher, and free time is visible as empty cells.
5. **Given** a session in any of these weeks, **When** the office selects its group, teacher or room
   name, **Then** that subject's timetable opens for the same week.
6. **Given** a one-off change published for one date (003 US5), **When** the office views that week,
   **Then** the changed or cancelled occurrence is marked; other weeks show the usual slot.

---

### User Story 2 - The office checks a draft against what is in force (Priority: P2)

While a new timetable is being prepared, the office opens a subject's timetable and switches
between "in force" and "draft" to see how that group, teacher, student or room will be affected.

**Why this priority**: Preparing a timetable is a few times a year, but each time the office needs
to check people one by one before publishing.

**Independent Test**: Open a draft that moves a group to another day. On the group's page, switch
between in force and draft and see the session move. Sign in as the group's teacher and a guardian
and check they still see the in-force week.

**Acceptance Scenarios**:

1. **Given** no open draft, **When** the office opens a subject's timetable, **Then** no switch is
   shown.
2. **Given** an open draft, **When** the office switches to draft, **Then** the week shows the
   draft's slots for that subject, labelled as a draft with its name and planned start date.
3. **Given** an open draft, **When** a teacher, student or guardian opens a timetable, **Then** they
   see only the published version and no trace of the draft.

---

### User Story 3 - A teacher finds their own, their groups' and their pupils' weeks (Priority: P2)

A teacher opens "جدولي" for their week. From a session, they open that group's week. From a
group's roster, they open a pupil's week, to see when the pupil is elsewhere.

**Why this priority**: Teachers already have their own week; reaching a pupil's week is new and
answers "where is this pupil on Thursday".

**Independent Test**: As a teacher, open a group from a session in "جدولي", then a pupil from its
roster, and see the pupil's week. Try a pupil of another group (refused).

**Acceptance Scenarios**:

1. **Given** a teacher's session, **When** they select its group, **Then** the group's week opens.
2. **Given** a pupil of a group the teacher currently teaches, **When** they open the pupil's
   timetable, **Then** they see the pupil's full published week, including sessions of other
   groups and their teachers.
3. **Given** a pupil of no group the teacher teaches, a colleague or a room, **When** the teacher
   tries to open its timetable (link, address or search), **Then** access is refused and no
   details are shown.

---

### User Story 4 - Guardians and students reach the timetable in one step (Priority: P2)

A student opens their timetable from the navigation. A guardian opens "Timetable" and sees one
child's week, with a switcher to the other children they are authorised for.

**Why this priority**: Families look at the timetable often; going back to the home to change
child is the friction they hit most.

**Independent Test**: As a guardian of two children in the demo, open the timetable, switch child,
and verify each week. Remove one guardian link and verify that child disappears from the switcher.

**Acceptance Scenarios**:

1. **Given** a guardian of two children, **When** they open the timetable, **Then** the first child's
   week shows and a switcher names both children; switching keeps the same week.
2. **Given** a guardian of one child, **When** they open the timetable, **Then** no switcher is shown.
3. **Given** a guardian link ended today, **When** the guardian opens the timetable, **Then** that
   child is no longer offered and their old address is refused.

### Edge Cases

- A subject with no published session this week: the week shows empty with a short explanation
  (no timetable in force, holiday, or no session for this subject).
- An archived group, an ended teacher or a former pupil: the office still sees past weeks; the
  current week says the subject is no longer active.
- A room whose sessions are at another campus with the same name: rooms stay distinct per campus.
- A temporary timetable for a date range (Ramadan, exams): each week shows the timetable governing
  each day, as 013 does.
- A teacher who stops teaching a group: from that day they can no longer open its pupils' weeks.
- A person with several roles (teacher and guardian): each role sees what that role allows.

## Requirements *(mandatory)*

### Functional Requirements

**Where timetables are found**

- **FR-001**: The group, teacher (staff), student and room pages available to the office and
  director MUST each offer that subject's timetable, reachable in one selection from the page.
- **FR-002**: Every session shown in a timetable MUST let a viewer who may open it reach the
  timetable of its group, its teacher and its room for the same week. Names the viewer may not open
  MUST NOT be links.
- **FR-003**: Rooms MUST have a page reachable from the office's room list and from any room name
  the office sees in a timetable.
- **FR-004**: The office "timetable" navigation item MUST keep leading to preparing and publishing
  timetables; this feature does not move that page.
  *Amended 2026-12-31 by 066: «الجدول» opens the week that can be changed; preparing a timetable starts there (066 FR-001).*
- **FR-005**: Guardians and students MUST have a timetable item in their navigation. A guardian with
  several authorised children MUST be able to switch child from within the timetable, keeping the
  same week.

**What each timetable shows**

- **FR-006**: A group's timetable shows its sessions. A teacher's shows sessions they teach,
  including cover sessions (004) marked as cover. A student's shows the sessions of all groups they
  belong to on each date, marking time overlaps. A room's shows every session held in it.
- **FR-007**: Every timetable MUST use 013's week table, move between weeks, mark one-off changes
  and cancellations (003 US5), and show times in the school timezone.
  *Amended 2027-01-01 (Amended by 067): Group, teacher, room, and student timetables use the unified proportional scale
  calendar (`week_axis`) with the compact segmented week selector and whole-week overview plus on-demand day focus.
  Published office group, teacher, and room views enable direct 066 lesson editing, drag and drop, and pre-filled
  lesson creation; teacher unavailable hours are hatched on the office teacher view (067 FR-014 to FR-018, FR-022).*
- **FR-008**: Each session MUST show its group, teacher and room, except where the subject already
  is that one (a group's timetable does not repeat the group on every session).

**Who may open what** (re-checked at every read, within one school)

- **FR-009**: Director and office roles MAY open the timetable of any group, teacher, student or
  room of their school.
- **FR-010**: A teacher MAY open their own timetable, the timetable of each group they currently
  teach, and the timetable of each pupil currently in one of those groups. Nothing else. A cover
  session appears in the covering teacher's own timetable but grants no access to the covered
  group's or its pupils' weeks.
- **FR-011**: A student MAY open only their own timetable. A guardian MAY open only the timetables
  of children they are currently authorised for.
- **FR-012**: A refused timetable MUST reveal nothing about the subject, including whether it exists:
  a subject outside the viewer's reach and a subject that does not exist get the same answer.

**Drafts**

- **FR-013**: Director and office roles MUST see the published timetable by default and, while one
  or more drafts are open (the regular draft and any special period drafts), MAY switch any
  subject's timetable to one of them. The draft view MUST be labelled with the draft's name and
  planned start, and shows each day as it would be once that draft is published.
  *Amended 2027-01-01 (Amended by 067): When one or more drafts exist, the version picker sits inside the toolbar
  dropdown slot where the global timetable places its subject picker. Version pills are not shown above the calendar
  panel, and the dropdown is omitted when no draft exists or for non-office viewers (067 FR-015).*
- **FR-014**: Teachers, students and guardians MUST only ever see published timetables (003 US4 #3).

**Platforms**

- **FR-015**: Every timetable in FR-001 to FR-014 MUST be available on the web, Android and iPhone
  with the same access rules (017 FR-003).
- **FR-016**: All new text MUST be translated, Arabic first and right to left by default.
- **FR-017**: The demo school MUST let every story above be tried: at least one room shared by two
  groups, one student in two groups, one teacher covering a session, one guardian with two children
  and one open draft.

### Key Entities

- **Subject**: a group, a teacher, a student or a room whose week is shown. No new data; timetables
  are read from existing published and draft timetables, sessions, changes, groups, enrolments,
  teaching assignments and rooms.
- **Viewer's reach**: the set of subjects a signed-in role may open, derived from current
  relationships (teaching assignments, enrolments, guardian links) and office roles.

## Success Criteria *(mandatory)*

- **SC-001**: From the page of any group, teacher, student or room, the director reaches its week in
  one selection, on web, Android and iPhone.
- **SC-002**: From any session in a timetable, the office reaches the group's, teacher's or room's
  week in one selection.
- **SC-003**: In a hallway test, a first-time office user answers "when does group X meet", "where is
  teacher Y on Tuesday at 10:00" and "is room Z free on Wednesday morning" in under 30 seconds each.
- **SC-004**: A guardian with two children changes child in one selection without leaving the
  timetable.
- **SC-005**: For every role, opening a subject outside its reach returns nothing about that subject
  (checked by the access tests for each role and subject kind, including a second school).
- **SC-006**: No teacher, student or guardian view ever shows a draft slot.

## Assumptions

- The office's sessions list, the preparation and publishing page, and the publications log stay as
  they are.
- Teachers' access to group and pupil timetables follows their teaching assignments as of today,
  whatever week they view; past teaching does not grant access, and cover never does.
- Printing a timetable is out of scope; it can be added later on the model of 018's printed
  directories.
- Global search keeps opening a subject's page; the timetable is one selection away from there.
