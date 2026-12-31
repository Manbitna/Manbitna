# Feature Specification: Invite from anywhere

**Feature Branch**: `057-invite-anywhere`

**Created**: 2026-12-27

**Status**: Draft

**Input**: User description: "The direction and office staff invite any person without an account in one or two taps from every place that person appears, on web, Android and iPhone, with one redesigned invite form."

**Approved screens**: [mockup](../../design/mockups/057-invite-anywhere/index.html) and its
[notes](../../design/mockups/057-invite-anywhere/NOTES.md) (founder, round 6, 2026-12-27).

Throughout, an **inviter** is someone allowed to manage invitations today. This feature gives no one
new rights and changes no access rule.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Invite the person in front of you (Priority: P1)

An inviter looking at a list or a person's page sees who has no account and invites them there,
without going to the People page and finding them again.

**Why this priority**: It is the request. Today only the People page can invite, so most missing
accounts are noticed and left.

**Independent Test**: From the teachers list and from a teacher's page, invite a teacher who has an
email and no account. The invitation is sent and both places show it as sent.

**Acceptance Scenarios**:

1. **Given** a teacher with an email and no account, **When** the inviter taps invite on their row,
   **Then** the invitation is sent with the teacher role, a confirmation offers to cancel it, and the
   row shows it as sent without leaving the page.
2. **Given** a teacher, guardian or student page of someone with no account, **When** the inviter
   opens it, **Then** an invite button is shown; **Given** they have an account, **Then** it is not.
3. **Given** a person with no email, **When** the inviter taps invite, **Then** one form asks for the
   email, saves it on the person and sends.
4. **Given** a sent invitation, **When** the inviter opens the row's menu, **Then** they can send it
   again or cancel it.
5. **Given** someone who may not manage invitations, **When** they open the same pages, **Then** they
   see no invite control and no invitation state.

---

### User Story 2 - One invite form that does not get in the way (Priority: P1)

When the person, email or role is not already known, the inviter gets one short form: type a name,
pick it, send.

**Why this priority**: Today's form needs a search, a button and a second list, and shows every
permission to every role.

**Independent Test**: Open the form with nobody chosen, type two letters, pick a teacher and send.
No other field needs touching.

**Acceptance Scenarios**:

1. **Given** the empty form, **When** the inviter types part of a name, **Then** matching people are
   suggested as they type, each with who they are and their account state.
2. **Given** a suggestion for someone who already has an account, **Then** it is shown and cannot be
   picked.
3. **Given** a picked teacher, **Then** the email and the teacher role are filled in, and extra
   permissions are closed.
4. **Given** the permissions are opened for a teacher, **Then** only phone numbers, cover
   announcements and card scanning are offered.
5. **Given** permissions were ticked, **When** the role changes, **Then** those the new role cannot
   hold are cleared and are not sent.

---

### User Story 3 - Invite many at once (Priority: P2)

The inviter selects rows in a list, or uses the list's header action, and invites everyone without
an account.

**Why this priority**: The start of a year means hundreds of families; one tap each is too slow.

**Independent Test**: Select five people in mixed states and invite. A summary states who will be
invited and who is skipped and why, and only the eligible are invited after confirmation.

**Acceptance Scenarios**:

1. **Given** a selection with people who have no account, no email, a pending invitation and an
   account, **When** the inviter chooses invite, **Then** a summary counts each group before anything
   is sent.
2. **Given** more eligible people than today's email allowance, **When** they confirm, **Then** the
   rest are queued and the summary and rows say so.

---

### User Story 4 - Be told who is still missing (Priority: P3)

The director's home and the absent-pupils follow-up point at families and staff who cannot be
reached because they have no account.

**Why this priority**: Useful prompts, but stories 1 to 3 already let the office act.

**Independent Test**: With demo data, the home shows the counts and leads to lists filtered to those
people.

**Acceptance Scenarios**:

1. **Given** families or staff without an account, **When** the inviter opens the home, **Then** one
   card gives both counts and leads to them.
2. **Given** an absent pupil whose guardian has no account, **When** the inviter reads the follow-up,
   **Then** they can invite that guardian there.

### Edge Cases

- The same person appears in several places or is tapped twice: one pending invitation, one email.
- Someone else invited them or they accepted since the page loaded: nothing is sent and the current
  state is shown.
- The email belongs to another person of the school: the form says so and saves nothing.
- Cancel after a one-tap send revokes the invitation; the email itself cannot be recalled, and its
  link then says it no longer works.
- A person with several roles (a teacher who is also a guardian): the role follows the page the
  invite was started from; where the page gives none, the form asks.
- A person who already has an account is never shown an invite control, even where their new role
  has no access yet; adding a role stays on the People page.
- Whether a pupil gets an account (001 FR-016) is decided by inviting them from their own page.
  Nothing else offers it.
- Sending fails after the invitation is recorded: the row shows it as sent with resend available,
  and the failure is visible where delivery failures are today.
- The phone app is offline: invite says it needs a connection and queues nothing.

## Requirements *(mandatory)*

### Functional Requirements

**Where**

- **FR-001**: Every place where an inviter sees a person MUST show how to invite them when they have
  no account: the teachers, employees, students, guardians and people lists; teacher, employee,
  guardian and student pages; group pages; search results; the new-message recipient picker; the
  absence follow-up; and the notice recipient preview.
- **FR-002**: Those places MUST show one of four states for each person: no account, no email,
  invitation sent, has an account. The first two offer invite; the third offers resend and cancel.
  An inviter who may not see contact numbers and addresses of guardians sees "no account" in place
  of "no email" for a guardian.
- **FR-003**: Lists MUST offer invite on the row and on a selection of rows; a list's header MUST
  offer inviting everyone in it without an account.
- **FR-004**: The guardian row on a student's page MUST keep call and invite visible and move its
  other actions into the row menu.
- **FR-005**: A person's page MUST show a full-width invite button under their details, only when
  they have no account. On the web guardian, student, teacher, and staff records, the invite button
  (`دعوة`) instead sits in the page header band; on guardian and student records the account status
  chip (with resend and cancel when pending) sits in the `حساب الدخول` row inside the details card,
  and on teacher and staff records the account status chip sits beside the name in the header band
  with resend and cancel in the header actions.
- **FR-006**: The invite control MUST use the style of the controls beside it and, except for the
  web guardian, student, teacher, and staff records noted in FR-005, MUST NOT take the primary place
  in a page header.

**Sending**

- **FR-007**: When the email is on file and the place gives the role, one tap MUST send, with a
  confirmation that offers to cancel.
- **FR-008**: One-tap and bulk invitations MUST carry the role's default permissions only, with no
  start or end date.
- **FR-009**: When the email is missing, the form MUST ask for it, save it on the person and send in
  one step. Where the inviter may not edit that address (a guardian's, without the contacts
  permission), the form MUST say who can, and send nothing.
- **FR-010**: Bulk invite MUST show how many will be invited and how many are skipped, by reason,
  and MUST wait for confirmation.
- **FR-011**: Bulk invite MUST respect the daily email allowance, queue the remainder and say so.
- **FR-012**: Student accounts MUST be invited only one at a time from the student's page. In
  student lists and group pages, the state and invite of a student's row concern that student's
  guardians.

**The form**

- **FR-013**: There MUST be one invite form, used everywhere a form is needed, including the People
  page and adding an employee (003 FR-022).
- **FR-014**: The person MUST be chosen with a single type-ahead field that matches Arabic names as
  search does elsewhere, and MUST be preselected when the form is opened from a person.
- **FR-015**: The role MUST be preset from who the person is and remain changeable among the roles
  the inviter may give today.
- **FR-016**: Permissions, dates and photo MUST be closed by default. Only permissions that can
  apply to the chosen role MUST be offered, here and on the permission grants page, and the system
  MUST refuse the others however the request arrives.
- **FR-017**: On the web the form MUST be a centred dialog on wide screens and a bottom sheet on
  narrow ones, never a side panel. Phone apps use a bottom sheet.

**Several guardians, and who is missing**

- **FR-023**: A student's row in a list or group page MUST summarise that student's guardians: it
  offers invite when any of them has no account, else shows sent when any invitation is pending, else
  has an account; with no guardian it shows nothing. With one guardian to invite, one tap invites
  them; with several, a short list offers each one and all of them.
- **FR-024**: The home MUST count families and staff without an account and lead to the guardian and
  staff lists filtered to those people; the same filter MUST be available on those lists.

**Rules that stay**

- **FR-018**: Only people who may manage invitations MUST see invite controls, invitation state or
  suggestions, and the check MUST be made again when the action is taken.
- **FR-019**: Suggestions, counts and bulk invite MUST never include another school's people.
- **FR-020**: Every invitation, resend, cancellation and email added MUST be recorded with who and
  when (001 FR-020).
- **FR-021**: Each place in FR-001 that exists in the Android or iPhone app MUST offer the same
  control there, and the programmatic interfaces MUST expose invitation state and bulk invite.
- **FR-022**: The demo school MUST contain people in all four states, and demo invitations MUST go
  to the demo mailbox only.

### Notifications

This feature raises no push alert: the person invited has no account and no device yet. The
invitation email is the only message.

### Key Entities

- **Person**: someone the school records, with or without an email and an account.
- **Invitation**: an offer of one role to one person, sent to their email, pending until accepted,
  cancelled or expired. Unchanged by this feature.
- **Account state**: what an inviter sees for a person: no account, no email, sent, has an account.
  Derived from the two above; an expired or cancelled invitation reads as no account.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An inviter invites a person with an email on file with one tap from the page they are
  on, with no navigation.
- **SC-002**: Inviting a named person from the empty form takes under 15 seconds: type, pick, send.
- **SC-003**: Every place listed in FR-001 passes a check that a person without an account can be
  invited from it.
- **SC-004**: Inviting all guardians of a 30-pupil group takes three taps or fewer.
- **SC-005**: No one-tap or bulk invitation grants a permission beyond the role's defaults.
- **SC-006**: Under a trial with the director after release, no invitation is sent to someone they
  did not intend.

## Assumptions

- The guardian row layout (call and invite visible, rest in the menu) is the recommended option of
  three in the mockup. The founder approved the mockup without naming one.
- No copy-link or WhatsApp sharing: a passed-around link reaches the wrong person too easily, and
  sign-in needs the email anyway.
- Teachers and other staff who cannot manage invitations have no "ask the office" action.
- Teachers can hold only phone numbers, cover announcements and card scanning. Allowing other staff
  permissions would be a separate change to the access rules.
- Invitation expiry, single use, delivery, branding and the daily allowance are as built (001, 016,
  050).
- The invite offered while enrolling a student (002 FR-022) stays as it is: the person is already in
  that form.

## Amendment (2026-12-30): sheet footer and eligibility rules

Approved in [mockups](../../design/mockups/062-mobile-screen-fixes/) (iOS and Android parity):

- `InviteSheet` ends with one sticky `MbSheetButtons` row (Cancel beside Send) on both platforms.
- Do not offer a student `دعوة للدخول` while the student status is `applicant`.
- Do not show an Invite button on `"ended"` memberships in the People list.
- Gate `InviteRecordAction` on staff records by `endedReason == null` (not `endsOn == nil`), so staff with a future scheduled end date can still be invited.
