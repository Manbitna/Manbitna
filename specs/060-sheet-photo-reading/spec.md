# Feature Specification: Read a sheet from a photo

**Feature Branch**: `060-sheet-photo-reading` (not created yet)

**Created**: 2026-12-29

**Status**: Planned. Mockups approved. Real-sheet trial (FR-027) moved to a post-Slice-1 validation gate before real-school rollout (founder decision, 2026-12-30).

**Input**: Founder question on 061: "can the iPhone neural engine do the OCR to try to automatically pick up the
input?", then "skip the written parts, but rearrange the rest with a format that only needs ticking". Split from
[061](../061-paper-teachers/spec.md) on 2026-12-29 so it can be drawn and tested on its own.

**Approved screens**: [mockup](../../design/mockups/060-sheet-photo-reading/index.html) and its
[notes](../../design/mockups/060-sheet-photo-reading/NOTES.md) (founder, round 3, 2026-12-30).

Words are those of 061: office, sheet, numbered sheet, code, check in, enter. In addition:

- **Reading**: the answers the phone proposes from what the camera sees, before a person confirms them.
- **Clear** answer: the phone found exactly what the sheet allows. **Doubtful** answer: anything else.
- **Scanner**: «المسح» in the bottom bar.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One scanner for everything (Priority: P1)

Someone from the office opens the scanner and points it at whatever they hold. It works out what it is. A student
card records the arrival, as today. A teacher's sheet is named and read. A slip or a request opens its form.

**Why this priority**: Everything else starts here, and nobody should have to choose a mode first.

**Independent Test**: Without leaving the scanner, show it a student card, an attendance sheet and a behaviour
slip. Each does its own thing.

**Acceptance Scenarios**:

1. **Given** the scanner just opened, **Then** it shows the camera and one line of text, and nothing about sheets.
2. **Given** a student card, **When** it is shown, **Then** the arrival is recorded and shown as today.
3. **Given** a sheet whose code is in view but not the whole page, **Then** its name appears, the screen says to move
   back, and entering by hand is offered.
4. **Given** a behaviour slip or a request, **Then** the screen says it is not read and opens its form with the
   teacher chosen, for those allowed (061 FR-035).
5. **Given** a teacher who may scan student cards (020) but not enter sheets, **When** they show a sheet, **Then** they
   learn nothing about it.

---

### User Story 2 - Attendance read in one pass (Priority: P1)

The office shows a returned attendance sheet. While the sheet is being named, its crosses are read. The result
comes up over the camera. The office settles what is doubtful, looks over the rest and sends.

**Why this priority**: Attendance comes back every day, and its answers are the simplest to read.

**Independent Test**: Show 20 real filled attendance sheets. Compare what was proposed with what a person reads.

**Acceptance Scenarios**:

1. **Given** a whole sheet in view, at any angle, **When** the phone is held still, **Then** it is named and read in one
   pass, without a button, and the progress is shown.
2. **Given** the sheet has been read, **Then** the result shows the number absent, late, excused, present and to
   confirm, and offers to review it or go on to another sheet.
3. **Given** the review, **Then** pupils to confirm come first, each open on the four answers, each answer carrying the
   circle as it is on the paper. Then every pupil read clearly, closed on their answer, absent ones first.
4. **Given** a pupil read clearly, **When** the office opens their row, **Then** it can change the answer the same way.
5. **Given** a faint mark or two marks for one pupil, **Then** no answer is final until a person taps one, and the
   sheet cannot be sent before.
6. **Given** two marks of which one is underlined, **Then** the underlined one is proposed and still has to be
   confirmed.
7. **Given** a reason beside a doubtful pupil, **When** it is tapped, **Then** the photo opens at that row with the rows
   around it.
8. **Given** the last row of a day not crossed, **Then** that day is not proposed as taken (061 FR-019).
9. **Given** days already sent on the sheet, **Then** they are ignored.
10. **Given** everything settled, **When** the office goes on, **Then** the review of 061 is shown before anything is
    sent, families' alerts included.

---

### User Story 3 - The other sheets that only need crosses (Priority: P2)

Recitation, exercises, end-of-term, availability and start sheets are read the same way. What was written by hand
is shown beside the field where it is typed.

**Why this priority**: More typing saved per sheet, but more kinds of answers and some handwriting.

**Independent Test**: Read one sheet of each kind, one entry of each written by hand. Every cross is proposed and
the handwriting is shown beside an empty field.

**Acceptance Scenarios**:

1. **Given** a recitation sheet, **Then** each pupil shows the word crossed for the new passage and the revision, and
   the repetitions.
2. **Given** a passage or an exercise written by hand, **Then** its picture is shown beside the field and never
   guessed.
3. **Given** an exercise sheet, **Then** the hand-ins are shown per exercise, with the pupils behind each number.
4. **Given** an end-of-term sheet, **Then** each pupil shows the sentence their family will read.
5. **Given** an availability sheet, **Then** the week is shown as read, with the doubtful hours marked.
6. **Given** a start sheet, **Then** the unit is read, and the surah and verse are typed pupil by pupil.

---

### User Story 4 - When it does not work, say so and go on (Priority: P1)

Whatever goes wrong, the screen says what and offers one way on. Entering by hand is always possible.

**Why this priority**: A camera that fails without a reason is worse than none.

**Independent Test**: Try a dark room, a folded sheet, a replaced sheet and a refused camera permission. Each gives
its own message and a way to finish.

**Acceptance Scenarios**:

1. **Given** too little light, blur or a missing corner, **Then** the camera says what to do, and goes on by itself once
   it is done.
2. **Given** part of a sheet folded or hidden, **Then** the pupils concerned are named, and can be answered by hand or
   read again without losing the rest.
3. **Given** more than a quarter of the answers doubtful, **Then** the product stops asking about each and offers to
   read again or enter by hand.
4. **Given** a replaced sheet, **Then** nothing is read from it and the new one is offered.
5. **Given** a layout this app does not know, **Then** it says the app needs an update and that entering by hand works
   now.
6. **Given** the camera permission refused, **Then** it says how to allow it on that phone and where to work without
   it.
7. **Given** a sheet of several pages, **Then** the screen shows which pages are read and which are missing, says when
   the same page is shown again, and allows a page to be entered by hand.

---

### User Story 5 - A pile in one go (Priority: P3)

While checking the pile in («استلام الأوراق», 061), the office shows each sheet once. It is checked in and read. The
sheets are then confirmed one after the other.

**Why this priority**: It joins two steps, once each works alone.

**Independent Test**: Show five sheets in a row, then confirm the five.

**Acceptance Scenarios**:

1. **Given** check-in is open, **When** a whole sheet is shown, **Then** it is checked in, read, and the camera is ready
   for the next. If only its code was shown, it is checked in and not read.
2. **Given** several sheets read, **When** the office goes to confirm, **Then** each says what it needs: ready, how many
   answers to confirm, or how many entries to type.
3. **Given** one sheet confirmed, **Then** it is saved or sent on its own, and the next is offered.
4. **Given** sheets read and not confirmed, **When** the app is closed, **Then** nothing from them is kept, and they stay
   checked in and waiting.

### Edge Cases

- A photocopy, a sheet printed pale, a shadow over some circles, a finger on the paper.
- A tick, a dot or a filled circle instead of a cross; a cross that runs into the next circle.
- Two sheets in view at once: the one whose four corners are visible is read; with two, neither, and it says so.
- A sheet upside down, or on a desk among other papers.
- The phone is moved to another sheet before the first is finished: the first is dropped without a trace.
- The register is sent by the teacher or a colleague between reading and sending: the sent one stands (061).
- The roster changed after printing: pupils who left are ignored, those who joined are asked for by hand.
- The connection is lost: a sheet cannot be named or saved without it. What was read stays on screen until the app
  closes.
- A phone too slow to read while moving: it reads once, when the phone is still.

## Requirements *(mandatory)*

### Functional Requirements

**The scanner**

- **FR-001**: There MUST be one scanner for student cards, sheets, slips and requests. It recognises what it sees from
  the code and never asks the person to choose.
- **FR-002**: Before anything is recognised, the scanner MUST show only the camera and one line of text.
- **FR-003**: Scanning student cards MUST keep working as in 020, as fast as before.
- **FR-004**: A sheet MUST be recognised and read in the same pass. Its name appears as soon as its code is seen, before
  the whole page is in view.
- **FR-005**: Once a sheet is recognised, entering it by hand MUST be offered at every step.

**Reading**

- **FR-006**: The sheet MUST be read as it lies in view: turned, upside down, off centre or slightly tilted. Nothing has
  to be lined up. The four corner marks have to be visible, wherever they are. What the screen draws on them only
  says they were found.
- **FR-007**: While reading, the screen MUST show the progress, and say in words what to change when it cannot read
  (light, blur, distance).
- **FR-008**: Only crossed circles are read. Handwriting MUST be shown as a picture beside the field where it is typed,
  and never guessed.
- **FR-009**: Every page of a sheet with several pages MUST be read or entered by hand before the sheet can be
  completed. The screen shows which are done.
- **FR-010**: A sheet printed with an earlier layout MUST be read, or refused with an offer to enter it by hand. A
  layout newer than the app MUST be refused with the reason.

**Confirming**

- **FR-011**: Reading MUST only propose. Nothing is saved or sent before a person confirms, under the rules of 061 for
  entry by hand, its review included.
- **FR-012**: An answer MUST be doubtful when its mark is faint or incomplete, when there is more than one mark where one
  is allowed, or when its circle could not be seen. Doubtful answers come first and block sending until settled.
- **FR-013**: When one of two marks is underlined, it MUST be proposed, and still be confirmed.
- **FR-014**: The result MUST name every pupil. A pupil to confirm is open on the possible answers, each with its circle as
  it is on the paper. A pupil read clearly shows the answer and opens to the same choices. Absent, late and excused
  pupils come before present ones.
- **FR-015**: The person MUST be able to see the photo at a doubtful row, with the rows around it.
- **FR-016**: When more than a quarter of a sheet's answers are doubtful, the product MUST stop asking about each and
  offer to read again or enter by hand.
- **FR-017**: When part of a sheet is unread, the pupils concerned MUST be named. Reading again fills only what is missing
  and keeps the answers already settled.
- **FR-018**: A sheet that cannot be read (replaced, unknown layout, slip or request, no camera permission) MUST get one
  message with the reason and a way on.

**A pile**

- **FR-019**: In check-in, a whole sheet in view MUST be checked in and read; a code alone MUST be checked in only.
- **FR-020**: Sheets read and not confirmed MUST be listed with what each needs. Each is confirmed on its own; a problem
  on one does not hold the others.

**Privacy and access**

- **FR-021**: Reading MUST happen on the phone. No picture of a sheet, whole or in part, may leave it, be written to its
  storage, or appear in a crash report.
- **FR-022**: Pictures and readings MUST be gone once the sheet is saved, dropped, or the app is closed. Readings are not
  kept for later.
- **FR-023**: Only those who may enter a sheet (061 FR-035, FR-036) can have it named or read. To anyone else a sheet
  answers like an unknown code. It is checked again when saving.

**Record and platforms**

- **FR-024**: A record entered from a reading MUST say so to the office, beside who confirmed it. Families see only the
  teacher's name (061 FR-018).
- **FR-025**: Android and iPhone MUST have the same screens, words and rules in the same change, and agree on the trial
  sheets of FR-027 within the limit of SC-007. The web has no reading: it shows the source line, and entry by hand is
  there.
- **FR-026**: Families MUST be notified exactly as for entry by hand (061 FR-021, FR-041). Reading sends no notification
  of its own. The demo school MUST have sheets that can be printed and read, and assistant tools (026) get nothing
  new.
- **FR-027**: Before rollout to a real school (after Slice 1 is built), reading MUST be tried on at least 100 sheets filled by real teachers, with different pens, cheap printers, folds and photocopies. Real sheets never enter the repository.

### Key Entities

- **Reading**: the proposed answers of a sheet's pages, each clear or doubtful, with its piece of the picture. On the
  phone only, in memory only.
- **Entry** (061): gains how it was made, by hand or from a reading.
- **Sheet**, **layout version** (061): unchanged.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On real filled attendance sheets, at least 99% of the answers proposed as clear are right.
- **SC-002**: No absence reaches a family without a person having confirmed it.
- **SC-003**: At most 1 answer in 20 on an attendance sheet is doubtful, in ordinary classroom light.
- **SC-004**: One day of attendance for a class of 16, from opening the scanner to sending, takes under 30 seconds when
  nothing is doubtful, half the time allowed by hand (061 SC-002).
- **SC-005**: A sheet held still in ordinary light is named and read within 3 seconds, on the oldest phones the apps
  support.
- **SC-006**: After a sheet is saved or dropped, and after the app is closed, no picture of it is found on the phone or
  the server.
- **SC-007**: On the same trial sheets, Android and iPhone give the same clear answer for at least 99.5% of circles.
- **SC-008**: Someone who has never used the scanner reads a first sheet without help.
- **SC-009**: Recording an arrival from a student card takes no longer than before.

## Assumptions

- 061 is in use, so real sheets exist for the trial, with the agreement of the teachers and the school. The Law 18-07
  gate applies to them.
- No text recognition is needed: the code says which sheet it is, and the layout says where each circle is.
- The limits of SC-001, SC-003, SC-005, SC-007 and the quarter cutoff of FR-016 are initial targets. The post-Slice-1 trial (FR-027) confirms or adjusts them before real-school rollout, and this spec is amended if any threshold changes.
- A new sheet layout ships in the apps before it is printed, so few people meet the "newer than the app" message.
- Out of scope: reading handwriting, slips and requests; scanned files from an office copier; reading on the web;
  reading without a connection; keeping a picture of the sheet.

## Dependencies

017, 020 (the scanner and its permission), 033 and 051 (the bottom bar) and 061: corner marks (FR-012), page and layout
version in the code (FR-013), check-in (FR-046), and the record of what each sheet showed (FR-050).
