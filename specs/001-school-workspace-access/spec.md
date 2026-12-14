# Feature Specification: School Workspace, Sign-in and Role-Based Access

**Feature Branch**: `001-school-workspace-access`

**Created**: 2026-11-30

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "What each person sees after
sign-in", "School identity and configuration" and "Arabic from the start", plus the Arabic
director brief ("بوابة المدرسة وصلاحيات الدخول"). Founder request: "students, teachers, admins
can login and each should see their appropriate interface; be Arabic first (RTL)."

## Clarifications

### Session 2026-11-30

- Q: How does a guardian prove who they are at first sign-in: an SMS code, a code handed over by
  the office, or a WhatsApp code? → A: Email first: a one-time code sent to the person's email
  address. WhatsApp verification may be added later only if it costs nothing; SMS later, because
  of its cost. (Founder decision; applies to every account, per constitution v1.1.0.)
- Q: Is school administration (invitations, roles, permissions, settings, audit, support grants)
  available only on the web, or also in the mobile app? → A: Also in the mobile app: every school
  role, administrators and directors included, can do their work from the app as well as on the
  web. (Founder decision; constitution v1.3.0 parity rule.)
- Q: Can a school enter any colours and font for its branding? → A: No. It picks one colour palette
  (a main and a second colour) and one typeface (Readex Pro or Rubik) from Manbitna's curated
  catalog. Inside the school, the Manbitna icon takes the school's palette when the school has no
  logo; outside any school, Manbitna is shown uncoloured (ink). (Founder decision; constitution
  v1.4.0; catalog defined in feature 009.)

### Session 2026-12-09

- Q: Do schools pay for Manbitna? → A: No. Manbitna is a charity project (constitution 1.8.0);
  other independent schools are onboarded free, with no subscription, pricing or sales. Founder
  decision 2026-12-09.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Staff sign in by invitation and land on their role's home (Priority: P1)

The director invites the administrator, a teacher and the finance officer. Each person accepts
their invitation, signs in, and lands on the Arabic home screen for their role. The header always
shows the current school and role. The director's home shows today's groups, uncovered sessions,
outstanding registers, school-wide notices and authorised balances; the administrator's home
shows the enrolment queue, timetable and cover desk; a teacher's home shows the next class, room,
roster and attendance action; the finance officer's home shows due instalments, receipts and open
pay records. Until other features fill them, these areas show clear Arabic empty states.

**Why this priority**: Nothing else in the product can be used until people can get in and reach
the right place. It is also the first thing a director sees in a demo.

**Independent Test**: Create a school with one person per staff role, send invitations, accept
each one on a phone and on a desktop, and verify each lands on the correct Arabic RTL home with
only their role's navigation visible.

**Acceptance Scenarios**:

1. **Given** a director has invited a teacher, **When** the teacher accepts the invitation and
   signs in, **Then** the teacher sees the teacher home in Arabic RTL with the school's name and
   the role "المعلّم" in the header.
2. **Given** a signed-in teacher, **When** they try to open a finance or school-settings page by
   direct link, **Then** access is refused with an Arabic message and nothing from that page is
   shown.
3. **Given** an invitation that has expired or been revoked, **When** the recipient opens it,
   **Then** it cannot be accepted and the recipient is told to contact the school office.
4. **Given** the finance officer is signed in, **When** they open their home, **Then** they see
   finance work lists but no student attendance or message content beyond what their role allows.
5. **Given** the director is signed in on the mobile app, **When** they invite a teacher, end a
   role or change a school setting, **Then** the result is the same as on the web, including the
   audit entry.

---

### User Story 2 - The school configures its identity and calendar basics (Priority: P1)

The director or administrator sets the school's name, logo, colour palette and typeface (each
chosen from Manbitna's catalog), contact details, timezone, currency, weekend days, digit style (Arabic-Indic or Western), date display,
language preferences and attendance mode (one daily register or per-session registers). These
settings appear immediately on every screen, invitation and printed document of that school.

**Why this priority**: The pilot needs Algeria, DA and the school's own branding; the second
school needs different values without code changes (Constitution Principle VI).

**Independent Test**: Configure two schools with different names, logos, weekends, currencies and
digit styles; verify that each school's screens and invitations reflect only its own settings.

**Acceptance Scenarios**:

1. **Given** school A uses Arabic-Indic digits and school B uses Western digits, **When** a user
   of each school views the same kind of screen, **Then** dates and numbers follow their own
   school's preference.
2. **Given** a long school name, **When** it is displayed beside the logo in the header and on an
   invitation, **Then** it remains fully legible without overlapping the logo.
3. **Given** the administrator changes the school timezone, **When** any user views times, **Then**
   times are shown in the school timezone, not the device timezone.
4. **Given** school A picks one palette and typeface and school B another, **When** users of each
   school open the app or the web, **Then** buttons, the selected tab and the Manbitna icon (for a
   school without a logo) use their own school's palette and typeface only.
5. **Given** the settings screen, **When** an administrator chooses colours, **Then** only catalog
   palettes are offered; there is no way to enter a custom colour or font.

---

### User Story 3 - Guardians and students sign in to their own space (Priority: P2)

A guardian receives an invitation tied to a verified person record, signs in on a phone, chooses
one of their linked children and sees only what the school has made available for that child. A
student the school has chosen to invite sees today's classes, notices for their classes and their
own published attendance. Younger pupils have no account; their guardians act for them.

**Why this priority**: Family access is half of the product's value, but it depends on student
and guardian records (feature 002) existing first.

**Independent Test**: Link a guardian to one child, invite the guardian and an older student,
sign in as each and verify each sees only their own scope.

**Acceptance Scenarios**:

1. **Given** a guardian linked to two children, **When** they sign in, **Then** they can choose
   either child and see each child's items separately.
2. **Given** a guardian linked to one sibling only, **When** they browse, search or open
   notifications, **Then** they can never discover the other sibling or another payer's
   transactions.
3. **Given** a student account, **When** the student signs in, **Then** they see only their own
   record and items for their enrolled groups.
4. **Given** a guardian whose record has an email address, **When** they accept their
   invitation, **Then** they sign in with a one-time code sent to that email address.
5. **Given** a guardian whose record has no email address, **When** the office prepares their
   invitation, **Then** the office is told that an email address is needed for an app account,
   and the guardian stays reachable by phone call (feature 002).

---

### User Story 4 - One person, several roles or schools (Priority: P2)

A teacher who is also a parent at the same school opens their own child in guardian view and
their assigned group in teacher view, switching explicitly between the two. A person who works at
two schools on the platform switches school explicitly. The header always shows which school and
role are active, and nothing from one context leaks into the other.

**Why this priority**: The product brief names the teacher-who-is-a-parent as a required test
case; it is common in small schools.

**Independent Test**: Give one person a teacher role and a guardian link in school A and a staff
role in school B; switch between the three contexts and verify each shows only its own data.

**Acceptance Scenarios**:

1. **Given** a person who is a teacher and a guardian, **When** they switch from teacher view to
   guardian view, **Then** the navigation, home screen and header change to the guardian context.
2. **Given** a person in teacher view, **When** they search for students, **Then** results are
   limited to their assigned groups even though they are also a guardian.
3. **Given** a person with memberships in two schools, **When** they switch school, **Then** no
   record, notification count or search result from the other school is shown.

---

### User Story 5 - Removing a role or ending an assignment removes access (Priority: P2)

When the administrator removes a role, ends a staff member's employment or ends a guardian link,
the person loses the associated access. A person who still holds other roles keeps those. All
role and permission changes are recorded with actor, date and reason.

**Why this priority**: Staff turnover and family changes happen during the pilot; stale access to
children's data is unacceptable (Constitution Principle III).

**Independent Test**: Remove a teacher role from a signed-in person and verify they can no longer
open rosters or messages for their former groups, while their guardian access remains.

**Acceptance Scenarios**:

1. **Given** a signed-in teacher whose role is removed, **When** they next load any teacher page,
   **Then** access is refused and they are returned to a remaining role or signed out.
2. **Given** an administrator ends a guardian link, **When** that guardian opens an older notice
   about the child, **Then** the notice is no longer readable.
3. **Given** any role change, **When** an administrator reviews the audit trail, **Then** they see
   who made the change, when and why.

---

### User Story 6 - Sensitive permissions are granted explicitly (Priority: P3)

Salary visibility, tuition handling, contact numbers (guardians' and staff's) and announcement rights for cover
staff are separate permissions. The director grants or delegates them to named people. For
example, an administrator can be given tuition duties without salary visibility, and the director
sees salaries only if explicitly granted.

**Why this priority**: Needed before finance features go live (006, 007) but not for the first
sign-in.

**Independent Test**: Grant tuition but not salary permission to an administrator; verify tuition
pages open and teacher-pay pages do not.

**Acceptance Scenarios**:

1. **Given** an administrator with tuition permission only, **When** they open teacher pay,
   **Then** access is refused.
2. **Given** a director without salary visibility, **When** they view the finance home, **Then**
   salary amounts are not shown.

---

### User Story 7 - Platform support with a school-approved, time-limited grant (Priority: P3)

**Amended 2026-12-14**: Authorised school managers can go directly to Support access from
web Administration. A new support grant explicitly authorises broad school editing for the
named operator, including ordinary school administration, roster, timetable, attendance, tuition
and teacher-pay workflows. Previously issued read-only grants retain their terms. The grant remains
school-scoped, purpose-stated, time-limited, revocable and audited. Independent school approval
governs the grant itself.

A platform operator sees school setup status, support requests and service status, but no school records. When a school needs help, an authorised school user grants the
operator time-limited access for a stated purpose. Every access during the grant is recorded and
visible to the school; the grant ends automatically.

**Why this priority**: Required before onboarding a second school, not for the founding pilot's
first day.

**Independent Test**: As an operator, attempt to open a student record without a grant (refused);
have the director grant two hours of access for a stated reason; open the record; verify the
access appears in the school's audit trail and stops after expiry.

**Acceptance Scenarios**:

1. **Given** no active support grant, **When** an operator tries to open any school record,
   **Then** access is refused.
2. **Given** an active grant, **When** it expires, **Then** the operator's access ends without
   manual action.
3. **Given** a director or administrator with manage-roles access, **When** they open web
   Administration, **Then** they have a dedicated Support access destination and can review,
   create and revoke grants there.
4. **Given** a school explicitly authorises broad editing for an operator, **When** the operator
   opens that school's workspace from Ops, **Then** ordinary school editing flows are available
   under the operator's own identity. The school sees the approved scope and operator in its audit.
5. **Given** a legacy read-only grant, an expired or revoked grant, or a request for a different
   school, **When** the operator attempts to edit through an existing form or a direct request,
   **Then** the edit is refused.
6. **Given** an operator working under editable support, **When** they try to issue or extend
   support access, or preserve their own access after the school's grant ends, **Then** the attempt
   is refused and the school keeps control of approval and revocation.

---

### Edge Cases

- The school's last director tries to remove their own director role: the system prevents a
  school from having no one able to manage roles.
- An invitation is sent to a wrong or outdated phone number or email: the administrator can revoke
  it and send a new one; the old one can no longer be used.
- Two guardians in the same family share one email address: only one account can use it; the
  other guardian needs their own address before getting an app account. They remain separate
  people with separate access.
- A person's role is removed while they have a page open: the next action is refused; no cached
  data from that role remains visible after refresh.
- A pupil is invited as a student and later becomes an adult learner: the same record and account
  continue; no duplicate person is created.
- A person's email address changes or is lost: an administrator updates it after confirming
  the person's identity; the old address can no longer receive sign-in codes.
- A device's language is French or English while the school language is Arabic: the school's
  language preference applies unless the person chose another supported language.

## Requirements *(mandatory)*

### Functional Requirements

**Workspace and configuration**

- **FR-001**: System MUST host each independent school as a separate workspace whose data is
  isolated from every other school.
- **FR-002**: System MUST let a school record one or more campuses within the school without
  creating a separate workspace.
- **FR-003**: Authorised school staff MUST be able to set the school's name, logo, colour palette
  and typeface (each chosen only from Manbitna's curated catalog, feature 009), contact details, timezone, currency, weekend days, digit style, date display (Gregorian, Hijri
  or both), language preferences and attendance mode.
- **FR-004**: System MUST apply the school's identity (name, logo, palette, typeface, contacts) to
  its screens, invitations, family portal and printed documents, with Manbitna shown only as a
  small provider endorsement. A school without a logo shows the Manbitna icon in its palette.
  Screens outside any school (sign-in before a school is chosen, the operator console) show
  Manbitna uncoloured.
- **FR-005**: System MUST display all times in the school's timezone.

**Invitations and sign-in**

- **FR-006**: Every account MUST originate from an invitation that belongs to one school and one
  verified person record, issued by an authorised school user (or by a platform operator for a
  school's first owner — see feature 008).
- **FR-007**: Invitations MUST expire, be revocable, and be single-use.
- **FR-008**: Every account (staff, guardian, student) MUST sign in with a one-time code sent to
  the person's email address; no passwords are stored. A person without an email address cannot
  have an account until one is added. WhatsApp verification MAY be added later only if it can be
  offered at no cost; SMS codes are out of scope for the pilot.
- **FR-009**: One-time codes MUST expire, be single-use and limit failed attempts. Sessions MUST
  persist on a personal device so teachers and families are not asked to sign in every day;
  sessions of people with tuition or salary access MUST expire sooner. A person who loses access
  to their email address regains access after an administrator updates it (see Edge Cases).
- **FR-010**: System MUST let a signed-in person sign out of all their devices, and let an
  administrator end all sessions of a person in that school.
- **FR-010a**: System MUST let a signed-in person list their own live sessions (not revoked, not
  expired) on every surface that offers sign-out of all devices, web and apps (015 FR-016). Each
  entry carries the app it is for (web, Android or iPhone), a device name when one is known, when
  it was created, when it was last used, and whether it is the session making the request; this
  one comes first, then the most recently used. The list belongs to the account, not to a school,
  holds only that account's sessions, and never carries a session token or its hash.

**Roles, homes and context**

- **FR-011**: System MUST support the school roles Director (مدير المدرسة), Administrator
  (مسؤول الإدارة), Teacher (المعلّم), Student (الطالب), Guardian (وليّ الأمر) and Finance officer
  (مسؤول المالية), and the platform role Platform operator (مسؤول المنصّة).
- **FR-012**: System MUST show each role its own first screen and navigation as described in User
  Story 1, and MUST refuse direct access to pages outside the active role.
- **FR-013**: The header MUST always show the current school and the active role.
- **FR-014**: A person holding several roles or school memberships MUST switch context explicitly;
  data, counts, search results and notifications MUST belong to the active context only.
- **FR-015**: Guardian access MUST be granted per linked child and per billing relationship; a
  shared address, surname, phone number or household MUST NOT grant access.
- **FR-016**: The school MUST be able to decide, per student, whether the student gets their own
  account; younger pupils are served through guardian access.

**Permissions and revocation**

- **FR-017**: Tuition handling, salary visibility, contact numbers (guardians' and staff's) and announcement rights
  for cover staff MUST be separate permissions that a director can grant or delegate to named
  people.
- **FR-018**: Removing a role, ending an assignment or ending a guardian link MUST remove the
  associated access, and access MUST be re-checked each time data is read.
- **FR-019**: System MUST prevent a school from being left without anyone able to manage roles.
- **FR-020**: System MUST record every invitation, role change, permission grant and revocation
  with actor, timestamp and reason, viewable by authorised school administrators.

**Platform operator**

- **FR-021**: Platform operators MUST see school setup, support-request and service status without access to school records.
- **FR-022**: Operator access to school records MUST require a school-approved support grant with
  a stated purpose and an end time; every access under the grant MUST be recorded and visible to
  the school; the grant MUST end automatically.
- **FR-022a**: Support access MUST be a dedicated destination under web Administration for
  users with permission to manage support grants.
- **FR-022b**: A newly approved grant MUST explicitly show the school's approval of edit access,
  including finance, attendance corrections and school configuration. The operator MUST use the
  normal school workflows within that school and under their own identity. Existing read-only
  approvals MUST retain their original scope. The authorised scope MUST be shown to the school.
- **FR-022c**: Edits MUST retain the same validation, permission distinctions, approval limits
  where applicable and audit history as the ordinary school workflow. The system MUST re-check
  the operator's account, grant scope, target school and expiry at each request. Operators using
  the grant MUST NOT issue, renew or extend support access, create permanent access for themselves,
  or count towards the school's last-manager safeguard.

**Arabic and accessibility**

- **FR-023**: All screens, messages, invitations and errors MUST be available in Arabic with RTL
  layout and RTL focus order on phone and desktop.
- **FR-024**: Phone numbers, emails, IDs and Latin-script names MUST be displayed in their natural
  direction within Arabic text.
- **FR-025**: Every school role's functions, including school administration (invitations,
  roles, permissions, settings, audit trail, support grants), MUST be available both in the
  mobile app and on the web. Teacher and family screens MUST be fully usable on a phone; office
  screens are optimised for desktop on the web and for one-handed use in the app. The platform
  operator console is web-only.

**Worker observability**

- **FR-026**: Cloudflare Worker traces MUST be enabled in staging, production and demo through
  the infrastructure and deployment configuration, preserving existing logs and invocation logs.
  Use Cloudflare's default trace sampling and retention; no custom spans, external exporter or
  paid-plan upgrade is required.
- **FR-027**: Every push to `main`, including code-only changes, MUST automatically deploy
  staging and demo after their infrastructure applies succeed. Production MUST remain a manual
  release. Automatic deployment remains gated on the configured infrastructure being ready.
- **FR-026a**: A Worker HTTP request awaiting a response MUST have a five-second wall-time
  deadline. On expiry, return a localised timeout response with a support request ID. For writes,
  tell the user to verify the result before resubmitting because a commit may already have taken
  effect. The Worker MUST abandon the timed-out database connection without replaying the request.
  Logs for stalled or failed database operations MUST identify the pending operation and elapsed
  time under the same request ID, without collecting SQL text, parameters, or school data.

### Key Entities

- **School**: an independent school's workspace; owns all of its records. Attributes: name,
  logo, palette and typeface (from the catalog), contacts, timezone, currency, weekend days, digit/date display, languages,
  attendance mode, enabled programmes, status.
- **Campus**: an optional physical site within one school.
- **Person**: a human known to a school (staff member, student or guardian), with name as entered
  in Arabic and optional Latin spelling. The same human may be a person in several schools; each
  school's record is separate.
- **Account**: the sign-in identity of a human, identified by their email address, linked to
  one or more school memberships.
- **Membership / Role assignment**: links an account to a school with one role, active dates and
  status.
- **Invitation**: a single-use, expiring offer for a verified person to create or link an account
  in a school with a given role.
- **Permission grant**: an explicit, named grant of a sensitive permission (tuition, salary
  visibility, contact numbers, cover-staff announcements) to a person, with grantor and dates.
- **Support grant**: a time-limited, purpose-stated authorisation for a platform operator to access
  a school's records.
- **Audit event**: an immutable record of who did what, when, in which school, and why.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every invited pilot staff member (director, administrator, at least one teacher,
  finance officer) signs in and reaches their role's home without founder help.
- **SC-002**: An invited guardian completes first sign-in on their own phone in under 3 minutes
  from opening the invitation.
- **SC-003**: Zero cross-school, unrelated-child or unauthorised salary disclosures across the
  agreed access checks, including direct links, search and notifications.
- **SC-004**: A person with two roles switches context in no more than two taps, and in 100% of
  checks sees only the active context's data.
- **SC-005**: After a role is removed, the person can no longer open any data from that role on
  their next action.
- **SC-006**: Arabic-speaking school staff review every role's home screen and report no
  direction, truncation or translation defects before pilot launch.
- **SC-007**: A second school with different name, logo, weekends, currency and digit style is
  configured without any code change.

## Assumptions

- The founding school's staff have smartphones; the office has at least one desktop or laptop.
- A guardian's registered phone number remains the main contact for calls (feature 002); an
  email address is required only for an app account during the pilot.
- Default sign-in settings (adjustable in planning): codes valid 10 minutes with at most 5
  attempts; family and teacher sessions last 30 days on a device; sessions with tuition or salary
  access end after 12 hours of inactivity.
- Which older pupils receive student accounts is decided by each school; the pilot default is
  guardian access only, with student accounts enabled per student.
- French and English interface translations are desirable for future schools but not required for
  the pilot; Arabic is required.
- Single sign-on with external identity providers is out of scope for the pilot.
- Home-screen content (groups, registers, balances, notices) is delivered by features 002–007;
  this feature delivers the role routing, shell and empty states.
- School provisioning and demo workspaces are covered by feature 008. Schools are not billed
  (constitution 1.8.0), so there is no subscription tracking.
