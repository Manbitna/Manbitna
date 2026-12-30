# Feature Specification: One data view for every list

**Feature Branch**: `046-data-views`

**Created**: 2026-12-23

**Status**: Built (approved by the founder, mockup rounds 1 to 4 in `design/mockups/046-data-views/`)

**Input**: "Walk all the tables and data views, there are many inconsistencies in the layout, display, conventions, how actions are drawn and displayed. Do the full inventory, mock up the ideal way to handle those data views for all roles." Then: "make all of them printable (prints always take filters and selection into account), make all of them selectable, unify how to display and apply filters and search."

The product has 64 lists built in about ten different ways. The [inventory](../../design/mockups/046-data-views/INVENTORY.md) names each one, with the pattern it takes, its row button and its ⋯ menu. The [list contract](contracts/lists.md) adds the views and filters.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read and work through any list the same way (Priority: P1)

A director opens late registers, then students, then today's sessions. Each list has the same parts in the same places: views with counts, one bar, rows of one height, one button at most per row, and the other actions under ⋯.

**Why this priority**: the inconsistency is the reported problem, and the other stories sit on this layout.

**Independent Test**: open any converted list as each role that has it, on the web, Android and iPhone, and compare it with the mockup.

**Acceptance Scenarios**:

1. **Given** the students list on a desktop, **When** it opens, **Then** views with counts replace the figure cards, every row is 56 px high on one line, and no row has more than one button besides ⋯.
2. **Given** the late registers list, **When** the director presses «تذكير» on a row, **Then** the reminder is sent and the row shows it was done, without leaving the list.
3. **Given** a row on the web, **When** the director clicks its first column, **Then** only the selection changes. **When** they click the group or guardian name, **Then** that record opens. **When** they click elsewhere on the row, **Then** the row's record opens.
4. **Given** a list on a phone, **When** the person taps a row, **Then** its record opens.
5. **Given** views wider than the screen, **When** the list opens, **Then** the row of views fades out under a chevron on the side that has more, and pressing it or swiping shows the rest.

---

### User Story 2 - Narrow a list with one kind of search, filter and sort (Priority: P1)

A finance officer finds the overdue charges of one group, sorted by amount, without learning a new form.

**Why this priority**: today each list has its own filter form, and most lists cannot be sorted.

**Independent Test**: on one list, combine a view, a search, a filter and a sort, then reload, go back and share the address.

**Acceptance Scenarios**:

1. **Given** a list at least 800 px wide, **When** the person changes a filter, **Then** the rows change at once and the filter is tinted.
2. **Given** a narrower list or a phone, **When** the person presses the filter icon, **Then** a panel (web) or a bottom sheet (phones) opens, applies with «عرض النتائج (n)», and the filters in use show as removable chips with their number on the icon.
3. **Given** a filtered list, **When** the person reloads it or comes back to it from a record, **Then** the view, search, filters and order are kept.
4. **Given** a filter that matches nothing, **When** the list redraws, **Then** it says so and offers «مسح التصفية».
5. **Given** a browser without JavaScript, **When** the person uses views, search, filters, sorting, «عرض المزيد», ⋯ and print, **Then** they all work.

---

### User Story 3 - Select rows and print exactly what is on the list (Priority: P1)

A director selects five pupils, or filters to one group, and prints.

**Why this priority**: the founder asked for it on every list.

**Independent Test**: print once with a selection, and once with a filter and no selection, and compare both PDFs with the screen.

**Acceptance Scenarios**:

1. **Given** five selected rows, **When** the person prints, **Then** the PDF holds those five rows only.
2. **Given** no selection and a filter with 96 results of which 25 are loaded, **When** the person prints, **Then** the PDF holds all 96 in the order on screen and names the view, filters, search, order and count.
3. **Given** every loaded row is selected and more results exist, **When** the person presses «تحديد الكل (n)», **Then** every result is selected, including rows not loaded.
4. **Given** a selection, **When** the person changes the view, search or a filter, **Then** the selection is cleared.
5. **Given** a phone, **When** the person holds a row or presses the select icon, **Then** selecting starts and each tap ticks a row until they leave selection.
6. **Given** a selected record the person can no longer open, **When** they print, **Then** it is left out of the document.

---

### User Story 4 - Families and teachers get the same lists (Priority: P2)

A guardian opens attendance or the statement, and a teacher opens registers or a class roster, with the parts described above and only their own records.

**Why this priority**: these lists are fewer and shorter, but they share the same faults.

**Independent Test**: as a guardian of two children, a student and a teacher, open each list, filter it and print it.

**Acceptance Scenarios**:

1. **Given** a guardian on attendance, **When** they choose «الغياب», **Then** only their child's absences show, with a correct count.
2. **Given** a teacher on a class roster, **When** they select two pupils and press «ملاحظة سلوك», **Then** the note opens with both pupils chosen.

### Edge Cases

- More than 1,000 rows to print: the first 1,000 print and the document says so (045).
- The PDF service is busy or its daily allowance is used up: the existing «تعذّر تجهيز المستند الآن. أعد المحاولة بعد قليل.» shows and nothing is recorded as printed.
- Student cards: up to 30 selected cards print directly, and more than 30 open the existing page of batches.
- Loading fails: the list keeps its bar and offers «أعد المحاولة».
- A long name is cut with «…» and shown in full on the record's page.
- An old address or a link from Home with today's filter names still opens the matching view.
- A row's action fails (for example the register was submitted meanwhile): the row says why and the list keeps its state.
- Offline on a phone: a list shows the rows it has already saved, as today. Printing says a connection is needed.

## Requirements *(mandatory)*

### Functional Requirements

**Layout**

- **FR-001**: Every list in the inventory MUST use one shared data view on the web, Android and iPhone, in one of four kinds: queue, directory, day list or settings list.
- **FR-002**: Parts MUST appear in this order: views, bar, active filter chips (narrow only), rows, footer with the loaded and total counts. The first row MUST be visible without scrolling at 1280 x 900 and 390 x 844.
- **FR-003**: Views MUST be named filters with their count, five at most, and replace figure cards above lists. The selected view uses the school tint. Money lists keep one line of totals. Amends 012 FR-031.
- **FR-004**: When views do not fit, they MUST fade out under a chevron on each side that has more. The chevron and a swipe both scroll them.
- **FR-005**: Web rows MUST be 56 px high, with no second record line; a long name, date or term wraps to two lines inside that height and is then cut with «…». Phone rows MUST be a name and details, 72 px high; the details may take two lines, and a row with both a status and a labelled button puts them under the text (009 FR-040). They also grow for the reader's larger text size.
- **FR-006**: Day lists MUST group rows under day headings. Numbers and amounts MUST line up on the right with digits of equal width.
- **FR-007**: Section tabs above a list MUST stay on one line with the rest under «المزيد». Amends 015 FR-007.
- **FR-008**: Late registers MUST be a view of their list, and undelivered messages MUST show on Home and in الإشعارات. Today's sessions MUST lose its two amber notices.

**Actions**

- **FR-009**: A row MUST have at most one button plus a ⋯ menu, as listed in the inventory. The row button exists only on queues, and on day lists whose inventory row names one.
- **FR-010**: On the web, the first column MUST only select, the last column MUST only act, a cell that names a group, guardian, teacher or room MUST open that record when the person may open it, and the rest of the row MUST open the row's own record. On phones a tap MUST open the row's record.
- **FR-011**: A linked cell MUST take the school colour on hover and show a focus ring. Nothing in a list is underlined.
- **FR-012**: Filter, print, select and clear MUST be icon buttons of at least 44 px with a tooltip and a spoken label. Actions that send or change something MUST show their word. Text buttons without a border, fill or icon MUST NOT be used.
- **FR-013**: ⋯ MUST open a menu on the web and a bottom sheet on phones. Forms and confirmations MUST open in a centred modal on desktop and a bottom sheet on narrow screens, never inside a row and never in a side panel. Replaces the side panel of 013 FR-017 to FR-019 for lists.
- **FR-014**: Changing or cancelling a session MUST sit under ⋯ and keep the rules of 038 FR-047 to FR-064.

**Search, filters and order**

- **FR-015**: The bar MUST hold search, filters and print in that order, plus select on phones. Settings lists have print, and select on phones.
- **FR-016**: Search MUST apply while typing and follow the Arabic matching rules already in use.
- **FR-017**: From 800 px of list width, filters MUST be dropdowns in the bar that show their value and apply when changed, and the search field MUST be at most 320 px wide. Below that and on phones, filters MUST open from one icon that shows how many are on, apply with «عرض النتائج (n)», and show as removable chips.
- **FR-018**: Each list MUST keep every filter it has today and have the views and filters of the list contract.
- **FR-019**: Name, date and amount columns MUST sort in both directions on the web.
- **FR-020**: The view, search, filters and order MUST live in the page's address. Today's filter names in saved or linked addresses MUST keep working.

**Selecting and printing**

- **FR-021**: Every list MUST be selectable for every role that sees it. While rows are selected, a selection bar replaces the filter bar with the count, «تحديد الكل (n)», the list's own bulk action if it has one, print and clear.
- **FR-022**: A selection MUST survive «عرض المزيد» and be cleared by a new view, search or filter.
- **FR-023**: Every list MUST print as a server-built PDF (045) with the selected rows if there are any, otherwise with every result of the current view, search, filters and order.
- **FR-024**: The document MUST name the view, filters, search, order and count under its title, show the columns on screen without actions, keep day headings, and add a total for money. Students keep the columns of 045, plus insurance for the office (049). Amends 018 FR-004 and FR-005 for the filters it names.
- **FR-025**: Bulk actions MUST be limited to: remind (late registers), publish and discard (drafts), behaviour note (class roster), print cards (students), mark insured and mark not insured (students, teachers, employees, people; 049). Other actions stay on one row at a time.

**Access and platform**

- **FR-026**: Rows, counts, selected ids, linked cells and printed rows MUST each pass the access check of the page at the time of the request. A count MUST NOT include a record the person cannot open.
- **FR-027**: Each print MUST write one audit entry with the list, the names of the filters in use, whether a selection was used, and the row count. Search text and personal details MUST NOT be recorded (018 FR-006).
- **FR-028**: Android and iPhone MUST change in the same feature as the web (017 FR-003). The operator console stays web only (017 FR-004) and prints with the product's mark instead of a school letterhead.
- **FR-029**: Every list MUST work without JavaScript on the web, by keyboard, and with a screen reader, right to left.
- **FR-030**: All new text MUST exist in Arabic, French and English, and permission reasons MUST show in the reader's language.
- **FR-031**: The demo school MUST have a row for every view in the list contract, including archived pupils, a session without a teacher and a cancelled session.
- **FR-032** *(added 2026-12-24)*: The office's group roster MUST show each pupil as the students list does, in place of the membership's period and details: name, birth date, guardian, school ID and status on the web and in print (the print names every current guardian), and birth date, guardian and status on phones. All three views do. A teacher's roster stays as it is (003 FR-021).

### Key Entities

- **List state**: the view, search text, filters and order of one list, as held in its address. Nothing is stored.
- **Selection**: record ids, or "every result of this state". It exists only while the list is open.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All 64 lists use the shared data view, and no list-specific table or row layout remains.
- **SC-002**: Every row is 56 px high on the web, and at least 72 px on phones, at the default text size.
- **SC-003**: On every list with data, the first row is on screen without scrolling at 1280 x 900 and 390 x 844. Today 12 lists show no full row on a phone.
- **SC-004**: A person can filter, sort, select and print any list with the controls learned on one list, in the same places.
- **SC-005**: The rows of a printed document match the selection or results on screen in 100% of tested cases.
- **SC-006**: No access test finds a count, row or printed line from a record outside the person's reach.

## Assumptions

- The founder's go-ahead to write the spec accepts the last four recommendations: linked cells (FR-010), the 1,000-row limit, the free print allowance shared by all schools, and cards printed directly up to 30.
- MCP list tools gain the same filters and sorting where a list gains them. MCP gets no print tool, because a PDF is of little use to an assistant.
- No new message leaves the product, so there is no new push event and no demo mailbox port (constitution VII).
- Week grids, chat threads, the Quran map, Home cards and the pupil duplicate comparison's inner layout are out of scope.
- The list of duplicates stays a pair of cards per row; it takes the views, bar and footer only.
- Selections are not kept between visits, and filters are not saved per person.
- Dependencies: 038 (cancel a session), 041 (notification center), 045 (PDF).

## Amendment (2026-12-30): mobile row actions, toolbar, and tab fade

Approved in [mockups](../../design/mockups/062-mobile-screen-fixes/) (iOS and Android parity):

- Row `answers` and crowded `chip + button` blocks render in `MbListRow.below` across the full row width below the name and `⋮`, keeping `⋮` aligned with the title.
- On the pending-enrolment (`applicant`) view, `رفض` uses the danger outline variant (`.danger`), paired equally with `.tinted` `قبول`.
- At normal text sizes, the data bar keeps search and icons on one row using the short `بحث` placeholder when crowded (the full `searchLabel` remains the accessibility label); it wraps only at accessibility text sizes.
- `MbViewTabs` uses a narrower 36pt/dp overflow fade so adjacent tab labels stay legible beside the scroll chevron.
