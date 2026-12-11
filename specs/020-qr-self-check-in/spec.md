# Feature Specification: QR self check-in for attendance

**Feature Branch**: `020-qr-self-check-in`

**Created**: 2026-12-10

**Status**: Clarified

**Input**: To make taking attendance easier, each session gets its own QR code. Students scan it to
say they are present, and their parents are told when it happens. Phone apps only for now.

## Context

Today the teacher of record marks every pupil by hand in the register (004 FR-012 to FR-016), and
guardians are told only about absences and lateness once the register is visible to families
(004 FR-022, FR-023). Student accounts exist but are off by default: a school turns them on per
student (001 FR-016).

This feature lets a student with an account record their own arrival by scanning a code shown on
the teacher's phone. The register stays the teacher's: a scan fills in "present" for that pupil,
the teacher can still change any mark, and the teacher still submits. Pupils without an account are
marked by the teacher exactly as today.

Self check-in is on by default; a school can turn it off. Guardians are told at the scan unless the
school turns that off.

**Scope**: scanning and showing the code happen in the Android and iPhone apps only. The office
can also print each session's code, from the same place it prints directories (018). The web
register is otherwise unchanged and shows scanned marks like any other mark. Every Android screen
added here has its iPhone screen in the same change (017 FR-003).

## Clarifications

### Session 2026-12-10

- Q: Is self check-in on or off by default? → A: On. A school can turn it off.
- Q: Where can the code be shown? → A: On the teacher's phone, and on a page the office prints
  with the code of each session.
- Q: When are guardians told? → A: At the scan, by default. A school can turn this off; its
  families then see the arrival only when attendance is released (004 FR-022).
- Q: Can the code stay time-limited when phones are offline? → A: Yes: the code is derived from a
  secret the teacher's phone already holds for the register and the current time, so it changes
  every few seconds without a connection, and the school can check later that a scanned code was
  genuine and when it was shown.

**Depends on**: 001 (student accounts, roles), 004 (registers, marks, release, family
notifications), 005 (push and inbox delivery, demo mailbox), 010 (demo school), 017 (iPhone app),
018 (print flow).

**Amends**: 004 FR-023 (a new "arrived" notification, see FR-014 below). The 004 spec text is
updated in the same change.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The teacher shows the session's code (Priority: P1)

At the start of a session, the teacher opens the register on their phone and taps "show check-in
code". The phone shows a QR code for that register, large enough to be scanned from a few steps
away, with a live count of how many pupils have checked in. The teacher can hide the code at any
time and go back to marking by hand.

**Why this priority**: Without a code there is nothing to scan; this is the entry point of the
feature.

**Independent Test**: As a teacher of record with an open register, show the code, verify it is
tied to that register only, and verify the count rises as test students scan it.

**Acceptance Scenarios**:

1. **Given** a teacher of record (regular or substitute) with a register for today's session,
   **When** they open the register on their phone, **Then** they can show a check-in code for that
   register.
2. **Given** a teacher who is not the teacher of record, or an expired substitute, **When** they
   look for the code, **Then** it is not offered (same access as 004 FR-012, SC-006).
3. **Given** a register already submitted, **When** the teacher opens it, **Then** no code is
   offered.
4. **Given** the school uses a daily register (004 FR-019), **When** the teacher shows the code,
   **Then** the code belongs to that daily register; in per-session mode, to that session's
   register.

---

### User Story 2 - A student checks in by scanning (Priority: P1)

A student with an account opens the Manbitna app, taps "check in" and scans the code on the
teacher's phone. The app confirms in Arabic that their arrival was recorded for that session, with
the group and time. In the teacher's register, the pupil now shows "present (scanned)".

**Why this priority**: The core value: the teacher no longer marks pupils one by one.

**Independent Test**: As a student on the roster, scan a valid code and verify the confirmation and
the mark in the teacher's register; as a student not on the roster, scan and verify refusal.

**Acceptance Scenarios**:

1. **Given** a student on the register's roster, **When** they scan a valid code, **Then** their
   mark becomes "present", shown as self-recorded, and the teacher's count goes up.
2. **Given** a student not on that roster, **When** they scan, **Then** the scan is refused with a
   clear message and nothing is recorded.
3. **Given** a student who already checked in, **When** they scan again, **Then** they see "already
   recorded" and nothing changes.
4. **Given** the teacher already marked the student by hand, **When** the student scans, **Then**
   the teacher's mark is kept and the student is told their attendance was already taken.
5. **Given** a code outside its valid window (see FR-007), **When** a student scans it, **Then**
   the scan is refused and nothing is recorded.
6. **Given** a school or a student with no student account, **When** the session runs, **Then**
   the register works exactly as in 004.

---

### User Story 3 - The teacher keeps control of the register (Priority: P1)

Scanned marks are a starting point. The teacher sees which marks came from a scan, can change any
of them (for example to "late" or "absent" if the pupil is not in the room), marks the remaining
pupils as usual, and submits.

**Why this priority**: The register stays the teacher's legal record (004); scans must never be
the last word.

**Independent Test**: With three scanned pupils, change one to "absent", mark the rest by hand,
submit, and verify the history shows the scan and the teacher's change.

**Acceptance Scenarios**:

1. **Given** a scanned "present" mark, **When** the teacher changes it before submitting, **Then**
   the new mark stands with its actor and time, and the history still shows the scan.
2. **Given** scanned and unmarked pupils, **When** the teacher uses "mark remaining present"
   (004 FR-014), **Then** only unmarked pupils change.
3. **Given** scanned marks and no submission, **When** the day ends, **Then** the register is still
   counted as not submitted and no pupil counts as absent (004 FR-021).

---

### User Story 4 - Guardians are told their child arrived (Priority: P2)

A guardian flagged to receive attendance updates gets a discreet notification that their child
checked in for a session, with the school name and time, and no other pupil's details.

**Why this priority**: The parent-facing value the founder asked for; it depends on US2.

**Independent Test**: Scan as a student with two linked guardians, one flagged and one not; verify
only the flagged guardian is told, and in the demo the message lands in the demo mailbox.

**Acceptance Scenarios**:

1. **Given** a flagged guardian linked to the student and a school with arrival notifications on
   (the default), **When** the school accepts the student's scan, **Then** the guardian receives
   an "arrived" notification in the inbox and by push if enabled, whatever the release policy.
5. **Given** a school that turned arrival notifications off, **When** the student scans, **Then**
   no "arrived" notification is sent and the guardian sees the mark only once the register is
   released (004 FR-022).
2. **Given** a guardian not linked to the student, or not flagged, **When** the student scans,
   **Then** they receive nothing.
3. **Given** the teacher changes a scanned "present" to "absent", **When** absences become
   visible, **Then** the guardian receives the usual absence notification (004 FR-023), and the
   history shows both.
4. **Given** the demo school, **When** a demo student scans, **Then** the guardian's notification
   appears in the visitor's demo mailbox and nothing is sent out (005 FR-027).

---

### User Story 5 - The office prints the session codes (Priority: P2)

An administrator prints a page with the check-in code of each session of a day (or of a group's
week), to post at the classroom door or hand to a teacher without a phone. Each code is labelled
with the group, room, day and time.

**Why this priority**: Not every teacher will show a code on their phone; a printed code keeps
self check-in working for them.

**Independent Test**: Print the codes for one day, scan one as a student on that session's roster
during its window (accepted), outside its window (refused) and as a student of another group
(refused).

**Acceptance Scenarios**:

1. **Given** an administrator, **When** they print the codes for a day, **Then** the page shows one
   labelled code per expected register (per session or per day, following 004 FR-019), and the
   print is recorded with requester and time, as in 018.
2. **Given** a printed code, **When** a student scans it outside that session's window, **Then** the
   scan is refused.
3. **Given** a session cancelled after printing, **When** a student scans its printed code, **Then**
   the scan is refused.
4. **Given** a teacher or another role without administration rights, **When** they look for the
   print page, **Then** it is not offered.

---

### Edge Cases

- A student photographs the phone code and sends it to a friend who is not in the room: the
  friend's scan is refused once the code has moved on (a few seconds), and the teacher still
  reviews every mark (FR-007, FR-008).
- A student photographs a printed code: each printed code belongs to one session of one group on
  one date, so the photo is refused for any other session, group or week. It still works for an
  absent classmate on the same roster during that session's window. The scan log and the teacher's review are the protection; scans
  from a printed code are shown as such to the teacher (FR-011).
- The teacher's phone is offline: the code still changes and can be checked later, because it is
  derived from the register and the time (FR-010); scans are recorded once either phone can reach
  the school, and the teacher sees which have (004 FR-016).
- The student's phone is offline: the scan is kept on the phone with the code it read and sent when
  it reconnects. The school accepts it if the code was genuine for that register and was shown
  during the window, and the scan arrives within the offline grace time (FR-010); otherwise it is
  refused and the teacher marks the pupil.
- A student scans just after the session start: recorded as "present"; the teacher decides
  whether to change it to "late".
- The session is cancelled (004 FR-021): no code is offered and any pending scan is refused.
- A substitute takes over mid-session: the code follows the register, not the person; the
  previous teacher's code stops working when their access ends.
- A student shares one phone with a sibling at the same school: each checks in from their own
  signed-in account.
- A student is enrolled in two sessions at the same time by mistake: the scan records only the
  session the code belongs to.

## Requirements *(mandatory)*

### Functional Requirements

**Showing the code**

- **FR-001**: The teacher of record (regular or substitute, 004 FR-012) MUST be able to show a
  check-in code for an open, unsubmitted register from the Android and iPhone apps.
- **FR-002**: A code MUST belong to exactly one register in one school; in daily mode it belongs
  to the daily register, in per-session mode to that session's register (004 FR-019).
- **FR-003**: The teacher MUST see a live count of checked-in pupils while the code is shown and be
  able to hide the code at any time.
- **FR-004**: Self check-in MUST be on by default, and a school MUST be able to turn it off.
  It still reaches only students who have their own account (001 FR-016).
- **FR-004a**: Administrators MUST be able to print a page with the check-in code of each expected
  register for a chosen day or a group's week, each labelled with group, room, day and time, from
  the same print flow as 018. Each print is recorded with requester and time. A printed code is
  valid only for its register and within that register's window (FR-007).

**Scanning**

- **FR-005**: Only a signed-in student whose own account is enabled (001 FR-016) and who is on the
  register's roster as of the session date MUST be able to check in.
- **FR-006**: A successful scan MUST set that pupil's mark to "present", marked as self-recorded,
  only if the pupil has no mark yet; an existing mark MUST NOT be changed by a scan.
- **FR-007**: A code MUST only be accepted during the session's check-in window. A code shown on
  the teacher's phone MUST change every few seconds and stop being usable shortly after, so that a
  photo forwarded later cannot record a pupil who is not in the room. The default window is from
  15 minutes before the session start until the register is submitted or the session ends,
  whichever comes first.
- **FR-008**: Every scan, accepted or refused, MUST be recorded with student, register, time and
  outcome, so the office can review suspected misuse.
- **FR-009**: Refusals MUST tell the student why in Arabic (not on the roster, code expired,
  already recorded, attendance already taken, check-in off) without revealing other pupils' data.
- **FR-010**: Scans and code display MUST work when either phone is offline, following 004 FR-016.
  The teacher's phone MUST be able to produce changing codes without a connection, and the school
  MUST be able to tell from a scanned code alone that it was genuine for that register and when it
  was shown, so it does not rely on the student's phone clock. An offline scan is queued on the
  student's phone and accepted if it reaches the school within an offline grace time (default:
  until the end of the school day) and the code was shown during the window; otherwise it is
  refused.

**The register**

- **FR-011**: The teacher MUST see which marks were self-recorded (and whether from the phone code
  or a printed code) and be able to change any of them
  before submitting, as with any mark; after submission, 004 FR-017 corrections apply.
- **FR-012**: Self-recorded marks MUST NOT count toward submission: the register stays in progress
  until the teacher submits (004 FR-015), and an unsubmitted register never counts as an absence
  (004 FR-021).
- **FR-013**: The scan MUST be kept with its time, and every mark MUST show who last set it and when.
  Before submission the teacher changes a scanned mark like any draft mark, with no reason asked
  (004). After submission, every change is a correction with actor, time and reason (004 FR-017,
  constitution IV).

**Families**

- **FR-014** *(amends 004 FR-023)*: Guardians linked to the student and flagged to receive
  attendance updates MUST receive an "arrived" notification through the inbox and push (005) as
  soon as the school accepts the scan, whatever the release policy (004 FR-022). This is on by
  default; a school MUST be able to turn it off, and then families see the arrival only when the
  register is released. Unlinked or unflagged guardians receive nothing.
- **FR-015**: Notifications MUST be discreet on the lock screen (005 FR-010): school name and a
  neutral line, no group or pupil details until opened.
- **FR-016**: In the demo build, every "arrived" notification MUST land in the visitor's demo
  mailbox; nothing is sent to a real device (005 FR-027).

**Platforms and demo**

- **FR-017**: The feature MUST ship on Android and iPhone together; the web register MUST show
  self-recorded marks but offers no code or scanning.
- **FR-018**: The demo school MUST include a session with self check-in turned on, student accounts
  with scans already recorded, and a flagged guardian, so a visitor can try both sides.
- **FR-019**: All text MUST be in Arabic first and read right to left (constitution I).

### Access boundaries

- Show a code: the register's teacher of record only, while their access lasts.
- Print codes: administrators and the director of that school.
- Scan: the student themself, for a register whose roster includes them.
- See self-recorded marks: whoever may see the register today (004).
- Scan log (accepted and refused): administrators and the director of that school.
- "Arrived" notifications: flagged guardians linked to that student only.
- Nothing crosses schools: a code from one school is refused in any other.

### Key Entities

- **Check-in code**: what proves a scan belongs to one register. On the teacher's phone it changes
  every few seconds; on a printed page it is fixed. Either is valid only within the register's
  window.
- **Code print**: a record that an administrator printed the codes of a day or a group's week.
- **Check-in**: one scan attempt by one student for one register, with time and outcome (accepted,
  or refused with a reason). An accepted check-in sets a self-recorded mark.
- **Self-recorded mark**: an attendance mark (004) whose first value came from a check-in; the
  teacher can change it like any mark.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a session where 20 students with accounts are present, the teacher has every one
  of them marked within 3 minutes of showing the code, without marking them by hand.
- **SC-002**: A student completes a check-in, from opening the app to the confirmation, in under
  10 seconds on a low-to-mid-range phone.
- **SC-003**: Zero accepted check-ins from a student not on the roster, from another school, or
  after the window closed, in the agreed checks.
- **SC-004**: Zero cases where a scan overwrites a mark the teacher set, in the agreed checks.
- **SC-005**: 100% of flagged guardians of a checked-in student receive the "arrived" notification,
  and zero unflagged or unlinked guardians do.
- **SC-006**: A photo of a phone code forwarded after it has moved on is refused in 100% of the
  agreed checks, with both phones offline at the time of the scan.
- **SC-007**: An administrator prints the codes for a full school day in under 1 minute.

## Assumptions

- Self check-in is on by default and a school can turn it off. It only reaches students the school
  has given an account (001 FR-016, off by default per student). Younger pupils are marked by the
  teacher.
- Scans never decide lateness: a scan is "present", and the teacher changes it to "late" if needed.
- A scan never replaces a mark the teacher already set.
- The teacher keeps the register in hand: scanned marks are pre-filled and the teacher submits.
- Codes are shown on the teacher's phone or printed by the office. Projected screens are out of
  scope.
- Location or proximity checks are out of scope. The short lifetime of phone codes, the scan log and
  the teacher's review are the protection against forwarded photos; printed codes accept that a
  photo forwarded during the session works, in exchange for not needing the teacher's phone.
- For the plan: a time-based code derived from a per-register secret (in the style of one-time
  password apps) meets FR-007 and FR-010 offline. The secret travels with the register the teacher's
  phone already downloads for offline use. The plan picks the step length and the grace time.
- Delivery reuses the existing inbox and push path (005, 017); no SMS.
- Each scan, and the guardian notifications it sends, fits the free-tier limits of one request
  (constitution, Technology Constraints).

## Out of scope

- Showing a changing code or scanning in a browser. The web only gains the office print page.
- Teachers or staff checking themselves in.
- Check-out or leaving early.
- Proximity, location or Wi-Fi checks.
