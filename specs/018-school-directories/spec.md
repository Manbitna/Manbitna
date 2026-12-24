# Feature Specification: School directories

**Feature Branch**: `018-school-directories`

**Created**: 2026-12-07

**Status**: Ready for implementation

**Input**: Print school lists, link names to profiles, and list other employees under Administration.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Separate teachers and other employees (Priority: P1)

An office user opens Teachers under the school community or Employees under Administration.
Each list keeps its own search and returns directly to the correct list from a record.

**Independent Test**: Open the two lists in a school with a teacher, a non-teaching employee and a
teacher who also works in administration. Add a teacher without an account or current group.

**Acceptance Scenarios**:

1. **Given** a school with both kinds of employees, **When** the office opens either directory,
   **Then** its rows match that directory, including after a search.
2. **Given** a teacher also works in administration, **When** both directories are opened,
   **Then** the teacher is shown in Teachers once per eligible work period.
3. **Given** a new teacher has no account or group, **When** added from Teachers,
   **Then** their record is immediately searchable there.

### User Story 2 - Open the person from the list (Priority: P1)

From a school list, the office user selects a name to open the corresponding profile directly.

**Independent Test**: Select a student in the directory, group roster and attendance follow-up,
then a teacher and an employee in their lists on desktop and phone layouts.

**Acceptance Scenarios**:

1. **Given** a student in an office list, **When** the office selects their name, **Then** their
   student profile opens. Attendance and membership actions remain available separately.
2. **Given** a person has a visible staff or guardian record, **When** their linked name is selected
   in a directory or office roster, **Then** their own record opens.
3. **Given** the active role can view a name but cannot open the corresponding record, **When**
   the list renders, **Then** it offers no profile link that exceeds that role's access.

### User Story 3 - Print a school directory (Priority: P1)

An office user prints a filtered directory for day-to-day school operations.

**Independent Test**: Filter the student, teacher and employee directories and open each print
view. Check the names, school identity, page continuation and right-to-left layout.

**Acceptance Scenarios**:

1. **Given** a directory has results, **When** the office prepares it for printing, **Then** the
   A4 view preserves its filters, row order and school identity with readable repeated headings.
2. **Given** a filtered directory spans several print batches, **When** the first batch is opened,
   **Then** the view clearly offers the next batch with the same filters.
3. **Given** the office prepares a print view, **When** a director reviews the audit trail,
   **Then** it records the requester and the directory. No contacts or financial data are printed.

### Edge Cases

- A teaching assignment on an ended work period still places that period in Teachers. An active
  teacher role also qualifies the person's staff records. Free-text job titles do not classify people.
- Blank filters use the directory defaults. A filter with no results renders a clear empty state.
- Switching schools or roles requires fresh access checks for both profiles and print views.

## Requirements *(mandatory)*

- **FR-001**: Show complementary Teachers and Employees directories on web, Android and iPhone.
  Employees belongs in Administration and both reuse the existing office staff permissions.
- **FR-002**: Treat a staff period as teaching when it was added as teaching, has a teaching
  assignment, or the person holds an active teacher role in that school. Preserve existing
  profiles, historical staff periods and links. Apply classification before pagination.
- **FR-003**: Link authorised names directly to their canonical profile in the main office
  person directories, group rosters and attendance follow-up. Preserve adjacent task actions.
- **FR-004**: Give office staff a web print action for the student, teacher and employee directories.
  Print a bounded series of matching rows with an explicit continuation for longer results.
  *(Amended by 046 FR-023 and FR-024: every list prints, with its selection and filters.)*
- **FR-005**: Print in the school's language and direction, with its name, a directory title,
  formatted values and no navigation, contact details, account roles or financial data.
- **FR-006**: Recheck same-school office access when producing a print view and record one audit
  event per generated batch. Exclude search text and personal details from audit metadata.

- **FR-007**: Serve the same print batches to the Android and iPhone apps over the bearer API
  (`GET /students/print`, `GET /staff/print`), as the same printable HTML document with the same
  access check, batch size, continuation and one audit event per batch as FR-004 to FR-006. The
  apps hand the document to the platform print or share sheet; they do not build their own.

- **FR-008**: On screen, directory print previews retain the signed-in school navigation and
  context switcher. Printed output excludes navigation and controls.
- **FR-009**: Directory documents show the current school's name and logo, or the school-coloured
  Manbitna mark when no logo exists, with a restrained school-branded header, document title,
  compact readable rows and a small Manbitna endorsement. Preserve readable headings on later
  pages and readability in grayscale. Do not add contact or financial data.

### Key Entities

- Existing student, person, staff period, membership and teaching assignment.
- A staff period's teaching designation affects the directories only.
- An audited print batch consists of authorised rows from one filtered directory.

## Success Criteria *(mandatory)*

- **SC-001**: A mixed-role teacher appears in Teachers and never in Employees in the same context.
- **SC-002**: A student or staff profile opens in one selection from each covered list.
- **SC-003**: All matching records can be printed in order, and every prepared batch is auditable.
- **SC-004**: An unauthorised role or second school sees zero records from the requested directory.

## Assumptions

- Directory printing is a web office workflow. Schools print or save to PDF with the system print
  dialog. Native directories share the split and staff profiles.
- Directory classification has no effect on teaching, contact, pay or sign-in permissions.
- The school controls the recipients and retention of physical copies.

## Amendment (2026-12-23): server PDFs

Since [feature 045](../045-printable-documents/spec.md) directories are printed from a PDF the server builds, not from
a web page. Where this spec describes a printable web page or HTML document, 045 applies.
