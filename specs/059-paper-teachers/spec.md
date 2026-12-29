# Feature Specification: Teachers on paper («المتابعة الورقية»)

**Feature Branch**: `059-paper-teachers`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "For the teachers who can't use the app (no means, too old for technology), the direction should be able to print absence sheets, student progress sheets and so on. The teacher fills them in and the direction inputs them. Do a full inventory of teacher actions that need to be printed, filled and input by the direction."

**Approved screens**: [mockup](../../design/mockups/059-paper-teachers/index.html),
[printable sheets](../../design/mockups/059-paper-teachers/sheets.pdf) and
[notes](../../design/mockups/059-paper-teachers/NOTES.md) (founder, round 3, 2026-12-29).

Words used below:

- **Office**: the director and the administrators of the school.
- **Paper teacher**: a teacher whose way of working is set to «المتابعة الورقية». They may have no account.
- **Sheet** («ورقة»): one printed form. A **numbered sheet** carries a number and a code, and is expected back.
- **Code**: the square code on a sheet or form. It is a link that opens the right place for someone allowed there.
- **Check in**: record that a sheet came back to the office, before anything is entered.
- **Enter**: the office types into the product what the teacher marked on a sheet.

## Scope and stages

| Stage | Content | State |
|---|---|---|
| 1 | Print the sheets, enter them by hand, start sheet, corner marks on the sheets | User Stories 1 to 7 and 9. To plan and build. |
| 2 | Read a numbered sheet from a photo | User Story 8, FR-050 to FR-058. Specified only. Not to be planned or built until the founder reopens it. |

### What a teacher does, and its sheet

| Teacher action | Sheet | Can the office enter it before this feature? |
|---|---|---|
| Take the register, correct a mark (004) | ورقة الحضور, weekly per group | Yes, one session at a time |
| Record a recitation, ask for and credit repetitions, correct them (029) | ورقة الحفظ والتكرار, per Qur'an session | No |
| Choose the learning unit and where a pupil starts (029) | ورقة البداية, once per Qur'an group and on change | The unit only, pupil by pupil |
| Give or withdraw an exercise, tick hand-ins (029) | ورقة التمارين, weekly per group | No |
| Term note, home activity, goals (029) | ورقة آخر الفصل, per group and term | Goals only |
| Behaviour note (040) | قسيمة ملاحظة سلوك, handwritten | The director only, as their own note |
| Report an absence (004), add an extra session (039), cancel a session (038), announce to the class's guardians (005) | طلب إلى الإدارة, handwritten | Yes |
| Suggestion to the direction (030) | طلب إلى الإدارة | Nothing to enter: the paper reaches the direction |
| Weekly availability (003) | أوقات التفرّغ, per term | Yes |
| Accept to supervise an activity (047) | None, asked in person | Yes |
| Read the week, changes, sessions to cover and announcements | برنامج الأسبوع, kept by the teacher | Nothing to enter |

No paper form: scanning student cards, live voice lessons, chat and direct messages, guardians' private
replies, calling a guardian, the cover coordinator's desk, search, notifications and account settings.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Attendance on paper (Priority: P1)

A paper teacher crosses only the pupils who are not there. At the end of the day the office enters that
day's column in one go, and families and the follow-up see it as any other register.

**Why this priority**: Attendance is taken every day, and an absence nobody records is a safety matter.

**Independent Test**: Print the weekly attendance sheet of one group, cross two pupils and the last row for
one day, and enter that column. The register is sent in the teacher's name and the two absences appear.

**Acceptance Scenarios**:

1. **Given** a group with five sessions in the week, **When** the office prints its sheet, **Then** it shows
   one row per pupil, one group of three empty circles (غائب، متأخر، بعذر) per session under named column
   headings, and a last row where the teacher marks that the register was taken.
2. **Given** a returned sheet, **When** the office opens it, **Then** the entry screen has the same rows and
   columns in the same order, days already sent are shown and locked, and days to come are closed.
3. **Given** the last row marked for Tuesday, **When** the office enters the crossed pupils and confirms,
   **Then** every other pupil is recorded present and the register is sent.
4. **Given** the last row not marked, **When** the office tries to send that day, **Then** it is refused and
   the register stays outstanding.
5. **Given** a column about to be sent, **When** the office reviews it, **Then** it sees the exceptions, the
   number present, and whether families will be alerted, before confirming.

---

### User Story 2 - Print the week for all paper teachers (Priority: P1)

The office marks which teachers work on paper, then prints everything they need for the week at once.

**Why this priority**: Without it the office has to find and print each sheet separately, every week.

**Independent Test**: Set two teachers to paper and print the week. One document holds a file per teacher,
in order, and each numbered sheet appears in the list as with the teacher.

**Acceptance Scenarios**:

1. **Given** a teacher's page, **When** the office sets the way of working to «المتابعة الورقية», **Then** the
   teacher is included in the weekly print and no longer receives late-register reminders.
2. **Given** two paper teachers, **When** the office prints the week, **Then** one document holds, for each,
   the week's programme followed by their sheets, with the usual sheets already chosen.
3. **Given** a printed sheet, **When** the office opens the list, **Then** it sees the sheet's kind, group,
   teacher, period, number and exactly what is still missing.
4. **Given** a teacher covering a session of a group they do not teach, **When** the office prints for them, **Then** they get the
   attendance sheet of that session only.

---

### User Story 3 - Recitation on paper (Priority: P1)

A Qur'an teacher crosses one of three words for the new passage and the revision, and how much the pupil
repeats. The office enters the sheet and the pupil's progress is up to date.

**Why this priority**: It is the largest gap: today nobody but the teacher can record it.

**Independent Test**: Print the sheet of one Qur'an session, mark three pupils, enter it as the office.
The three recitations appear in the pupils' progress under the teacher's name.

**Acceptance Scenarios**:

1. **Given** a pupil with a learning unit, **When** the sheet is printed, **Then** it shows the next new
   passage, the passage most in need of revision and the repetitions still owed, with empty circles.
2. **Given** a passage crossed «محفوظ», **When** the office saves it, **Then** the pupil's passage is shown as
   محفوظ and the average takes the matching mark of FR-024.
3. **Given** an empty row, **When** the sheet is saved, **Then** nothing is recorded for that pupil.
4. **Given** a pupil recorded absent that day, **When** the office opens the sheet, **Then** no recitation can
   be entered for them and the screen says why.
5. **Given** another passage written by hand, **When** the office types it, **Then** it is recorded like any
   recitation, with a word or an exact mark.
6. **Given** a teacher whose assignment to the group had ended by the session's date, **When** the office
   tries to enter a recitation in their name, **Then** it is refused.

---

### User Story 4 - No pupil gets a unit nobody chose (Priority: P1)

Before the first recitation sheet, the teacher says how much each pupil learns at a time and where they
start. Until that is known the product suggests nothing.

**Why this priority**: The product silently assumes one page today. For a teacher who never opens the app
that would print the wrong passage for many pupils, session after session.

**Independent Test**: In a group with no unit set, print the recitation sheet: passages are blank. Set
«عدد من الآيات» for the whole group and one exception, print again: each pupil has the right passage.

**Acceptance Scenarios**:

1. **Given** a Qur'an group with no unit set, **When** the office prints the week, **Then** the start sheet is
   proposed for the pupils who miss one.
2. **Given** a returned start sheet, **When** the office sets one unit for the whole group, **Then** it applies
   only to pupils who have none, and each pupil can then be changed.
3. **Given** a pupil without a unit, **When** a recitation sheet is printed or a passage is suggested anywhere,
   **Then** no passage is proposed and the screen says the unit is missing.
4. **Given** pupils without a unit in a group whose teacher uses the app, **When** the teacher or the office
   opens the group's progress, **Then** they see how many are missing one and can set it.

---

### User Story 5 - Exercises and end of term (Priority: P2)

The teacher crosses who handed in, writes new exercises, and once a term crosses ready-made choices
instead of writing a note.

**Why this priority**: Weekly and termly work, useful once daily attendance and recitation run.

**Independent Test**: Enter one exercise sheet and one end-of-term sheet, then open a pupil's report as a
guardian: the hand-ins and a readable note are there.

**Acceptance Scenarios**:

1. **Given** an exercise sheet, **When** it is printed, **Then** hand-ins already recorded are shown as done
   and the others have an empty circle.
2. **Given** a new exercise written by hand, **When** the office types it, **Then** it is created for the group
   in the teacher's name.
3. **Given** choices crossed for a pupil, **When** the office saves, **Then** the family reads them as one
   sentence, and the office saw that sentence before saving.
4. **Given** a note written on the back, **When** the office types it, **Then** it is kept with the choices.

---

### User Story 6 - Behaviour slips and requests (Priority: P2)

Slips and requests stay handwritten. The office opens the form the product already has, with the teacher
already chosen.

**Why this priority**: Occasional, and mostly possible today; the gain is speed and the right author.

**Independent Test**: From «إدخال ورقة», enter a behaviour slip written by a teacher. The note shows the
teacher as its author and the director as the person who entered it.

**Acceptance Scenarios**:

1. **Given** a behaviour slip, **When** the director enters it and chooses who wrote it, **Then** the note is
   the teacher's, and the family sees only the teacher's name.
2. **Given** an administrator, **When** they open «إدخال ورقة», **Then** the behaviour slip is not offered.
3. **Given** a request to be absent, **When** the office chooses it, **Then** the absence form opens with the
   teacher filled in.

---

### User Story 7 - Find, enter and check sheets on the phone (Priority: P2)

The office does the same on Android and iPhone. Scanning the code opens the right sheet.

**Why this priority**: The office is often away from the desk; the computer remains the faster place.

**Independent Test**: Scan the code of an attendance sheet in the app on each phone and send one day.

**Acceptance Scenarios**:

1. **Given** a numbered sheet, **When** someone from the office scans it, **Then** the product names the sheet and opens
   its entry in one tap.
2. **Given** a student card scanned in the same place, **Then** it works as before.
3. **Given** a sheet of another school, **When** it is scanned, **Then** the answer is the same as for an
   unknown code.

---

### User Story 9 - Check the pile in, and open anything from its code (Priority: P2)

At the end of the day the office scans the sheets it received, one after the other. It then sees which teacher
has not returned what, before typing anything. Any code, scanned with any phone camera, opens the right place.

**Why this priority**: The paper has to travel both ways every day. Without this, a missing sheet looks the same as
one waiting on the desk.

**Independent Test**: Scan three of four expected sheets in check-in. Three show as returned and the fourth,
with its teacher, as not returned. Then scan one with the phone's own camera: its entry screen opens on today.

**Acceptance Scenarios**:

1. **Given** check-in is open, **When** the office scans several sheets in a row, **Then** each is marked returned
   without leaving the camera, and the screen counts what is in and lists what is still
   expected first.
2. **Given** a sheet scanned by mistake, **When** the office undoes it, **Then** it is no longer returned.
3. **Given** an attendance sheet checked in on Tuesday, **When** Tuesday is entered, **Then** the sheet is with the
   teacher again and is expected on Wednesday.
4. **Given** a sheet of three pages, **When** two are scanned, **Then** it says which page is missing.
5. **Given** a phone without the app, **When** its camera reads the code, **Then** the sheet opens in the browser
   after sign-in; with the app, it opens in the app.
6. **Given** a sheet that was replaced or is already entered, **When** it is scanned, **Then** the screen says so
   first, and offers the new sheet or what was entered.
7. **Given** a behaviour slip or a request form, **When** it is scanned, **Then** its form opens with the teacher
   already chosen.
8. **Given** a parent or a teacher who scans a sheet, **Then** they learn nothing about it.

---

### User Story 8 - Read a sheet from a photo (Priority: P3, stage 2, not to be built now)

The office photographs a numbered sheet. The phone reads the crossed circles, fills the entry screen and
asks about anything doubtful.

**Why this priority**: It saves typing, but it is unproven and the first stage works without it. The sheets
are ready for it from the start so none has to be redesigned.

**Independent Test**: Photograph 20 real filled attendance sheets. Compare what was proposed with what a
person reads.

**Acceptance Scenarios**:

1. **Given** the four corner marks in view, **When** the phone is held still, **Then** it reads the sheet
   without a button.
2. **Given** a missing corner, **Then** it says what to do and typing stays one tap away.
3. **Given** a faint mark or two marks for one answer, **Then** that answer is left open, shown with the
   piece of the photo, and nothing can be sent until a person decides.
4. **Given** handwriting, **Then** it is shown to be typed and never guessed.

### Edge Cases

- **Teacher and office record the same register**: the first one sent stands; the other side sees it as sent
  and can only correct it, with a reason (004 FR-017).
- **Pupil joined or left after printing**: the entry screen follows the roster of each session's date. Blank
  rows on the sheet take a new pupil by hand.
- **Session cancelled or moved after printing**: its column is closed on screen, with the reason. A session
  added later gets its own sheet.
- **Sheet checked in but not entered by the evening**: it stays in the list and on the home card.
- **Sheet entered without being checked in**: entering is enough; it counts as returned.
- **Same page scanned twice**: said once, counted once.
- **Code torn or badly printed**: the number under it opens the sheet.
- **Slip printed for a teacher who has left**: the form opens without a teacher chosen and says why.
- **Sheet lost**: it can be printed again with the same number. When its content has changed, a new number
  replaces it, and the old one says so and leads to the new one.
- **Two crosses for one answer**: the sheet tells the teacher to underline the right one. The office decides.
- **Long group**: the sheet continues on numbered pages, each with the headings, code and corner marks.
- **Repetitions above what was asked**: refused, naming the pupil (029 FR-016).
- **Teacher leaves or their assignment ends**: sheets for earlier dates can still be entered in their name;
  later dates cannot.
- **Teacher moves from paper to the app**: sheets already printed can still be entered.
- **Entry interrupted**: what was typed on an unsent sheet is not lost when the page is left by mistake.
- **Black and white printer, photocopy**: nothing on a sheet depends on colour.

## Requirements *(mandatory)*

### Functional Requirements

**Who works on paper**

- **FR-001**: The office MUST be able to set a teacher's way of working to «التطبيق» (default) or «المتابعة
  الورقية», from the teacher's page, whether or not the teacher has an account. The change is audited.
- **FR-002**: The setting MUST decide only who is in the weekly print and who gets late-register reminders:
  a paper teacher gets none. It MUST NOT remove access to the app.
- **FR-003**: The office MUST be able to print and enter a sheet for any teacher, whatever the setting.

**Place and name**

- **FR-004**: «المتابعة الورقية» MUST be a tab of «اليوم» for the director and administrators, on the web,
  Android and iPhone. One printed page is called «ورقة».
- **FR-005**: The list MUST show sheets not entered, not returned, not printed and entered, with search by number, teacher or
  group, filters by teacher and kind, and for each sheet what is still missing (for example «بقي يوم الثلاثاء»).
- **FR-006**: The office home MUST show one card while at least one sheet is due back and not entered, with
  their number. It disappears when none is left.
- **FR-007**: «إدخال ورقة» MUST open a numbered sheet from its number or code, and offer the unnumbered slips with the
  teacher to choose.

**Printing**

- **FR-008**: The office MUST be able to print, in one document, the files of all or chosen paper teachers for a
  chosen week: programme, attendance, recitation, exercises, two behaviour slips and one request. Start,
  end-of-term and availability sheets are added on demand. The number of pages is shown first.
- **FR-009**: Each teacher's sheets MUST also print from the teacher's page.
- **FR-010**: Sheets MUST follow 045: the school's letterhead, Arabic right to left, the school's digits and
  dates, the same access check and audit as the screens, nothing stored after printing.
- **FR-011**: Circles MUST be empty. The heading of each column says what its position means, and long sheets
  repeat the headings.
- **FR-012**: The attendance, recitation, start, exercise, end-of-term and availability sheets MUST be numbered.
  Each of their pages carries the number, a code, and four black corner marks. The behaviour slip and the request
  carry a code for the teacher (FR-049), no number and no corner marks. The week's programme carries none of them.
- **FR-013**: The code of a numbered sheet MUST identify the sheet, its page and the version of its layout, and MUST
  be refused when altered. It MUST hold no name of a person, mark, date or group, and MUST give no access by
  itself: whoever opens it needs the right to that sheet.
- **FR-014**: Sheets MUST print names, dates and everything already known. They MUST carry no phone number,
  birth date or health detail, and slips and notes MUST ask the teacher not to write health details.
- **FR-015**: Sheets MUST be readable by an older person: text the teacher reads to fill the sheet at least
  9 pt, names at least 12 pt, circles at least 6 mm wide.
- **FR-016**: The week's programme MUST show the teacher's sessions, what changed, sessions to cover,
  announcements addressed to them, and which sheets to return and when. Printing an announcement MUST NOT count
  as the teacher having read or acknowledged it.

**Entering**

- **FR-017**: Each entry screen MUST show the same rows and columns, in the same order, as its sheet, and MUST
  be usable from the keyboard alone on a computer.
- **FR-018**: Everything entered MUST be recorded as the teacher's, with who entered it, when, and the sheet's
  number when it has one. The office sees all of it on the record; families see only the teacher's name.
- **FR-019**: Attendance MUST be entered per session. Pupils not marked are recorded present only when the
  office confirms that the last row of the column was marked. An unconfirmed column MUST NOT be sent and never
  counts as presence or absence.
- **FR-020**: A sheet MUST accept entry in several visits. What is already sent is shown and locked; changing it
  is a correction with a reason (004, 029).
- **FR-021**: An absence entered on the day it happened MUST alert families as the school's settings say (004
  FR-022, FR-023). One entered on a later day MUST appear on the child's page without an alert. The screen
  says which applies before sending.
- **FR-022**: The office MUST be able to record, for an assigned teacher, recitations, repetitions asked and
  done, exercises, hand-ins, term notes and home activities, and to correct or withdraw them under the same
  rules as the teacher.
- **FR-023**: On paper, a passage MUST be graded with one of three words: متقن، محفوظ، يحتاج مراجعة. They are
  the states families already see (029 FR-006).
- **FR-024**: Each word MUST be saved as a mark so averages keep working: متقن 20, محفوظ 16, يحتاج مراجعة 10.
  The three marks are the same for every school, and the record keeps that the grade came from a word. The
  office MAY type an exact mark from 0 to 20 instead when the teacher wrote one.
- **FR-025**: Grading in the app MUST stay a mark from 0 to 20 (029 FR-012).
- **FR-026**: Errors and prompts MUST NOT be on the sheet. A recitation entered from paper has none.
- **FR-027**: Repetitions done MUST be offered on paper as all or half of what was asked, and repetitions to ask
  as 5, 10 or 20. Any whole number allowed by 029 can be typed.
- **FR-028**: The end-of-term sheet MUST offer ready-made choices in three groups (أحسن في، يحتاج إلى تحسين، في
  البيت), three per group, plus goals. The office can change the wording for its school. Text typed from the
  back of the sheet is added.
- **FR-029**: Choices and typed text together MUST be shown as the family will read them before saving, and stay
  within the limits of 029 FR-028.
- **FR-030**: A mistake (a mark out of range, a passage that does not exist, too many repetitions) MUST be named
  with the pupil before saving, and MUST NOT lose the rest of the sheet.

**Learning unit**

- **FR-031**: A pupil without a chosen learning unit MUST be shown as such to the teacher and the office,
  wherever the unit or a suggested passage appears. No passage is suggested and no unit is assumed for them.
  This applies to every teacher, on paper or in the app.
- **FR-032**: The teacher or the office MUST be able to set a unit for all pupils of a group who have none, in
  one action, and change any pupil after.
- **FR-033**: A starting passage MUST be settable for each pupil. Without any recitation, the first suggested
  passage begins there. It counts as no recitation and earns nothing.
- **FR-034**: Pupils who had no chosen unit before this feature MUST become "not set"; their recorded
  recitations and assignments keep their passages.

**Access**

- **FR-035**: Printing, listing and entering sheets MUST be open to the director and administrators of the
  school only. Behaviour slips can be entered by the director only (040 FR-019).
- **FR-036**: Entering in a teacher's name MUST be allowed only for what that teacher could record themself on
  the date concerned: the teacher of record for a register, an assigned teacher for progress (029 FR-021), a
  teacher who reaches the pupil for a behaviour note (040 FR-001). It is checked again when saving.
- **FR-037**: A covering teacher MUST get an attendance sheet only, never a progress sheet.
- **FR-038**: Teachers, finance officers, guardians and students MUST NOT see the list, a sheet, or who entered a
  record. A teacher with an account sees on their own records that the office entered them.
- **FR-039**: No sheet, number or code of one school may be opened or recognised from another.

**Across the product**

- **FR-040**: Every screen MUST exist on the web, Android and iPhone, in the same change, with the same words and
  results. On phones attendance is entered one day at a time and recitation one pupil at a time.
- **FR-041**: Families MUST receive the same notifications as if the teacher had recorded it in the app, within
  FR-021. No new notification is sent to the office: the home card is enough, since the office itself prints
  and expects the sheets.
- **FR-042**: The director's assistant tools MUST be able to list sheets and enter them on the same terms as the
  web, with the same confirmation before anything is sent to families.
- **FR-043**: The demo school MUST include two paper teachers and sheets in every state, with fictional data.
- **FR-044**: Printing, entering, correcting and changing a teacher's way of working MUST be in the audit trail.

**The code on the paper**

- **FR-045**: Every code MUST be a link at the school's own web address. Read by any phone camera, it opens the
  app when installed and the browser otherwise, asking to sign in when needed and then going on to the same place.
  The app's scanner reads the same code.
- **FR-046**: The office MUST be able to check sheets in by scanning them one after the other on a phone, or by
  typing numbers on a computer, and to undo a mistake. A sheet is returned until something is entered from it,
  or until the mistake is undone. Checking in is optional: entering never requires it.
- **FR-047**: Opening a sheet from its code MUST land on what is left to do: today's session if it is on the sheet
  and not sent, else the first one missing, else the first empty row.
- **FR-048**: Opening or checking in a sheet MUST say first when it was replaced, is already entered, belongs to a
  week to come, or misses a page.
- **FR-049**: Behaviour slips and requests MUST be printed for a teacher, with their name and a code. The code opens
  the matching form with that teacher chosen, for those allowed to enter it (FR-035).

**Stage 2: reading a photo (specified, not to be planned or built yet)**

- **FR-050**: On Android and iPhone, the office MAY photograph a numbered sheet to fill its entry screen. Entry by
  hand is always available.
- **FR-051**: Only crossed circles are read. Handwriting is shown as an image to be typed.
- **FR-052**: Reading MUST happen on the phone. The photo MUST NOT leave it or be kept after the sheet is saved
  or abandoned.
- **FR-053**: Reading MUST only propose. A person confirms before anything is saved or sent.
- **FR-054**: A faint mark, several marks for one answer, or an unmarked last row MUST stay open, come first,
  and block sending until settled.
- **FR-055**: The person MUST be able to compare each proposed exception with its piece of the photo.
- **FR-056**: Every page of a sheet with several pages MUST be read before the sheet can be completed.
- **FR-057**: A sheet printed with an earlier layout MUST still be read, or be refused with an offer to type.
- **FR-058**: Before planning this stage, reading MUST be tried on sheets filled by real teachers, with
  different pens, cheap printers, folds and photocopies. Real sheets never enter the repository.

### Key Entities

- **Way of working**: a teacher's choice of app or paper, dated.
- **Sheet**: kind, number, layout version, teacher, group, period, pages, who printed it and when, whether it was
  replaced, when it was returned, and what is still to enter.
- **Entry**: links a register, recitation, exercise, hand-in, note or behaviour note to the teacher it belongs
  to, the person who entered it, the time and the sheet.
- **Learning unit**: as in 029, now with "not set" as a real state.
- **Starting passage**: where a pupil's learning begins, with who set it and when.
- **Ready-made choice**: one phrase of the end-of-term sheet, in one of three groups, per school.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A teacher who has never used the product fills an attendance sheet for a class of 16 correctly at
  the first try, with no help beyond the sheet.
- **SC-002**: The office enters one day of attendance for a class of 16 in under 1 minute, and a recitation sheet
  of 12 pupils in under 3 minutes.
- **SC-003**: The office prints the week for five paper teachers in under 2 minutes.
- **SC-004**: Over ten teaching days, at least 90% of paper teachers' registers are sent the same day.
- **SC-005**: In a check of 50 entered sheets, at most 1 answer in 200 differs from the paper.
- **SC-006**: No suggested passage, on a sheet or a screen, ever uses a unit nobody chose.
- **SC-007**: For every record entered from paper, the office can tell in under 30 seconds who entered it and
  from which sheet.
- **SC-008**: An administrator cannot enter a behaviour slip, no one can enter progress for a teacher not assigned
  on that date, and no one can open a sheet of another school.
- **SC-009**: Every numbered sheet prints complete on A4, in colour and in black and white, for groups of 8, 16
  and 35 pupils.
- **SC-011**: The office checks in 20 sheets in under 2 minutes, and names every missing one without looking at the
  paper.
- **SC-012**: Codes printed on an ordinary office printer, in black and white, open at the first try for at least
  19 sheets in 20, with the app's scanner and with the phone's camera.
- **SC-010** (stage 2): on real filled attendance sheets, at least 99% of the answers proposed as clear are
  right, and no wrong absence is sent without a person having confirmed it.

## Assumptions

- The sheet returns to the office at the end of each day, which enters that day and gives it back. Entering once
  a week works but delays absences, so the sheet and the list both ask for daily return.
- The office keeps or destroys the paper under its own rules. The product stores no copy.
- The three marks of FR-024 and the wording of the ready-made choices are proposals until the school reviews
  them. An Arabic speaker from the school reviews every sheet, ideally by having a teacher fill one.
- The code shows the school's web address, whose name is already on the letterhead. School addresses do not change
  (014).
- Weekly printing for all teachers stays within the printing allowance of 045; a large school may get
  several documents.
- Printed sheets carry pupils' names, as existing printed lists do. Real data waits for the Law 18-07 gate.
- Out of scope: guardians or students on paper, reading handwriting, scanned files from an office copier,
  sending sheets to a teacher by message, and grading with words in the app.

## Dependencies and amendments

Depends on 001 to 005, 010, 017, 020, 026, 029, 037 to 041, 045, 046 and 051. When built, it changes:

- **029**: FR-017 (no silent page), FR-018 (starting passage), FR-022 (office records in a teacher's name),
  FR-028 (ready-made choices), and the scope note on recording from the apps, for the office only.
- **040**: FR-001 and FR-019 (a note's author can differ from the director who entered it).
- **004**: FR-018 (no reminder to a paper teacher), FR-023 (late entry without an alert).
- **051**: one more tab under «اليوم».
