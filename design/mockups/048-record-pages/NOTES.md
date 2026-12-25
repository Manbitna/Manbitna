# 048 · Pupil and teacher record pages (mockup notes)

Mockups only. Fictional data. Screens are in `index.html`.

## Screens drawn

- Pupil record (B2): iPhone, Android scrolled, ⋮ menu, web.
- Teacher record with the same hero: view (iPhone), adding a free time (Android, scrolled), edit
  sheet, web.

## Decided (founder, before mockups)

- Free times become a week grid: days as columns, hours as rows, drag to add and resize.
- Timetable and edit are top-bar icons on the teacher page.
- iPhone, Android and web all get the change.

## Review round 1 (founder)

- The two web pages: fine, but the two columns must start level. Fixed with a title on both.
- B: asked for a variant with a green hero like the home screen. Drawn as B2.

## Review round 2 (founder)

- Pupil layout: B2 (green hero) and its scrolled state. Rejected: A compact row, B plain centred
  hero, C no header.
- Less space above the avatar. Done: it shares the row with the top-bar icons.
- Try the hero on the teacher page too. Drawn.
- Teacher web: too much empty space. Facts moved into the header; grid is full width.

## Already in the product

- Saving free times replaces the whole week (`replaceStaffAvailability`), so the grid needs no new API.
- Type, title and phone can be changed (`updateStaff`, `setStaffContact`). A new number needs a
  reason when one exists. The start date can change only while it is in the future.
- The teacher's name cannot be changed by the current staff API.
- The web avatar already opens the photo picker.

## Open questions

1. The web pupil page still shows values on the attendance, timetable and memorisation rows. The
   phones no longer do. Recommended: drop the values on web too, so no new data is needed.
2. Should the teacher's name be editable? Recommended: not in this feature; it needs a new API field.
3. End date: a field in the edit sheet, or only the existing "end work" step? Recommended: only
   "end work", which also ends teaching assignments.
4. Hours shown in the grid? Recommended: 07:00 to 20:00, scrolled to 08:00, 30-minute steps.
5. Copy a free time to other days? Recommended: yes, it replaces most repeated dragging.
6. Should the grid keep a tap-and-type way to set a time? Recommended: yes, tapping the time label of
   a selected block opens start and end fields. Drag alone excludes screen-reader users.

## For the spec

- Amends 002 (pupil record), 003 (staff record and availability) and 017 (app parity).
- Accessibility: the grid needs a non-drag path (question 6).
- No new data, so no demo seed, mailbox or MCP change.

## Overview, progress and family tabs (`overview-progress.html`)

Decided by the founder:

- Family tab: one card per guardian, call and ask-to-come as buttons, the rest behind ⋮.
- Progress: variant A, one green header with the pupil and the three results, tabs below.
- Progress header: avatar, name and unit centred, like the record pages (changed on 2026-12-25, after
  seeing it on the Android app).
- The month goes in the top bar, above everything it changes (rejected: beside the name, between name
  and results).
- Overview: facts in a two-column card with age, then the first guardian.

## Week links and version switch (`week-links.html`)

- Decided, founder, round 1: the links under the week get a «جداول أخرى» heading, one card, and on each
  row an icon, the type and an arrow (option A, chips rejected).
- Decided, founder, round 2: top of the week screen is option C, the version as a menu under the title and the
  week as one pill (rejected: segmented control).
\n## Teacher home actions (`teacher-home.html`)\n\n- Decided, founder, round 1: option B, two by two tinted tiles under the next lesson (rejected: tiles in\n  the green header, one card of rows).\n