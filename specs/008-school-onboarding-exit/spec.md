# Feature Specification: School Onboarding, Demo Workspace, Subscription and Exit

**Feature Branch**: `008-school-onboarding-exit`

**Created**: 2026-11-30

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "A product other schools can
buy" ("From sign-up to exit", "Commercial hypothesis"), "What a buyer should be able to see in a
demo" and the "Ready for school two" milestone. Founder ambition: "sell this to other private
religious schools".

## Clarifications

### Session 2026-11-30

- Q: What export window and deletion terms are offered when a school leaves? → A: 90 days to export, then deletion. (Founder decision 2026-11-30, question page.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Provision a new school (Priority: P1)

A platform operator verifies the owner of a new school, creates the school workspace from a
template (e.g. full-time day school: school-wide calendar, classrooms, daily office inbox), sets its
name, timezone, currency and initial terms, and invites the school's director. The director then
assigns the other school-level staff roles (feature 001).

**Why this priority**: The second school cannot exist without it, and the founding school itself
needs a clean, repeatable setup.

**Independent Test**: Provision a fictional second school with different branding, weekends,
currency and terms using only the operator console and the onboarding guide; verify its director
can sign in and that it shares nothing with the founding school.

**Acceptance Scenarios**:

1. **Given** a verified owner, **When** the operator provisions a school from the day-school
   template, **Then** the school has the template's calendar structure, rooms placeholder and
   office inbox, with its own name and settings.
2. **Given** a newly provisioned school, **When** its director signs in, **Then** they see their own
   school only and an onboarding checklist.
3. **Given** the operator has provisioned the school, **When** they try to open its student records,
   **Then** access is refused without a support grant (feature 001).

---

### User Story 2 - Give a prospective director a branded demo workspace (Priority: P1)

For a sales conversation, the operator creates a separate demo workspace branded with the
prospect's school name and logo and filled with fictional data. The prospective director can change
a class, take attendance and find the resulting family record, entirely in Arabic. The demo can be
reset and expires; it never contains real data and is isolated from real schools.

**Why this priority**: The second sale depends on directors experiencing the product on their own
"school day"; competitors already claim Arabic RTL and attendance.

**Independent Test**: Create a demo for a fictional prospect; perform the three demo actions as the
prospect; reset the demo; verify it returns to its initial state and that no real school is affected.

**Acceptance Scenarios**:

1. **Given** a demo workspace, **When** the prospect changes tomorrow's class and takes attendance,
   **Then** the resulting absence appears on the fictional family's record.
2. **Given** a demo is reset, **When** the prospect reopens it, **Then** it shows the initial
   fictional data.
3. **Given** a demo workspace, **When** it expires, **Then** it can no longer be opened.

---

### User Story 3 - Import, rehearse and go live (Priority: P2)

With a person appointed by the school, the operator or administrator imports the roster (feature
002) and opening balances (feature 006), and they reconcile them together. They publish a sample
week of timetable and test each role (director, administrator, teacher, finance, guardian, student)
before sending real invitations. A go-live checklist shows what remains.

**Why this priority**: A messy start loses trust with staff and families; rehearsal catches it.

**Independent Test**: Run the checklist for the fictional second school: import, reconcile, publish
a sample week, sign in as each role; verify the checklist reports ready only when all steps are done.

**Acceptance Scenarios**:

1. **Given** imported opening balances, **When** the school's appointed person signs off the
   reconciliation, **Then** the sign-off is recorded with name and date.
2. **Given** invitations have not been sent, **When** the checklist is incomplete, **Then** the
   system warns before bulk invitations are sent.

---

### User Story 4 - Operate across terms (Priority: P2)

At the end of a term or year, the administrator rolls groups, teacher assignments and the timetable
forward into the next term (choosing what to carry over), archives the prior term, invites new users
and revokes leavers. Prior terms stay readable for authorised users.

**Why this priority**: The pilot will cross at least one term boundary; re-creating everything by
hand would be a serious burden.

**Independent Test**: Roll a term with three groups forward, dropping one; verify the new term's
groups and timetable drafts, and that the archived term's registers remain readable.

**Acceptance Scenarios**:

1. **Given** a term ending, **When** the administrator rolls it forward, **Then** a draft of the next
   term's groups, assignments and timetable is created for review, not published automatically.
2. **Given** an archived term, **When** a director opens its registers, **Then** they are readable
   but not editable without a recorded correction.

---

### User Story 5 - Track the school's subscription (Priority: P2)

The operator records each school's subscription: plan, active-student band, start and renewal dates,
and status (trial, active, overdue, suspended, closed). This is independent of any family tuition.
A suspension is reversible and does not delete data.

**Why this priority**: Required before taking the first paid subscription.

**Independent Test**: Record a subscription for the second school, suspend and reactivate it; verify
users are informed during suspension and that all data is intact after reactivation.

**Acceptance Scenarios**:

1. **Given** a school in "suspended" status, **When** staff sign in, **Then** they see a clear
   Arabic message and can export their data during the agreed window, but cannot create new records.
2. **Given** a suspended school is reactivated, **When** staff sign in, **Then** everything is as it
   was before suspension.
3. **Given** a school's active-student count exceeds its band, **When** the operator views
   subscriptions, **Then** the school is flagged for review (no automatic charge).

---

### User Story 6 - Export data and leave (Priority: P3)

A school that leaves requests a full export of its data. The export is produced in open, documented
formats, delivered to the agreed recipients, and recorded. After the agreed export window, the
school is closed and its personal data is deleted or retained according to the agreed terms.

**Why this priority**: Schools must trust they can leave; it must be defined before the first paid
subscription, though no school is expected to leave during the pilot.

**Independent Test**: Request an exit export for the fictional second school; verify completeness
(students, guardians, groups, timetable, attendance, notices, finance, audit trail) and that closure
removes access after the window.

**Acceptance Scenarios**:

1. **Given** an exit request, **When** the export is produced, **Then** it contains every category
   of the school's records in documented formats and is delivered only to the agreed recipients.
2. **Given** the export window has ended, **When** anyone tries to open the closed school, **Then**
   access is refused and data handling follows the agreed retention terms.

---

### Edge Cases

- A prospect demo is mistakenly given real data: demos MUST accept only fictional/sample data and
  offer no import from real files.
- Two schools choose the same name: workspaces remain distinct; addresses/links differ.
- An owner leaves the school before exit: another authorised person must be designated before
  exports are released.
- A suspended school receives a family payment at the desk: recording is blocked in-app; the school
  is told to record it once reactivated or export first (no data loss).
- A roll-forward includes a teacher who has left: the draft flags them for replacement.

## Requirements *(mandatory)*

### Functional Requirements

**Provisioning and templates**

- **FR-001**: Platform operators MUST be able to provision a school after verifying its owner, from
  a template, and invite the school's first director.
- **FR-002**: System MUST provide a full-time day-school template (school-wide calendar, classrooms,
  daily office inbox) and allow schools to change every templated setting afterwards.
- **FR-003**: An onboarding guide and checklist MUST let an independent school administrator
  complete setup without founder help.

**Demo workspaces**

- **FR-004**: Operators MUST be able to create a demo workspace branded for a prospect, filled with
  fictional data, resettable, with an expiry date. It is a copy of feature 010's demo school with the
  prospect's name and logo and a longer life (010 defines the demo school, copies and the demo
  mailbox).
- **FR-005**: Demo workspaces MUST be isolated from real schools and MUST NOT accept imports of
  real data.

**Rehearsal and operation**

- **FR-006**: System MUST support reconciliation sign-off of imported rosters and opening balances
  by a person appointed by the school, recorded with name and date.
- **FR-007**: System MUST warn before bulk invitations if the go-live checklist is incomplete.
- **FR-008**: Administrators MUST be able to roll groups, assignments and timetable forward into a
  new term as a reviewable draft, and archive prior terms.
- **FR-009**: Changes to permissions, balances, pay, attendance, message audiences and exports MUST
  be recorded with actor and date and be reviewable by the school (Constitution Principle IV).

**Subscription**

- **FR-010**: Operators MUST be able to record each school's subscription plan, active-student band,
  dates and status, independent of family tuition.
- **FR-011**: Suspension MUST be reversible, MUST NOT delete data, and MUST allow the school to
  export its data during suspension.

**Export and exit**

- **FR-012**: A school MUST be able to request a full export of its data in open, documented formats,
  delivered to agreed recipients and recorded.
- **FR-013**: Closure MUST follow a 90-day export window, after which the school's data is deleted;
  the subscription agreement states these terms.

### Key Entities

- **School template**: a predefined starting configuration (calendar structure, rooms, inbox).
- **Onboarding checklist**: the steps to go live and their completion state.
- **Reconciliation sign-off**: a recorded confirmation by the school's appointed person.
- **Demo workspace**: a fictional, resettable, expiring school workspace for a prospect.
- **Term roll-forward**: a draft carrying groups, assignments and timetable into a new term.
- **Subscription**: a school's plan, student band, dates and status with history.
- **Exit export**: a complete export package with recipients, time and requester.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An independent administrator sets up a differently branded second school from the
  onboarding guide without founder help.
- **SC-002**: Both schools run with different calendars and fees, and every access check stays
  within the correct school, family and role.
- **SC-003**: A prospective director completes the three demo actions (change a class, take
  attendance, find the family record) in Arabic in under 10 minutes without help.
- **SC-004**: An export-and-exit rehearsal for the fictional second school succeeds, with every
  record category present.
- **SC-005**: A suspended school is reactivated with 100% of its data intact.

## Assumptions

- Subscription invoicing and collection happen outside the platform for now; the platform records
  status only.
- The commercial hypothesis (one annual subscription per school with an active-student band) is
  still to be validated with directors; the system records bands without enforcing prices.
- Provisioning is operator-assisted for the first schools; self-serve sign-up is out of scope.
- Separately owned schools never share records; multi-campus within one school is supported
  (feature 001).
- Assisted setup and historical data clean-up are services quoted separately, not product features.
- Before the first paid subscription, counsel confirms that no record must legally be kept longer
  than the 90-day window; the leaving school keeps its own export.
