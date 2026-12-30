# Feature Specification: School activities (الأنشطة)

**Feature Branch**: `047-school-events`

**Created**: 2026-12-24

**Status**: Draft

**Input**: User description: "The direction creates an activity (a trip is one kind), invites any students (groups or individuals), picks supervisors from staff, teachers and guardians; after publishing the product suggests inviting guardians and asking their approval, notifying supervisors and creating a group chat; the direction sees all students with their answers and prints the list."

**Approved screens**: [`design/mockups/047-school-events/`](../../design/mockups/047-school-events/index.html), decisions in [`NOTES.md`](../../design/mockups/047-school-events/NOTES.md) (founder, 2026-12-24).

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) replaces the rule that lock-screen text never names a student or activity, and adds email. Not built yet.

**Amended**: 2026-12-30 (with [037](../037-mobile-push-notifications/spec.md)). Guardian and supervisor
replies send a batched (15-minute UTC window) `activity_reply` push to directors and administrators
under optional `school_notices`, opening the office activity page (`activity_office`).

## Vocabulary

The product says «الأنشطة» for the section and «نشاط» for one item. The folder name and mockup address say "events" for the same thing; they are internal only. A trip (رحلة), a ceremony, a competition and a sports day are all activities.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Prepare and publish an activity (Priority: P1)

A director or administrator writes the name, place, date, start and end time, a description for families and what to bring, chooses the students (whole groups, single students, or both), chooses the supervisors, saves a draft and publishes it.

**Why this priority**: Nothing else exists without an activity with its people.

**Independent Test**: Create a draft with two groups, two extra students and four supervisors, publish it, and check the list of activities and the activity page show the same people.

**Acceptance Scenarios**:

1. **Given** a director on the activities page, **When** they choose two groups and two students of a third group, **Then** the form shows one deduplicated student count.
2. **Given** the supervisor picker, **When** they search a name, **Then** teachers, staff and guardians are found in one list, each labelled, and can be filtered by kind.
3. **Given** a chosen teacher who has sessions during the activity, **When** the picker or the activity page shows them, **Then** the clash is stated; no session is changed.
4. **Given** a draft, **When** anyone outside the direction looks for it, **Then** they cannot see it and nothing has been sent.
5. **Given** a teacher, guardian or student, **When** they try to create or edit an activity, **Then** they are refused.

---

### User Story 2 - Guardians approve their child's participation (Priority: P1)

Guardians of invited students receive an invitation, see it on Home and on the child's page, and answer yes or no with an optional note, until the answer deadline. The office records answers given by phone or at the door and reminds those who have not answered.

**Why this priority**: The school needs to know who may leave with it.

**Independent Test**: Invite one student with two guardians, answer from one, change the answer before the deadline, then record another student's answer from the office.

**Acceptance Scenarios**:

1. **Given** an activity that requires approval, **When** invitations are sent, **Then** each recipient guardian gets one invitation per invited child and a discreet lock-screen alert naming neither child nor place.
2. **Given** an open invitation, **When** the guardian agrees, **Then** the student counts as participating and the guardian sees the recorded answer.
3. **Given** the deadline has passed, **When** a student has no answer, **Then** the student is not a participant.
4. **Given** the deadline has passed, **When** a guardian tries to change the answer, **Then** they are told to contact the school; the office can still record a change.
5. **Given** a phone call with a parent, **When** the office records the answer, **Then** it keeps who answered, who recorded it, when and how.
6. **Given** an activity that does not require approval, **When** invitations are sent, **Then** guardians receive the information and are asked for no answer.
7. **Given** a published activity, **When** the direction chooses to invite guardians from the activity page, **Then** every invited student not yet invited gets an invitation, and doing it again sends nothing twice.
8. **Given** unanswered students, **When** the direction reminds them, **Then** all their recipient guardians are reminded in one action.

---

### User Story 3 - See who is coming and print the list (Priority: P1)

The direction opens the activity and sees counts of approved, declined and unanswered students, the list with each answer and the guardian to call, and prints it for the day.

**Why this priority**: This is what the school takes out of the door.

**Independent Test**: With mixed answers, compare the counts with the list, filter to the unanswered, and print the participants with and without phone numbers.

**Acceptance Scenarios**:

1. **Given** 36 invited students, **When** the direction opens the activity, **Then** approved, declined and unanswered add up to 36.
2. **Given** the list, **When** they filter to unanswered, **Then** they see only those students and can call any one of their guardians.
3. **Given** a person with the guardian contact permission, **When** they print, **Then** they may include phone numbers; without it the option is absent.
4. **Given** the printed list, **Then** it shows name, group, departure and return tick boxes and the confirmed supervisors, and never a guardian's note.

---

### User Story 4 - Supervisors accept and follow the activity (Priority: P2)

Each supervisor is asked whether they will take part, from their own Home. Those who accept see the invited students with their names, group and answer until the activity day ends.

**Why this priority**: The direction can run an activity without it, but supervisors otherwise depend on paper.

**Independent Test**: Ask one teacher and one guardian; accept as both; check what each sees before and after the activity day.

**Acceptance Scenarios**:

1. **Given** a supervisor request, **When** the person accepts or declines, **Then** the direction sees it on the supervisors tab.
2. **Given** a guardian who accepted to supervise, **When** they open the activity, **Then** they see names, group and answer only: no phone numbers, notes or other record.
3. **Given** the activity day has ended, **When** a guardian supervisor opens the link, **Then** they no longer see the student list.
4. **Given** a supervisor removed from the activity, **When** they next read it, **Then** access is refused.
5. **Given** a published activity, **When** the direction chooses to ask the supervisors from the activity page, **Then** each one not yet asked receives the request.

---

### User Story 5 - Suggested next steps after publishing (Priority: P2)

Publishing opens one step proposing: invite the guardians, ask the supervisors, create a group chat for the supervisors, and optionally one for the families of participants. Each can be unticked, the invitation text is shown before sending, and every action stays available on the activity page.

**Why this priority**: It saves three separate errands and prevents forgotten invitations.

**Independent Test**: Publish, untick the families' group, send; then dismiss the step on another activity and run each action from its page.

**Acceptance Scenarios**:

1. **Given** the suggestion step, **When** the direction opens it, **Then** invitations, supervisor requests and the supervisors' group are ticked and the families' group is not.
2. **Given** they choose «لاحقًا», **Then** nothing is sent or created.
3. **Given** recipients without the app, **Then** the step says how many so the office can call them.
4. **Given** a school with group chat turned off, **Then** no group is proposed.
5. **Given** a supervisors' group, **When** a supervisor is added or removed, **Then** membership follows, and the group links back to the activity.

---

### User Story 6 - Change or cancel an activity (Priority: P3)

The direction corrects details, adds or removes students and supervisors, or cancels with a reason.

**Why this priority**: Needed for real use, after the main path works.

**Independent Test**: Change the date of an invited activity, then cancel it.

**Acceptance Scenarios**:

1. **Given** answers received, **When** the date or time changes, **Then** guardians are told and asked again, and the earlier answers stay in history.
2. **Given** a change to the description or what to bring, **Then** answers stand.
3. **Given** a published activity, **When** it is cancelled with a reason, **Then** everyone invited or asked to supervise is told and it stays readable as cancelled.
4. **Given** a student added after invitations, **Then** their guardians can be invited alone.

### Edge Cases

- A student is in two chosen groups or also chosen alone: counted and invited once.
- Two guardians of one child answer differently: the latest answer before the deadline stands, both see the recorded answer, and the history keeps both.
- A guardian is also a supervisor, or also a teacher: each role sees only what that role allows; the supervisor request and the child's invitation are separate.
- A student has no verified recipient guardian: the student is flagged for the office, which records the answer.
- A student is 18 or over on the activity day: no guardian is invited or asked; the office records the student's answer.
- A guardianship ends or a student leaves the school: access and reminders stop; recorded answers stay in history.
- A student joins a chosen group after publishing: not added automatically.
- A guardian supervisor in no chat-enabled role: still joins only that activity's supervisors' group.

## Requirements *(mandatory)*

### Functional Requirements

**Activity and people**

- **FR-001**: Only the director and administrators MUST be able to create, edit, publish, cancel and follow all activities.
- **FR-002**: An activity MUST hold a name, place, one date, start and end time, and optionally a description for families and what to bring; it says whether guardian approval is required and, if so, the answer deadline, which cannot be after the activity starts.
- **FR-003**: An activity MUST be a draft, published, cancelled or past; drafts are visible to the direction only and send nothing. A draft can be discarded, which removes it from every list.
- **FR-004**: The direction MUST be able to invite whole groups and single students, with one deduplicated count; the invited list is fixed at selection and changes only by the direction.
- **FR-005**: The direction MUST be able to choose supervisors among the school's current teachers, staff and verified guardians, searched in one list and labelled by kind; students cannot supervise.
- **FR-006**: The product MUST show a chosen teacher's or staff member's sessions that overlap the activity and link to cover; it MUST NOT change any session by itself.
- **FR-007**: The activity page MUST offer the students, supervisors, conversation and details of the activity.

**Guardians and answers**

- **FR-008**: Invitation recipients MUST be the guardians 005 selects by default for a child-specific item (005 FR-029 to FR-031); one invitation per child.
- **FR-009**: Invitations MUST appear on the guardian's Home and on the child's page («الأنشطة»), never in «الرسائل».
- **FR-010**: Where approval is required, a recipient guardian MUST be able to agree or decline with an optional note, and change the answer until the deadline.
- **FR-011**: A student without an approval at the deadline MUST NOT count as a participant. Without the approval requirement, every invited student counts as a participant and no answer is asked.
- **FR-012**: The direction MUST be able to record or change an answer on a guardian's behalf at any time until the activity ends, keeping who answered, who recorded, when and how.
- **FR-013**: The direction MUST be able to remind all unanswered recipients, or one, on demand.
- **FR-014**: A guardian's note MUST be readable only by the direction and by confirmed teacher or staff supervisors. It may hold health information and MUST NOT appear in a push, a printed list, an export or an assistant-tool result.

**Following and printing**

- **FR-015**: The direction MUST see counts of approved, declined and unanswered students, and a list with search and filters by answer, each student's birth date, the recipient guardian and a call action for those holding the contact permission.
- **FR-016**: The direction MUST be able to print the participants or all invited students, with name, birth date, group, departure and return tick boxes and the confirmed supervisors; guardian phone numbers only when chosen by someone holding the contact permission. On the web the pupil list's own print does this (046): the view on screen chooses who («وافق» is the participants, «الكل» all invited), and guardian numbers are an action on a selection.

**Supervisors**

- **FR-017**: Each supervisor MUST be asked and able to accept or decline; the direction sees the state.
- **FR-018**: A confirmed supervisor MUST see the activity and its students' names, group and answer until the end of the activity day, and nothing else about them. This access is an explicit grant given by the activity, ends with it or on removal, and is checked at each read.

**Next steps and conversations**

- **FR-019**: After publishing, the product MUST propose inviting guardians, asking supervisors, creating a supervisors' group and creating a families' group; the first three ticked, the last not. Nothing is sent or created without confirmation, and each action remains available on the activity page.
- **FR-020**: The supervisors' group MUST follow the supervisor list. The families' group MUST contain only guardians of participating students, follow their answers, and never show one guardian's name to another (031 FR-006).
- **FR-021**: Activity groups MUST follow 031's rules (adults only, moderation, school opt-in). Students are never members. 031 is amended so a named guardian supervisor can join that one activity's group.

**Changes and records**

- **FR-022**: A change of date or time after invitations MUST notify and ask guardians and supervisors again; other changes leave answers as they are.
- **FR-023**: Cancelling a published activity MUST require a reason and notify everyone invited or asked.
- **FR-024**: Publications, changes, cancellations, answers and supervisor changes MUST keep actor and time; earlier values stay readable.
- **FR-025**: Registers of sessions that overlap a published activity MUST mark its participating students «في نشاط» so they are not reported absent by mistake; the mark does not fill the register.

**Across the product**

- **FR-026**: Every screen MUST exist on the web, Android and iPhone for the roles above, Arabic first, with the same labels and outcomes.
- **FR-027**: Invitations, supervisor requests, reminders, changes and cancellations MUST follow the school's notification rules and each person's preferences, with a discreet lock-screen text; the Home card exists whether or not an alert is delivered. The direction's notification center lists answers and supervisor replies.
- **FR-028**: No activity, person or answer of one school MUST be visible to or inferable by another.
- **FR-029**: The director's assistant tools MUST offer what the web offers on activities, within FR-014.
- **FR-030**: The demo school MUST include an upcoming activity with mixed answers and a past one, and every message it sends goes to the demo mailbox.
- **FR-031**: An invitation MUST stop offering an answer when the activity is cancelled, its date or time changes (a new invitation replaces it), the student is removed, or the activity day has passed.
- **FR-032**: Once a student has an answer, the invitation MUST show the answer and one action to change it («تغيير الردّ»), not the question and the two answer buttons.
- **FR-033**: On the web the direction MUST be able to record an answer for one student from the list in one action, as a phone answer of the first recipient guardian, and return to the same view and search. A student whose guardians are all unverified MUST read «لا وليّ أمر موثّق» with a link to the family tab.

### Notifications and recipients

| Event | Who is alerted |
|---|---|
| Invitation, reminder | The invited student's recipient guardians (FR-008) |
| Date or time changed, cancelled | Recipient guardians and supervisors |
| Supervisor request | That supervisor |
| Guardian answer, supervisor reply | No push; listed in the direction's notification center |

Publishing a draft, editing the description and printing alert nobody. Lock-screen text never names a student, a place or the activity.

### Key Entities

- **Activity**: the event itself: what, where, when, approval rule and deadline, state, cancellation reason, history.
- **Invited student**: a student on an activity, with the current answer.
- **Answer**: agree or decline by or for a guardian, with note, channel, actor and time; kept as history.
- **Supervisor**: a teacher, staff member or guardian asked to take part, with their reply.
- **Activity conversation**: the supervisors' or families' group linked to an activity.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A director prepares, publishes and invites for an activity with two groups and four supervisors in under 3 minutes on the web.
- **SC-002**: A guardian answers an invitation from Home in at most two taps.
- **SC-003**: From the activity page, the direction knows how many students are coming and who has not answered without opening anything else.
- **SC-004**: The list for the day is printed in under 30 seconds from the activity page.
- **SC-005**: Access checks find no case where an unrelated guardian, a removed or expired supervisor, or another school reads an activity's students.

## Assumptions

- One activity is on one day. Multi-day trips and repeating activities are later.
- Fees and payments for activities are out of scope (they would belong to 006).
- Roll call on the day in the app is out of scope; the printed list has tick boxes.
- A recorded in-app or office answer is enough approval for an outing; no signature upload. **To confirm with the founding school before rollout.**
- The activity does not book rooms and does not cancel or move sessions.
- Builds on 001 (roles), 002 (guardians, contact permission), 003 (groups), 004 (registers, cover), 005 (child-specific items), 017 (apps), 031 (group chat), 037 and 041 (notifications), 045 and 046 (lists and printing).
