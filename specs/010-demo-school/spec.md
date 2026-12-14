# Feature Specification: Demo School

**Feature Branch**: `010-demo-school`

**Created**: 2026-12-01

**Status**: Draft

**Input**: User description: "Demo school for Manbitna (feature 010). A complete, fictional demo
school that people can try without an account, used for our own testing (the founder, the director
and his staff) and to show Manbitna to other schools. Decisions from the founder (2026-12-01): (1) it
runs both locally with one command (Docker: database plus app, seeded, ready in minutes on any
computer) and on the web at a demo address (for example demo.manbitna.com) once the Cloudflare, Neon
and Resend accounts exist; (2) visitors enter by picking a role on a demo-only page, no email, and
this entrance must never exist in the real product; (3) because other schools will see it, each
visitor's changes must not disturb other visitors: every visitor gets their own copy of the demo
school, which expires and is erased automatically. […] The demo is clearly marked as a demo on every
page, warns visitors not to enter real personal data, sends no real emails or messages (a demo
mailbox shows what would have been sent), and stays within the free-tier budgets."

## Clarifications

### Session 2026-12-01

- Q: Where does the demo run? → A: Both: one command starts it on any computer with Docker, and the
  same demo is published at a web address once the accounts exist. (Founder decision 2026-12-01.)
- Q: How do people enter the demo? → A: By picking a role on a demo-only page, without email; the
  real product never has this entrance. (Founder decision 2026-12-01.)
- Q: Who is the demo for? → A: Our own testing and also schools that might buy Manbitna, so each
  visitor's changes must not disturb other visitors. (Founder decision 2026-12-01.)
- Q: Should the demo be a school inside production, reached at its own subdomain? → A: No. The demo is
  its own environment at demo.manbitna.com (its own app and database, like staging); inside it each
  visitor's copy is an ordinary school. (Founder decision 2026-12-01.) The later
  [production school subdomains](../014-school-subdomains/spec.md) do not apply to demo copies.

## Relation to other features

- **008 (onboarding and exit), User Story 2** lets an operator prepare a branded demo for a named
  prospect. That demo is a copy of this feature's demo school with the prospect's name and logo and a
  longer life; 008 builds on 010 and does not define a second demo.
- **Every feature (001–009 and later)** adds its own demo data to the demo school when it ships, so
  the demo always shows everything the product can do (FR-014).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Try the school as any role, in one click (Priority: P1)

A visitor opens the demo address. A demo-only entrance page, in Arabic with French and English
available, explains in two sentences that this is a fictional school to try freely, warns not to type
real personal data, and offers the roles: the director, the administrator, the finance officer, a
teacher, a guardian, a student and an adult learner, each with one line on what that person does and
sees. The visitor picks "the director" and lands on the director's home of their own copy of the demo
school, already full of realistic data: students and guardians, staff, groups, the calendar and, as
features ship, the timetable, attendance, notices, fees and pay. A bar on every page says "demo
school", and lets the visitor change role ("see what the teacher sees") or start over.

**Why this priority**: It is the whole point: testers and prospective schools try the product in
seconds, without an account, an invitation or an email.

**Independent Test**: Open the demo, pick each role in turn, and confirm each lands on that role's
home of the same copy, with that role's data and nothing more (a teacher sees her groups only, a
guardian his children only).

**Acceptance Scenarios**:

1. **Given** a first visit to the demo, **When** the visitor picks "the director", **Then** they see
   the director's home of a new copy of the demo school within a few seconds, with the demo bar.
2. **Given** a visitor acting as the director, **When** they enrol a new student and then change to
   "a teacher" from the demo bar, **Then** they see the school as that teacher sees it, in the same
   copy, without signing in.
3. **Given** a visitor acting as a guardian, **When** they open the address of a director's page,
   **Then** access is refused exactly as in the real product: the demo grants nothing a role would
   not have.
4. **Given** the real product (staging or production), **When** anyone asks for the demo entrance
   or the demo bar's actions, **Then** they do not exist there.

---

### User Story 2 - My copy is mine, and it cleans itself up (Priority: P1)

Each visitor works in their own copy of the demo school. What one visitor adds, changes or removes
never appears for another visitor, and the original demo school never changes. Coming back later in
the same browser opens the same copy, as the visitor left it. "Start over" erases the copy and
starts a fresh one. A copy that nobody uses for 7 days is erased with everything typed into it.

**Why this priority**: Prospective schools see the demo at the same time as our own testers; one
person's experiments must not spoil another's visit, and anything typed into a demo must not linger.

**Independent Test**: Two visitors in two browsers each enrol a student with the same name and
withdraw a different existing student; each sees only their own changes; "start over" restores the
original data for one of them only; a copy left unused past its expiry no longer exists.

**Acceptance Scenarios**:

1. **Given** two visitors in different browsers, **When** one changes a group, **Then** the other's
   copy still shows the group unchanged.
2. **Given** a visitor who returns the next day in the same browser, **When** they open the demo,
   **Then** their copy opens as they left it, with the dates arranged as on the first day.
3. **Given** a visitor who chooses "start over" and confirms, **When** the new copy opens, **Then**
   none of their earlier changes remain, and the old copy no longer exists.
4. **Given** a copy unused for 7 days, **When** the nightly cleanup runs, **Then** the copy and
   everything in it are erased, including its demo mailbox and history.

---

### User Story 3 - Run the whole demo on my computer with one command (Priority: P1)

The founder, a developer or a tester runs one command on a computer with Docker. A few minutes later
(the first time, after downloads) the demo opens in the browser at a local address with the same
entrance page, the same demo school and the same behaviour as the web demo. No account, password,
secret or internet connection (after the first download) is needed. Stopping and running the command
again starts cleanly.

**Why this priority**: It works today, before any hosting account exists, and gives every tester the
same setup in minutes.

**Independent Test**: On a clean computer with Docker only, run the documented command, open the
printed address, pick a role and use the school.

**Acceptance Scenarios**:

1. **Given** a computer with Docker and no other setup, **When** the documented command runs,
   **Then** the demo is ready at the printed local address within 10 minutes the first time and
   within 2 minutes after that.
2. **Given** the local demo running, **When** the computer has no internet connection, **Then** the
   demo still works, fonts and icons included.
3. **Given** the local demo, **When** the command is stopped and run again, **Then** it starts
   without errors and the demo school is complete.
4. **Given** a developer with Rust and Docker, **When** they use the host-run launcher, **Then**
   only the disposable database runs in Docker and the demo app runs on the host with the same
   fictional school and fresh-start behaviour.

---

### User Story 4 - See the messages the school would have sent (Priority: P2)

Nothing leaves a demo: no email, text message or notification reaches anyone. Every message the
school would have sent (an invitation, a sign-in code, an absence alert, a notice, a receipt) appears
instead in the copy's demo mailbox, reachable from the demo bar, showing who it was for, when, and its
content as the recipient would have read it.

**Why this priority**: Prospective schools want to see what families receive; testers need to check
messages; and a public demo must never be usable to send messages to real people.

**Independent Test**: In a copy, invite a new teacher with any address; confirm the invitation is
listed in the demo mailbox and that no message reached that address.

**Acceptance Scenarios**:

1. **Given** a copy, **When** the director invites someone at a real-looking address, **Then** the
   invitation appears in the demo mailbox and nothing is sent.
2. **Given** a copy, **When** the visitor opens the demo mailbox, **Then** they see only their own
   copy's messages, newest first.

---

### User Story 5 - A school that looks real, today (Priority: P2)

The demo school feels like a real Algerian Islamic private school on the day of the visit: its
academic year and term include today, the timetable runs this week, past weeks have attendance,
upcoming holidays lie ahead, and fees and pay show a believable month. Its people are fictional:
staff with availability and phone numbers, about a hundred students in families (siblings, a family
with one guardian, an adult learner, a withdrawn student, applicants waiting, a few unverified
numbers), groups across full-time, Arabic and Qur'an programmes, one group at capacity. Names, dates
and wording read naturally in Arabic, with Latin spellings for French and English.

**Why this priority**: A thin or obviously fake demo does not convince a director; realistic data
also exercises the product the way a real school would.

**Independent Test**: Open a copy on any date, including a weekend day or a date in the summer
break, and confirm the home pages show a current week with classes, recent attendance and upcoming
events; the founder's director confirms the data looks like a real school.

**Acceptance Scenarios**:

1. **Given** a copy created on any date, **When** the visitor opens the teacher's home, **Then** it
   shows the next teaching day's classes and a past week of attendance (once 004 ships).
2. **Given** a copy created on a weekend day, **When** the visitor opens the director's home,
   **Then** it shows the next teaching day.
3. **Given** a copy, **When** the visitor browses students, **Then** every name and number is
   fictional and no data of a real person or school appears anywhere.

---

### User Story 6 - Suggested things to try (Priority: P3)

The entrance page and the demo bar offer a short list of things to try for the chosen role, for
example "enrol a student with two guardians", "move a student to another group", "take today's
attendance", "send a notice to a group's families". Each opens the right page. The list follows the
features that have shipped.

**Why this priority**: Prospective directors complete the key actions faster with a guide; useful but
not required for the demo to work.

**Independent Test**: For the director, follow each suggestion and confirm it opens the page where
the action can be done.

**Acceptance Scenarios**:

1. **Given** the director role, **When** the visitor opens "things to try", **Then** each suggestion
   opens the page where it can be done, in the visitor's language.

---

### Edge Cases

- **Cookies cleared or another browser**: the visitor cannot reach their old copy; picking a role
  creates a new copy; the old one expires on its own.
- **Two tabs**: both tabs work in the same copy.
- **Copy expired while open**: the next action leads to the entrance page with a short message that
  this demo copy has ended and an offer to start a new one.
- **Many visitors at once**: copies are created as fast as the budget allows; when the demo holds its
  maximum number of copies, the least recently used copy not used for 24 hours is erased to make room;
  if none qualifies, the visitor is told the demo is busy and to try again shortly. Creating copies is
  limited per network address (FR-007).
- **Real personal data typed in**: the warning on the entrance page and the demo bar is the guard;
  the copy expires and is erased with it; nothing is sent, exported to a third party or shown to
  another visitor.
- **A spreadsheet of a real school uploaded to the import**: the demo import accepts only the sample
  rosters it offers; any other file is refused with a message (008 FR-005).
- **A logo uploaded in the settings**: accepted, kept in the copy and erased with it.
- **A visitor guesses another copy's page address or a real school's address**: not found; demo
  copies are unreachable from one another, and a demo deployment holds no real school.
- **A copy created on the last teaching day of a term, during a holiday or in the summer**: the
  copy's calendar is arranged so that a teaching week is current or next.
- **Search engines**: demo pages ask not to be indexed.
- **Local demo started twice on one computer**: the second start reports the address already in use.
- **The demo deployment runs an older version than a copy's data**: copies are erased on each
  release of a new demo school version that cannot read them, with the entrance page saying so.

## Requirements *(mandatory)*

### Functional Requirements

**Where the demo exists**

- **FR-001**: The demo entrance, the demo bar, demo copies and the demo mailbox MUST exist only in a
  deployment explicitly made as a demo (the web demo and the local demo). Staging and production
  MUST NOT offer them, and an automated check MUST prove a production build answers "not found" to
  every demo address.
- **FR-002**: A demo deployment MUST hold no real school and no real person; it is a separate
  environment with its own database, managed as code like staging and production.
- **FR-003**: The local demo MUST start with one documented command on a computer with Docker, with
  no account, password or secret, and work offline after the first download.

**Entering and using the demo**

- **FR-004**: The entrance page MUST describe the demo, warn visitors not to enter real personal
  data, offer the roles (director, administrator, finance officer, teacher, guardian, student, adult
  learner) each with a one-line description, and offer Arabic (default), French and English.
- **FR-005**: Picking a role MUST open the visitor's own copy of the demo school (creating it on the
  first pick) as a fictional person who holds that role, with exactly that role's access as in the
  real product; the demo MUST grant nothing beyond what that role has.
- **FR-006**: Every page of a demo copy MUST show the demo bar: the words "demo school", the warning
  about real data, "change role", "demo mailbox" and "start over". The Android app shows the same
  bar when connected to a demo deployment.
- **FR-007**: Creating copies MUST be limited per network address (at most 10 an hour) and in total
  (a maximum number of live copies sized to the demo database's free storage, at least 100); when
  the maximum is reached, the least recently used copy unused for 24 hours is erased first,
  otherwise the visitor is told the demo is busy.

**Copies**

- **FR-008**: Each copy MUST be a separate school: nothing done in one copy is visible in another copy
  or changes the demo school it was made from.
- **FR-009**: A visitor's browser MUST reopen the same copy until it is erased; "start over" MUST
  erase the visitor's copy, after a confirmation, and create a fresh one.
- **FR-010**: A copy unused for 7 days MUST be erased with everything in it (its people, records,
  uploads, mailbox, audit and history) by the nightly cleanup; erased copies MUST leave no data
  behind beyond anonymous counts.
- **FR-011**: When a copy is created, its dates MUST be arranged around the creation date: the current
  academic year and term contain it, the current or next week is a teaching week, past weeks hold
  history (attendance, payments) and future dates hold upcoming events (holidays, due dates).

**Messages and data**

- **FR-012**: No email, text message or push notification MUST leave a demo deployment. Every message
  the product would send MUST instead be stored in the copy's demo mailbox, listed newest first with
  recipient, time and content as the recipient would read it.
- **FR-013**: The import in a demo MUST offer the sample rosters and MUST refuse any other file.
- **FR-014**: The demo school MUST hold realistic, fictional data for every shipped feature: school
  settings (a palette and typeface from the catalog, Algerian timezone, phone region, Friday–Saturday
  weekend), a year with three terms, programmes (full-time, Arabic, Qur'an), rooms, about 12 staff
  with availability and numbers, about 100 students in families (siblings, single-guardian families,
  an adult learner, a withdrawn student, applicants, unverified numbers), groups with teachers and
  enrolments (one at capacity), and, as each later feature ships, its records (timetable, attendance
  history, notices and messages, tuition, pay). A feature MUST NOT be marked done until the demo
  school shows its data, and an automated check MUST fail when a feature's school data stays empty
  in the demo school.
- **FR-015**: Demo pages MUST ask search engines not to index them.

**Operating the demo**

- **FR-016**: The operator console of the demo deployment MUST show anonymous counts only: live
  copies, copies created and erased per day, copies refused as busy; it MUST NOT record anything
  about visitors beyond what the per-address limit needs, kept no longer than one day.
- **FR-017**: A new version of the demo school MUST reach new copies on the next release; copies
  that the new version cannot read MUST be erased, and the entrance page MUST say so to returning
  visitors.
- **FR-018**: Copying the demo school and erasing a copy MUST stay within the free-tier limits of a
  single request, working in steps with a short progress message if one request cannot do it.

### Key Entities *(include if feature involves data)*

- **Demo school (template)**: the reference fictional school with all its data, versioned with the
  product; never used directly, only copied.
- **Demo copy**: a school made from the template for one visitor; holds creation date, last use and
  the version of the template it came from; erased on expiry or "start over".
- **Demo persona**: a fictional person of the template offered on the entrance page for a role
  (the director, a teacher with groups, a guardian of two children, a student, an adult learner…).
- **Demo visit**: the link between a visitor's browser and their copy; holds no personal data.
- **Demo mailbox message**: a message the product would have sent from a copy: recipient as typed,
  kind, time and content.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A first-time visitor sees their role's home in their own copy within 10 seconds of
  picking a role on the web demo, and within 3 seconds on later visits.
- **SC-002**: A prospective director completes the three 008 demo actions (change a class, take
  attendance, find the family record) in under 10 minutes without help, once 003 and 004 ship.
- **SC-003**: In tests with two visitors acting at the same time, 0 changes of one visitor appear to
  the other, and the demo school template is unchanged.
- **SC-004**: On a computer with Docker only, the local demo is usable within 10 minutes of the
  single command the first time and within 2 minutes after.
- **SC-005**: Over a month of the web demo, 0 emails or messages reach anyone.
- **SC-006**: 7 days after a copy's last use, 0 records of that copy remain.
- **SC-007**: The web demo serves at least 100 live copies at once within the free tier.
- **SC-008**: 100% of the product's pages show the demo bar in a demo copy, and 0 demo addresses
  answer in a production build.
- **SC-009**: The founder's director and two of his staff confirm the demo school reads like a real
  school (names, groups, calendar, numbers) and would recognise their own work in it.

## Assumptions

- The web demo waits for the founder's Cloudflare, Neon and Resend accounts like staging and
  production; the local demo works before them. The web demo needs no email provider, since it sends
  nothing (FR-012).
- The demo deployment is its own environment (for example demo.manbitna.com) with its own database,
  defined in the infrastructure code next to staging and production.
- A copy lives 7 days after its last use; "start over" is always available. These defaults suit
  both our testers and a prospect who shows the demo to colleagues over a few days.
- Roles offered on the entrance page are fixed personas of the template; a visitor cannot create
  accounts by email in a demo (invitations land in the demo mailbox and can be read there; accepting
  one is not available in the demo, so no account is ever made from a typed address).
- The Android app reaches the demo when a build is pointed at a demo deployment; its role picker and
  demo bar come with the Android work (pending the SDK).
- Anonymous counts are enough to run the demo; no analytics or tracking of visitors is collected.
- The demo school's data is fictional and written with the product; the founder reviews it for
  realism (SC-009).
