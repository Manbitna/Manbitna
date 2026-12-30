# Feature Specification: Direct messages and findable conversations

**Feature Branch**: `054-direct-messages`

**Created**: 2026-12-26

**Status**: Draft

**Input**: User description: "Staff can send private direct messages to any colleague or guardian from anywhere they see that person, and the Messages tab is redesigned on web, Android and iPhone so conversations are easy to find. Students are out of scope."

**Mockups**: [`design/mockups/054-direct-messages/`](../../design/mockups/054-direct-messages/), approved by the founder on 2026-12-26 after five rounds.

**Amends**: [005](../005-school-inbox/spec.md) FR-013 and FR-014, [031](../031-school-conversations/spec.md) FR-004, FR-012 and FR-013, and [033](../033-mobile-school-hub/spec.md) FR-015 and FR-016.

## Clarifications

### Session 2026-12-26

- Q: Who may start a direct message? → A: The office (director, administrator, finance officer) with any staff member and any guardian. Teachers with any staff member and with guardians of the pupils they currently teach.
- Q: Are students included? → A: No. A later feature.
- Q: Who sees a direct message written by an office member? → A: Only the two people. Anyone else needs a recorded reason (005 FR-014). The school office enquiry queue stays as it is.
- Q: May a guardian start a direct message? → A: No. They reply, and keep the office enquiry.
- Q: One conversation per pair of people, or per child? → A: Per pair.
- Q: Where do existing private threads and notice discussions appear? → A: In the same conversation list, keeping their own rules.
- Q: Read receipts? → A: No.
- Q: Does switching group chat off switch off direct messages? → A: No.
- Q: What about someone who has not joined the app? → A: Listed and marked «لم ينضم بعد», with a call action instead of sending.
- Q: How is a direct message reported? → A: It is listed for the director and administrators, who use the reviewed access. They can mark it reviewed or dismissed.
- Q: Alerts? → A: A discreet push that can be muted per conversation; email follows the 050 per-category switch.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Write to a colleague or guardian (Priority: P1)

The director needs to tell one teacher, or one pupil's father, something that concerns only them. They open «رسالة جديدة», type a name, tap it and write. Today there is no way to do this without publishing a notice.

**Why this priority**: it is the missing capability the school asked for.

**Independent Test**: as director, teacher and finance officer, send a message to a colleague and to a guardian, reply as the recipient, and check that a third person sees nothing.

**Acceptance Scenarios**:

1. **Given** an office member, **When** they pick any staff member or guardian, **Then** the conversation between the two opens and they can write.
2. **Given** a conversation already exists between two people, **When** either picks the other again, **Then** the same conversation opens.
3. **Given** a teacher, **When** they look for a guardian of a pupil they do not teach, **Then** that guardian is not offered.
4. **Given** a new conversation with no message yet, **When** the recipient opens their list, **Then** it is not there.
5. **Given** a guardian who received a message, **When** they open it, **Then** they can reply, and they have no way to start a message to a person.
6. **Given** a person who has not joined the app, **When** they are picked, **Then** they are marked «لم ينضم بعد» and calling is offered instead of sending.

---

### User Story 2 - Find a conversation (Priority: P1)

Staff open «الرسائل» and find private messages, groups, office enquiries and official discussions in one list, newest first. They narrow it by kind or search by a name, a class or words said.

**Why this priority**: a message nobody can find again is as good as unsent.

**Independent Test**: with a mix of conversation kinds, find a given private message, a group and a discussion on web, Android and iPhone.

**Acceptance Scenarios**:

1. **Given** conversations of several kinds, **When** the list opens, **Then** all of them appear together, newest activity first, each saying who or what it is.
2. **Given** the kind switch (الكل، الخاصة، المجموعات، النقاشات), **When** one is chosen, **Then** only that kind shows.
3. **Given** a search, **When** text is typed, **Then** results come as matching conversations, then people with no conversation yet, then messages containing the text.
4. **Given** the filter button, **When** unread, enquiries or hand-over is chosen, **Then** the list shows only those.

---

### User Story 3 - Message from wherever the person is (Priority: P2)

While reading a pupil's page, the administrator taps «مراسلة» next to a guardian and lands in that conversation. From the conversation, «الملف» leads back to the person.

**Why this priority**: it removes the detour through the Messages tab, but Story 1 already works without it.

**Independent Test**: from each entry point in FR-014, reach the conversation in one action, then return to the person's page.

**Acceptance Scenarios**:

1. **Given** a page showing a person the viewer may write to, **When** they tap «مراسلة», **Then** the conversation is created if needed and opened.
2. **Given** a person the viewer may not write to, **When** the page is shown, **Then** no «مراسلة» action appears.
3. **Given** a private conversation, **When** the viewer taps «الملف», **Then** the other person's page opens, if the viewer may see it.

---

### User Story 4 - Create a group, announcement or official discussion (Priority: P2)

One button creates everything. The group audience is picked from a short sectioned list instead of one long list of options, and an official discussion is its own choice instead of a checkbox at the bottom of the announcement form.

**Why this priority**: these exist today but are hard to use or to discover.

**Independent Test**: as director, create each of the three from «رسالة جديدة» on web and phone; as finance officer, see none of them.

**Acceptance Scenarios**:

1. **Given** a director, **When** they open «رسالة جديدة», **Then** «مجموعة جديدة», «إعلان» and «نقاش رسمي» are listed above the people, and typing leaves only matching people.
2. **Given** the group audience picker, **When** «جميع موظفي المدرسة» is ticked, **Then** all staff are chosen; **When** it is opened and two names are ticked instead, **Then** it shows as partly chosen and only those two count.
3. **Given** chosen audiences, **When** they overlap, **Then** the count shown counts each person once.
4. **Given** the school has discussions turned off, **When** the director opens «رسالة جديدة», **Then** «نقاش رسمي» is shown unavailable with a link to the setting.

### Edge Cases

- A teacher no longer teaches a guardian's child: the conversation stays readable by both, and neither can send until one of them may write to the other again.
- A guardian link ends, or a membership ends: that person loses the conversation; the other keeps the history read-only.
- A person holds two roles in the school (teacher and guardian): the conversation belongs to the role it was addressed to, and never shows under the other.
- A guardian has children in several classes: one conversation per staff member, not one per child.
- Two people start the same conversation at the same moment: only one exists.
- A message is retried after a lost connection: it appears once.
- A search by name uses Arabic matching across diacritics and letter variants.
- An existing per-child private thread between the same two people stays separate from their direct message.

## Requirements *(mandatory)*

### Functional Requirements

**Who may write to whom**

- **FR-001**: Directors, administrators and finance officers MUST be able to start a direct message with any staff member or guardian of their school.
- **FR-002**: Teachers MUST be able to start a direct message with any staff member, and with guardians holding a verified, current link to a pupil the teacher currently teaches.
- **FR-003**: Guardians MUST be able to read and reply to direct messages sent to them, and MUST NOT be able to start one. Their office enquiry (005 FR-013) is unchanged.
- **FR-004**: Students MUST NOT be offered as recipients or senders of direct messages.
- **FR-005**: The right to write MUST be checked again at every send. When it is lost, the conversation becomes read-only for those who keep access to it.

**Conversations**

- **FR-006**: Between two people there MUST be at most one direct conversation. Opening it again returns the same one.
- **FR-007**: A conversation with no message MUST appear only to the person who opened it, and only while they are in it.
- **FR-008**: A direct message MUST be visible only to its two participants. The director or an administrator who is not a participant MAY open one only under 005 FR-014: a recorded reason, shown to both participants and written to the audit trail. The conversation MUST say this on screen.
- **FR-009**: Either participant MUST be able to report a message of the conversation; the report is listed for the director and administrators, and it is from the report that the reviewed access of FR-008 is reached.
  A report MUST be closable as reviewed or dismissed by the director or an administrator.
- **FR-010**: The product MUST NOT show read receipts.
- **FR-011**: A recipient who has not joined the app MUST be listed and marked, with calling offered instead of sending, subject to the viewer's right to see the number.
- **FR-012**: Direct messages MUST work whether or not the school has turned group chat or discussions on (031 FR-011).
- **FR-013**: A new direct message MUST send a discreet push (005 rules, no message text), which the participant can mute per conversation. Email follows the 050 per-category switch.

**Reaching a conversation**

- **FR-014**: Wherever a viewer sees a person they may write to, a «مراسلة» action MUST open the conversation in one step: teacher and employee pages and directory rows, pupil page guardians, guardian and family pages, group page teachers and guardians, the people directory, search and actions, the absence call sheet and follow-up, activity supervisors, and the tuition payer page.
  *Amended 2026-12-29*: the action MAY open the conversation with a draft in the message field. The person edits and sends it; opening sends nothing. A group page also offers, to those who may publish to that
  group, writing a notice to that class (005 FR-038).
- **FR-015**: A direct conversation MUST link to the other person's page when the viewer may see that page.

**The Messages destination**

- **FR-016**: «الرسائل» MUST open on one conversation list holding direct messages, existing private threads, group rooms and official discussions, newest activity first. Announcements and suggestions keep their own tabs.
- **FR-017**: Each row MUST show the other person or the room's name, their role or the kind, the last message, when, and the unread count.
  *Amended 2026-12-29*: a private thread's row names the other party, the notice subject or title when there is
  one and the child, shows the last message and the viewer's own unread count. To a family, the other party of an
  office thread is the school's administration, never the member in charge. A thread offered for hand-over names
  nobody and shows nothing of its content.
- **FR-018**: The list MUST offer a kind switch (all, private, groups, discussions) and, behind a filter button, unread, enquiries and hand-over, each only to those who have them.
- **FR-019**: Search MUST return matching conversations, then people the viewer may write to who have no conversation yet, then messages containing the text (old private threads are found by name, notice subject and child), never anything the viewer may not read.
- **FR-020**: The Messages count MUST add unread announcements and unread conversations, old private threads included; muted conversations add nothing.
- **FR-021**: Existing private threads MUST keep their participants, assignment, resolution and review rules unchanged; only where they are listed changes.

**Creating**

- **FR-022**: «رسالة جديدة» MUST be one list with one search: the things the viewer may create («مجموعة جديدة», «إعلان», «نقاش رسمي»), then the people they may write to, by section. Typing leaves only matching people.
  *Amended 2026-12-29*: a guardian's row names their pupils and classes, limited to what the viewer may see, and a
  pupil's name finds their guardians.
- **FR-023**: What may be created MUST stay as 005 and 031 define it. A guardian's button remains the office enquiry.
- **FR-024**: The group audience picker MUST offer, on web and phones: all staff as a parent that can be opened to choose by name, teachers only, class guardians and class teachers. It MUST show chosen audiences as removable chips with the deduplicated count.
- **FR-025**: «نقاش رسمي» MUST open the announcement composer with discussion on; the composer lets the sender switch between announcement and official discussion. 031 FR-001 and FR-002 limits are unchanged, and the choice is shown unavailable when the school has discussions off.

**Surfaces and demo**

- **FR-026**: Web, Android and iPhone MUST offer the same screens and actions, Arabic first and right to left.
- **FR-027**: The director's agent access (026) MUST be able to list, read and send the director's own direct messages, under the same rules.
- **FR-028**: The demo school MUST contain fictional direct messages, and every alert they cause MUST land in the demo mailbox only.

### Key Entities

- **Direct conversation**: exactly two school members, their messages, and each one's unread position and mute.
- **Message**: author, time, text. Never edited in place; corrections are new records.
- **Review record**: who opened a conversation they are not part of, when and why.
- **Report**: who reported which conversation, when.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A director sends a message to a named guardian within 20 seconds of opening the app.
- **SC-002**: From a page showing a person, staff reach the conversation with them in one action.
- **SC-003**: At least 4 of 5 staff find a private message from the past week within 15 seconds.
- **SC-004**: Zero unauthorised disclosures in the access matrix, including another school, a third person, an ended assignment and an ended guardian link.
- **SC-005**: A director creates a group for one class's guardians and the teachers in under one minute.

## Assumptions

- "Staff" means members with a staff role in the school: director, administrator, finance officer, teacher. An employee without an app account is listed as not joined.
- Administrators can open a director's direct message under the reviewed access, as 005 FR-014 already allows for private threads. A stricter rule would be a change to this spec.
- Messages are text only, up to 2,000 characters, the limit group chat already has.
- Retention follows the school's existing rule for private threads.
- Operator impersonation (053) sees what the member sees, as the constitution states.
- Depends on 005, 031, 033, 037, 050 (email switch) and 051.
