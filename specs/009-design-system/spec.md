# Feature Specification: Design System and Brand

**Feature Branch**: `009-design-system`

**Created**: 2026-11-30

**Status**: Draft

**Input**: User description: "Design system and brand for Manbitna: one shared visual language for the
web pages and the native Android app, Arabic-first and right-to-left, minimal. Manbitna is the
uncoloured book-and-arch icon; inside a school the icon takes the school's palette. A curated
catalog of eight two-colour palettes and two typefaces (Readex Pro, Rubik); schools pick, never
enter custom values. Fixed attendance colours paired with a shape and a word. Foundations,
components with states for both clients, brand assets." Founder decisions of 2026-11-30;
brand proposal page https://claude.ai/artifact/8oNGfJ154bxd61JokDDXdx; constitution v1.4.0.

## Clarifications

### Session 2026-11-30

- Q: Can several schools use the same palette, and what happens to schools when a palette is
  retired? → A: Palettes are shared configuration. Any number of schools may use the same
  palette, and nothing tracks which schools use which. Retiring a palette only stops offering it;
  schools that already chose it keep it. (Founder decision 2026-11-30.)

### Session 2026-12-09

- Q: Do schools pay for Manbitna? → A: No. Manbitna is a charity project (constitution 1.8.0);
  other independent schools are onboarded free, with no subscription, pricing or sales. Founder
  decision 2026-12-09.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Each school looks like itself (Priority: P1)

The director opens school settings, browses Manbitna's palettes and the two typefaces with a live
preview of the school's header, a button and a notice, and picks one palette and one typeface.
From then on every screen of that school, on the web and in the Android app, uses them: primary
buttons and the selected tab in the main colour, small highlights in the second colour, text in
the chosen typeface. A school without its own logo sees the Manbitna icon in its two colours
beside its name.

**Why this priority**: The founder's brand idea ("Manbitna is the uncoloured mark; every school
colours it in") and the promise that a second school keeps its own identity depend on it.

**Independent Test**: Give two fixture schools different palettes and typefaces; open the same
screens in both on web and Android and verify each shows only its own palette, typeface and icon
colours.

**Acceptance Scenarios**:

1. **Given** a school chooses the "Nour" palette and Rubik, **When** a guardian of that school
   opens the app, **Then** the primary button, selected tab, unread dot and header icon use the
   Nour colours and all text uses Rubik.
2. **Given** the settings screen, **When** the director looks for a way to type a colour or upload
   a font, **Then** there is none; only catalog palettes and typefaces can be chosen.
3. **Given** a school that has uploaded its logo, **When** its screens are shown, **Then** its
   logo replaces the coloured Manbitna icon in the header, and Manbitna appears only as a small
   footer endorsement.
4. **Given** a person signed in but not yet inside a school, or a platform operator, **When** they
   see Manbitna's own screens, **Then** the icon and actions are ink on white.

---

### User Story 2 - The same controls behave the same everywhere (Priority: P1)

A teacher learns to take the register on the Android app and later uses the web on the school's
computer. Buttons, text fields, lists, tabs, the attendance control, notices, dialogs and messages
look and behave the same in both, in Arabic, right to left, with the same words. Office staff
moving between their phone and their desk find their tools where they expect them.

**Why this priority**: Two client applications built by a team of two stay coherent only if they
share one system; teachers and families must not relearn the product per device.

**Independent Test**: For every component in the inventory, place the web and Android versions
side by side in both typefaces and verify the same anatomy, variants, states and wording.

**Acceptance Scenarios**:

1. **Given** the attendance control on Android and on the web, **When** a teacher marks a pupil
   absent, **Then** both show the same four marks, the same unmarked state, the same shape, word
   and colour for "غائب", and the same "mark remaining present" action.
2. **Given** an action that ends or revokes something, **When** it is confirmed on either client,
   **Then** the same dialog asks for a reason and cannot be confirmed without one.
3. **Given** an email, phone number or student ID inside Arabic text or a field, **When** it is
   shown or typed on either client, **Then** it reads left to right without breaking the
   surrounding Arabic.

---

### User Story 3 - Readable and usable for everyone (Priority: P1)

A grandfather with large text enabled on his phone, a colour-blind teacher, and a guardian who
uses a screen reader can all use the school's screens. Text keeps enough contrast, touch targets
are large, nothing relies on colour alone, and the screen reader speaks Arabic labels.

**Why this priority**: Families and staff at an independent school span every age and ability;
accessibility failures exclude real people and are expensive to fix later.

**Independent Test**: Run automated contrast and target-size checks on every component in both
themes, both typefaces and every catalog palette; review key screens at 200% text size and with a
screen reader in Arabic.

**Acceptance Scenarios**:

1. **Given** any catalog palette, **When** white text sits on its main colour, **Then** contrast
   is at least 4.5:1, in light and in dark mode.
2. **Given** a register shown in greyscale, **When** a teacher reads it, **Then** each pupil's
   status is still identifiable by its shape and word.
3. **Given** the device text size set to 200%, **When** the teacher home and the register are
   opened, **Then** no text is cut off and every action remains reachable.
4. **Given** a screen reader in Arabic, **When** a guardian moves through a notice, **Then** every
   control announces an Arabic label and its state (for example "تأكيد الاطّلاع، زر").

---

### User Story 4 - Dark mode that keeps the school's identity (Priority: P2)

A teacher whose phone is in dark mode opens the app at night. The school's colours remain
recognisable but are adapted so text and buttons stay readable on a dark background. Status
colours stay distinguishable. Each person can override the device setting.

**Why this priority**: Most Android phones offer dark mode and many people use it; an app that
ignores it feels broken, but the pilot can start in light mode.

**Independent Test**: Switch a device between light and dark with each catalog palette and verify
contrast thresholds and recognisability.

**Acceptance Scenarios**:

1. **Given** the Layl (night) palette, whose main colour is very dark, **When** dark mode is on,
   **Then** buttons use the palette's adapted dark-mode main colour and still meet contrast
   thresholds.
2. **Given** a person who chose light mode in their account, **When** their device is in dark
   mode, **Then** the app stays light.

---

### User Story 5 - Manbitna's own brand assets are ready to use (Priority: P2)

The founder needs logo files for the website, the Google Play listing, invitations and
presentations to other directors: Arabic and Latin lockups, the icon, the app launcher icon and
favicons, with simple rules for using them.

**Why this priority**: Required before the store listing and the first demo to another director, not for the
pilot's first day.

**Independent Test**: Use the asset set to build the store listing graphics and a one-page
letter; verify every needed size and colourway exists and follows the rules.

**Acceptance Scenarios**:

1. **Given** the Arabic lockup, **When** it is placed on a page, **Then** the icon sits to the
   right of مَنبِتنا, the vowel marks are present, and Latin text is never stacked under it.
2. **Given** the launcher icon, **When** the app is installed, **Then** it shows the uncoloured
   Manbitna icon whatever school the person belongs to.

---

### User Story 6 - Printed documents carry the school's identity (Priority: P3)

The finance officer prints a receipt and a month-end summary. They carry the school's name, logo
(or coloured icon), typeface and digit style, and remain clear when printed in black and white.

**Why this priority**: Receipts matter to families, but the founder rated printing low priority;
on-screen receipts come first.

**Independent Test**: Print a receipt for each fixture school on a black-and-white office printer
and check identity, digits and legibility.

**Acceptance Scenarios**:

1. **Given** a school using Arabic-Indic digits, **When** a receipt is printed, **Then** amounts,
   dates and the receipt number follow that setting and stay legible in greyscale.

---

### Edge Cases

- A school name is very long: it wraps to two lines beside the icon or logo and is never cut
  mid-word.
- A person's name contains Latin letters with accents (é, ç) or rare Arabic characters: both
  typefaces render them; if a glyph is missing, a fallback typeface shows it rather than an empty
  box.
- Arabic-Indic digits are typed into a code, phone or amount field: they are accepted and
  understood as the same numbers.
- A palette is retired from the catalog while schools still use it: those schools keep it until
  they choose another; it is no longer offered to anyone else, and no school ever falls back to
  unstyled screens.
- The icon is shown below 24 px: it is drawn in one colour (the main colour, or ink outside a
  school) so the page lines do not blur.
- A screen is printed from a browser in dark mode: printed output always uses the light theme.
- Directional icons (back, next, send) point the right way in right-to-left layouts; clocks,
  check marks and media icons are not mirrored.

## Requirements *(mandatory)*

### Functional Requirements

**Brand**

- **FR-001**: The Manbitna icon (open book with an arch between its pages) MUST keep its existing
  geometry. Outside any school it MUST appear in a single neutral colour (ink on light, white on
  dark); inside a school it MUST use the school's main colour for the book and second colour for
  the page lines.
- **FR-002**: The Arabic lockup (icon to the right of مَنبِتنا, with vowel marks) and the Latin
  lockup (icon to the left of Manbitna) MUST be separate; Arabic and Latin are never stacked in
  one lockup.
- **FR-003**: Logo usage rules MUST define clear space (half the icon's height), minimum sizes
  (lockup 96 px wide, icon 16 px; one colour below 24 px), and forbid other colours, gradients,
  outlines and effects.
- **FR-004**: The app launcher icon and website favicons MUST use the uncoloured icon, because one
  app serves every school.
- **FR-005**: When a school has uploaded its own logo, that logo MUST replace the coloured icon in
  the school's header; Manbitna then appears only as a small endorsement in the footer.

**Branding catalog**

- **FR-006**: The catalog MUST offer eight named two-colour palettes at launch (Sidr, Nour,
  Zaytoun, Rumman, Bahr, Layl, Teen, Khuzama, as shown on the brand proposal page). Each palette
  defines a main colour, a second colour, a darker shade of the second colour for small marks, and
  dark-mode equivalents of all three.
- **FR-007**: Every catalog palette MUST meet, in light and dark mode: main colour with white text
  at 4.5:1 or more; the second colour's mark shade at 3:1 or more against the background. A
  palette that fails cannot be added to the catalog.
- **FR-008**: The catalog MUST offer two typefaces, Readex Pro and Rubik. Each MUST render Arabic
  with vowel marks, Latin with French accents, and both Western and Arabic-Indic digits.
- **FR-009**: Schools MUST choose their palette and typeface only from the catalog, with a live
  preview; entering a custom colour or font MUST be impossible. Changes are recorded in the
  school's audit trail.
- **FR-010**: Catalog entries are shared configuration: any number of schools MAY use the same
  entry, and the system MUST NOT track or limit which schools use which. Only platform operators
  MAY add or retire entries. A retired entry is no longer offered, but schools that already chose
  it keep it. Entries are never deleted, so every id a school has stored stays valid.
- **FR-011**: Manbitna's own screens (website, sign-in before a school is chosen, operator
  console) MUST use one default typeface: Readex Pro until the founder chooses between Readex Pro
  and Rubik (decision deliberately deferred on 2026-11-30). The final logo files MUST be produced
  only after that choice is recorded in this spec.

**Foundations**

- **FR-012**: A fixed set of neutral colours (page, surface, raised surface, primary and secondary
  text, control boundary, divider, ink, focus ring and dimming layer, each with a dark equivalent)
  MUST be shared by all schools for text, surfaces and dividers.
- **FR-013**: Attendance statuses (present, absent, late, excused, unmarked) MUST use fixed
  colours that no palette can change, and each MUST always appear with its own shape and its
  Arabic word.
- **FR-014**: One type scale (display, title, heading, body, small, caption) MUST be applied the
  same way on both clients, with line heights that keep Arabic vowel marks clear of the line above
  (at least 1.6 for running text).
- **FR-015**: Spacing, corner radius (controls 6 px, sheets and panels 12 px, pills fully round),
  line weight (1 px) and elevation (flat; only a dimming layer behind dialogs and sheets) MUST be
  defined once and used by both clients. Shadows and gradients MUST NOT be used.
- **FR-016**: Layouts MUST be right-to-left by default, mirror directional icons, and adapt to
  phone, tablet and desktop widths; office screens are optimised for desktop on the web and for
  one-handed use in the app.
- **FR-017**: Transitions MUST be short (200 ms or less) and purposeful. Only loading indicators
  may loop. When the person has asked their device to reduce motion, transitions are instant and
  loading placeholders stay still.
- **FR-018**: Digit style and date display MUST follow the school's settings (feature 001) in all
  components, including inputs, tables and printed documents.
- **FR-019**: Light and dark mode MUST be supported; the app follows the device setting unless the
  person chooses otherwise in their account.

**Components**

- **FR-020**: Both clients MUST provide the same component inventory with the same anatomy,
  variants, states (default, pressed, focused, disabled, loading, error where relevant) and
  Arabic wording: buttons (primary, secondary, quiet, danger, and an ink button for screens
  outside a school), icon buttons, text fields, one-time code input, search, select, date picker,
  checkbox, radio, switch, segmented control, attendance control, tabs, bottom tab bar, side
  navigation, school header with context switcher, list rows, section headers, status chips, count
  badges, notices with acknowledgement, private message thread, banners, toasts, dialogs, bottom
  sheets, empty states, loading and offline indicators, data tables (desktop) and printable
  documents.
- **FR-021**: Email, phone, ID and code fields MUST read left to right inside right-to-left
  screens; numeric and code fields MUST accept Arabic-Indic digits.
- **FR-022**: The date picker MUST follow the school's calendar settings (weekend days, Gregorian,
  Hijri or both) and month-name style.
- **FR-023**: Search MUST find Arabic text with or without vowel marks and letter variants
  (constitution principle I).
- **FR-024**: The attendance control MUST let a teacher set each of the four marks with one tap,
  show unmarked pupils distinctly, and offer "mark remaining present"; it MUST be usable one-handed
  on a phone.
- **FR-025**: Any action that ends, revokes, reverses or corrects a record MUST use a dialog that
  requires a reason before it can be confirmed.
- **FR-026**: Screens that work offline (the register) MUST show whether data is saved on the
  phone only or has reached the school.
- **FR-027**: Every list or screen that can be empty MUST show an empty state with one line of
  explanation and, where possible, the next action.
- **FR-028**: Data tables on desktop MUST align numbers and use digits of equal width; on phones,
  the same data MUST be shown as lists.
- **FR-029**: Printable documents MUST use the school's identity and typeface, always print in the
  light theme, and stay legible in black and white.

**Accessibility**

- **FR-030**: Text MUST meet 4.5:1 contrast (3:1 for large text and for control boundaries and
  icons); focus MUST be visible; touch targets MUST be at least 44 px on the web and 48 dp on
  Android, except links inside a sentence (the WCAG 2.5.8 inline exception); no information may
  rely on colour alone.
- **FR-031**: All screens MUST remain usable with system text size up to 200% and MUST expose
  Arabic labels, roles and states to screen readers.

**Shared source and reference**

- **FR-032**: Colours, type, spacing and the other foundations MUST be defined once and used by
  both clients, so a change appears identically on the web and on Android.
- **FR-033**: A browsable reference MUST show every foundation and component with live examples in
  both typefaces, in light and dark mode, and with any catalog palette, and stay in step with what
  the clients use.
- **FR-035**: A web form with a required field left empty, or a field whose value cannot be read, MUST
  NOT be sent: the message appears under the field, in the page's language, and what was typed stays.
  A date typed as eight digits (day, month, year) is accepted, because phone number pads have no
  separator. Rules that need the school's data (a taken email, an overlap, a full group) stay with the
  server, which still checks everything.
- **FR-036**: Every date, time and moment a person reads on the web, Android and iPhone, in pages, notices,
  cards, exports for printing and emails, MUST be written with the school's month names, digits and calendar
  settings. An ISO date or a time zone identifier MUST NOT be shown. There are three forms: a record date
  (birth, since, period, due) is «3 ديسمبر 2026»; a session day is «الخميس 3 ديسمبر», with the year when it
  is not the school's current one; a moment is the session day followed by a 24-hour «14:30» in the school's
  time zone. The stored text of a notice in the product always keeps the
  year. A notice already sent stays as it was.
- **FR-037**: A time range MUST be isolated left to right so that the start reads first, with Western and with
  Arabic-Indic digits: U+2066, the start, U+200E, an en dash, U+200E, the end, U+2069.
- **FR-038**: On phones a date is chosen with the product's date picker, which reaches any year in a few steps,
  and a time with its time picker, in steps of five minutes. Neither is typed. A stored time between two steps
  stays selectable. On the web the date field shows and accepts «dd/mm/yyyy».
- **FR-039**: On phones the focused field, and the results of a search being typed, MUST stay visible above the
  keyboard.
- **FR-040**: A list row MUST keep the record's name and its status readable on a 375 pt wide phone and in a
  1280 px window: headers never overlap, dates and names may wrap to two lines, and on a phone row that has both
  a status and a labelled button they move under the text.
- **FR-041**: A person reads one word for a group, «مجموعة». «فوج» stays only as a search word.

### Key Entities

- **Palette**: a named entry in the branding catalog: Arabic and Latin name, main colour, second
  colour, second-colour mark shade, and their dark-mode equivalents; status (offered, retired).
- **Typeface**: a named entry in the catalog (Readex Pro, Rubik) with its weights and script
  coverage.
- **Foundation value**: a named colour, size, spacing, radius, duration or breakpoint shared by
  both clients.
- **Component**: a reusable control with its anatomy, variants, states, wording and usage rules,
  available on both clients.
- **Brand asset**: a logo, lockup, app icon or favicon file in a given colourway and size.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After a school changes its palette or typeface, a 30-screen audit across web and
  Android finds zero screens still showing the previous palette or typeface.
- **SC-002**: 100% of catalog palettes pass the contrast thresholds in both light and dark mode.
- **SC-003**: At least 90% of pilot teachers who learned the register on one client complete it
  on the other without help.
- **SC-004**: Automated checks of every component, in both themes, both typefaces and all
  palettes, report zero contrast, target-size or missing-label failures.
- **SC-005**: A 20-screen audit at 200% text size finds no clipped text or unreachable action.
- **SC-006**: Arabic-speaking school staff review every component in both typefaces and report
  no direction, mirroring, vowel-mark or truncation defects.
- **SC-007**: The brand asset set covers every size and colourway needed for the website, the
  Google Play listing, invitations and presentations, with no asset created ad hoc afterwards.
- **SC-008**: A receipt printed in black and white on an ordinary office printer is judged fully
  legible by the finance officer.

## Assumptions

- The eight launch palettes and the two typefaces are those on the brand proposal page; their
  names may be refined in Arabic without changing the colours.
- A school may change its palette or typeface at any time; there is no cost or approval step
  beyond the school's own role permissions (feature 001).
- No photography or illustration style is defined for the pilot; the only images are school
  logos and the Manbitna icon.
- Icons come from one simple line-icon set with an open licence, drawn on a common grid.
- Dark mode is part of the design system now, but the pilot may ship light-only screens first if
  a screen's dark version is not ready; no screen may ship broken in dark mode.
- The future iOS app will follow the same system.
- Final logo files wait for the decision in FR-011; until then working files use Readex Pro.

### Scroll indicators

- **FR-034**: All scrollable product and demo surfaces MUST hide visible scrollbars and scroll
  indicators while retaining scrolling by touch, wheel, trackpad and keyboard where supported.
  Content and actions remain reachable at narrow widths and enlarged text.

## Amendment (2026-12-30): Switch, row, sheet footer, and loading rules

Approved in [mockups](../../design/mockups/062-mobile-screen-fixes/) (iOS and Android parity):

- **`MbSwitch`**: four distinct token states: ON enabled (`main` / `onMain`), ON disabled (`main` at 50% / `onMain`), OFF enabled (`lineStrong` / `raised`), OFF disabled (`sunken` with 1px `lineStrong` border / `surface`). When `showsLabel` is false, the tap target keeps at least 48pt width on iPhone.
- **`MbListRow`**: when `below` is present, the top row holds `(leading, primary + secondary, trailing)` and `below` spans the full row width underneath. On iPhone, `trailingIsAction` must not add a second `s4` gap before `trailing`. Only attach tap/clickable gestures and `.isButton` traits when a row is selecting or has an `onOpen` handler.
- **`MbSegmented` (Android)**: allow up to two lines, stack vertically at accessibility text sizes (`fontScale >= 1.3`), and use `surface` for unselected segments.
- **Sheet and dialog footers**: `MbDialog`, `MbFilterFooter`, `MbColumnsPicker`, `MbNotice`, and print-naming sheets use `MbButtonRow` / `MbSheetButtons` so actions share one equal row (Cancel beside primary) and stack only at accessibility text sizes.
- **Inline loading**: forms and action buttons show loading inside the tapped button instead of inserting a separate spinner row that shifts layout or freezes unrelated controls.
- **`MbRecordPage` (Android)**: wrap the scroll container in `MbNoStretch` and fall back to a sensible bar height before first collapse measurement.
