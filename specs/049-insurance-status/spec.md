# Feature Specification: Insurance status

**Feature Branch**: `049-insurance-status`

**Created**: 2026-12-25

**Status**: Draft

**Input**: User description: "Declare students, teachers and staff as insured, then filter and print that list from the existing directories."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Mark people as insured (Priority: P1)

The office records that a student, teacher or employee is insured, one person at a time or many at once.

**Why this priority**: Without the marks there is nothing to filter or print.

**Independent Test**: Select several students and mark them insured, mark one employee from their row, then remove one mark.

**Acceptance Scenarios**:

1. **Given** students who are not insured, **When** the office selects them and marks them insured, **Then** each shows as insured.
2. **Given** an insured person, **When** the office marks them not insured, **Then** they show as not insured and the earlier mark stays in the history with who and when.
3. **Given** a selection with some people already insured, **When** it is marked insured, **Then** only the others change and the result says how many changed.

---

### User Story 2 - Filter and print the insured list (Priority: P1)

The office narrows the students, teachers, employees or People list to insured (or not insured) people and prints it.

**Why this priority**: This is the list the school hands over or checks against.

**Independent Test**: Filter each of the four lists by insured and by not insured, and print each.

**Acceptance Scenarios**:

1. **Given** a directory with both states, **When** the office filters by insured, **Then** only insured people show, with matching counts.
2. **Given** the insured filter is on, **When** the list is printed, **Then** the document holds exactly those people, names the filter and shows the count.
3. **Given** the filter "not insured", **When** combined with a search or another filter, **Then** results satisfy all of them.

### Edge Cases

- A person who is both a teacher and an employee has one status, the same wherever they appear.
- A new student or staff member is not insured.
- An archived or departed person keeps their status and history; it changes nothing about their access.
- A selection containing someone the user may no longer edit changes nothing for that person and says so.
- A second school never sees or changes another school's statuses.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every student, teacher and employee MUST have an insurance status: insured or not insured, not insured by default.
- **FR-002**: The status MUST stay until someone changes it. It has no dates, school year, policy number or payment.
- **FR-003**: Directors and administrators MUST be able to mark a person insured or not insured, from the row menu and from the record: a pupil's edit page (the record itself only states it), or the staff record.
- **FR-004**: The students, teachers, employees and People lists MUST offer «mark insured» and «mark not insured» on a selection, including «select all». Amends 046 FR-025.
- **FR-005**: Each change MUST be kept as a new history entry with the actor and time, never overwritten, and appear in the school's audit trail.
- **FR-006**: The three directories and the People list MUST show the status in its own column (on phones, on the row) and filter by insured or not insured, combined with their existing search and filters.
- **FR-007**: Directory printing (046 FR-023) MUST include the status column and name the insurance filter when on. Amends 046 FR-024 for the students print columns.
- **FR-008**: Only roles with office access to these lists may see or change the status. Teachers, guardians and students MUST NOT see it on any screen, list, print, search or interface.
- **FR-009**: Access MUST be checked again for every person at the time of each change, filter, count and print.
- **FR-010**: Web, Android and iPhone MUST offer the same functions, in Arabic (designed first), French and English.
- **FR-011**: The director's assistant connection (026) MUST be able to read and set the status wherever it can for the web director.
- **FR-012**: The demo school MUST include insured and not insured students, teachers and employees.
- **FR-013**: On the People list the insurance column MUST replace the form of address column, on screen, on phones and in print. Form of address stays editable in the person's edit dialog, and the «form of address not set» view stays. Amends 013 FR-031.
- **FR-014**: On the People list, a person who is not a student, teacher or employee (a guardian only, for example) MUST show no status and cannot be marked.

### Key Entities

- **Insurance mark**: a school, one person who is a student or staff member, insured or not, who set it, when. The latest mark is the current status.

### Personal data

One new field, the insurance status, needed so the school can tell and show who is covered. It holds no health information and nothing about the policy.

### Notifications

None. The status is internal office record keeping, so no push or inbox message.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The office can mark a class of 30 students as insured in under 1 minute.
- **SC-002**: The office can get a printed list of insured students in under 30 seconds.
- **SC-003**: Every printed list matches the filtered screen exactly, person for person.
- **SC-004**: Teachers, families and other schools see the status of zero people.

## Assumptions

- The school decides who is insured; the product records it and does not check with any insurer.
- There is no new insurance page. The People list can show all staff together; students print from their own directory.
- "Staff" means the people in the existing Employees directory.
- Imports of students do not set the status.
- Exporting to a spreadsheet file is out of scope.
