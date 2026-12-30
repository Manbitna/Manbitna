# Feature Specification: Teacher Absence, Cover and Student Attendance

**Feature Branch**: `004-attendance-and-cover`

**Created**: 2026-11-30

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "Teacher absence and cover ·
غياب المعلّمين والاستخلاف", "Student attendance · حضور الطلاب", "Reaching a family" and steps 1–2
of "The day the pilot should handle", plus the Arabic director brief ("حين يغيب معلم قبل بدء
الدوام", "من يتولى الحصة يسجل حضورها", "سجل واضح لما حدث وما تقرر"). Founder request: "absences
for teachers and students".

## Clarifications

### Session 2026-11-30

- Q: Who receives a teacher's absence report in the morning, and who assigns a substitute if the timetable manager cannot be reached? → A: A named person (for example the timetable manager), with the director as backup. (Founder decision 2026-11-30, question page.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Report a teacher absence and see what it affects (Priority: P1)

Before lessons, a teacher reports that she will miss two sessions, either from her phone (a time
range and optional reason) or by calling the office, which enters it on her behalf. The office
confirms the absence and immediately sees every affected session with its group, time and room.

**Why this priority**: This is the first event of the pilot's operating day and the trigger for
cover; without it, sessions silently go untaught.

**Independent Test**: Report an absence for a teacher with two sessions in the range; verify the
office sees both sessions listed as needing a decision and the director's home counts them as
uncovered.

**Acceptance Scenarios**:

1. **Given** a teacher with sessions at 08:00 and 10:00, **When** she reports an absence from 07:30
   to 11:00, **Then** both sessions appear as affected once the office confirms.
2. **Given** the office enters an absence on the teacher's behalf, **When** it is saved, **Then**
   the record shows who entered it and for whom.
3. **Given** an absence is reported but not yet confirmed, **When** the director opens today's
   view, **Then** the affected sessions are visible as pending.

---

### User Story 2 - Cover, cancel or explicitly leave each affected session (Priority: P1)

For each affected session the office sees teachers who are free and available at that time, and
can assign one (including an occasional external substitute), cancel the session, or leave it
explicitly uncovered. An undecided session stays visible until someone decides. Publishing an
assignment updates the substitute's and the office's timetables; the absent teacher's future
timetable is untouched. A single-day substitute gets that session's roster and attendance action
only.

**Why this priority**: The pilot scorecard requires every affected class to have a substitute, a
cancellation or a documented uncovered status.

**Independent Test**: For an absence affecting two sessions, assign a free teacher to one and leave
the other uncovered; verify both timetables, the uncovered list, and that the absent teacher's next
week is unchanged.

**Acceptance Scenarios**:

1. **Given** an affected session, **When** the office opens the cover options, **Then** only
   teachers free at that time (no session, within availability, active) are suggested, with
   others available behind an explicit override.
2. **Given** a substitute is assigned and published, **When** the substitute opens their phone,
   **Then** the cover session appears with its group, room, roster and attendance action.
3. **Given** a session is left uncovered, **When** the director views today, **Then** it remains in
   the uncovered list until it is covered, cancelled or marked "uncovered — decided" with a note.
4. **Given** the absent teacher returns the next day, **When** they open their timetable, **Then**
   their usual sessions are there and the cover remains documented on the covered session.
5. **Given** a cancelled session, **When** expected registers are counted, **Then** it is excluded.

---

### User Story 3 - Take attendance on a phone (Priority: P1)

The teacher (or substitute) opens today's roster for the session. Every pupil starts unmarked. The
teacher marks each pupil present (حاضر), absent (غائب), late (متأخر) or excused absence (غياب
بعذر), may use a deliberate "mark remaining present" action, and submits. The system distinguishes
an untouched roster, a roster in progress and a submitted register.

**Why this priority**: The scorecard's main usage metric is registers submitted by the cutoff; it is
the most frequent teacher action.

**Independent Test**: On a phone, open a 25-pupil roster, mark two absent and one late, use "mark
remaining present", submit; verify the register's status and marks.

**Acceptance Scenarios**:

1. **Given** an opened roster with no marks, **When** the teacher leaves without submitting,
   **Then** the register counts as not submitted and no pupil counts as absent.
2. **Given** two pupils marked absent, **When** the teacher taps "mark remaining present",
   **Then** only unmarked pupils become present and the absent marks are kept.
3. **Given** a submitted register, **When** the teacher reopens it within the correction window,
   **Then** they can correct a mark with a reason, and the change records actor, time and reason.
4. **Given** a slow or interrupted connection, **When** the teacher submits, **Then** the marks are
   not lost and the teacher is clearly told whether the submission reached the school.

---

### User Story 4 - Office follows outstanding registers and corrections (Priority: P2)

The administrator sees which expected registers are missing for today and recent days, reminds the
teacher, and can correct records with a dated reason (including a late change to a teacher absence
or cover). Every correction keeps the original and records actor, time and reason.

**Why this priority**: Needed to reach the 90% submission target and to keep records trustworthy.

**Independent Test**: Leave one of five registers unsubmitted; verify it appears as missing; correct
a submitted mark as administrator; verify the audit trail.

**Acceptance Scenarios**:

1. **Given** five expected registers today and four submitted, **When** the administrator opens
   outstanding registers, **Then** exactly one is listed with its teacher.
2. **Given** a family calls with an excuse for yesterday's absence, **When** an authorised person
   changes "absent" to "excused absence" with a reason, **Then** both the original and the
   correction are visible in history.

---

### User Story 5 - Families see published attendance (Priority: P2)

Under the school's policy, attendance becomes visible to linked guardians (and to students with
accounts). Guardians who are flagged to receive attendance updates get an in-app notification when
their child is marked absent or late. Each child's attendance is shown separately; a guardian sees
only children linked to them.

**Why this priority**: Families care most about absences, but the school must control when records
are released.

**Independent Test**: Set the policy to release on submission; submit a register with one absence;
verify the flagged guardian sees the absence and gets a notification and an unlinked guardian sees
nothing.

**Acceptance Scenarios**:

1. **Given** the school releases attendance only after office review, **When** a teacher submits,
   **Then** guardians see nothing until the office releases it.
2. **Given** a student attends two sessions in a day, **When** marked present in one and absent in
   the other, **Then** the guardian sees both marks per session.

---

### User Story 6 - Reach the family by phone about an absence (Priority: P2)

When a pupil is absent and the office needs to speak to the family, the administrator opens the
pupil's record, chooses an authorised guardian (name and relationship shown) and calls. The call is
recorded as a contact event, separate from any in-app acknowledgement. This works even if the family
has not installed the app or disabled notifications.

**Why this priority**: Urgent follow-up must never depend on the app.

**Independent Test**: From an absence in today's register, call the designated guardian and record
the outcome; verify the contact event appears on the pupil's record and is distinct from notice
acknowledgements.

**Acceptance Scenarios**:

1. **Given** an absent pupil, **When** the administrator taps the absence, **Then** they can reach
   the guardian's call action in no more than two taps.
2. **Given** a call was made and a notice was acknowledged, **When** the history is viewed,
   **Then** they appear as two distinct events.

---

### User Story 7 - Daily register or per-session registers (Priority: P3)

A school taking attendance once per day designates one session (or a daily register) as the
register of record; a school running independent classes expects one register per session.
Expected-register counts follow the school's attendance mode.

**Why this priority**: The founding school's mode must be supported from day one, but the second
mode matters mainly for school two.

**Independent Test**: Configure two schools with different modes and verify expected-register
counts for the same timetable shape.

**Acceptance Scenarios**:

1. **Given** daily mode, **When** a pupil has four sessions, **Then** only one register is expected
   per group per day.
2. **Given** per-session mode, **When** a session is cancelled, **Then** its register is not
   expected and no pupil counts as absent.

---

### Edge Cases

- A cancelled session or an unsubmitted register never counts as a pupil absence.
- A pupil is enrolled in the group from tomorrow: they do not appear on today's roster.
- A substitute's cover assignment is removed after they took the register: the register stays; the
  substitute loses access after the correction window.
- The absent teacher is also the only teacher available for a later session: the office sees the
  conflict and cannot assign them during their absence.
- A teacher reports an absence after a session already started: the office can record it with a
  dated reason; the session's register can still be taken by whoever covers it.
- Two office staff try to assign different substitutes to the same session at the same time: one
  succeeds; the other is told and sees the current assignment.
- An external substitute has no account yet: the office can invite them for the cover window only.
- A pupil arrives after being marked absent: the mark can be corrected to late within the window.

## Requirements *(mandatory)*

### Functional Requirements

**Teacher absence**

- **FR-001**: Teachers MUST be able to report an absence as a time range with an optional reason;
  authorised office staff MUST be able to enter one on a teacher's behalf.
- **FR-002**: The office MUST confirm a reported absence; confirmation MUST list every affected
  session in the range.
- **FR-003**: Teacher absences MUST NOT by themselves change teacher pay or create family charges;
  they are evidence for separately approved adjustments (feature 007).
- **FR-004**: Teacher-absence reports MUST go to the school's cover coordinator, a named staff
  member designated in school settings (for example the timetable manager), who assigns cover. The
  director receives the same reports as backup and may also assign cover.

**Cover**

- **FR-005**: For each affected session, the office MUST be able to assign a substitute, cancel the
  session, or mark it "uncovered — decided" with a note; undecided sessions MUST remain listed.
  *(Amended 2026-12-22, 038 FR-060.)* Cancelling an affected session from any other place records the same
  decision here.
  *(Amended 2026-12-29, 038 FR-048.)* Cancelling belongs to the director and the administrators. A cover
  coordinator who is neither confirms absences, assigns a substitute or leaves a session uncovered, and is
  refused a cancellation on every channel.
- **FR-006**: Cover suggestions MUST list teachers who are active, free and within availability at
  that time; other staff may be chosen only through an explicit override. *(Amended 2026-12-29.)*
  Teachers (018 FR-002) come first; other employees follow in a group of their own.
- **FR-007**: The office MUST be able to use an occasional or external substitute (feature 003) and
  invite them for the cover window only.
- **FR-008**: Publishing a cover assignment MUST update the substitute's timetable and the session
  without altering the absent teacher's future timetable.
- **FR-009**: A substitute MUST get access to the covered session's roster and attendance action
  only, ending when the assignment ends and the correction window closes.
- **FR-010**: Family announcements remain the office's responsibility unless the office grants the
  cover teacher announcement rights for that group. *(Amended 2026-12-22, 038 FR-055.)* Cancelling a session
  offers an automatic cancellation notice to its families, on by default. Assigning a substitute sends families
  nothing; the office gets a link to write a notice to the group's guardians.
- **FR-011**: Late changes to absences or cover MUST be recorded with a dated reason by an
  administrator. *(Amended 2026-12-29.)* A dated reason is required for an absence only when an affected
  session has already started, and for a cover decision when the session has already started or a decision is
  being replaced. The form shows the reason field whenever it is required, and a refused form keeps what was
  chosen and typed.
- **FR-041** *(2026-12-29)*: Recording a teacher absence MUST be one action from the cover desk, the absences
  list and the teacher's page, on web, Android and iPhone, preset to the whole of today. An absence entered by
  someone who may confirm it is confirmed on saving, and the screen then lists the affected sessions with their
  decision action. After a decision the person returns to where they started from.
- **FR-042** *(2026-12-29)*: No decision form is shown while the absence is unconfirmed: the page says so and
  offers to confirm it, then shows the form.
- **FR-043** *(2026-12-29)*: An absence is written in the school's date format everywhere, notices included: a
  whole day as the day and "the whole day", several whole days as first to last day, anything else with its
  times. A teacher may edit or withdraw a report while it is unconfirmed, on every channel.

**Attendance**

- **FR-012**: For each expected register, the teacher of record (regular or substitute) MUST be able
  to open the roster as of that session's date with all pupils unmarked.
- **FR-013**: Marks MUST be present, absent, late, or excused absence; schools MAY rename labels
  but not add meaning-changing states in the pilot.
- **FR-014**: System MUST provide a deliberate "mark remaining present" action that affects only
  unmarked pupils. Pupils whose family announced an absence for that day (059) are left unmarked by this action.
- **FR-015**: System MUST distinguish untouched, in-progress and submitted registers.
- **FR-016**: Marks entered on a phone MUST survive a lost connection and be submitted when
  connectivity returns, with a clear indication of whether the register has reached the school.
- **FR-017**: Corrections after submission MUST be allowed within a school-configured correction
  window for the teacher of record, and at any time for authorised administrators, always with
  actor, time and reason, keeping the original.
- **FR-018**: The office MUST see outstanding (not submitted) registers by day, group and teacher,
  and be able to remind the teacher.
- **FR-019**: Schools MUST choose an attendance mode: daily register or per-session registers;
  expected-register counts MUST follow it.
- **FR-020**: A student in two sessions on the same day MUST be able to have different marks.
- **FR-021**: A cancelled session or an unsubmitted register MUST never count as a pupil absence.

- **FR-026** *(2026-12-29)*: A mark sent from a device MUST change a mark the school already holds only
  when the device names the mark it was replacing. A device that names none, including an app version older
  than this rule, is taken to have seen the pupil unmarked, so it can never change a stored mark. "Mark the
  rest present" MUST never replace a mark. A refused change MUST be shown to the person with the pupil's
  name, and MUST stop a submission until they have seen it.
- **FR-027** *(2026-12-29)*: A register page reopened without a connection MUST show every mark the school
  has already acknowledged to that device.
- **FR-028** *(2026-12-29)*: A teacher's "to do" registers and their count MUST contain exactly the registers
  they can write now and whose session has started, including past ones inside the correction window. Future
  registers, those of a session later today among them, are listed apart and not counted. Unsent registers
  past the window are listed apart and say that the administration records them.
- **FR-029** *(2026-12-29)*: A role that may not change an absence into an excused absence (FR-025) MUST NOT
  be offered that choice.
- **FR-030** *(2026-12-29)*: When a register was already submitted from elsewhere, a device MUST drop its
  unsent marks that equal the school's and keep only those that differ, naming the pupil and both marks. Who
  may correct opens the correction (in the apps with the device's mark chosen; on the web it is chosen by
  hand, 015 FR-036); everyone may delete the unsent marks.

**Family visibility and follow-up**

- **FR-022**: Schools MUST choose when attendance becomes visible to families (on submission, or
  after office release); visibility applies only to linked guardians and the student's own account.
- **FR-023**: Guardians flagged to receive attendance updates MUST receive an in-app notification
  when their child's absence or lateness becomes visible. Feature 020 adds an "arrived" notification
  when a teacher or office staff member scans a student card, unless the school turns it off
  (020 FR-014).
- **FR-024**: The office MUST be able to call an authorised guardian from an absence entry (name and
  relationship shown first) and record the call, its outcome and an optional short note (for example
  "will call back after 14:00") as a contact event distinct from any notice acknowledgement. The
  note is the only free text kept about a call, is limited to 280 characters, and carries the same
  hint as other free text not to write health details.
- **FR-025**: Which roles may convert an absence into an excused absence after a family contact
  MUST be configurable; the pilot default is administrators.
- **FR-031**: An absence, late or excused entry MUST stay in «للاتصال» and in the menu count until a contact
  attempt about that entry has the outcome «تم الرد» or «تُركت رسالة». «لا رد», «رقم خاطئ» and a dial with no
  recorded outcome keep it there, with the latest outcome shown. A call made from a past day's list is about
  that day's entry. (FR-026 to FR-030 are the register amendments of the same audit.) An entry marked absent or
  excused whose family announced the absence (059) is not to be called either.
- **FR-032** *(2026-12-29)*: Registers and the absent list MUST show a family's announced absence (059), never its
  reason. The announcement never fills a mark.

### Key Entities

- **Teacher absence**: a time range when a staff member is unavailable, with reporter, confirmer,
  reason and status (reported, confirmed, withdrawn).
- **Cover decision**: the decision for one affected session: substitute assigned, cancelled, or
  uncovered — decided; with actor, time and note.
- **Cover assignment**: a substitute's time-limited responsibility for one session, granting roster
  and attendance access.
- **Register**: the expected attendance record for a session (or a daily register), with status
  (untouched, in progress, submitted), teacher of record and submission time.
- **Attendance mark**: one pupil's mark in one register, with history of corrections.
- **Correction**: a change to a submitted mark or cover decision, with actor, time and reason.
- **Release**: the act (automatic or manual) that makes a register visible to families.
- **Contact event**: a recorded phone contact with a guardian, its purpose, outcome and optional
  short note.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: At least 90% of expected registers are submitted by the school's cutoff across ten
  consecutive teaching days.
- **SC-002**: A teacher completes a typical 25-pupil roster on a phone in under 2 minutes without
  founder help.
- **SC-003**: 100% of sessions affected by a teacher absence end the day with a substitute, a
  cancellation, or a documented uncovered decision, including at least one same-day change.
- **SC-004**: The office assigns a substitute to an affected session in under 1 minute from opening
  the cover options.
- **SC-005**: Zero cases where a cancelled session or unsubmitted register is counted as a pupil
  absence in the agreed checks.
- **SC-006**: Zero cases where an expired substitute can still open a roster in the agreed checks.

## Assumptions

- The default correction window for teachers is until the end of the next teaching day; schools can
  change it.
- The pilot default is that attendance is released to families when the register is submitted;
  schools can switch to office release.
- Teachers use their own phones; intermittent connectivity is expected in classrooms.
- Cover allowances and pay adjustments are approved and recorded in feature 007.
- Message notices about cover or room changes are sent through the inbox (feature 005).

## Amendment (2026-12-29): teachers on paper

Takes effect when [061](../061-paper-teachers/spec.md) is built.

- **FR-018**: a teacher who works on paper gets no reminder of an outstanding register (061 FR-002).
- **FR-023**: an absence the office enters from a sheet on a later day appears on the child's page without an
  alert (061 FR-021).
