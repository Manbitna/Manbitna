# Feature Specification: Read a sheet from a photo on the web

**Feature Branch**: `063-web-sheet-photo-reading` (worktree branch: `worktree/web-sheet-photo-reading`)

**Created**: 2026-12-30

**Status**: Draft

**Input**: Extend sheet photo reading ([060](../060-sheet-photo-reading/spec.md)) to the web and responsive web, including the installed school web app ([023](../023-install-school-app/spec.md)), with both live camera capture and photo/image file selection. Reading runs entirely in browser memory and populates the existing web sheet entry screens with doubtful-first review.

Words match [061](../061-paper-teachers/spec.md) and [060](../060-sheet-photo-reading/spec.md): office, sheet, numbered sheet, code, check in, enter, reading, clear answer, doubtful answer, and scanner (`/office/scan`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One web scanner for cards, sheets, and forms (Priority: P1)

An office member opens the scanner on a desktop browser, a mobile browser, or an installed school web app (023). They either point a live camera at the page or pick a photo or flatbed scan from their device. The scanner recognises student cards, numbered sheets, behaviour slips, and requests from the code without asking the user to pick a mode first.

**Why this priority**: Office staff work on shared desks, laptops with scanners, and phones without the native app. One entry point avoids forcing them to learn separate tools for each paper type.

**Independent Test**: On desktop and mobile browsers, pass a student card, an attendance sheet, and a behaviour slip through the scanner via live camera and via image file upload. Each opens the right action, and a teacher without sheet permission sees nothing about sheets.

**Acceptance Scenarios**:

1. **Given** the scanner just opened for an office member, **Then** it shows the live camera start control and an option to take a photo or choose an image file, with one short line of guidance and no sheet mode selector.
2. **Given** a student card is shown to the live camera, **Then** the arrival is recorded and shown as it is today (027).
3. **Given** a sheet whose code is visible while a corner is cut off, **Then** its name appears, the screen asks to move back or choose a full photo, and entering by hand is offered.
4. **Given** a behaviour slip or request form code, **Then** the screen states that handwritten forms are not read and opens the matching form with the teacher chosen for authorised staff (061 FR-035).
5. **Given** a teacher who may scan student cards (020, 027) without permission to enter sheets, **When** they present a sheet code, **Then** they learn nothing about it and see the same answer as an unknown code.
6. **Given** an installed school web app on Windows or Mac (023), **When** the office member opens the scanner or sheet entry screen, **Then** both input options and review flows behave the same as in a regular browser window, inside that school's own session.

---

### User Story 2 - Attendance read and confirmed on the web (Priority: P1)

The office feeds a returned attendance sheet to the web scanner by live camera, mobile photo capture, or a saved photo or flatbed scan, or starts the same action from the sheet's entry screen. The browser reads the crossed circles and populates the existing attendance entry screen for review before sending.

**Why this priority**: Attendance returns every day. Many schools already have a desk webcam, phone browser, or office flatbed scanner, and typing each day's crosses slows the desk down.

**Independent Test**: Read 20 filled attendance sheets (both live photos and flatbed scan images) into the web attendance entry screen. Confirm doubtful items, check the counts and zoom preview, and send one day. Confirm the office sees the photo-reading source mark and families see only the teacher's name.

**Acceptance Scenarios**:

1. **Given** a whole attendance sheet in a live frame (held still) or in a chosen photo or scan image, at any angle, **Then** the browser names the sheet and reads its crosses in one pass while showing progress.
2. **Given** the sheet has been read, **Then** the summary shows the counts for absent, late, excused, present, and answers to confirm, with actions to review the sheet or scan another.
3. **Given** the office opens the review on the attendance entry screen, **Then** doubtful pupils appear first and open on the four attendance choices, each showing the small circle crop from the paper. Clear pupils appear collapsed below, ordered absent, late, excused, and then present.
4. **Given** a clear pupil row, **When** the office opens it, **Then** the answer can be changed the same way.
5. **Given** a faint mark or two marks for one pupil, **Then** no final answer is committed until a person picks one, and sending stays blocked until every doubtful answer is settled.
6. **Given** two marks where one is underlined, **Then** the underlined choice is proposed and still requires confirmation before sending.
7. **Given** the reason label beside a doubtful pupil, **When** the office selects it, **Then** an enlarged view opens showing that row with the row above and the row below from the paper image.
8. **Given** the last row of a day is not crossed, **Then** that day is not proposed as taken and cannot be sent until confirmed (061 FR-019).
9. **Given** days on the sheet that were already sent, **Then** those days are ignored by the reader and stay locked.
10. **Given** every doubtful answer is settled, **When** the office continues, **Then** the existing 061 confirmation review appears before sending, including whether families will be alerted, and the submitted register records that it came from a photo reading alongside the confirmer's name (060 FR-024).

---

### User Story 3 - Clear errors and safe fallbacks (Priority: P1)

When a camera, browser, or sheet prevents reading, the screen gives a plain Arabic reason and a single way to continue. Picking an image file covers weak live cameras (including mobile Safari autofocus issues), and manual entry is always available.

**Why this priority**: Browser cameras vary widely across phones, laptops, and operating systems. Staff must never get stuck on a blank preview or silent failure.

**Independent Test**: Test a dark image, a blurred image, a cropped corner, two sheets in view, a folded row, a heavily marked sheet, a replaced sheet, an unknown layout, a refused camera permission, and a lost connection. Confirm each displays its own message and a working way forward.

**Acceptance Scenarios**:

1. **Given** a live frame that is too dark, blurry, or missing a corner, **Then** the screen states what to fix and continues automatically once resolved, while keeping the photo/file button visible.
2. **Given** a chosen photo or scan image that is too dark, blurry, or unreadable, **Then** the screen names the problem and offers to pick another photo, try the camera, or enter by hand.
3. **Given** part of a sheet is folded or covered, **Then** the unread pupils are named first. The office can answer them by hand or read the sheet again to fill only the missing rows while keeping answers already settled.
4. **Given** more than a quarter of active answers on the page are doubtful, **Then** the screen stops asking row by row and offers to read again or enter by hand.
5. **Given** a replaced sheet, **Then** nothing is read from it and the screen offers the replacement sheet.
6. **Given** a sheet layout newer than this web client knows, **Then** reading is refused with a notice to refresh or wait for an update, and manual entry works immediately.
7. **Given** camera permission is refused or no camera is attached, **Then** the screen explains how to allow the camera in that browser (or notes none was found), offers taking a photo or choosing an image file, and links to manual entry.
8. **Given** a multi-page sheet, **Then** the screen shows which pages are read and which are missing, flags a page shown twice, and lets the office enter any missing page by hand.

---

### User Story 4 - Memorisation sheets read on the web (Priority: P2)

After attendance, the office can read recitation and start sheets the same way on the web. Crossed circles populate the matching entry fields. Handwritten passages, surahs, and verses are shown as small cropped pictures right next to the empty typing boxes and are never guessed.

**Why this priority**: Once daily attendance is reliable, recitation and start sheets save the most typing per page while keeping handwriting under human judgement.

**Independent Test**: Read one recitation sheet and one start sheet containing crossed choices and handwritten notes. Confirm every cross populates the right option and each handwritten box appears beside its empty input field.

**Acceptance Scenarios**:

1. **Given** a recitation sheet, **Then** each pupil row shows the proposed word for the new passage and revision, owed repetitions crossed, and next repetitions crossed, populating the web entry screen.
2. **Given** a handwritten passage or number on a recitation or start sheet, **Then** its cropped image sits beside an empty input field and the browser never attempts to guess the text.
3. **Given** a start sheet, **Then** the crossed learning unit is proposed, and unit size, starting surah, and verse are typed beside their cropped images pupil by pupil.
4. **Given** exercises, end-of-term, and availability sheets once 061 Phase 5 lands, **Then** those web entry screens gain the same circle-reading flow with doubtful-first review and cropped handwriting boxes.

---

### User Story 5 - Check in a pile from the web scanner (Priority: P3)

During end-of-day check-in on the web, the office scans or selects several sheets one after another. Each whole sheet is checked in and read into a temporary queue for the current browser tab. The office then opens and confirms each sheet individually.

**Why this priority**: Useful at busy desks once single-sheet reading and review are proven.

**Independent Test**: Check in and read five sheets in one session using camera and image files, then confirm them one by one. Close or reload the tab with one unconfirmed sheet left and verify its reading is gone while check-in status stays saved.

**Acceptance Scenarios**:

1. **Given** check-in mode is open, **When** a whole sheet is read, **Then** it is checked in and added to the waiting queue, and the scanner stays ready for the next sheet. If only the code is visible, the sheet is checked in without reading.
2. **Given** multiple sheets sit in the waiting queue, **Then** each item states whether it is ready, how many answers need confirmation, or how many handwritten fields remain to type.
3. **Given** one queued sheet is confirmed, **Then** it is saved or sent on its own (errors on one sheet do not block others) and the next sheet is offered.
4. **Given** unread or unconfirmed sheets remain in the queue, **When** the tab closes, reloads, or leaves the check-in flow, **Then** all readings and images are discarded while checked-in records remain recorded.

### Edge Cases

- Photocopies, pale prints, shadows across circles, or a finger covering part of a row.
- Ticks, dots, or filled circles instead of crosses, or a cross spilling into an adjacent circle.
- Two sheets visible in one frame or flatbed scan: neither is read and the screen asks to show one sheet at a time.
- Sheets rotated 90, 180, or 270 degrees, upside down, slightly skewed, or placed on a desk among other papers.
- Flatbed scan or desktop photo files that are very large, low resolution, unsupported format (such as PDF or video), or corrupted: unsupported files receive a clear message and never upload.
- Mobile Safari or older phone browsers where continuous video focus fails: the photo capture button opens the device camera directly to take a sharp still frame.
- Moving the camera to a different sheet before the current read finishes drops the first read completely.
- A register submitted by the teacher or another office colleague between reading and confirmation: the earlier submission stands (061) and the office is shown the current state.
- Roster changes after printing: pupils who left are ignored; pupils who joined appear as unanswered for manual entry.
- Connection lost: resolving a sheet code or saving requires a connection; an already-read sheet stays on screen in memory until the tab closes, reloads, or saves.
- Low-memory or slow devices: full frames are released immediately after extracting small crops, and live reading falls back cleanly to a single still frame.
- A second school configured with different teaching days, branding, vocabulary, and digit or date styles.

## Requirements *(mandatory)*

### Functional Requirements

**Web scanner and input modes**

- **FR-001**: The product MUST extend the existing web scanner (`/office/scan`) and web sheet entry screens so desktop browsers, mobile browsers, and installed school web apps (023) share one unified workflow. There MUST be no separate mode toggle to choose between student cards and sheets.
- **FR-002**: The scanner MUST offer both live camera scanning and a still-image action (take a photo with the device camera or pick an existing image file from disk). Both paths feed the same reader and review flow.
- **FR-003**: Before a sheet or card is recognised, the scanner MUST show only the camera or photo controls and one short line of guidance.
- **FR-004**: Scanning student cards via live camera MUST keep working as specified in 020 and 027 without slowing down recognition.
- **FR-005**: A sheet MUST be recognised from its code and read in the same pass whenever the full page is visible. Its name appears as soon as the code is decoded.
- **FR-006**: Once a sheet is recognised, entering it by hand MUST be offered at every step. Staff MUST also be able to start "read from photo or image" directly from an open web sheet entry screen.

**Reading and sheet entry population**

- **FR-007**: Reading MUST handle sheets turned at any angle, upside down, off centre, or slightly tilted, whether from a live camera, a mobile photo, or a flatbed scan, as long as all four black corner marks are visible.
- **FR-008**: Reading MUST show progress while working and tell the user in plain Arabic what to adjust when quality is insufficient (lighting, blur, distance, or two sheets in view).
- **FR-009**: Only crossed circles are read. Handwritten fields MUST be shown as cropped images beside empty entry inputs and never guessed.
- **FR-010**: Reading results MUST populate the existing web sheet entry screens: attendance first (Phase 1), then recitation and start sheets (Phase 2), followed by exercises, end-of-term, and availability sheets once 061 Phase 5 is available (Phase 3).

**Review and confirmation**

- **FR-011**: Reading MUST only propose answers. Nothing is saved or sent until a person confirms through the existing 061 review step.
- **FR-012**: An answer MUST be marked doubtful when its mark is faint or incomplete, when more than one circle is marked where one is allowed, or when the circle could not be seen cleanly. Doubtful and unread answers come first and block sending until settled.
- **FR-013**: When two marks appear and one is underlined, the underlined option MUST be proposed and still require confirmation before sending.
- **FR-014**: On the review screen, every pupil MUST be named. Doubtful rows start open on the allowed choices, each showing its paper circle crop. Clear rows start collapsed, ordered absent, late, excused, then present, and expand on selection to change the answer.
- **FR-015**: Selecting the reason beside a doubtful answer MUST open an enlarged view showing that row with the rows immediately above and below it from the page image.
- **FR-016**: On attendance sheets, an uncrossed last row for a session MUST NOT be proposed as taken (061 FR-019), and days already sent MUST be ignored and remain locked.

**Recovery and multi-page sheets**

- **FR-017**: When part of a sheet is folded or hidden, the affected pupils MUST be named. Reading the sheet again MUST fill only missing rows while keeping answers already settled.
- **FR-018**: When more than a quarter of active answers on a page are doubtful or unread, the screen MUST stop asking row by row and offer to read again or enter by hand.
- **FR-019**: A sheet that cannot be read (replaced sheet, layout newer than the web client, older unsupported layout, behaviour slip or request, unsupported file type, missing or refused camera permission) MUST show one message stating the reason and a clear way to continue.
- **FR-020**: For multi-page sheets, the screen MUST track which pages are read and which are missing, announce when the same page is supplied again, and allow any page to be entered by hand.

**Pile check-in**

- **FR-021**: In check-in mode on the web, a full readable sheet MUST be checked in and read into a temporary in-memory queue, while a code-only frame checks the sheet in without reading. Each queued sheet lists what remains, saves on its own, and clears when saved, dropped, or when the tab closes or reloads.

**Privacy, access, and browser footprint**

- **FR-022**: All image decoding, corner detection, reading, and cropping MUST run entirely in browser memory. No sheet image, full or cropped, may be uploaded to the server, sent to error-reporting or replay tools, or written to persistent browser storage, offline caches, session storage, or device disk.
- **FR-023**: Images and unconfirmed readings MUST be discarded as soon as the sheet is saved, dropped, replaced by another scan, or when the user navigates away, closes the tab, or reloads the page.
- **FR-024**: Access MUST match 060 and 061 exactly. Only the director and administrators may resolve, read, or enter sheets; behaviour slips are director-only; foreign-school codes answer the same as unknown codes; non-office teachers who may scan student cards learn nothing about sheets. Permissions are re-checked on save.
- **FR-025**: The web scanner and reader MUST stay within the constitution's 30 KB compressed JavaScript budget per page (including existing page scripts), load reader code only when scanning or reading starts, and require no new front-end build step.

**Record, notifications, parity, and rollout**

- **FR-026**: A record submitted from a web reading MUST be recorded with the existing photo-reading source mark (060 FR-024) through the same server flow as the phone apps, visible to the office beside the confirmer's name. Families see only the teacher's name (061 FR-018).
- **FR-027**: No new notifications are sent. Families receive alerts only when a confirmed sheet is saved, following 061 FR-021 and FR-041. Assistant tools (026) gain no new capabilities.
- **FR-028**: All screens and messages MUST be Arabic first and RTL by default, honour school digit and date preferences, isolate mixed-script values, use the shared translation catalog with no hard-coded text, and pass review by an Arabic-speaking school user before rollout.
- **FR-029**: All tests, fixtures, demos, and screenshots MUST use fictional data only. The feature MUST work on a second fixture school with different days, terms, branding, and digit or date preferences.
- **FR-030**: Reading MUST follow the same printed layout definition and reading rules as Android and iPhone (060) across Chrome, Edge, Safari (desktop and mobile), and Firefox, and agree with both phone apps on the shared synthetic fixture set within 060 SC-007. Real-school rollout waits for the 060 FR-027 real-sheet trial gate.

### Key Entities

- **Reading**: the proposed answers for a sheet's pages, each marked clear, doubtful, or unread, paired with small in-memory paper crops (circle, 3-row context, or handwriting box). Lives strictly in the active browser tab's memory.
- **Pile queue**: the ordered list of checked-in, read, and unconfirmed sheets during a single check-in session. Lives strictly in the active browser tab's memory.
- **Entry** (060, 061): records whether a submitted register or progress record came from manual entry or from a confirmed photo reading.
- **Sheet and layout version** (061): unchanged.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the trial set of filled attendance sheets (060 FR-027), at least 99% of answers proposed as clear on the web are right.
- **SC-002**: Zero absences reach a family without a person confirming the sheet review step.
- **SC-003**: At most 1 answer in 20 on an attendance sheet is flagged doubtful in ordinary lighting or from a clean flatbed scan.
- **SC-004**: On desktop or mobile web, entering one day of attendance for a class of 16 via photo reading takes under 30 seconds from opening the scanner to sending when no answers are doubtful (half the 1-minute manual target in 061 SC-002).
- **SC-005**: A still sheet in a live frame or a selected image file is named and read within 3 seconds on an ordinary laptop or mid-range phone.
- **SC-006**: After saving, dropping, reloading, or closing the tab, zero sheet images or unconfirmed readings appear in network uploads, browser storage, offline caches, error reports, or server records.
- **SC-007**: On the shared synthetic fixture set (060 SC-007), web reading gives the same clear answer as Android and iPhone for at least 99.5% of circles across Chrome/Edge, Safari, and Firefox.
- **SC-008**: An office member who has never used the web scanner reads and confirms a first attendance sheet without help, using either a camera or an image file.
- **SC-009**: Student card scanning on `/office/scan` takes no longer than before.
- **SC-010**: Every web page serving the scanner or reader stays within the 30 KB compressed JavaScript budget and adds no front-end build step.

## Assumptions

- 060 Phase 1 provides the shared photo-reading source record, single-pass sheet lookup, printed layout definition, shared reading rules, and synthetic fixture set.
- Standard still-image formats accepted by modern browsers (such as JPEG, PNG, and WebP) cover mobile photos and flatbed scans exported as images. PDF scan files and multi-page TIFFs are out of scope; multi-page sheets are supplied one page image at a time.
- Continuous live camera autofocus can be inconsistent in mobile Safari and on inexpensive webcams, so the prominent photo/file control is a primary input alongside live video.
- Browser reading stops when no connection is available for code lookup or saving, matching 060.
- The browser demo school includes printable sheets and the existing photo-sourced register from 060 so reviewers can inspect web reading end to end with fictional data.
- Initial thresholds (SC-001, SC-003, SC-005, SC-007, and the quarter cutoff in FR-018) follow 060 and may be adjusted after the post-Slice-1 real-sheet trial (060 FR-027).
- Out of scope: reading handwriting, slips, or requests; PDF or copier batch imports; offline reading without code lookup; storing sheet images anywhere; changing assistant (026) tools; changing notification rules.

## Dependencies and amendments

Depends on 023 (installed school web app), 027 (web scanner `/office/scan`), 060 (layout contract, reading rules, single-pass resolve, `from_photo` provenance, shared fixtures, and FR-027 trial gate), and 061 (printed sheets, corner marks, codes, check-in, and sheet entry screens).

When adopted, this specification supersedes the clause in [060 FR-025](../060-sheet-photo-reading/spec.md) and the 060 Assumptions line that stated reading is absent on the web and excludes still scanned image files.
