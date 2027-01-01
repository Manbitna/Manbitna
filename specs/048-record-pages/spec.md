# Feature Specification: Pupil and teacher record pages

**Feature Branch**: `048-record-pages`

**Created**: 2026-12-24

**Status**: Draft

**Input**: Founder review of the pupil and teacher records on the apps: the pupil page stacks a photo and several rows of buttons above its tabs, the teacher page places the timetable button badly, its details are not editable on the apps, and free times are a list of intervals.

**Design**: approved mockups and decisions in [design/mockups/048-record-pages](../../design/mockups/048-record-pages/).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See and change a teacher's free times on a week (Priority: P1)

The office opens a teacher's record and sees free times drawn on a week: days across, hours down. They draw a new time by dragging, stretch or shorten one, remove one, copy one to other days, then save.

**Why this priority**: A list of intervals cannot be read or compared at a glance, and entering a week is slow.

**Independent Test**: On a teacher with no free times, draw three, resize one, delete one, copy one to two days, save, reload and compare.

**Acceptance Scenarios**:

1. **Given** a teacher with saved free times, **When** the record opens, **Then** each appears as a block on its day at its hours.
2. **Given** the week, **When** the office drags over empty hours of a day, **Then** a block appears there and nothing is stored until Save.
3. **Given** a selected block, **When** its start or end is dragged or typed, **Then** it changes in the week and Save becomes available.
4. **Given** unsaved changes, **When** the office chooses to discard them, **Then** the saved week returns.
5. **Given** a person who cannot drag, or uses a screen reader, **When** they add, change or remove a time, **Then** they can do it with buttons and time fields alone.

---

### User Story 2 - Correct a teacher's details from the record (Priority: P2)

The office taps the pencil on a teacher's record and changes the type, job title, phone number or, for someone who has not started yet, the start date. Ending the person's work is in the same place.

**Why this priority**: Today the apps can only show these details.

**Independent Test**: Change title and phone on a phone app, reload on the web, see both.

**Acceptance Scenarios**:

1. **Given** an office user who may edit staff, **When** they open the sheet, **Then** it holds the current type, title, phone and start date.
2. **Given** a teacher with a phone number, **When** the number is replaced without a reason, **Then** the change is refused and the sheet says why.
3. **Given** a teacher who already started, **When** the sheet opens, **Then** the start date is shown and cannot be changed.
4. **Given** the details save succeeds and the phone save fails, **When** the sheet reports it, **Then** the saved part stays saved and the typed number is kept for another try.

---

### User Story 3 - A clear record header on pupil and teacher pages (Priority: P3)

A pupil or teacher record opens on a green header holding the photo, the name, the main facts and the actions. Scrolling shrinks it to a bar with the name. The tabs and content follow directly.

**Why this priority**: Layout only, but it is the first thing seen on both pages.

**Independent Test**: Open both records on each app: no row of buttons sits between the header and the content.

**Acceptance Scenarios**:

1. **Given** a pupil record, **When** it opens, **Then** photo, name, status, group, school number and the actions this viewer may use are in the header, and the tabs follow it.
2. **Given** the page is scrolled, **When** the header leaves the screen, **Then** a green bar with the name, back and the page actions stays at the top.
3. **Given** a viewer who may not take an action, **When** the record opens, **Then** that action is absent.

### Edge Cases

- A saved time that does not fall on a half hour (08:15) keeps its exact minutes until someone changes it.
- A saved time before 07:00 or after 20:00 stretches the week to show it.
- Two blocks of one day that overlap or touch become one.
- A block cannot be shorter than 30 minutes or cross midnight.
- Removing every block saves "no free times declared".
- A long name wraps or is cut in one line without pushing the header actions off screen.
- A record with no phone, group or school number leaves no empty gap or separator.

## Requirements *(mandatory)*

### Functional Requirements

**Record header (apps)**

- **FR-001** The pupil record MUST open with a header in the school tint, with the pattern used on the home screen, holding: the photo (still the control that changes it, 024 FR-010), name, status, current group, school number, and the actions attendance, timetable, memorisation and requesting a guardian's presence.
- **FR-002** The teacher record MUST use the same header, holding only photo, name and job title, with timetable and edit as icon actions in its top row. Type and phone (only to viewers who may see it) MUST sit side by side in one card under the header, which also gives the dates of work once it has ended.
- **FR-003** When the header scrolls away, a bar in the same tint with the name, back and the top-row actions MUST stay. This is how these two pages meet 028 FR-038: the record is named once on screen at any time.
- **FR-004** Each action MUST appear only to viewers who may use it today. No permission changes.
- **FR-005** Pupil status changes (and any other rare action) MUST sit in the header's overflow menu, not in the page body or a tab. *Amended 2027-01-01: on the web, a teacher or staff header shows these as buttons while it has room and moves them to the menu only when it does not; approving and declining an applicant are buttons on the pupil page itself at every width, never in a menu, and the approval keeps the group the applicant already has selected.*

**Editing a teacher (apps and web)**

- **FR-006** An office user who may edit staff MUST be able to change type, job title and phone, and the start date while it is in the future. The name stays read-only.
- **FR-007** Replacing a phone number MUST require a reason. The new number is unverified, as today (003).
- **FR-008** Ending the person's work MUST be reached from the same edit surface, keeping its date and reason. The apps use a bottom sheet; the web a centred dialog.

**Free times (apps and web)**

- **FR-009** Free times MUST be shown and edited as a seven-day week, in the school's week order, 07:00–20:00, stretched when a saved time falls outside.
- **FR-010** Users MUST be able to add a time by dragging over empty hours (press and hold first on touch, so scrolling still works), move its start or end by dragging a handle, remove it, and copy it to other days. Drags snap to 30 minutes.
- **FR-011** Every one of those changes MUST also be possible without dragging, and each block MUST be announced with its day and times.
- **FR-012** Nothing is stored until Save. Unsaved changes MUST be visible, discardable, and saved as the whole week in one action.
- **FR-013** Viewers who may not edit see the week without editing controls.

**Family tab (apps)**

- **FR-016** On the pupil's family tab each guardian MUST be one card: the name and link facts (opening the guardian's record for office viewers, calling otherwise), then calling and asking the guardian to come (038 FR-022) as two labelled buttons. Changing the call order, the link and ending it MUST sit in the card's overflow menu. Who may do each is unchanged.

**Overview tab (apps)**

- **FR-017** The pupil's overview tab MUST NOT repeat what the header shows (name, school number, status). It MUST show date of birth, age, sex, the Latin name and the date the current status started, side by side in one card, leaving out what is unknown.
- **FR-018** Under that card the tab MUST show the first guardian in call order, with a call button for viewers who may call. Tapping the rest of the row opens the guardian's record for office viewers and calls otherwise, as on the family tab.

**Teacher home and week pages (apps)**

- **FR-019** The teacher home's shortcuts under the next session MUST be tinted tiles with an icon and a name, two by two, one per page the teacher may open.
- **FR-020** On a group, teacher, room or pupil week, the links to other weeks MUST sit under a heading in one card, each row saying whether it opens a group, a teacher or a room.
- **FR-021** When the office has an open draft, the week page's version MUST be a menu under the title that lists the timetable in force and each draft with its start date; without a draft there is no menu (019 FR-013). While a draft is shown, a warning MUST stay on the page with the draft's start date.
- **FR-022** The apps' week stepper MUST be one control showing the week's dates between previous and next, with the way back to this week under the dates when another week shows.

**Web layout**

- **FR-023** Each group assignment on the web teacher page MUST be a row that opens the group's page, for who may see groups. *Added 2026-12-25.*
- **FR-014** The web teacher and staff pages MUST show the name, account status chip beside the name, and job title in the header band, with labelled action buttons (`الجدول` for teachers, `مراسلة`, and `دعوة` when eligible) that collapse to icon-only buttons only when the header lacks horizontal space, plus the overflow menu (`⋮`). Type, job title, dates of work, roles, phone (only to viewers who may see it), email (under the same visibility rule), and insurance (only to who manages it) MUST be arranged as cells of one card beside the portrait, with the group assignments listed below it. Editing moves off the header into that card via a top-end pencil icon button swapping to check/cancel icon buttons (`✓` / `✕`), editing job title, type, upcoming start date, phone (prompting for the audit reason only when replacing an existing number), email, and insurance inline. The week runs across the full page width. *Amended 2026-12-31.* *Amended 2027-01-01 (Amended by 067): The teacher timetable view opened from the page uses the unified proportional scale calendar (`week_axis`), compact segmented week selector, toolbar version dropdown when drafts exist, hatched teacher unavailability hours, and direct 066 lesson editing for office viewers (067 FR-009, FR-014 to FR-018).* *Amended 2027-01-01: below the header the page is split into tabs (overview with the facts card, which holds the way of working as a dropdown with the sheets as an icon beside it, groups, free times), one shown at a time; groups are cards with the name, programme, pupil count, dates and a current or ended chip, current first. A person who neither teaches nor was ever assigned has no groups tab.*
- **FR-015** The web pupil page MUST show the timetable and memorisation as plain links without summary values, next to the pupil's details. The web has no pupil attendance page, so it gets no attendance link.
- **FR-024** Below 600 px the web pupil page MUST open like the apps' (FR-001, FR-005): a header in the school colour holding the photo, name, status, current group, school number and the schedule, memorisation and presence-request actions as tiles, with edit and «المزيد» in its top row. «المزيد» holds the status changes, the behaviour note and adding a guardian, which have no other place on the web. The overview does not repeat the header's links. From 600 px the page is unchanged.

### Key Entities

No new data. The staff record, its phone contact and its weekly availability (003) are unchanged.

## Success Criteria *(mandatory)*

- **SC-001** Entering five working days of free times takes under 30 seconds (draw one, copy to four).
- **SC-002** On a 390-wide phone the pupil record's tabs are visible without scrolling and reach the top after one swipe.
- **SC-003** A title or phone change takes three taps plus typing.
- **SC-004** The same teacher shows the same free times on web, Android and iPhone.

## Assumptions

- Week order, permissions, phone rules and availability warnings are those of 003.
- "End work" is the only way to set an end date; it also ends teaching assignments, as today.
- The web keeps its current page header style, except the pupil page on a phone (FR-024); the green header is otherwise for the apps.
- Photo, attendance, timetable, memorisation and guardian-presence behaviour is unchanged; only where they are reached from moves.

## Amendment (2026-12-30): unified record cards and applicant overview

Approved in [mockups](../../design/mockups/062-mobile-screen-fixes/) (iOS and Android parity):

- On the student overview tab, replace the bare empty-guardian state with a compact card matching the populated first-guardian row. Section headers align flush with card edges (no double horizontal padding).
- Embed insurance status and account/invite controls inside the `البيانات` card as hairline-separated labeled rows on Student, Guardian, and Staff records (instead of floating uncarded controls).
- While a student's status is `applicant`, hide both `الرسوم` and the student's `دعوة للدخول` on the overview tab until enrolled.
- On Family, Guardian, and Staff cards, keep at most one equal-width `MbButtonRow` (two actions max) and place overflow actions (`مراسلة`, `دعوة للدخول` when the row is full, reorder, edit, end) under `⋮`. The Family tab's `+ إضافة وليّ أمر` button uses the `.tinted` variant on both platforms.
