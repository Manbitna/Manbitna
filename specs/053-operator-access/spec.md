# Feature Specification: Operator Access to a School

**Feature Branch**: `053-operator-access`

**Created**: 2026-12-26

**Status**: Draft

**Amended**: 2026-12-26, founder: no limits on operator access for now (no maximum duration,
exports and prints allowed, salary and pay visible).

**Input**: User description: "A real operator flow: one that can do pretty much everything on a school, unblock use cases and debug." Founder decisions, recorded in constitution 2.0.0: (2026-12-26) operators must be able to impersonate any member of the school, see and do exactly what that member can, with the audit trail recording that it was the operator; (2026-12-26) all of today's school-approved support access is removed, only operators decide, and the school keeps being told.

## What exists today

The operator console lists schools, shows usage, creates a school and sends its first director invitation (feature 008). A school can approve a support grant of at most seven days (feature 001, US7), on the web, in the apps and through the director's assistant. The grant only reads, and the one school page it opens is a list of people with their roles.

This feature removes support grants and replaces FR-022 of feature 001.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open access and work in a school (Priority: P1)

An operator opens a school in the console, writes the reason, chooses `read` or `act`, and confirms with a fresh sign-in code. Nobody at the school has to approve. The operator then uses the same screens the school's director uses, on the web, on Android and on iPhone, with a support bar on every screen.

**Why this priority**: This is how a school gets unblocked: fix an import, repair a timetable, correct a wrong enrolment, change a locked-out director's sign-in address.

**Independent Test**: In the fictional school, open `act` access, correct a student's group and end it. The change is in the school's audit trail with the reason, and the operator's next request is refused.

**Acceptance Scenarios**:

1. **Given** an active platform operator and a school, **When** they give a reason, a level and a fresh code, **Then** access opens at once without any approval.
2. **Given** a missing reason, a wrong or old code, or a notice that cannot be recorded, **When** they try to open it, **Then** nothing opens.
3. **Given** a `read` access, **When** the operator browses, **Then** every change is refused and nothing is marked as read, seen or acknowledged.
4. **Given** an `act` access, **When** the operator changes a record, **Then** it is saved as any change is, and the audit trail names the operator, the access and the time.
5. **Given** any access, **When** the operator prints, downloads or exports school data, salaries and pay included, **Then** it works and the audit trail records what was taken.
6. **Given** an access that has ended, **When** the operator sends anything, including work saved on a phone, **Then** it is refused.

---

### User Story 2 - Impersonate any member (Priority: P1)

A teacher cannot submit a register, or a guardian cannot answer a request. The operator picks that member and uses the school exactly as they do: the same home, menu, pages, counts, unread marks and private content, and, with `act` access, the same actions. The product shows what was done as done by the member. The audit trail says it was the operator impersonating them.

**Why this priority**: Most reports are "I cannot see X" or "I cannot do X", which a director-level view cannot reproduce or fix.

**Independent Test**: With `act` access, impersonate a fictional teacher, compare each screen with the teacher's own and submit a register. The register shows the teacher as its author; the audit trail shows the operator impersonating the teacher. Repeat with `read` access and check that the submission is refused.

**Acceptance Scenarios**:

1. **Given** an active access, **When** the operator impersonates a member, **Then** they see what that member sees, no more and no less, including private messages, suggestions, pay, tuition and phone numbers where the member sees them.
2. **Given** an `act` access, **When** the operator does anything the member can do, **Then** it succeeds with the same rules and checks, shows as the member's, and is recorded as the operator impersonating that member.
3. **Given** a `read` access, **When** the impersonating operator tries to change, send, acknowledge or answer anything, **Then** it is refused.
4. **Given** an impersonation, **When** the operator only opens a page that would mark something as read or seen, **Then** the member's state is unchanged.
5. **Given** a member invited but never signed in, **When** the operator impersonates them, **Then** they see what that member would see at first sign-in.
6. **Given** a member who also belongs to another school, **When** the operator impersonates them, **Then** nothing of the other school can be seen or changed.

---

### User Story 3 - The school is told and can stop it (Priority: P2)

When an access opens, the director and everyone who manages the school are told by email and in the product: who, why, `read` or `act`, since when. They can end it from the notice or from the support page in their settings, which lists past accesses. They are told again when it ends.

**Why this priority**: The school no longer approves anything, so knowing and stopping is what it keeps.

**Independent Test**: Open an access, check the notices in the demo mailbox, end it as the director and check that the operator's next request is refused.

**Acceptance Scenarios**:

1. **Given** an access opens, **When** notices are sent, **Then** each school manager gets one by email and in the product, and cannot turn them off.
2. **Given** a school manager, **When** they end the access, **Then** the operator's next request is refused on every surface.
3. **Given** past accesses, **When** a manager opens the support page, **Then** they see each one with its reason, level, times and who was impersonated.

---

### User Story 4 - Diagnose without entering the school (Priority: P3)

The operator opens a school's page in the console and reads its health: status, the first director invitation, email and push delivery counts and failures, queued or failed background work, and past accesses. Nothing there names or describes a person of the school.

**Why this priority**: Many faults are delivery or job failures, and can be fixed without seeing any record.

**Independent Test**: Make one email delivery and one background job fail in the fictional school, then find both on the console page, with no name, address or record content shown.

**Acceptance Scenarios**:

1. **Given** no access, **When** the operator opens the school's console page, **Then** they see the health figures and no personal data other than the first director invitation feature 008 already shows.

### Edge Cases

- Two operators have access to one school at once: each has their own access, support bar, notices and audit entries.
- The operator also belongs to the school as a real member: that membership is unchanged and clearly separate from support access.
- The operator is removed as a platform operator, or their account is disabled: every access of theirs ends at once.
- The last-director and last-manager protections count only the school's own people.
- The email quota is reached: access notices go first; they appear in the product at once either way.
- The school is closed: no access opens. A school still waiting for its director can be opened.
- A support grant is in force on the day this ships: it ends; past grants stay in the audit trail.

## Requirements *(mandatory)*

### Functional Requirements

**Removing today's support grants**

- **FR-001**: Schools MUST NOT be able to create, approve or revoke support grants anywhere (web, Android, iPhone, director's assistant), and no access may rest on one. Past grants and their audit entries stay readable.

**Opening an access**

- **FR-002**: An active platform operator MUST be able to open access to a school from the web console by giving a reason, `read` or `act`, and a fresh sign-in code. No approval is asked. The access has no maximum duration: it stays open until the operator or the school ends it.
- **FR-003**: Opening and ending MUST notify the director and everyone who manages the school by email and in the product, with the operator, the reason, the level and the times. These notices cannot be turned off. If the access and its notices cannot be recorded, it MUST NOT open.
- **FR-004**: Anyone who manages the school MUST be able to end an access at once, and to see past accesses.
- **FR-005**: The access MUST be checked again on every request. Nothing may remain usable after it ends: no session, token, assistant connection, device registration or offline work.

**Working inside the school**

- **FR-006**: An access MUST let the operator use the school as its director would, on web, Android and iPhone, tuition and guardian phone numbers included. Every screen MUST show that this is support access, the school, the level and since when, and offer to end it.
- **FR-007**: A `read` access MUST refuse every change and leave no trace on anyone's read, seen or acknowledgement state.
- **FR-008**: An access MUST include salaries and teacher pay: readable under `read`, changeable under `act`.
- **FR-009**: Under any access the operator MAY print, download and export whatever they can read. Each one MUST be recorded in the school's audit trail.
- **FR-010**: An operator, impersonating or not, MUST NOT: give any platform operator's account a membership, permission or sign-in address in the school; or change or remove audit entries.
- **FR-011**: Operator changes MUST follow the same history rules as any change.
- **FR-012**: Outside impersonation, messages an operator sends MUST be shown as sent by Manbitna support.
- **FR-013**: The operator MUST NOT appear in the school's people, staff or recipient lists, count towards any total or protection rule, or receive the school's notices, emails or pushes.
- **FR-014**: When an operator changes a person's sign-in address or a manager's permissions, the other managers MUST be told, and a changed address MUST also be told at the old address.

**Impersonating a member**

- **FR-015**: During an access the operator MUST be able to impersonate any one member, whatever their role, on web, Android and iPhone, and see exactly what that member sees. With `act` they MUST be able to do everything that member can, under the same rules; with `read` they can change nothing.
- **FR-016**: What is done while impersonating MUST show in the product as the member's, and in the audit trail as the operator impersonating the member. Opening a page MUST leave the member's read and seen state untouched. Impersonating MUST NOT sign the member out, notify their devices or appear among their sessions, MUST NOT reach another school or change the member's account outside this school, and MUST NOT lift FR-010.

**Trace**

- **FR-017**: Every access (opened, ended, by whom), every request under it, every change and every member impersonated MUST be recorded in the school's audit trail with the operator as actor, and be readable by those who manage the school.

**Console diagnostics**

- **FR-018**: The school's console page MUST show, without any access, its status, delivery counts and failures, queued and failed background work, and past accesses, with no personal data beyond feature 008's first invitation.

**Law, privacy and language**

- **FR-019**: A new version of the privacy policy (feature 035) MUST take effect no later than the day this ships. It MUST say that Manbitna support can open a school's data without the school asking, see and do what any member can, private messages included, and that the school is told and every access recorded. Text in the product that promises only certain people see something (for example, that only the directors see a suggestion) MUST be corrected in the same change.
- **FR-020**: All screens, notices and messages MUST be in Arabic first (right to left), French and English.
- **FR-021**: The operator console MUST be laid out like a school's staff pages: side navigation
  beside a content area on wide screens and a bottom bar on narrow ones, with the same page header,
  spacing, tables and cards. Its navigation MUST list only console destinations, and it MUST keep
  the neutral colours used outside any school.

### Key Entities

- **Operator access**: operator, school, reason, level, opened, ended, ended by. Replaces the support grant.
- **Audit entry** (exists): operator actions carry which access they happened under and, while impersonating, which member.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From a report, the operator fixes a wrong enrolment in under five minutes without database access.
- **SC-002**: A director who has lost access to their email is signing in again within 30 minutes of the operator learning of it.
- **SC-003**: In tests, 100% of requests after an access ends are refused, on every surface.
- **SC-004**: In tests, every access and every operator change is visible to the school's managers, with none missing.
- **SC-005**: No test finds another school's data under any access.
- **SC-006**: For each role, impersonating a member shows the same pages, menu, entries and counts that member gets.

## Assumptions

- There are very few operators (today, the founder). No approval by a second operator.
- "For now": limits on duration, exports or pay may return; nothing in this feature depends on their
  absence.
- The operator checks outside the product that the person asking for help is who they say they are.
- The director's assistant connection is not offered to operators in this feature.
- The demo stays self-contained: notices go to the demo mailbox, and its demo data gains past accesses.
- Searching server logs stays outside the product (feature 032).
