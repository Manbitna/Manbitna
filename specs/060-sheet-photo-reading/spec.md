# Feature Specification: Read a sheet from a photo

**Feature Branch**: `060-sheet-photo-reading` (not created yet)

**Created**: 2026-12-29

**Status**: Draft. Not to be planned until the mockups are complete and approved, and the trial of FR-009 is done.

**Input**: Founder question on 059: "can the iPhone neural engine do the OCR to try to automatically pick up the
input?", then "skip the written parts, but rearrange the rest with a format that only needs ticking". Split from
[059](../059-paper-teachers/spec.md) on 2026-12-29 so it can be drawn and tested on its own.

**Mockups so far**: [four screens](../../design/mockups/060-sheet-photo-reading/index.html) and
[notes](../../design/mockups/060-sheet-photo-reading/NOTES.md), which list what is still to draw.

Words are those of 059: office, sheet, numbered sheet, code, enter. A **reading** is what the phone proposes from a
photo, before a person confirms it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Attendance from a photo (Priority: P1)

The office photographs a returned attendance sheet. The phone reads the crossed circles, fills the entry screen
and asks about anything doubtful. The office confirms and sends.

**Why this priority**: Attendance comes back every day, and its answers are the simplest to read.

**Independent Test**: Photograph 20 real filled attendance sheets. Compare what was proposed with what a person
reads.

**Acceptance Scenarios**:

1. **Given** the four corner marks in view, **When** the phone is held still, **Then** it reads the sheet without a
   button.
2. **Given** a missing corner, **Then** it says what to do and typing stays one tap away.
3. **Given** a faint mark, or two marks for one pupil on one day, **Then** that answer is left open, shown with its
   piece of the photo, and nothing can be sent until a person decides.
4. **Given** the last row of a column not crossed, **Then** the column is not proposed as taken.
5. **Given** a day already sent, **When** the sheet is read again, **Then** that column is ignored.

---

### User Story 2 - The other sheets that only need crosses (Priority: P2)

Recitation, start, exercises, end-of-term and availability sheets are read the same way. What was written by hand
is shown to be typed.

**Why this priority**: More typing saved per sheet, but more kinds of answers and some handwriting.

**Independent Test**: Read one sheet of each kind with one handwritten entry. Every cross is proposed and the
handwriting is shown beside an empty field.

**Acceptance Scenarios**:

1. **Given** a passage crossed «محفوظ», **Then** the entry screen shows محفوظ for that passage.
2. **Given** a passage or an exercise written by hand, **Then** its image is shown to be typed and never guessed.
3. **Given** a sheet of several pages, **When** one is missing, **Then** the screen names it, and what was read is
   kept while the office photographs it.

---

### User Story 3 - A pile in one go (Priority: P3)

While checking the pile in (059, «استلام الأوراق»), the office photographs each sheet instead of only its code, then
confirms them one after the other.

**Why this priority**: It joins two steps, once each works alone.

**Independent Test**: Photograph five sheets in a row, then confirm the five.

**Acceptance Scenarios**:

1. **Given** five sheets photographed in a row, **Then** each is checked in and waits to be confirmed, with the
   number of doubtful answers.
2. **Given** a reading nobody confirmed, **Then** nothing from it is saved or sent.

### Edge Cases

- Blurry, dark, folded or partly covered paper; a shadow over some circles; a photocopy.
- A pen that is too light, a tick or a dot instead of a cross, a filled circle, a cross that overlaps two circles.
- A correction as the sheet asks: two crosses, the right one underlined. A person decides.
- A sheet printed with an older layout, or one the installed app does not know yet.
- A replaced sheet, a slip or request form, a student card.
- Camera permission refused, or a phone too old to read fast enough: typing remains.
- The connection is lost after the photo: the reading waits on the screen, and is not stored if the app closes.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: On Android and iPhone, those who may enter a numbered sheet (059 FR-035, FR-036) MUST be able to
  photograph it to fill its entry screen. Entry by hand is always one tap away.
- **FR-002**: Only crossed circles are read. Handwriting is shown as an image to be typed.
- **FR-003**: Reading MUST happen on the phone. The photo MUST NOT leave it, and MUST NOT be kept once the sheet is
  saved or abandoned.
- **FR-004**: Reading MUST only propose. A person confirms before anything is saved or sent, on the same screen and
  under the same rules as entry by hand (059).
- **FR-005**: A faint mark, several marks for one answer, or a last row not crossed MUST stay open, come first, and
  block sending until settled.
- **FR-006**: The person MUST be able to compare each proposed exception with its piece of the photo.
- **FR-007**: Every page of a sheet with several pages MUST be read, or typed, before the sheet can be completed.
- **FR-008**: A sheet printed with an earlier layout MUST still be read, or be refused with an offer to type.
- **FR-009**: Before this feature is planned, reading MUST be tried on sheets filled by real teachers, with
  different pens, cheap printers, folds and photocopies. Real sheets never enter the repository.
- **FR-010**: What was entered from a reading MUST be marked so in the record the office sees, so errors can be
  traced to reading or typing.
- **FR-011**: Both apps MUST offer the same screens and words in the same change, and propose the same answers for
  the same photo. The web has none: it has no camera flow, and entry by hand is there.

### Key Entities

- **Reading**: the proposed answers of one page, each clear or doubtful, with its piece of the photo. It exists on
  the phone only.
- **Sheet**, **entry**: as in 059. An entry gains how it was made, read or typed.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On real filled attendance sheets, at least 99% of the answers proposed as clear are right.
- **SC-002**: No absence reaches a family without a person having confirmed it.
- **SC-003**: At most one answer in 20 on an attendance sheet is left doubtful, in ordinary classroom light.
- **SC-004**: Entering one day of attendance for a class of 16 takes less time than by hand (059 SC-002),
  confirmation included.
- **SC-005**: No photo, whole or in part, is found on the phone or the server after a sheet is saved or abandoned.

## Assumptions

- 059 is in use, so real sheets exist for the trial, with the teachers' and the school's agreement. The Law 18-07
  gate applies to them.
- No text recognition is needed: the code says which sheet it is, and the layout says where each circle is.
- Out of scope: reading handwriting, reading slips and requests, scanned files from an office copier, and reading
  on the web.

## Dependencies

Depends on 017, 020 and 059: corner marks (059 FR-012), page and layout version in the code (059 FR-013), and the
record of what each sheet showed (059 FR-050).
