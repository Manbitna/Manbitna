# Feature Specification: Printable documents as server-built PDFs

**Feature Branch**: `045-printable-documents`
**Created**: 2026-12-23
**Status**: Approved (founder, mockups round 1 in `design/mockups/045-printable-documents/`)

**Input**: "Today printable pages get generated from the raw HTML we show on the web, where it should
be a server generated clean PDF that always looks the same (and beautiful). On mobile it's even worse."

## User Scenarios & Testing

### US1 - The office prints a clean list from any device (P1)

The office prints the teacher, employee or student directory and gets a PDF with the school's
letterhead. It looks the same from a laptop, an Android phone and an iPhone.

**Acceptance**: the PDF holds only the document (no menu, button or search box); every page has the
letterhead, a repeated column header and "page x of y"; the filter in use is applied.

### US2 - Receipts, reports, collection lists and cards (P1)

The same for the tuition receipt, the pupil progress report and certificate, the guardian collection list and the
student cards.

**Acceptance**: a desk receipt is one A4 page with the sheet for the guardian and a copy for the
school; a guardian's download is a copy only; cards are 10 to an A4 page at 85 x 54 mm with cut lines;
the collection list has empty collector and signature columns where nothing is recorded.

### US3 - The operator knows when to start paying (P2)

The operator console shows, per day, the browser time used and the documents refused because the
free allowance ran out, against the free limits.

**Acceptance**: after a document is built the day's browser time grows; at 70% of 10 minutes the
metric is in alert.

### Edge Cases

- The renderer refuses (rate limit or daily allowance): the person reads "try again shortly" in
  Arabic. Nothing is recorded as printed, so an original receipt is not used up.
- The renderer is not available (local run without Chrome): the same kind of message.
- A directory longer than 1,000 rows prints the first 1,000 and says so.
- More than 30 students selected for cards: the office picks a batch of 30.
- A school without a logo prints the school mark.

## Requirements

- **FR-001**: Every printable document MUST be a PDF built by the server: teacher, employee and
  student directories, student cards, pupil progress report, guardian collection list, progress
  certificate, tuition receipt (desk and guardian).
- **FR-002**: Documents MUST carry the school's letterhead (mark or logo, name, contact, palette) and
  a footer with who printed it, when, and the page number. Cards and receipts keep their own layouts.
  The tuition receipt PDF reuses the exact layout, typography and stylesheet of the web receipt
  (006), sized naturally to its content with no fixed box height pushing the footer down, stacked
  two-up on A4 portrait for desk prints.
- **FR-003**: Documents MUST be Arabic and right-to-left, honour the school's digit and date settings,
  and stay legible in greyscale. A receipt keeps its own language setting (006).
- **FR-004**: Each document MUST apply the same access check, audit entry and school isolation as the
  page it replaces, at the time it is built.
- **FR-005**: Documents MUST NOT be stored by the server; responses are `no-store`.
- **FR-006**: The renderer MUST receive only the document being built, and MUST NOT run script or
  load anything except the product's own fonts.
- **FR-007**: A document MUST be recorded as printed only when the PDF was produced.
- **FR-008**: Android and iPhone MUST open the same PDF with the system's viewer or print dialog.
- **FR-009**: Browser time and refusals MUST be counted per day with no school or person data, and
  shown on the operator console against the free limits.
- **FR-010**: On the web, a document that was asked for by a form MUST open in a new tab from the
  browser's memory, so that the viewer's download saves it without asking the server again.

## Success Criteria

- **SC-001**: The same document printed from web, Android and iPhone is page-for-page identical.
- **SC-002**: A one-page document is on screen in under 5 seconds on a normal connection.
- **SC-003**: No printed page contains a navigation item or control.

## Assumptions

- The student directory also prints the birth date and the names of the current guardians (owner,
  2026-12-23). Other columns stay as they are. Guardian phones and groups, shown in the mockups, are
  not printed.
- No push notification is warranted: the person who asks for a document is looking at it.
- The product has no real school data yet, so installed apps need no old HTML endpoint.
