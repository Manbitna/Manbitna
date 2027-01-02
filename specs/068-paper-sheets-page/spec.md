# Feature Specification: Paper sheets page

**Feature Branch**: `068-paper-sheets-page`

**Created**: 2027-01-01

**Status**: Draft

**Input**: User description: "Rebuild the web paper sheets page and check-in of feature 061 per the approved mockups in design/mockups/068-paper-sheets-page/."

[Approved mockups](../../design/mockups/068-paper-sheets-page/) (founder, 2027-01-01). This feature changes how
[061 Teachers on paper](../061-paper-teachers/spec.md) is shown on the web; 061's rules on who may do what,
what a sheet holds and what is recorded stay as they are.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what waits (Priority: P1)

The office opens «المتابعة الورقية» and sees the sheets that need work, without a print form or a column of
buttons above them.

**Why this priority**: It is the page's main job, and the current page buries it.

**Independent Test**: With sheets in every state, open the page and find the sheet of one teacher.

**Acceptance Scenarios**:

1. **Given** sheets in several states, **When** the office opens the page, **Then** it sees the sheets to enter,
   with the number of sheets in each view.
2. **Given** the list, **When** the office searches a number, a teacher or a group, **Then** only matching sheets show.
3. **Given** no teacher works on paper and no sheet exists, **When** the office opens the page, **Then** it is told so
   and offered to choose teachers.

---

### User Story 2 - Print any week (Priority: P1)

The office prints from a dialog: it picks the week as on the timetables, the teachers and what to print.

**Why this priority**: Weekly work, and past weeks cannot be reached easily today.

**Independent Test**: Print last week for one teacher from the sheets page, then from the teacher's page.

**Acceptance Scenarios**:

1. **Given** the dialog, **When** it opens, **Then** this week, all paper teachers and the usual sheets are chosen.
2. **Given** the dialog, **When** the office steps back twice, **Then** the dates of that week show and the
   document is for that week.
3. **Given** choices that print nothing, **When** the office tries to print, **Then** it is told what to choose.
4. **Given** a paper teacher's page, **When** the office prints from it, **Then** a small dialog asks only for the week and prints that teacher with the usual choices.

---

### User Story 3 - Check the pile in (Priority: P2)

The office marks sheets returned on the sheets page itself: by scanner, camera, image, a row action or for
several ticked rows (amended 2027-01-02, founder review round 5: the separate check-in page goes away).

**Why this priority**: Daily, and a second page for it only split the work.

**Independent Test**: Mark three sheets returned by scanner, row action and selection.

**Acceptance Scenarios**:

1. **Given** sheets still out, **When** one is marked returned, **Then** the header counts it, it moves to
   «للإدخال» and the message offers undo.
2. **Given** a torn code, **When** the office searches the printed number and chooses «استُلمت», **Then** the
   sheet is checked in.
3. **Given** a hand scanner, **When** it reads a code anywhere on the page, **Then** the sheet is checked in.
4. **Given** a returned sheet marked by mistake, **When** the office chooses «تراجع» in its row menu, **Then** it
   is still out again.
5. **Given** several ticked sheets, **When** the office marks them returned, **Then** all of them are.

---

### User Story 4 - Choose who works on paper (Priority: P2)

The office sees every teacher with their way of working and changes it in place.

**Independent Test**: Move two teachers to paper from the tab and print one of them from their row.

**Acceptance Scenarios**:

1. **Given** the teachers tab, **When** the office changes a teacher's way of working, **Then** the row shows it and
   the office stays on the tab.
2. **Given** a paper teacher's row, **When** the office chooses print, **Then** the dialog opens for that teacher only.

### Edge Cases

- A past week in which a teacher had no session or no assignment: the document has no sheet for them and the office
  is told who was left out.
- A week with no lessons (holiday, outside the school year): the dialog says there is no numbered sheet. Slips and
  requests still print when chosen; with nothing chosen, printing is refused before any document is made.
- A code of another school or an unknown number at check-in: the same answer for both (061).
- Camera refused or missing: image choice and typed number still work.
- Narrow screen: header actions show as icons and dialogs open as bottom sheets.

## Requirements *(mandatory)*

### Functional Requirements

**Page**

- **FR-001**: The web page MUST have two tabs, «الأوراق» (default) and «المعلّمون على الورق», and no print form,
  button stack or way-of-working list in the page body.
- **FR-002**: Its header MUST offer: print the week, receive sheets by camera, a slip or request written by hand, the
  end-of-term choices, and receiving from an image; icon-only actions sit at the end (amended 2027-01-02).
- **FR-003**: «الأوراق» MUST offer the views not returned, to enter, entered and not printed, each with its count;
  it opens on not returned while any sheet is out, otherwise on to enter. Search by number, teacher or group, and
  filters by teacher and kind (061 FR-005; amended 2027-01-02). Phones keep their views.
- **FR-004**: Each row MUST show number, teacher, group, kind, week and what is still missing, at one row height,
  with the product's list actions: «استُلمت» for a sheet still out; «إدخال», with «تراجع» in the row menu, for a
  returned one. Opening a row opens the sheet.
- **FR-005**: «المعلّمون على الورق» MUST list the school's teachers with their groups and way of working, changeable in
  place as on the teacher's page. Paper teachers have a print action on their row.

**Printing**

- **FR-006**: Printing MUST happen in a dialog on the current page: week, teachers, and what to print, grouped as every
  week, per class, and for the teacher. Attendance is always printed and shown as such. Memorisation, exercises and end
  of term are each chosen for all classes at once or class by class. Teachers are chosen all at once or one by one,
  with a search when there are many (amended 2027-01-02, founder feedback).
- **FR-007**: The week MUST be chosen with the control the timetables use (previous, this week, next), showing the
  dates of the chosen week. Past and future weeks MUST be printable.
- **FR-008**: The number of pages MUST be shown before printing and follow the choices (061 FR-008).
- **FR-009**: The print button on a teacher's row and on the teacher's page MUST open the same dialog for that teacher:
  the same week and paper choices, without the teacher choice (061 FR-009; amended 2027-01-02, founder feedback).
- **FR-010**: The print sheet on Android and iPhone MUST offer the same week choice (061 FR-040).

**Receiving sheets**

- **FR-011**: Receiving MUST happen on the sheets page: row action, selection of several rows, camera, image or hand
  scanner. A typed number goes in the search. There is no check-in page; its address leads to the sheets page.
- **FR-012**: A hand scanner MUST work anywhere on the sheets page without first selecting a field.
- **FR-013**: The header MUST show how many of the sheets awaited are back, in words and as a line. After receiving
  or undoing, screen readers MUST hear the result and the count, although the page reloads.
- **FR-014**: The camera and photo readings MUST open above the list, without a page change. The warnings of 061
  FR-048 still show.

**Slips and requests**

- **FR-018**: «قسيمة أو طلب» MUST be a dialog on the sheets page: the teacher, then a behaviour slip (pupil of that
  teacher, director only) or a request (each line opens the screen that records it). A scanned slip or request code
  opens it with the teacher chosen.

**General**

- **FR-015**: Arabic first and right to left: directional icons MUST point the reading way, every string MUST be
  translated, and dialogs and tabs MUST work by keyboard.
- **FR-016**: The search shortcuts «طباعة أوراق» and «إدخال ورقة» MUST keep working: the first opens the print dialog
  on the sheets page, the second lands on the list (061 FR-051).
- **FR-017**: These pages stay open to the director and administrators only; teachers, finance officers, guardians and
  students are refused, and nothing of another school shows (061 FR-035 to FR-039).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the sheets page, the office prints a past week with the usual choices in at most four actions.
- **SC-002**: On a 1440×900 screen, at least eight sheets are visible without scrolling.
- **SC-003**: Receiving ten sheets by scanner needs no click between scans.
- **SC-004**: The founder accepts the page against the approved mockups.

## Assumptions

- No new data and no change to who may open these pages.
- No push notification: the feature only shows and prints what the office already has, so no one has news to receive.
- The sheet entry screen and the sheets themselves are out of scope.
- The phone apps already have views, search, header actions and a print sheet; only their week choice changes.
