# Feature Specification: Staff, Groups and Weekly Timetable

**Feature Branch**: `003-staff-groups-timetable`

**Created**: 2026-11-30

**Status**: Draft

**Amended**: 2026-12-20. Extra one-off sessions added by teachers (FR-014, FR-021), with an optional
reason for extra sessions, as specified in 039 (`specs/039-exceptional-session/spec.md`). Input:
`design/mockups/039-exceptional-session/` and 039's clarification session of 2026-12-20.

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "Staff and groups ·
المعلّمون والمجموعات" and "Weekly timetable · الجدول الدراسي", plus the Arabic director brief
("البيانات التي يقوم عليها الجدول"). Founder request: "the list of teachers; the groups, their
schedules etc."

## Clarifications

### Session 2026-11-30

- Q: How does the school change its timetable during Ramadan or exam periods? → A: With a separate timetable for that period. (Founder decision 2026-11-30, question page.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Set up the school year, programmes and rooms (Priority: P1)

The administrator defines the academic year and its terms, teaching days, school holidays and
closures, the programmes the school runs (e.g. full-time classes, Arabic, Qur'an memorisation), and
the rooms. Labels are the school's own words.

**Why this priority**: Groups and timetables cannot exist without terms, teaching days and rooms.

**Independent Test**: Create an academic year with three terms, two holidays, Friday–Saturday
weekend, two programmes and four rooms; verify they are available when creating groups and slots.

**Acceptance Scenarios**:

1. **Given** the school's weekend is Friday and Saturday, **When** the administrator creates
   recurring slots, **Then** weekend days are not offered unless the school marks them as teaching
   days for a programme.
2. **Given** a holiday from 10 to 14 March, **When** the timetable is published, **Then** no
   sessions are scheduled on those days.

---

### User Story 2 - Maintain the staff directory (Priority: P1)

The administrator keeps a directory of teachers and other staff: name, contact details (visible to
authorised staff only), active dates, roles, teaching assignments and weekly availability. Finance
manages compensation privately (feature 007); it is never shown in the directory.

**Why this priority**: Timetables, cover and pay all refer to staff records.

**Independent Test**: Add three teachers with different availability; verify the directory shows
their assignments and availability, and that a teacher without contact permission cannot see
colleagues' phone numbers.

**Acceptance Scenarios**:

1. **Given** a teacher's employment ends on 31 January, **When** the office plans February,
   **Then** the teacher is not offered for new sessions after that date, and past sessions still
   show their name.
2. **Given** a teacher available only Sunday–Tuesday mornings, **When** the office assigns them a
   Wednesday slot, **Then** the system warns that it is outside their availability.
3. **Given** an operator who may add staff and manage invitations, **When** they open Add employee
   (إضافة موظف), enter a new person or select an existing person, and leave the invitation checked (choosing an app access role for an employee),
   **Then** one submission adds the employee and requests the invitation. The account is created
   or linked only through the existing invitation acceptance flow (feature 001).
4. **Given** an operator who may add staff, **When** they choose Add without login, **Then** the
   employee is added without an invitation or a new app role.
5. **Given** an invalid invitation or missing authorization, **When** the operator submits the
   combined action, **Then** neither the employee nor the invitation is added.
6. **Given** the employee and invitation were saved but mail submission failed or cannot be
   confirmed, **Then** the operator sees that the employee was added and can recover using the
   existing invitation's Resend action. Repeating the same Add employee submission does not add
   another employee or send another invitation.

---

### User Story 3 - Create groups and place students in them (Priority: P1)

A group belongs to a programme and an academic year and carries a label the school chooses, such as
"Arabic beginners" or "حلقة المراجعة". The administrator assigns one or more teachers to a group
and adds students with an effective start date. A student may attend several groups without being
enrolled twice. Moving a student changes membership from a date forward only.

**Why this priority**: Rosters for attendance and audiences for messages come from group
memberships.

**Independent Test**: Create an Arabic group and a Qur'an circle, add the same student to both, then
move the student to a later Arabic group next month; verify current and future rosters and the
unchanged history.

**Acceptance Scenarios**:

1. **Given** a learner attends Arabic on Saturday and a Qur'an circle on Wednesday, **When** they
   move to a later Arabic group from next month, **Then** only future Saturday rosters change;
   their Wednesday group, past attendance and posted charges remain attributable to the original
   group.
2. **Given** a group with a capacity set by the school, **When** adding a student would exceed it,
   **Then** the administrator is warned and may override with a reason.
3. **Given** an academic year with two terms, **When** the office creates a group for the year and
   publishes a timetable for the second term, **Then** it can use the same group, continuing
   roster and teaching assignments, and view the first term's attendance on that group.
4. **Given** a group with a shorter activity period, **When** the office schedules it, **Then**
   recurring and one-off sessions are confined to that period.
5. **Given** a teacher already started teaching a group and is still in the same staff stint,
   **When** the office records the assignment late, **Then** the assignment takes effect on its
   recorded start date and previously taught sessions and submitted registers stay as recorded.
6. **Given** a new assignment's start date falls outside the teacher's staff stint,
   **When** the office submits it, **Then** the form retains the teacher and date and explains the
   refusal next to the date.

---

### User Story 4 - Draft, check and publish the weekly timetable (Priority: P1)

The office builds recurring weekly slots: day, start and end time, group, teacher and room where
relevant. Drafts stay with the office. The system blocks double-booking of a group, a room or a
teacher, and flags students whose group memberships overlap in time. Before publishing, the office
sees exactly whose schedules change (teachers, students, guardians). Publishing makes the
timetable visible to everyone concerned.

**Why this priority**: The published timetable drives the director's "today" view, attendance and
cover; it is the backbone of the operating day.

**Independent Test**: Draft a week for three groups; attempt a double-booking (blocked); create a
student overlap (flagged); publish and verify each teacher and student sees only their sessions.

**Acceptance Scenarios**:

1. **Given** a teacher already teaches group A on Sunday 08:00–09:00, **When** the office drafts
   group B with the same teacher at 08:30, **Then** the slot is blocked with an explanation.
2. **Given** a draft change, **When** the office opens the publish preview, **Then** it lists the
   affected teachers, groups and number of students and guardians.
3. **Given** a draft not yet published, **When** a teacher or guardian looks at the timetable,
   **Then** they still see the currently published version.

---

### User Story 5 - Handle one-off changes, holidays and cancellations (Priority: P2)

The office changes a single session's room or time, cancels a session, adds a holiday, or applies a
temporary timetable for a date range. Each change can be published on its own. Cancelled sessions
drop out of expected attendance. Previously taught sessions and submitted registers are never
altered by later edits.

**Why this priority**: Day-to-day changes are frequent, but a plain weekly timetable already gives
value without them.

**Independent Test**: Move Wednesday's Arabic session to room 3, cancel Thursday's Qur'an session,
and verify the teacher's and students' views, the expected registers and the unchanged past.

**Acceptance Scenarios**:

1. **Given** a session moved to room 3 for one Wednesday, **When** the change is published,
   **Then** only that occurrence shows room 3; the following Wednesday shows the usual room.
2. **Given** a cancelled session, **When** the director checks outstanding registers, **Then** that
   session is not counted as missing.
3. **Given** a recurring slot edited from next week, **When** anyone views last week, **Then** last
   week's sessions and registers appear as they were.

---

### User Story 6 - Everyone sees their own timetable (Priority: P2)

Teachers see their sessions for today and the week, including cover sessions (feature 004).
Students and guardians see the child's schedule and changes. The director sees which groups meet
today. All times are in the school timezone.

**Why this priority**: Visibility is what makes the timetable useful outside the office.

**Independent Test**: Sign in as a teacher, a student and a guardian and verify each sees the
correct sessions for today and this week, including a one-off room change.

**Acceptance Scenarios**:

1. **Given** a published room change for tomorrow, **When** a guardian opens the child's schedule,
   **Then** the change is visibly marked.
2. **Given** a teacher on a phone, **When** they open their home, **Then** the next session's group,
   time and room are shown first.

---

### Edge Cases

- A teacher is assigned to two groups that meet at overlapping times in different rooms: blocked.
- Two groups share a room at different campuses with the same room name: rooms are distinct per
  campus.
- A student is placed in two groups that overlap in time: flagged, not blocked (the school may
  intend it, e.g. a pupil leaving early for a circle).
- A term ends and a new term starts: the same group continues within its activity dates.
- An academic year ends: its groups remain available for historical access. Scheduling in a new
  academic year requires a group for that year.
- Existing term-based groups retain their identity and former term dates as their activity period.
  Existing groups with the same label retain their own rosters and history.
- A daylight-saving or timezone change: sessions keep their local school time.
- Ramadan or exam periods change daily hours for weeks: handled as a temporary timetable for a date
  range (see FR-014).
- A slot is deleted after sessions were taught: past sessions and registers remain.

## Requirements *(mandatory)*

### Functional Requirements

**Calendar and structure**

- **FR-001**: Administrators MUST be able to define academic years, terms (with dates), teaching
  days, holidays and closures, per school.
- **FR-002**: Administrators MUST be able to define programmes (school-chosen names) and enable or
  disable them.
- **FR-003**: Administrators MUST be able to define rooms (per campus where campuses exist).

**Staff**

- **FR-004**: System MUST keep a staff directory with name, contact details, active dates, roles,
  teaching assignments and weekly availability. A web staff save MUST commit the person, staff stint
  and audit entries together. If commit cannot be confirmed, the page MUST direct the user to check
  the directory before trying again, and the server MUST NOT replay the submission.
- **FR-005**: Staff contact details MUST be visible only to staff with the contact permission.
- **FR-006**: System MUST support occasional or external substitute teachers as staff records with
  limited active dates (used by feature 004).
- **FR-007**: Staff compensation MUST NOT appear in the staff directory.
- **FR-022**: The teacher and employee directories on desktop web, mobile web,
  Android and iPhone MUST open the appropriate one-screen creation form. In both forms
  the operator enters a new name or selects an authorized school-local autocomplete
  match. A supplied email reveals a checked invitation option for authorized operators.
  When reusing an existing person, the operator may opt in to an invitation to their
  recorded address.
  The teacher action uses the teacher access role without a selector. The employee action
  offers applicable non-teaching roles and requires an explicit choice when inviting.
  Employment type and title do not confer access. An operator can opt out of the invitation.
  The combined action requires both staff and invitation management authority and preserves
  the existing acceptance workflow. The standalone invitation flow remains available.
- **FR-023**: The combined action MUST save the employee and invitation together or neither.
  After saving, feedback MUST distinguish mail accepted for processing, held by the quota,
  and mail submission not confirmed. It MUST NOT claim inbox delivery. A repeat of the same
  submission MUST NOT create another person, staff record or invitation. If submission is not
  confirmed, recovery MUST target the existing invitation without re-adding the employee.

**Groups and memberships**

- **FR-008**: A group MUST belong to one programme and one academic year and have a school-chosen
  label, an optional capacity and effective-dated teaching assignments. Creation MUST require a
  school year and allow optional activity start and end dates inside that year. By default the group
  is available for the full academic year. The office creates groups on the web. Group details on
  the web, Android and iPhone MUST show the academic year.
- **FR-008a**: Timetable versions and one-off changes MUST use the group's activity period for
  scheduling. Crossing a term boundary within that period MUST preserve the group, student
  memberships, and teaching assignments.
- **FR-008b**: When existing term-based groups move to the year-based model, they MUST retain
  their identity, former term date range, and historical records. A shared label MUST NOT cause
  distinct groups to be merged.
- **FR-008c**: The office MAY record a new teaching assignment with a past start date within the
  teacher's still-active staff stint. The system MUST record who entered it, when they entered it,
  and its effective start date. Access follows the assignment's dates and the existing relationship
  rules. Taught sessions and submitted registers MUST be preserved. In the assignment form,
  validation refusals MUST retain the submitted values and show a localised message at the field
  that needs correction.
- **FR-008d** *(added 2026-12-29)*: A new staff stint MAY start on a past date, so a school can record
  people who already work there. The system records who entered it and when. A stint that overlaps an
  earlier one of the same person is still refused. Changing or ending an existing stint keeps its
  current date rules.
- **FR-009**: Student memberships in groups MUST be effective-dated; a change applies from its
  effective date forward and never alters past rosters, registers or charges.
- **FR-010**: A student MUST be able to belong to several groups simultaneously.
- **FR-010a** *(2026-12-29)*: The office MUST be able to add several pupils to a group in one action, with
  one start date. Pupils already in the group are skipped and counted. Pupils over the capacity need one
  override reason, and the form MUST show the places left before submission.

**Timetable**

- **FR-011**: The office MUST be able to create recurring weekly slots (day, start, end, group,
  teacher, optional room) in a draft that only the office sees.
  *Amended 2026-12-31 by 064: the office changes a lesson of a published timetable from the week, once or every week, without a draft (064 FR-012, FR-016).*
- **FR-012**: System MUST block double-booking of a group, a room or a teacher, and MUST flag
  students whose memberships overlap in time.
- **FR-013**: Before publication, system MUST show who is affected: teachers, groups and counts of
  students and guardians.
  *Amended 2026-12-31 by 064: a single weekly change needs no draft or publish preview; its confirmation window says who is told (064 FR-010, FR-029).*
- **FR-014**: The office MUST be able to make one-off changes (room, time, teacher), cancel a
  session, add an extra one-off session, add a holiday, and apply a temporary timetable for a date range: a separate timetable
  (for example for Ramadan or exams) that replaces the regular one for that period, is drafted and
  published like the regular one, and after which the regular timetable resumes unchanged.
  *(Amended 2026-12-20, 039 FR-015.)* An extra one-off session added by a teacher, or applied at once by
  the office, goes live without a draft; the office keeps the option to save one as a draft. For an extra
  session the reason is optional when adding, editing or cancelling (039 FR-004, FR-026).
  *(Amended 2026-12-22, 038 FR-047, FR-050.)* Cancelling a session is no longer one kind of change in the
  change form: it has its own confirmation, applies at once without a draft, and takes a reason from a
  short list.
  *Amended 2026-12-31 by 064: a change made once may move a lesson to another day and asks for no reason (064 FR-011, FR-013).*
- **FR-024** *(2026-12-29)*: A one-off change MUST apply every value the person changed or refuse with a
  message; it never reports success when nothing changed. Saving a slot or a change never clears a room or
  teacher the person did not touch, even when it is archived or has left.
- **FR-025** *(2026-12-29)*: Publishing a one-off change or a holiday tells each affected teacher, and, unless
  the publisher unticks it, the guardians of the affected groups. The notice states group, day, date, time and
  room, with no reason and no pupil name; a holiday's states its name and its first and last day. Several changes to one group on one day make one notice. Past
  sessions send nothing, and publishing a timetable version stays silent.
  *Amended 2026-12-31 by 064: weekly changes made from the week tell people, notices may wait five minutes, and families get a push and a Home card instead of a message in «الرسائل» (064 FR-030, FR-032).*
- **FR-026** *(2026-12-29)*: Every employee picker lists teachers first and other employees after them, in a
  group of their own.
- **FR-027** *(2026-12-29)*: Ending an employment links to the sessions left without a teacher, and those
  sessions say so in every week view. Archiving a room says how many future sessions keep it and links to
  them. In a school with campuses a room belongs to one.
- **FR-028** *(2026-12-29)*: A timetable warning names each session it concerns (group, day, time, teacher)
  and links to it, without pupil names.
- **FR-015**: Cancelled sessions MUST be excluded from expected attendance.
- **FR-016**: Edits MUST preserve previously taught sessions and submitted registers unchanged.
- **FR-017**: All times MUST be entered and displayed in the school's timezone.

**Visibility**

- **FR-018**: Teachers MUST see their own sessions (regular and cover) for today and the week.
- **FR-019**: Students and authorised guardians MUST see the child's published schedule and marked
  changes.
- **FR-020**: The director MUST see which groups meet today and which sessions lack a teacher.

**Access boundaries**

- **FR-021**: Access MUST follow relationships and be re-checked on every read (constitution III):
  - the director and administrator manage the calendar, staff, groups, memberships and timetables, and
    alone see drafts of timetables, one-off changes and holidays;
  - *(amended 2026-12-20, 039 FR-001, FR-025, FR-036)* a teacher may add an extra one-off session for a
    group she is assigned to on the session's date, with herself as its teacher, and edit or cancel an
    extra session she added while she is still its teacher and assigned to the group, until its start time
    and as long as its register holds no mark; she is told a room is taken without learning who holds it;
  - *(amended 2026-12-22, 038 FR-049)* a teacher may cancel a session she is the regular teacher of, before it
    starts and while its register holds no mark; restoring it is the office's;
  - a teacher sees the roster (names only) of a group only while assigned to it, their own sessions, and
    their own staff record, never a colleague's record or phone number;
  - a student or guardian sees only published sessions of the student's own groups (guardians through an
    active link), never a roster of other students or a teacher's phone number;
  - nobody sees another school's data; the staff phone number follows FR-005 and no pay field exists (FR-007).

### Key Entities

- **Academic year / Term**: the year scopes groups. Terms divide the calendar for scheduling,
  charges and reports.
- **Calendar day exception**: holiday or closure affecting all or some programmes.
- **Programme**: a school-defined offering (e.g. full-time class, Arabic, Qur'an circle).
- **Room**: a teaching space, optionally within a campus.
- **Staff member**: a person who works for the school, with active dates, roles, availability and
  type (regular, occasional, external).
- **Group**: a set of students in a programme and academic year with a school-chosen label and assigned
  teachers.
- **Group membership**: a student's effective-dated membership of a group.
- **Teaching assignment**: a teacher's effective-dated assignment to a group.
- **Timetable slot**: a recurring weekly time for a group, teacher and room, with draft/published
  status and effective dates.
- **Session**: a dated occurrence of a slot (or a one-off), with its actual teacher, room, time and
  status (scheduled, changed, cancelled, taught).
- **Timetable publication**: a recorded publication of changes with its affected audience.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The founding school's full weekly timetable is entered and published before pilot
  launch, with zero double-bookings.
- **SC-002**: An administrator changes tomorrow's timetable (one room change and one cancellation)
  and publishes it in under 3 minutes without founder help.
- **SC-003**: After publication, 100% of affected teachers and guardians with the app see the change
  the next time they open it.
- **SC-004**: In a test where a student moves group mid-term, 100% of past registers and charges
  remain attributable to the original group.
- **SC-007**: A class meeting in two terms of the same year needs one group creation and no
  roster re-entry. Both terms' sessions and registers are available under the same group.
- **SC-005**: A teacher finds their next session (group, time, room) on a phone within 5 seconds of
  opening the app.
- **SC-006**: In two fictional schools, an authorized operator can add and invite a new or existing
  person in one submission, selecting the access role once. Repeating that submission after an
  unconfirmed mail handoff leaves exactly one employee and one invitation; neither school can
  act on the other's people or invitations.

## Assumptions

- The founding school uses a weekly recurring timetable; rotating (A/B week) timetables are out of
  scope for the pilot.
- The pilot has one campus; campuses are supported but not required.
- Group capacity is advisory.
- Teacher pay basis and amounts live in feature 007; absence and cover live in feature 004.
- Notifications about published changes follow FR-025.
- The combined action does not change first-director provisioning or how invitation links are
  accepted. People who already have a staff record can still be invited from the people directory.
