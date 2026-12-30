# Feature Specification: School Inbox, Notices and Parent App

> **Amended by [054](../054-direct-messages/spec.md)** (FR-013, FR-014): staff also hold direct conversations with colleagues and guardians; guardians reply but do not start one; the director or an administrator reads one only after a report, with a recorded reason.

**Feature Branch**: `005-school-inbox`

**Created**: 2026-11-30

**Status**: Draft

**Amended**: 2026-12-20. Per-pupil guardian audience and child-specific items (User Story 8,
FR-029–FR-036), so that 038 (presence requests), 039 (extra-session notice) and 040 (behaviour notes)
can build on 005. Input: `design/mockups/038-040-review/index.html` and the NOTES.md of the 038 and
040 mockups.

**Input**: Converted from `docs/Manbitna-Product-Spec.md` section "The school inbox · صندوق رسائل
المدرسة" (including "What happens when a teacher presses send" and "First release and later
discussion") and step 3 of "The day the pilot should handle", plus the Arabic director brief
("صندوق رسائل المدرسة", "التطبيق والتنبيهات والاتصال المباشر").

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) replaces the email fallback of FR-026 and the "never email" rule of FR-034: email follows a per-category switch. It also adds an optional title to notices and private threads. Not built yet.

**Amended**: 2026-12-29 (usability audit). A notice cannot be sent to nobody and starts with no audience
(FR-037 to FR-040), «المرسل» holds only written notices (FR-041), private threads continue, read as a
conversation and carry the reader's own unread count (FR-042, FR-043), correction and archive are on the
notice (FR-044), and FR-015, FR-017, FR-019 and FR-020 change.

**Amended**: 2026-12-30 (with [037](../037-mobile-push-notifications/spec.md)). Opening an attendance
notice link (`/inbox/open/{locator}` or `GET /api/v1/inbox/links/{locator}`) resolves straight to the
actionable resource (`register`, `office_absence`, `my_absence`, `family_attendance`) while keeping
the notice in the inbox as history. `LinkTarget` also supports `activity_office`, `statement`,
`voice_lesson` (with `webPath`), and `destinationDate`.

## Clarifications

### Session 2026-11-30

- Q: May the director or administrators read private threads between a teacher and a family? → A: Only when needed, with the reason recorded and visible to the participants. (Founder decision 2026-11-30, question page.)
- Q: Who answers the office inbox day to day, and who phones families about urgent unacknowledged notices? → A: The administrator, with the director as backup. (Founder decision 2026-11-30, question page.)

### Session 2026-12-20

- Q: When a guardian has no active push destination and has opted in to email, do child-specific items also send FR-026's generic email? → A: Never. Child-specific items reach families only through the app (push, Home card, child's page) and office calls. (Founder decision 2026-12-20; FR-034.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A teacher sends one notice to two groups' families (Priority: P1)

The teacher of groups A and B writes "Wednesday's Arabic lesson moves to room 3" in Arabic, selects
both groups and chooses guardians (or students, or both), and sees a preview of the school, the
class labels and the number of unique recipients before publishing. A mother with children in both
groups receives one notice showing both class labels. Families see that the sender is the class
teacher, not the office.

**Why this priority**: This is the pilot's core communication moment and the scorecard's
"one notice to two groups" test.

**Independent Test**: With a guardian linked to children in both groups, publish one notice to both
groups' guardians; verify the recipient count, the single delivery to that guardian and the sender
label.

**Acceptance Scenarios**:

1. **Given** a guardian linked to children in groups A and B, **When** the teacher sends to both
   groups' guardians, **Then** the guardian receives exactly one notice listing both class labels.
2. **Given** the teacher is assigned to groups A and B only, **When** choosing an audience,
   **Then** no other groups are offered.
3. **Given** the preview shows 41 unique recipients, **When** published, **Then** exactly those 41
   recipients are saved as the audience at send time. If the audience changes after preview,
   publishing stops and the sender must confirm an updated preview.
4. **Given** the notice is a room change, **When** sent, **Then** the timetable is not changed;
   changing the timetable remains a separate, authorised action (feature 003).

---

### User Story 2 - A guardian opens, acknowledges and replies privately (Priority: P1)

The guardian receives a discreet push notification, taps it, signs in if needed and lands on the
notice. If the notice requests acknowledgement, the guardian explicitly acknowledges it. The
guardian asks a question about their son; this opens a private thread between the guardian and the
sender. Other families see neither the question nor any reply or contact details. If push is off,
the notice is still in the app's inbox, filterable by child.

**Why this priority**: The family side of the pilot scorecard: open from push, acknowledge once,
reply privately; an unrelated family cannot read it.

**Independent Test**: As a guardian with push enabled, open the notice from the push, acknowledge,
reply; as another guardian of the same group, verify the reply is invisible; disable push and verify
the notice is still in the inbox.

**Acceptance Scenarios**:

1. **Given** a push notification, **When** it appears on the lock screen, **Then** it shows no
   personal details beyond the school name and a generic prompt.
2. **Given** the guardian opens the notice but does not tap acknowledge, **When** the sender checks
   status, **Then** the guardian shows as opened, not acknowledged.
3. **Given** a private reply, **When** another guardian of the same group opens the notice,
   **Then** they see no replies and no contact details.
4. **Given** a guardian with two children, **When** they filter the inbox by one child, **Then** only
   notices concerning that child (and school-wide notices) appear.
5. **Given** a recipient has no active push destination and has opted in to email for this school
   role, **When** a new notice arrives, **Then** their verified sign-in address receives a generic
   prompt and a link that requires sign-in. Without consent or a verified address, the inbox still
   receives the notice.

---

### User Story 3 - The office announces to staff and families separately (Priority: P1)

An administrator sends school-wide announcements choosing among: all staff, teachers only, selected
staff, all authorised guardians, or selected groups of families and/or students. They can mark a
notice important, pin it until a date, and request acknowledgement.

**Why this priority**: The scorecard requires the administrator to reach staff and families
separately; it replaces paper notes and ad-hoc messaging groups.

**Independent Test**: Send one notice to teachers only and another to all guardians; verify each
audience receives only its notice and that pinned notices stay on top until their date.

**Acceptance Scenarios**:

1. **Given** a notice to "teachers only", **When** a guardian who is also a teacher views their
   guardian context, **Then** the notice is not in the guardian inbox but is in their teacher inbox.
2. **Given** a notice pinned until Thursday, **When** Friday comes, **Then** it is no longer pinned
   but remains in the inbox.
3. **Given** a sender composing a notice, **When** they choose an audience, **Then** they first
   choose the broad audience and see only the relevant choices for narrowing it; a staff audience
   can include everyone or selected staff, while groups require a selection of groups and recipients.
4. **Given** a saved draft, **When** it is reopened, **Then** its audience and narrowing choices
   are restored, and the preview continues to show the resolved audience before publication.
5. **Given** a long list of groups or staff, **When** the sender types a name, **Then** matching
   choices are suggested as they type, selected choices remain visible, and they can add or remove
   multiple choices without losing earlier selections. Arabic search ignores diacritics and common
   letter variants. A search with no matches is identified clearly.

---

### User Story 4 - Senders track acknowledgements and remind (Priority: P2)

The sender sees, per notice, who has not opened it, who opened it and who acknowledged it, and can
send a reminder to outstanding recipients only. For urgent unacknowledged notices, the office can
call the registered guardian directly; the call and the acknowledgement remain distinct events.

**Why this priority**: Acknowledgement only matters if the school can act on who has not seen a
notice.

**Independent Test**: Send a notice requesting acknowledgement to 10 guardians; have 6 acknowledge;
remind; verify only the 4 others receive the reminder.

**Acceptance Scenarios**:

1. **Given** 6 of 10 recipients acknowledged, **When** the teacher sends a reminder, **Then** only
   the 4 others receive it.
2. **Given** an urgent notice is unacknowledged by a guardian, **When** the office opens that
   recipient with the contact permission, **Then** it can call the registered guardian in one more
   tap. A follow-up assignee without that permission sees the status only, and the designated
   backup can call if they hold the permission.

---

### User Story 5 - Private enquiries reach the right person (Priority: P2)

A guardian starts a private enquiry with the office about their child. The office inbox shows it,
assigns it to a named staff member and marks it open or resolved. Replies to office notices also
land in the office inbox as private threads.

**Why this priority**: Without assignment, family questions get lost in a shared inbox.

**Independent Test**: As a guardian, start an enquiry; as administrator, assign it and resolve it;
verify the guardian sees replies and that other staff without access do not.

**Acceptance Scenarios**:

1. **Given** a new enquiry, **When** an administrator assigns it to a colleague, **Then** the
   colleague sees it in their open items.
2. **Given** a resolved enquiry, **When** the guardian replies again, **Then** it reopens.

---

### User Story 6 - Correct or archive a sent notice (Priority: P2)

An administrator (or the sender within their rights) corrects a notice. A significant correction is
shown to recipients as corrected and may request a fresh acknowledgement. Archiving removes a notice
from active views while keeping its history.

**Why this priority**: Mistakes in sent notices (wrong room, wrong date) are inevitable.

**Independent Test**: Correct a sent notice as significant with re-acknowledgement; verify recipients
see the correction marker and previous acknowledgements are reset for the new version.

**Acceptance Scenarios**:

1. **Given** a significant correction, **When** a recipient opens the notice, **Then** they see that
   it was corrected and when, and are asked to acknowledge again if requested.
2. **Given** a minor correction (typo), **When** published, **Then** acknowledgements are kept.

---

### User Story 7 - Students read their class notices (Priority: P3)

A student with an account reads notices addressed to their enrolled groups and acknowledges when
asked. If the school enables it for their age group, they can ask staff a question privately.
Student-to-student messaging is not offered.

**Why this priority**: Student accounts are optional per school and per student.

**Independent Test**: Send a notice to students of group A; sign in as a student of group A and of
group B; verify only the first sees it.

**Acceptance Scenarios**:

1. **Given** student questions are disabled for an age group, **When** a student of that group opens
   a notice, **Then** no reply action is offered.
2. **Given** a student is within an enabled age group, **When** they start an office enquiry about
   themselves or reply to a notice, **Then** it reaches only the designated staff.

---

### User Story 8 - The school writes to the guardians of named pupils (Priority: P1)

*Amended 2026-12-20.* The office picks one or more pupils and addresses "the guardians of these
pupils". The preview lists each pupil with the guardians who will receive it, and the office can
untick one. Each family gets its own copy about its own child. When the copy is a child-specific
item (a presence request in 038, a behaviour note in 040), the guardian finds it on Home while it is
open and in a list on that child's page, never in الرسائل. The push opens it directly.

**Why this priority**: 038, 039 and 040 all reach families this way. Until now 005 could only
address whole groups.

**Independent Test**: As an administrator, address one child-specific item to two pupils, one with
two linked guardians, and untick one guardian. Check the preview, the saved audience, that a sibling's
guardian gets one copy per child, and that the item opens from the push, the Home card and the child's
page but not from الرسائل.

**Acceptance Scenarios**:

1. **Given** pupil X has two currently linked guardians and pupil Y has one, **When** the
   administrator addresses the guardians of X and Y, **Then** the preview lists X with two guardians
   and Y with one, 3 recipients in all. Unticking one of X's guardians leaves 2, and the send keeps
   who unticked whom and when.
2. **Given** an item type that teachers may send, **When** a teacher picks pupils, **Then** only
   pupils in their currently assigned groups are offered, the preview shows how many guardians each
   pupil has, and the teacher cannot add or untick a guardian.
3. **Given** a guardian linked to selected siblings A and B, **When** the item is sent, **Then** they
   get one copy for A and one for B, each naming only its own child. A guardian of A alone never sees
   B's name, class label or copy.
4. **Given** a child-specific item that waits for the guardian's answer, **When** the guardian taps
   the push, **Then** the item opens directly after sign-in. It stays a Home card until its item type
   closes it and stays listed on the child's page after that. It never appears in الرسائل, with or
   without push.
5. **Given** the guardian's link to the child ends after the send, **When** they try to open the
   item from the push, Home or the child's page, **Then** it is unavailable.

---

### Edge Cases

- A guardianship ends after a notice was sent: the former guardian can no longer open it, even
  though they were in the saved audience (access is re-checked at read time).
- A teacher's assignment to a group ends: they can no longer post to that group; their past threads
  stay readable by their participants, and other staff may open them only as FR-014 allows.
- A guardian is linked to a child in a selected group and is also a staff member in the selected
  staff audience: they receive the notice once per context (staff inbox and guardian inbox).
- A notice is sent to a group with no guardians who have the app: the notice is stored; the sender
  sees zero opened, and the office can call.
- A reply contains a phone number or personal detail: it stays within the private thread.
- A recipient has the app in a different language: the notice is shown as written (Arabic); the
  interface around it follows the recipient's language.
- A sender closes the app mid-draft: the draft is kept.
- A selected pupil has no currently linked guardian, or the sender unticks all of them: the preview
  flags that pupil, and publishing needs the sender to confirm that this family will not receive it.
  The office can still call.
- A guardian of a selected pupil has no app or account: they stay in the saved audience, show as not
  reached in tracking, and the office can call them (FR-020).

## Requirements *(mandatory)*

### Functional Requirements

**Composing and audiences**

- **FR-001**: School administration MUST be able to address all staff, teachers only, selected
  staff, all authorised guardians, or selected groups of families and/or students.
- **FR-002**: A class teacher MUST be able to address one or more of their currently assigned
  groups, choosing students, authorised guardians or both, and to contact one linked family
  privately. Feature 004's explicit, time-limited cover announcement grant permits group notices
  for its named group while current.
- **FR-003**: Composition MUST support Arabic text with correct RTL and mixed-direction content;
  drafts MUST be saved. If connectivity drops mid-edit, the same signed-in editor MUST be
  able to resume their pending draft after closing the app.
- **FR-004**: Before publishing, the sender MUST see the school, the selected class labels and the
  unique recipient count.
- **FR-005**: System MUST deduplicate recipients so a guardian linked through several selected
  groups receives one notice showing all relevant class labels. *Amended 2026-12-20:* child-specific
  items are never merged across pupils (FR-031).
- **FR-006**: The audience MUST be saved at send time; access MUST be re-checked at read time after
  guardianship or staff changes.
- **FR-007**: A notice MAY be marked important, pinned until a date, and set to request
  acknowledgement.
- **FR-007a**: The web composer MUST present broad audiences first and show the applicable
  narrowing choices only for the chosen audience. Choosing specific staff is optional for the
  staff audience; groups require one or more groups and a recipient type. Changing audience MUST
  NOT add recipients from a hidden choice. Saved drafts and the existing preview retain their meaning.
- **FR-007b**: The web composer MUST provide searchable, keyboard-operable suggestions for selecting
  groups and individual staff, with retained visible selections and Arabic-normalized matching. Search
  text MUST NOT change the saved audience. Existing authorization and preview rules still apply.

**Receiving**

- **FR-008**: Each notice MUST show whether it comes from the school office or a named class teacher.
- **FR-009**: Families MUST be able to filter their inbox by child. *Amended 2026-12-20:*
  child-specific items are not in the inbox; the child's page lists them (FR-033).
- **FR-010**: For eligible recipients with an active push destination and permission, the product MUST attempt
  discreet push (school name and a generic prompt, no personal details) that opens the notice after
  sign-in, subject to mandatory and optional category policy in [037](../037-mobile-push-notifications/spec.md).
  Push delivery is best effort; a disabled optional category suppresses its push while mandatory
  categories have no in-product off switch. [041](../041-notification-center/spec.md) specifies browser
  opt-in and delivery for eligible roles and preserves the existing source destinations and email rules.
- **FR-011**: The inbox MUST keep every notice regardless of push status, with an unread count.
  *Amended 2026-12-20:* for child-specific items the child's page list gives the same guarantee
  (FR-033).
- **FR-012**: Only an explicit action by the recipient MUST count as acknowledgement; opening is
  recorded separately.

**Replies and threads**

- **FR-013**: Guardians MUST be able to reply privately to the office or to the class teacher, or
  start a private enquiry with the office about their child.
- **FR-014**: A private thread MUST be visible only to its participants. The director or an
  administrator MAY open one only when needed, after recording a reason; the reason, who opened it
  and when MUST be shown to the participants in the thread and written to the audit trail.
- **FR-015**: Office threads MUST be assignable to a named staff member and marked open or resolved.
  *Amended 2026-12-29:* the assignment control MUST show the current assignee, assigning to the same
  person changes nothing, and a reassignment MUST be confirmed to the person who did it.
- **FR-016**: Other families MUST never see private replies, participants' contact details or
  recipient lists. Only a separate, deliberately published discussion post may be shared under
  [031 FR-001–003](../031-school-conversations/spec.md). Existing replies always stay private.
- **FR-017**: Students MAY ask staff questions only if enabled by the school for their age group;
  student-to-student messaging MUST NOT be offered. *Amended 2026-12-29:* an enrolled adult learner MAY
  always send an office enquiry about their own record and reply to notices about themselves. Whoever may
  not write is not shown the action.

**Tracking and follow-up**

- **FR-018**: Senders MUST see per notice: not opened, opened, acknowledged, and sent history.
- **FR-019**: Senders MUST be able to remind outstanding recipients only. A reminder appears on
  their existing notice in the inbox while it remains outstanding, including with alerts off.
  *Amended 2026-12-29:* for a notice that asks for no acknowledgement, outstanding recipients are those
  who have not opened it. Recipient status MUST show, for a guardian, the pupil or pupils the notice
  concerns, within the viewer's reach, and no phone number.
- **FR-020**: For urgent notices, the office MUST be able to call the registered guardian from the
  recipient status view under feature 002's separate contact permission. An urgent notice is
  marked important and requests acknowledgement. The call is recorded as a contact event distinct
  from acknowledgement.
- **FR-021**: By default the office inbox and the follow-up of urgent unacknowledged notices MUST
  be assigned to the school's administrator, with the director as backup; the school can change
  these assignments in its settings.

**Corrections**

- **FR-022**: Administrators MUST be able to archive or correct a notice; senders may correct their
  own notices within school policy.
- **FR-023**: A significant correction MUST be visibly marked to recipients and MAY request a fresh
  acknowledgement; earlier versions MUST remain in history.

**Parent app**

- **FR-024**: Parents MUST be able to install the app from the school invitation, sign in, and allow
  or refuse push notifications.
- **FR-025**: The app MUST open in the inviting school's branded workspace (name, logo, palette,
  typeface; see feature 001 FR-004).

**Outbound channels and demo**

- **FR-026**: The product MUST offer optional email for newly published notices, reminders and
  significant corrections when the recipient has no active push destination in that school role.
  Turning off an optional push category alone does not make an active destination inactive and MUST
  NOT trigger email fallback. *Amended 2026-12-20:* never used for child-specific items (FR-034).
  Email is off by default. It requires the recipient's opt-in and verified sign-in address.
  Each email contains the school name, a generic prompt and a link requiring sign-in, with no
  notice text or personal details. Consent and access are checked again at dispatch.
  *Amended 2026-12-25:* it may also carry the store sentence of
  [023](../023-install-school-app/spec.md) FR-015.
- **FR-027**: Every push or email the demo would send MUST appear in that visitor's own demo
  mailbox under its channel. Demo builds MUST use mailbox-backed implementations for both
  channels and MUST send neither externally (feature 010 FR-012).
- **FR-028**: Feature 005 MUST deliver the inbox items and attempt discreet push for feature 004
  absence, cover, register reminder and released attendance events, subject to the category and
  permission rules in [037](../037-mobile-push-notifications/spec.md). The audience MUST be
  re-resolved from current relationships and attendance preferences at delivery. Optional email
  in FR-026 is for school notices and their follow-ups.
  *(Amended 2026-12-29, 003 FR-025, 004 FR-041.)* It also delivers a published one-off change and a published
  holiday: to the affected teachers as a mandatory staff alert, and to the guardians of the affected groups,
  unless unticked, as an automatic non-urgent notice. The direction's notice about a reported absence carries
  an action that opens the cover desk on that date, for a reader who may open it.

**Per-pupil guardian audience and child-specific items** *(amended 2026-12-20, for 038, 039 and 040)*

- **FR-029**: A sender MUST be able to address "the guardians of these pupils" by selecting one or
  more pupils within their reach. For each pupil the default recipients are every guardian with a
  current verified 002 link to that pupil, the same qualifying link FR-006 and the Access Boundaries
  use. The payer, charges and attendance-update flags do not restrict it. The feature that defines
  an item type MAY narrow that default (038, for example, preselects guardians who receive attendance
  updates) and says who may send it. School administration MAY use this audience for any pupil
  enrolled in the school. A teacher MAY use it only for pupils currently in one of their assigned
  groups, or in a group they currently cover under a 004 cover assignment, for as long as that cover
  lasts *(cover amended 2026-12-20 after the spec cross-check)*, and only for item types that allow
  teachers to send.
- **FR-030**: Before publishing, school administration MUST see each selected pupil with the
  guardians who will receive it (name and relationship, no contact details), MAY untick any of them
  and MAY tick any other currently linked guardian of that pupil. Each change is kept with the send,
  with actor and time. A teacher sees only the number of recipients per pupil and MUST NOT add or
  untick guardians. A pupil left with no recipient is flagged, and publishing needs the sender's
  confirmation. FR-004's preview and FR-006's send-time snapshot apply.
- **FR-031**: A child-specific item MUST be addressed per pupil. A guardian of several selected pupils
  receives one copy per pupil, not one merged copy. A copy names only its own child and never shows
  another pupil, the recipient list, recipient counts or another family's answer. Whether co-guardians
  of the same child see each other's answer is left to the item type.
- **FR-032**: A child-specific item is a 005 delivery whose type a later feature defines (038 presence
  requests, 040 behaviour notes). It reuses 005's send-time snapshot and read-time re-check (FR-006),
  opened and acknowledged tracking (FR-012, FR-018), reminders to outstanding recipients only
  (FR-019; for these items the reminder shows on the Home card and the child's page entry), the private reply to the sender, or to the participant the item type names (040: the note's author), and its review rules (FR-013, FR-014, FR-016), corrections
  (FR-022, FR-023), calling from tracking (FR-020) and the audit trail. The item type adds its own
  answer, states and closing rule. An answer counts only when the guardian gives it explicitly, as
  with acknowledgement. Each item type defines the office view where it is tracked; that view shows
  FR-018's per-recipient states within the viewer's current reach.
- **FR-033**: A child-specific item MUST NOT appear in الرسائل, its unread count or its child filter.
  An item that waits for the guardian's answer or acknowledgement MUST appear as an action card on the
  guardian's Home while it is open; the item type says when it closes. Open urgent presence requests sit above
  the child's day. Every other open item sits below today's status, newest first. An answered invitation
  shows as one line. Every card names its child *(order amended 2026-12-29)*. Every child-specific item the
  guardian can still open MUST be listed on that child's page, open items first, then past items,
  newest first. This list keeps every item whatever the push or email outcome, so it plays the role
  FR-011 and constitution VII give the inbox. The private reply thread opens from the item.
- **FR-034**: The push for a child-specific item MUST open that item directly after sign-in and
  re-authorisation, never الرسائل. Its category and wording follow 037 (FR-015 to FR-021). FR-026's
  email fallback MUST NOT apply to child-specific items: they reach families only through the app
  (push, Home card, child's page) and office calls. FR-027's demo mailbox applies to their pushes.
- **FR-035**: Child-specific items reach guardians only. A student account does not receive them
  unless a later item type says so. A guardian who is also staff receives them in the guardian
  context only.
- **FR-036**: The per-pupil audience MAY also address an ordinary notice, which stays in الرسائل.
  FR-031's rule applies to its text and labels: it shows no other pupil's name, and a guardian of two
  selected pupils sees only their own children's class labels.

**Reaching the intended people, and private threads that read as conversations** *(added 2026-12-29)*

- **FR-037**: A notice MUST NOT be published when its audience resolves to no recipient, except the
  selected-pupils audience confirmed under FR-030. The preview MUST say how many guardians in the
  selection are left out because their link to the pupil is not verified, and offer the office the way to
  verify them. A teacher sees that count only.
- **FR-038**: The composer MUST NOT preselect an audience. Choosing groups preselects guardians as the
  recipient type. Opening the composer saves nothing until there is text or a deliberate save.
- **FR-039**: The review and every summary of an unsent notice MUST name the audience: recipient type,
  classes and, once resolved, the count. The review replaces the form.
- **FR-040**: After publishing, the product MUST confirm that the notice was sent and to how many people.
- **FR-041**: A sender's sent list holds only notices a person wrote; automated notices are not listed
  there. School administration also sees colleagues' written notices, each with its author's name; no other
  reader learns that name.
- **FR-042**: A second private reply to the same notice about the same child continues the existing thread,
  and the notice offers that thread instead of an empty form.
- **FR-043**: A family participant sees the messages and recorded reviews of a thread, not its opening,
  assignment and resolution events, nor who is in charge (a member who answers signs their message). A thread reads oldest first,
  and its header names the other party, the child and the notice. Each participant's unread position is
  their own: no one else, participant or not, can see it.
- **FR-044**: Correcting and archiving a sent notice MUST be offered on the notice itself to those who may.
  Its history is read only.

### Access Boundaries

- Each school role has a separate inbox. Saved recipients are deduplicated by person and role.
  An eligible guardian without an app or account still belongs to the saved audience. An inbox
  becomes available once that person has an active guardian membership and a current link.
- A family or student must still have a current qualifying relationship to the saved child or
  student at each read. A new child link or group membership cannot add a recipient to a sent
  notice. Ended memberships and expired substitutes lose their associated access.
- A private thread requires active participation, an active office assignment, or the recorded
  director or administrator review in FR-014. A family participant's qualifying child link
  must remain current. A teacher participant with an active teacher role can read their own past
  threads after a group assignment ends. Opening another person's thread for review grants no
  right to reply or see contacts.
- Senders and authorised office staff can see recipient status within their current reach.
  Selecting an audience exposes counts and class labels only. Support access never substitutes
  for participation or the recorded school-office review.
- *Amended 2026-12-20:* the per-pupil preview shows guardian names and relationships only to school
  administration, which already sees them under 002; a teacher sees counts per pupil. A copy of a
  child-specific item needs a current qualifying link to its own pupil at each read. Holding a
  sibling's copy, or a copy of another item, grants nothing.

### Key Entities

- **Notice**: a message from the school office or a teacher, with body, sender, flags (important,
  pinned until, acknowledgement requested), version history and status (draft, published,
  archived).
- **Audience selection**: the sender's selection (staff sets, groups, recipient types, or pupils with
  their ticked and unticked guardians) and the resolved recipient snapshot at send time.
- **Child-specific item** *(amended 2026-12-20)*: a delivery about one pupil to that pupil's
  guardians, with an item type defined by a later feature, an open or closed state, and the item
  type's own answer. Shown on Home while open and on the child's page, never in الرسائل.
- **Delivery**: one recipient's copy of a notice with state (delivered, opened, acknowledged),
  timestamps, linked children/class labels, push outcome.
- **Thread**: a private conversation tied to a notice or an enquiry, with participants, assignee and
  status (open, resolved).
- **Message**: one post in a thread.
- **Reminder**: a follow-up sent to outstanding recipients of a notice.
- **Device registration**: a recipient's permission and target for push notifications.
- **Draft recovery**: a transient pending edit keeps the draft recoverable for its author on
  the same device and signed-in school role.
- **Email preference**: the recipient's consent for their school role, using the existing verified
  account address. Device targets and consent are stored solely to deliver and control alerts.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An administrator reaches staff and families separately, and a teacher reaches two
  assigned groups in a single notice, in the pilot.
- **SC-002**: A linked parent opens a notice from a push, acknowledges once and replies privately,
  in under 1 minute, without help.
- **SC-003**: With push disabled, 100% of notices remain in the guardian's inbox.
- **SC-004**: Zero cases where an unrelated family can read a notice, reply, recipient list or
  contact detail in the agreed checks.
- **SC-005**: A teacher composes and sends a two-group notice in under 2 minutes on a phone.
- **SC-006**: Reminders reach only outstanding recipients in 100% of checks.
- **SC-007**: Both demo channels produce the expected in-copy mailbox entry per logical dispatch
  across a replay, with zero external sends and zero entries visible in another visitor's copy.
- **SC-008** *(amended 2026-12-20)*: In the agreed checks, zero copies of a child-specific item or
  per-pupil notice show another family's child, and with push disabled 100% of child-specific items
  stay listed on the child's page for their current guardians.

Automated acceptance covers two schools, unrelated children, a sibling under another payer,
expired substitutes, dual-role context, immutable corrections and their audit records, RTL
rendering, and both demo channels. An Arabic-speaking school user reviews the notification,
error and inbox copy before release.

## Assumptions

- Notices are text; attachments (images, PDFs) are out of scope for the first release.
- SMS is a later option. The pilot uses the in-app inbox, push, opt-in email fallback and office
  phone calls.
- The [031 proposal](../031-school-conversations/spec.md) covers opt-in moderated adult
  discussions. Personal matters stay in private threads.
- One downloadable Manbitna parent app serves all schools; the invitation opens the right branded
  workspace (feature 001).
- Default policy: students cannot start questions; schools can enable it per age group.
- Feature 004 supplies attendance and cover events and contact attempts. Feature 010 supplies
  the isolated demo copies and their mailbox.

Private thread alerts follow [037 FR-001 and FR-004](../037-mobile-push-notifications/spec.md), including routing an unassigned enquiry to the authorized office handover list.
