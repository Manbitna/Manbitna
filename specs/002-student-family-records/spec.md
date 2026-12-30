# Feature Specification: Student and Family Records

**Feature Branch**: `002-student-family-records`

**Created**: 2026-11-30

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` section "Student and family directory ·
سجلات الطلاب والأسر" and the guardian-calling part of "Reaching a family", plus the Arabic
director brief ("البيانات التي يقوم عليها الجدول"). Founder request: "student profiles (name,
birthdate…) and student parent info (contact etc.)".

## Clarifications

### Session 2026-11-30

- Q: Who verifies each guardian, their registered phone number and their payer role? → A: The administrator, at the enrolment desk, on sight of an ID card or the family booklet. (Founder decision 2026-11-30, question page.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Enrol a student with their guardians (Priority: P1)

At the office desk, the administrator creates a student: school ID, name as supplied in Arabic,
optional Latin spelling, date of birth, sex, enrolment date and status. They add one or more
guardians with name, relationship to the child, registered phone number, contact priority and
optional email, and record for each guardian whether they receive attendance updates, can see
charges and are an accountable payer. If the guardian already exists (a sibling is enrolled), the
administrator links the existing guardian instead of creating a new one.

**Why this priority**: Every other module (groups, attendance, messages, tuition) depends on
correct student and guardian records.

**Independent Test**: Enrol two siblings sharing one mother, with the father as payer for only one
of them; verify the records, links and flags are stored exactly as entered.

**Acceptance Scenarios**:

1. **Given** the administrator enters a name with diacritics (e.g. "مُحَمَّد أَمِين"), **When** the
   record is saved, **Then** the name is stored and displayed exactly as typed.
2. **Given** a guardian already linked to one child, **When** the administrator enrols a sibling
   and links that guardian, **Then** a single guardian record is linked to both children.
3. **Given** a student without any guardian, **When** the administrator tries to activate the
   enrolment, **Then** the system asks for at least one guardian unless the student is recorded
   as an adult learner.
4. **Given** two guardians, **When** contact priority is set, **Then** the office sees the
   guardians in that order on the student record.

---

### User Story 2 - Find a student and reach the right guardian (Priority: P1)

The administrator searches by Arabic name (with or without diacritics, tolerant of common letter
variants), Latin spelling, school ID or guardian phone, opens the student record, sees guardians
in contact-priority order, and taps a guardian's registered number to call. Before dialling, the
screen shows the guardian's name and relationship (e.g. "الأم — فاطمة"). Only authorised staff see
the number.

**Why this priority**: The office's most frequent action, and the urgent fallback when a family has
no app or notifications are off.

**Independent Test**: Search "محمد" and find a student stored as "مُحَمَّد"; open the record and
start a call to the designated guardian on a phone; sign in as an unauthorised user and verify the
number is hidden.

**Acceptance Scenarios**:

1. **Given** a student stored as "إيمان", **When** the administrator searches "ايمان", **Then** the
   student is found.
2. **Given** an authorised administrator on a phone, **When** they tap the guardian's number,
   **Then** the phone's dialler opens with that number after the name and relationship are shown.
3. **Given** a teacher without contact-number permission, **When** they open a student in their
   group, **Then** guardian names may be shown but numbers are not.
4. **Given** any guardian, **When** they use the family app, **Then** they never see another
   family's names or numbers.

---

### User Story 3 - Import an existing roster from a spreadsheet (Priority: P2)

The administrator uploads the school's existing spreadsheet of students and guardians, maps
columns, previews the result, reviews flagged possible duplicates and errors, and confirms. Nothing
is created until confirmation. The import is recorded so it can be reviewed later.

**Why this priority**: The founding school already has records; re-typing them would block the
pilot. Manual entry (Story 1) still works without it.

**Independent Test**: Import a sample spreadsheet with one duplicate student, one guardian shared by
two students and one invalid date; verify the preview flags each issue and the confirmed import
creates the expected records only.

**Acceptance Scenarios**:

1. **Given** a spreadsheet where two rows have the same name and date of birth, **When** the
   preview is shown, **Then** both rows are flagged as a possible duplicate for review.
2. **Given** a row with an existing guardian phone number, **When** previewed, **Then** the system
   proposes linking to the existing guardian rather than creating a new one.
3. **Given** the administrator cancels at preview, **When** they return to the directory, **Then**
   no records were created or changed.

---

### User Story 4 - Keep family relationships correct over time (Priority: P2)

Families change: a guardian is added or removed, the payer changes from one parent to the other, a
guardian's phone number changes, custody arrangements change. The administrator updates links with
an effective date and reason. Changes are recorded with actor and date, and access follows the
current links (feature 001).

**Why this priority**: Wrong guardian links expose children's data to the wrong adult; the pilot
will meet such changes within its first term.

**Independent Test**: Remove a guardian's link to a child with a reason; verify the guardian loses
access to that child and the change appears in the record's history.

**Acceptance Scenarios**:

1. **Given** a guardian's link is ended today, **When** that guardian signs in, **Then** the child
   no longer appears in their app.
2. **Given** the payer changes from the father to the mother from next term, **When** next term's
   charges are created, **Then** they are assigned to the mother, while earlier charges remain with
   the father.
3. **Given** a guardian's phone number is changed, **When** the change is saved, **Then** the old
   number is kept in history and the new one is marked unverified until verified.

---

### User Story 5 - Transfer, withdraw and re-enrol without losing history (Priority: P2)

A student moves to a different group from a given date, leaves the school, or returns a year later.
A transfer ends one group membership on its effective date and starts another. Withdrawing archives
the student from current rosters while preserving authorised access to past registers, notices and
financial records. A returning student reuses their existing record.

**Why this priority**: Mid-year moves are routine; losing history would break attendance and
finance records.

**Independent Test**: Transfer a student between groups mid-term, archive another, re-enrol the
archived one; verify rosters, history and the single person record.

**Acceptance Scenarios**:

1. **Given** a student moves from group A to group B effective next Saturday, **When** the office
   views group A's past registers, **Then** the student still appears on them.
2. **Given** an archived student, **When** a teacher opens current rosters, **Then** the student
   does not appear.
3. **Given** a former student returns, **When** the administrator searches before creating a new
   record, **Then** the existing record is found and reactivated rather than duplicated.

---

### Edge Cases

- Two different children share the same name and date of birth: the duplicate flag is advisory and
  the administrator can confirm they are different people.
- One phone number is registered for two guardians (e.g. shared family phone): allowed, with a
  warning; each guardian keeps separate links and access.
- A guardian is linked to children who have different payers: the guardian sees only charges for
  which they are the payer or explicitly allowed.
- An adult learner enrols without a guardian: the record is marked as adult and the learner is
  their own contact and payer.
- A name is entered only in Latin script (e.g. a foreign student): allowed; the Arabic field may be
  completed later.
- A spreadsheet uses mixed date formats or Arabic-Indic digits: the preview interprets them or
  flags them for correction; nothing is silently guessed.
- A guardian asks to be removed from attendance updates but remains a payer: the flags are
  independent.

## Requirements *(mandatory)*

### Functional Requirements

**Student record**

- **FR-001**: System MUST store for each student: school ID (unique within the school, entered or
  generated), name as supplied in Arabic, optional Latin spelling, date of birth, sex, enrolment
  dates and status (e.g. applicant, enrolled, withdrawn, graduated), and adult-learner indicator.
- **FR-002**: Sex MUST be recorded to produce grammatically correct Arabic wording in notices and
  documents and to support schools that organise groups by sex; it MUST NOT be used for any other
  automated decision.
- **FR-003**: System MUST preserve names and spellings exactly as entered, including diacritics.
- **FR-004**: A student MUST be able to belong to several groups at once without being enrolled
  twice as a person (group memberships are defined in feature 003).

**Guardian record and links**

- **FR-021**: The student directory MUST open a single enrollment form on desktop web,
  mobile web, Android and iPhone. The name field surfaces accessible school-local student
  matches while typing. A match opens the existing record for review. New learners can be
  enrolled directly with their guardians in one save, preserving duplicate confirmation.
- **FR-022**: Each guardian entered during enrollment MUST support an optional email. For
  operators who can manage invitations, supplying an email reveals a checked invitation
  option. Saving with it checked MUST record the guardian invitation with the enrollment
  and dispatch the email after commit. Guardian access uses the existing invitation
  acceptance and relationship checks. Unchecking saves the email without inviting.
- **FR-023**: An invalid requested invitation or unauthorized request MUST leave no
  partial enrollment. Retrying the same submission MUST NOT create another record or
  invitation. After saving, the office sees whether mail was submitted, held or unconfirmed.
  No push is sent by this operation.

- **FR-005**: System MUST store for each guardian: name, registered phone number, contact language
  preference and optional email; and, per linked child: relationship, contact priority, whether
  they receive attendance updates, whether they can see charges, and whether they are an
  accountable payer.
- **FR-006**: System MUST allow multiple guardians per student and multiple students per guardian.
- **FR-007**: Guardian links, payer assignments and phone numbers MUST be effective-dated, with
  actor, date and reason recorded for every change.
- **FR-008**: A newly entered or changed guardian phone number MUST be marked unverified until an
  administrator verifies it at the enrolment desk, on sight of an ID card or the family booklet. The
  same check confirms the guardian's identity, relationship and payer role. The system records who
  verified, when, and which kind of document was seen, never the document's number.

**Search and contact**

- **FR-009**: Authorised staff MUST be able to search students and guardians by Arabic name
  (insensitive to diacritics and common letter variants), Latin spelling, school ID and guardian
  phone number.
- **FR-010**: Search results MUST respect the searcher's access: a teacher finds only students in
  their current groups; a guardian finds only their linked children.
- **FR-011**: An authorised staff member MUST be able to start a phone call to a guardian's
  registered number from the student or guardian record; the guardian's name and relationship MUST
  be shown before dialling.
- **FR-012**: Guardian phone numbers and emails MUST be visible only to staff holding the contact
  permission and MUST never be shown to other families.

**Import**

- **FR-013**: Administrators MUST be able to import students and guardians from a spreadsheet with
  column mapping and a full preview before anything is created.
- **FR-014**: The import preview MUST flag possible duplicate students (e.g. same or similar name
  and same date of birth) and existing guardians (same phone number) and invalid or ambiguous
  values.
- **FR-015**: Each confirmed import MUST be recorded with actor, date, file name and counts of
  records created, linked and skipped.

**Lifecycle**

- **FR-016**: A transfer MUST end one group membership on its effective date and start another,
  leaving older registers and records attributable to the original group.
- **FR-017**: Archiving a student MUST remove them from current rosters and work lists while
  preserving authorised historical access.
- **FR-018**: Re-enrolling a returning student MUST reuse their existing record.
- **FR-019**: System MUST keep a readable history of each student's enrolment, memberships and
  guardian links.

**Access**

- **FR-020**: Access to student and guardian data MUST follow verified relationships, and the
  boundaries are these. Directors and administrators see every student and guardian of their
  school. A finance officer holding the tuition permission sees student names and payer data only.
  A teacher sees names, relationship and contact priority only for students in their current
  teaching or cover assignments. A guardian sees only the children they are currently linked to,
  and a student only their own record. A shared surname, address or phone number never grants
  access. Guardian numbers and emails need the separate contact-number permission. Every one of
  these is checked each time data is read, so ending a link or an assignment removes access at once.

**Groups, one record per parent, billing** *(amended 2026-12-29)*

- **FR-024**: The office MUST be able to choose a group while enrolling a pupil, while approving an
  applicant or re-enrolling, per imported row, from the pupil's record and for a selection of pupils.
  The group is optional and nothing is preselected; the forms say that a pupil without a group appears
  on no register. A pupil with no current group MUST be findable with a list filter. Membership rules,
  capacity and history are those of feature 003. A refused group refuses the whole enrolment or
  approval; in an import it does not: the pupil is created without a group and the row says why.
- **FR-025**: When a typed guardian name or number matches an existing guardian, the enrolment and
  add-guardian forms MUST offer to link that guardian, naming at most three of their children, never a
  number. Creating a second guardian with a registered number stays possible only as an explicit
  confirmation.
- **FR-026**: The office MUST be able to merge a duplicate guardian into another, with a reason. The
  merge rewrites nothing: each current or scheduled link of the duplicate ends that day and an equal
  link to the kept guardian starts. Earlier links, charges, payments and history stay on the duplicate
  and nothing is deleted. When both are linked to the same pupil only the duplicate's link ends, and
  its flags pass to the kept guardian only when the office confirms it. The new links are unverified
  unless the office checks a document at that moment (FR-008): notices and messages about the child wait
  for it. The kept guardian sees the children of both records and nothing more. A pending invitation of
  the duplicate is revoked. The merged guardian is marked and no longer offered in searches, matches or
  imports. Both belong to the same school.
- **FR-027**: The duplicate check MUST compare Arabic names and Latin spellings separately; a missing
  spelling in one record MUST NOT lower the similarity of the other.
- **FR-028**: Ending or changing the link of the only current payer MUST ask for the new payer among the
  remaining guardians, or an explicit confirmation that nobody is billed. The new payer also sees
  charges. Past charges stay with the former payer.
- **FR-029**: The office MUST be able to approve or decline an applicant from the list of applicants.
  Approving needs no reason (the history records `enrolment`); declining, withdrawing, graduating and
  re-enrolling do.
- **FR-030**: The pupil's overview MUST show the first guardian in call order with their relationship
  and whether the relationship is verified, with the call action for holders of the contact permission.
  The words for a verified relationship and a verified number MUST differ.
- **FR-031**: The office MUST be able to open the list of the pupils an import created and, before
  confirming, download the rows that will not be created with their reasons.
- **FR-032**: The guardian directory MUST offer a filter of guardians whose identity is unverified, and
  verifying from it MUST lead to the next one. Each verification stays one person on sight of a
  document (FR-008).

### Key Entities

- **Student**: a learner in one school. School ID, Arabic name, optional Latin name, date of birth,
  sex, enrolment status and dates, adult-learner indicator.
- **Guardian**: an adult responsible for one or more students. Name, registered phone (with
  verification status), optional email, preferred contact language.
- **Guardian link**: the relationship between one guardian and one student, with relationship
  type, contact priority, receives-attendance flag, can-see-charges flag, payer flag, effective
  dates.
- **Enrolment period**: a span during which a student is enrolled in the school.
- **Import batch**: one spreadsheet import with its preview, decisions and outcome.
- **Duplicate candidate**: a pair of records flagged for review and its resolution.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The founding school's full roster and guardian links are imported or entered and
  reconciled with the school's appointed person before invitations are sent.
- **SC-002**: An administrator enrols a new pupil with two guardians in under 5 minutes without
  founder help.
- **SC-003**: Searching any pilot student's name without diacritics finds them in the first page of
  results in 100% of a 20-name test sample.
- **SC-004**: From a student's record, an authorised administrator starts a call to the designated
  guardian in no more than two taps.
- **SC-005**: Zero cases in the agreed checks where a guardian sees an unlinked child or another
  family's contact details.

- **SC-006**: In each supported client, an authorized office user can add a new minor and request a guardian invitation with one valid save from the student directory.

## Assumptions

- Guardians are identified primarily by phone; email is optional.
- No health, medical or disability information is stored in the pilot (data minimisation). If a
  school needs it, a separate spec must justify it.
- Addresses are outside the pilot. Optional portraits are governed by [024](../024-profile-photos/spec.md).
- Spreadsheet imports are CSV or common spreadsheet formats exported from the school's current
  tools.
- Phone calls happen through the staff member's own phone; the system does not place or record
  calls.
- Group definitions and group memberships are specified in feature 003. This feature keeps the
  student's enrolment status and history, and asks feature 003 to end memberships on withdrawal
  and to carry out a transfer from the student record; it stores no membership itself.
- Account invitations for guardians and students follow feature 001.
