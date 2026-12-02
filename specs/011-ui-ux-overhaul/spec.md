# Feature Specification: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Feature Branch**: `011-ui-ux-overhaul`

**Created**: 2026-12-02

**Status**: Draft

**Input**: User description: "Completely revamp the UI/UX design across the Manbitna web product and demo school based on the 67-screen browser audit: fix local Safari/WebKit demo entry and Arabic-first entrance defaults, converge all screens onto the 009 design system, replace unstructured flex rows with true desktop data tables that fall back to phone lists, align forms/checkboxes/chevrons/headers, split concurrent weekly timetable slots, declutter the app shell, and surface real actionable items on role homes."

## Relation to other features

- **009 (design system and brand)** defines the shared foundations, palettes, typefaces, flat surface rules and component inventory. This feature brings every shipped web screen (001 to 005 and 010) into full compliance with 009 and adds the responsive workspace layout and rich data-table capabilities needed by real multi-column school directories and queues.
- **010 (demo school)** defines the public entrance, per-visitor copy and demo bar. This feature makes the entrance Arabic-first regardless of browser locale, anchors it with the brand lockup and aligned role rows, ensures local plain-HTTP visits work in Safari/WebKit as well as Chromium, and keeps the demo bar compact.
- **001 to 005** keep all existing access boundaries, tenant isolation, append-only history and API contracts unchanged.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Enter the demo in any browser, in Arabic first, into a calm shell (Priority: P1)

A prospective school director on a Mac (Safari), an Android phone or a Windows laptop opens the demo address. Even if their operating system is set to English or French, the entrance opens in Arabic right to left first, anchored by the Manbitna mark, with a clear warning banner, language pills, and seven aligned persona rows whose chevrons all sit on one vertical line and point forward in the reading direction. Picking a role signs into their private copy in one click without redirect loops. Inside the school on a desktop screen, the school identity and context switcher sit cleanly at the top of the side navigation rather than adding a second full-width header bar across the workspace, and the demo bar stays compact above the page header.

**Why this priority**: If Safari/WebKit visitors cannot enter the local demo, or if the first two screens look misaligned and stacked with three competing top bars, prospective schools lose trust immediately.

**Independent Test**: Open the demo in both Chromium and WebKit with an English default browser locale; verify Arabic RTL renders first, chevrons share one inline-end edge and point forward in both RTL and LTR, clicking a persona enters the school in one step, and the desktop shell shows a single compact school header in the navigation column.

**Acceptance Scenarios**:

1. **Given** a browser sending `Accept-Language: en-US` with no `lang` parameter, **When** the visitor opens `/`, **Then** the entrance renders in Arabic (`lang="ar"`, `dir="rtl"`) with the Manbitna mark and seven aligned persona rows.
2. **Given** Safari or another WebKit browser opening the local demo over plain HTTP (`localhost`), **When** the visitor selects any persona, **Then** their copy opens on that role's home without redirecting back to `/`.
3. **Given** any signed-in screen on a desktop viewport (`600 px` and wider), **When** the page renders, **Then** the school header and context switcher appear at the top of the side navigation column rather than spanning a duplicate full-width bar above the page header, and switching language to French or English displays Latin persona names in the header.
4. **Given** any list row or entrance persona row with a directional chevron, **When** viewed in Arabic RTL or French/English LTR, **Then** the chevron points forward in the reading direction (left in RTL, right in LTR) and aligns on one edge.

---

### User Story 2 - Scan directories and operational queues in true data tables (Priority: P1)

The director and administrator open Students, Guardians, Staff, Groups, Group Rosters, Today's Sessions, Cover Desk, Outstanding Registers, Absent Pupils and People on a desktop computer. Instead of five-line stacked text blocks flushed to the right with a wide empty void on the left, each dataset renders as a structured multi-column table with a sticky header, aligned columns, status chips with shape and word, and compact row actions. On a phone below `600 px`, the same data adapts cleanly into scannable stacked rows without horizontal scrolling or duplicate interactive controls.

**Why this priority**: Office work in a school is fundamentally tabular: comparing IDs, capacities, verification states, dates, rooms and teachers across dozens of records requires aligned columns.

**Independent Test**: Open each directory and operational queue at `1280 px` desktop width and `390 px` phone width; verify multi-column tables with column headers on desktop, stacked list presentation with zero horizontal overflow on phones, single-list roster presentation on group pages, and localized Arabic event labels on the audit trail.

**Acceptance Scenarios**:

1. **Given** a desktop viewport (`>= 600 px`), **When** an office user opens Students, Guardians, Staff, Groups, Today/Sessions, Cover Desk, Outstanding Registers, Absent Pupils, Release Queue or Teacher Registers, **Then** records appear in aligned columns under clear Arabic column headings with no wide empty horizontal void.
2. **Given** a group's detail page, **When** an office user views the active roster, **Then** each enrolled student appears once in a structured roster table with transfer and end-enrolment actions, and historical ended memberships appear separately only when present or requested.
3. **Given** the People administration page, **When** the director views the school's people, **Then** rows present name, email, active memberships/invitations and actions cleanly without rendering an open full-width email form on rows that already have an email address.
4. **Given** the Audit Trail in Arabic, **When** the director reviews recorded events, **Then** event names and timestamps are shown in localized Arabic wording and school-formatted dates rather than raw system identifiers, and empty optional cells display a consistent placeholder.
5. **Given** a phone viewport (`< 600 px`), **When** any of those screens is opened, **Then** rows stack legibly with touch targets of at least `44 px` and zero horizontal page overflow.

---

### User Story 3 - Use consistent, properly styled controls in Attendance and School Inbox (Priority: P1)

A teacher takes attendance on her phone and desktop, reports an absence, and reads or composes school notices; an administrator configures inbox routing and cover decisions. Every button, tab bar, text field, select dropdown, checkbox and attendance segment uses the school's shared component vocabulary and visual hierarchy: secondary and quiet actions look distinct from the single primary call to action, inbox views switch via a proper tab bar with a clear "New notice" action, every status badge pairs its colour with its shape and word, and the teacher's sticky "Submit register" bar clears the phone's bottom navigation bar completely.

**Why this priority**: Broken button variants (rendering every secondary link as a solid primary button), raw unstyled browser inputs, and a hidden submit button on mobile registers directly block daily teaching and communication tasks.

**Independent Test**: Open School Inbox, Inbox Settings, Teacher Register (desktop and phone), Absence forms and Cover Options; verify zero raw unstyled form controls, distinct primary vs secondary/quiet buttons, tab navigation with active indicator on Inbox, shape+word attendance controls, and full visibility and tap reachability of "Submit register" above the mobile bottom bar.

**Acceptance Scenarios**:

1. **Given** the School Inbox on any role, **When** the person views the inbox navigation, **Then** views (`Received`, `Sent`, `Drafts`, `Private threads`, `Archive`, `Settings`, `Alert preferences`) render as a tab bar marking the active view, and authors see a direct "New notice" primary action.
2. **Given** a teacher opening a session register on a phone (`390 x 844`), **When** she scrolls through the pupil list, **Then** each pupil row shows the four attendance marks with both their shape icon and Arabic word, and the sticky submit bar sits visibly above the bottom tab bar so "Submit register" is always tappable.
3. **Given** Inbox Settings, Guardian child filter, Cover Desk, Outstanding Registers or Absence forms, **When** rendered in light or dark mode, **Then** every select, date input, text field and checkbox uses the design system's styled field and choice components rather than raw browser controls.

---

### User Story 4 - Read and fill forms and filter bars with balanced proportions (Priority: P2)

An administrator enrols a new student, filters the student or staff directory, imports a sample roster, or updates school settings. Filter bars arrange search, dropdowns, dates and the apply button horizontally on desktop instead of stacking four `1,136 px`-wide full-bleed bars. Data-entry forms keep a comfortable reading measure so labels and inputs do not stretch edge-to-edge across wide monitors, checkboxes sit immediately beside their labels rather than `1,100 px` across the page, student enrolment opens the first guardian section by default while keeping guardians 2 and 3 neatly expandable unless filled, and student record headers align cleanly along a single start margin.

**Why this priority**: Proper measure, start-aligned checkboxes and compact horizontal filter bars eliminate visual fatigue and make data entry fast and accurate on desktop and mobile alike.

**Independent Test**: Open Student Enrolment, Student Record, School Settings, Student Import and directory filter pages on desktop and phone; verify checkboxes sit adjacent to their labels, filter controls sit on one compact row on desktop, forms share a consistent measure without width cliffs, and Guardian 2/3 sections expand cleanly on demand or when populated.

**Acceptance Scenarios**:

1. **Given** any checkbox in School Settings, Student Enrolment, Groups or Inbox, **When** rendered on a wide desktop screen, **Then** the checkbox box sits directly at the inline-start edge next to its label text, with the whole row remaining clickable.
2. **Given** a multi-field filter form (Students, Staff, Groups, Audit Trail, Cover Desk, Outstanding Registers), **When** viewed on desktop (`>= 600 px`), **Then** filter controls align on a compact horizontal toolbar row with consistent `44 px` control height and spacing.
3. **Given** the Student Enrolment page with empty guardian 2 and guardian 3 fields, **When** opened initially, **Then** Guardian 1 is open and Guardians 2 and 3 are collapsed disclosures that open on click (and remain open automatically whenever they contain values or validation errors).
4. **Given** a Student Record page, **When** viewed in RTL or LTR, **Then** the student name, metadata chips, action buttons and tabs share one aligned inline-start margin without double gutter indentation.

---

### User Story 5 - See all concurrent classes on the weekly timetable without overlap (Priority: P2)

The director opens the weekly timetable editor or a week schedule where two or more groups meet at the same time (for example, `First A` and `First B` both at `08:00-09:00`). Instead of one block painting on top of the other and hiding half the school's classes, concurrent slots within the same day split the day column side by side so every class is visible and selectable. Duplicate page titles are removed, time ranges stay on one line, and top-level navigation pages show no spurious back button.

**Why this priority**: A school timetable normally runs several classes in parallel every period; hiding concurrent classes makes the school-wide timetable unreadable.

**Independent Test**: Open a school timetable containing parallel classes at `08:00-09:00` and `09:15-10:15`; verify both parallel classes render side by side within the day column with distinct non-overlapping bounding boxes, and verify top-level sidebar destinations show no back arrow.

**Acceptance Scenarios**:

1. **Given** two or more timetable slots or sessions overlapping in time on the same day, **When** the week grid renders, **Then** overlapping blocks divide the day column horizontally without covering one another, and every slot title remains readable and clickable.
2. **Given** the timetable editor on desktop with JavaScript active, **When** the interactive week grid is ready, **Then** only one page heading appears and the fallback day-list does not duplicate the grid on screen.
3. **Given** a top-level destination reached directly from the side navigation or bottom tab bar (such as Inbox, Students, Staff, Groups, Timetables or Calendar), **When** rendered, **Then** its page header does not display a redundant back arrow, whereas drill-down child pages retain their back arrow.

---

### User Story 6 - Act immediately from role homes and sub-navigation without false empty states (Priority: P2)

Each persona lands on a home page tailored to their daily decisions:
- The **Director** and **Administrator** see accurate counts and direct links for missing registers over the rolling 7-day window (matching the Outstanding Registers page), uncovered sessions, recent school notices, today's sessions and the enrolment queue, without duplicate empty finance placeholders, and can switch between daily office queues (`Today`, `Sessions`, `Cover desk`, `Outstanding registers`, `Absent pupils`, `Staff absences`, `Release`) via a shared tab bar.
- The **Teacher** sees tappable register rows that open each session's attendance register directly in one tap, alongside quick links to her registers and absence reporting.
- The **Guardian** sees her children alongside their upcoming classes and recent school notices.
- The **Student** sees his profile with dates formatted according to the school's date preference, his classes and notices.

**Why this priority**: Home screens are the entry point of every role; false "nothing missing" messages when 6 registers are overdue, or unclickable text where a teacher expects to tap into a register, undermine daily operations.

**Independent Test**: Enter the demo as Director, Teacher, Guardian and Student; verify Director Home matches Outstanding Registers count and shows recent notices, Teacher Home register items click directly into the session register, Office Today tabs navigate across daily attendance/cover queues while keeping `Today` highlighted in the sidebar, and Student Home formats all dates consistently.

**Acceptance Scenarios**:

1. **Given** overdue registers exist within the school's active lookback window, **When** the director or administrator opens their home screen, **Then** the missing-registers section displays the non-zero count and opens the Outstanding Registers queue rather than showing "No missing registers".
2. **Given** a teacher with sessions due for attendance, **When** she opens Teacher Home on a phone or desktop, **Then** each due register is a clickable link opening that session's register directly in one tap.
3. **Given** a director or administrator viewing Today, Cover Desk, Outstanding Registers, Staff Absences, Absent Pupils or Release, **When** switching among those daily operations, **Then** a shared office-operations tab bar links them directly and the `Today` navigation item remains marked current.
4. **Given** a student or guardian viewing their home screen, **When** profile facts, classes or notices are shown, **Then** all dates follow the school's configured date format and no typographic em-dash characters (`—`) appear in generated UI strings.

---

### Edge Cases

- **200% text zoom and narrow `320 px` phones**: Horizontal filter bars wrap cleanly onto multiple lines; responsive tables stack cells vertically with visible field labels and zero horizontal overflow; sticky register submit bars remain above the `56 px` bottom tab bar plus safe-area inset.
- **Three or more simultaneous classes in one period**: When 3+ groups run concurrently on a school-wide week grid, slots share equal fractional inline slices (up to 4 columns per cluster, falling back to stacked badges/scroll at narrow widths) without zero-width clipping.
- **Validation error inside collapsed Guardian 2 or 3**: If an administrator enters partial invalid data in Guardian 2 or 3 and submits without JavaScript, the server renders that guardian disclosure `open` so the field error is immediately visible.
- **Production HTTPS vs local HTTP cookies**: Production, staging and web-demo Workers over HTTPS continue to issue strict `__Host-mb_session; Secure; HttpOnly; SameSite=Lax` cookies unchanged; cookie adaptation applies exclusively to local plain-HTTP loopback development/demo requests from WebKit browsers that reject `Secure` over `http://localhost`.
- **Dark mode & all 8 catalog palettes**: Every updated table header, chip, tab bar, disclosure and sticky bar uses only `--mb-*` semantic tokens (no colour literals, shadows or gradients), preserving WCAG AA contrast in both light and dark themes across all eight school palettes.

## Requirements *(mandatory)*

### Functional Requirements

**Demo Entrance, Browser Compatibility & App Shell**

- **FR-001**: The demo entrance (`GET /` in demo builds) MUST default to Arabic (`ar`, `dir="rtl"`) whenever no explicit `lang` query/form choice is supplied, regardless of the browser's `Accept-Language` header, while keeping explicit language switches (`?lang=ar|fr|en`) working and Carrying the chosen language into the visitor's persona preference.
- **FR-002**: Local plain-HTTP loopback runs (`localhost` and `127.0.0.1` in local dev/Docker demo) MUST allow WebKit/Safari browsers to store and send the demo visit and session cookies without altering the strict `__Host-` + `Secure` cookie contract on HTTPS or Chromium requests.
- **FR-003**: The demo entrance MUST display the Manbitna mark above the heading, stretch persona forms to full row width so all trailing chevrons align on one inline-end axis, and link or cleanly format the "Things to try" preview.
- **FR-004**: Directional row chevrons in list rows and persona rows MUST point forward in the active reading direction (left in RTL, right in LTR), and warning banners MUST use the alert-triangle icon rather than a clock icon.
- **FR-005**: On viewports `600 px` and wider, the signed-in app shell MUST place the single school header and context-switcher trigger at the top of the side-navigation column rather than spanning a duplicate full-width bar above the page header; on viewports below `600 px`, the school header MUST remain at the top of the page flow above the sticky page header.
- **FR-006**: When a signed-in user views the school in French or English (`ltr`), person display names in the school header and context switcher MUST prefer the Latin spelling when present, falling back to Arabic.
- **FR-007**: The demo bar MUST render its controls with uniform height, spacing and styled compact buttons on a single primary row on desktop (with "Things to try" opening as an anchored popover/disclosure without forcing a permanent tall double band).

**Design System Convergence (004 Attendance & 005 Inbox)**

- **FR-008**: Every button and link-button across all templates MUST use the 009 `data-variant` (`primary`, `secondary`, `quiet`, `danger`, `ink`) and `data-size` attributes rather than undefined legacy classes (`btn-ghost`, `btn-secondary`, `btn-primary`, `btn-danger`), and every CSS custom property referenced in `static/css/` MUST be defined in `tokens.css`.
- **FR-009**: Every form input, select dropdown, date input, textarea and checkbox across Inbox and Attendance templates (`inbox/settings`, `inbox/list`, `inbox/compose`, `inbox/threads`, `attendance/office/*`, `attendance/teacher/*`) MUST use 009 styled field and choice structures with associated visible labels.
- **FR-010**: School Inbox views (`Received`, `Sent`, `Drafts`, `Private threads`, `Archive`, `Settings`, `Alert preferences`) MUST use the 009 Tabs component (`nav::tabs`) marking the current view with `aria-selected="true"`, and users permitted to compose notices MUST have a visible primary "New notice" action on the Inbox header/toolbar.
- **FR-011**: The Teacher Attendance Register MUST display each pupil's four attendance options with both status shape icon and Arabic status word (009 FR-013, FR-024), avoid duplicate status text in the header metadata, and position its sticky submit bar above the `56 px` mobile bottom navigation bar on viewports below `600 px`.

**Tabular Workspaces & Responsive Lists**

- **FR-012**: Structured multi-attribute collections on desktop (`>= 600 px`) MUST render as aligned multi-column tables with sticky column headers and `tabular-nums` numeric alignment, adapting cleanly below `600 px` into stacked list rows with zero horizontal page overflow. This applies to: Students Directory, Guardians Directory, Staff Directory, Groups Directory, Group Detail Roster, Today's Sessions, Sessions List, Session Changes, Timetable Publications, Cover Desk, Outstanding Registers, Absent Pupils, Attendance Release Queue, Teacher Registers and Teacher Groups.
- **FR-013**: The Group Detail page MUST present active enrolled students in a single unified roster table with transfer and end-membership actions rather than listing every active student twice on the same screen; ended/historical memberships MUST appear in a separate collapsed or secondary section only when historical rows exist.
- **FR-014**: The People administration list MUST align person identity, email, memberships/roles, invitations and actions cleanly on desktop, showing the inline "add email" form only when a person lacks an email address (`needs_email`) and organising the "Add person" and "Send invitation" forms in structured bounded sections/disclosures.
- **FR-015**: The Audit Trail table MUST render localized human-readable labels for every recorded event code in the active language, format timestamps according to the school's timezone and digit preferences, and display an explicit placeholder (`–`) for empty optional cells.

**Forms, Checkboxes, Filter Bars & Typography**

- **FR-016**: Checkboxes (`.check`) MUST place the `20 x 20 px` control at the inline-start edge directly beside its label (matching radio buttons) with a `>= 44 px` tall row target, rather than splitting the label and box to opposite edges of wide containers.
- **FR-017**: Multi-control search and filter forms MUST use a responsive horizontal filter-bar layout on desktop (`>= 600 px`) with aligned baselines and `44 px` control heights, wrapping cleanly on narrow screens.
- **FR-018**: Single-column data-entry forms and settings sections MUST share a consistent reading measure (`<= 44rem`) so pages such as Student Enrolment and School Settings do not exhibit jarring width cliffs between sections.
- **FR-019**: On Student Enrolment, Guardian 1 MUST render open by default while Guardians 2 and 3 render inside expandable disclosures that open automatically whenever any field inside them has a value or validation error; on Student Record, header blocks MUST not double-apply inline page gutters.

**Timetable Grid, Navigation & Role Homes**

- **FR-020**: When two or more blocks in the Week Grid (`ui::week_grid`) overlap in time on the same weekday, the server-side placement MUST assign non-overlapping horizontal column fractions (`col` / `cols`) rendered via CSP-safe CSS classes (no inline `style` attributes) so concurrent classes sit side by side and remain individually readable and clickable.
- **FR-021**: Top-level pages opened directly from the primary navigation (`Inbox`, `Today`, `Students`, `Staff`, `Groups`, `Timetables`, `Calendar`, `My Schedule`, `My Groups`, `My Record`) MUST NOT display a redundant back arrow in their page header; child/detail pages MUST keep their back arrow.
- **FR-022**: Office daily-operations screens (`Today`, `Sessions`, `Cover desk`, `Outstanding registers`, `Absent pupils`, `Staff absences`, `Release`) MUST share a sub-navigation tab bar and highlight the `Today` sidebar item (`nav.rs` `owns`/`also`), and Teacher `My Schedule` (`nav.rs`) MUST own Teacher Registers and Absences routes while providing direct links to them.
- **FR-023**: Role Home screens MUST reflect live operational state accurately:
  - Office homes MUST count missing registers across the same rolling lookback window as Outstanding Registers, surface recent school notices when present, and avoid duplicate empty tuition sections when the director already sees Tuition;
  - Teacher Home MUST render due registers as clickable links straight to each session's register;
  - Guardian Home MUST surface recent notices alongside linked children;
  - Student Home MUST format birth and enrolment dates using `SchoolFormat::date`.
- **FR-024**: All generated UI strings and templates MUST eliminate typographic em-dashes (`U+2014`), keep inline code and technical identifiers bidi-isolated (`dir="ltr"`), keep avatar initials vertically balanced (`line-height >= 1.2`), and stay within the 009 performance budgets (`<= 25 KB` gzipped product CSS, `<= 30 KB` gzipped page JS, zero stylelint or CSP errors).

### Key Entities

- **Responsive Data Table**: A semantic tabular view (`<table>` with `<thead>`/`<tbody>`) that aligns multi-column school records on viewports `>= 600 px` and adapts via CSS/component structure to labelled stacked rows below `600 px` without duplicating form IDs or interactive controls.
- **Week Grid Overlap Cluster**: A group of `GridSlot` items on the same weekday whose `[start_minute, end_minute)` intervals intersect, assigned 0-based `lane` and `lanes` (`1..=4`) indices mapped to CSP-safe width/offset classes.
- **Daily Operations Tab Group**: The cohesive sub-navigation set linking daily office attendance, session changes and cover workflows under the `Today` navigation area.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Visitors using both Chromium and WebKit on `http://localhost` enter any of the 7 demo roles in 1 click with 0 redirect loops, and `GET /` with an English `Accept-Language` header renders Arabic RTL (`lang="ar"`, `dir="rtl"`).
- **SC-002**: 100% of audited desktop directories and queues (15 screens across 001–005) render multi-column aligned tables at `1280 px` width and pass zero-horizontal-overflow checks (`scrollWidth <= clientWidth`) at `390 px` and `320 px` phone widths.
- **SC-003**: Zero templates in `crates/app/templates/` reference undefined `.btn-*` or `.input` classes, zero CSS files reference undefined `--mb-*` custom properties, and `npx stylelint "static/css/**/*.css"` reports 0 errors.
- **SC-004**: On a `390 x 844` mobile viewport, the Teacher Register's sticky "Submit register" button has a visible bounding box strictly above the `56 px` bottom tab bar (`submitBottom <= bottomBarTop`) and every attendance option displays both a shape icon and its Arabic word.
- **SC-005**: On any school timetable with parallel classes (such as `First A` and `First B` at `08:00–09:00`), 100% of concurrent slots on the desktop week grid have non-overlapping horizontal bounding boxes and non-zero clickable area without CSP violations.
- **SC-006**: Automated accessibility checks (`axe-core` WCAG 2.2 AA) pass with 0 violations across Entrance, Role Homes, Students, Groups, Timetable, Inbox and Teacher Register in Arabic RTL.
- **SC-007**: Product asset budgets remain strictly within constitutional limits (`tokens budget` passes: product CSS `<= 25.0 KB` gzip, page JS `<= 30.0 KB` gzip).
- **SC-008**: Zero typographic em-dash characters (`U+2014`) appear in rendered HTML across all audited screens, and Audit Trail events in Arabic display 0 raw dotted English event codes.

## Assumptions

- Existing database schemas, RLS policies, SQL functions and JSON API contracts for Android remain unchanged; all improvements are web presentation, view-model assembly, Fluent localization keys, CSS tokens/components and local devserver HTTP cookie bridging.
- Top-level role navigation items in `nav.rs` keep their established role boundaries (for example, the teacher's 5 bottom-bar destinations), while `also` path ownership and in-page `nav::tabs` connect child/sibling workflows (`registers`, `absences`, `cover`, `outstanding`).
- Capping concurrent week-grid lane splitting at 4 visual lanes per day (wrapping/stacking beyond 4) covers all realistic school timetable parallelisms while keeping static CSS tiny under the 25 KB gzip budget.
