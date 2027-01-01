# Feature Specification: Unified weekly timetable and overview

**Feature Branch**: `067-timetable-weekly-overview`

**Created**: 2027-01-01

**Status**: Draft

**Input**: User description: "We recently overhauled the timetables screen on web with a zoomed view on today or another selected day, but we lost the overview of the whole week. We need to get that back in a way that still allows both focusing/zooming on a day and keeping the overview of the week. Use the compact segmented week selector style on every timetable view without the long week name sentence. Adopt the same timetable view and editing flow on all screens that show a timetable, including group timetable, regular timetable, teacher timetable, room timetable, and drafts."

**Approved screens**: [mockup](../../design/mockups/067-timetable-weekly-overview/index.html) and [notes](../../design/mockups/067-timetable-weekly-overview/NOTES.md) (founder, round 2, 2027-01-01).

Words used below:

- **Office**: the director and administrators of the school.
- **Whole-week overview**: the default calendar layout where all seven days of the week share equal width.
- **Day focus**: the zoomed calendar layout where one chosen day opens wide enough to read every concurrent lesson side by side while the other six days remain beside it as narrow preview strips.
- **Cluster card**: a compact stacked card inside the whole-week overview that stands for three or more overlapping lessons in the same time span of a day.
- **Cluster window**: a centered dialog on desktop (or bottom sheet on narrow screens and phones) that lists every lesson inside a cluster card.
- **Compact week selector**: the three-part segmented bar holding «الأسبوع السابق», «هذا الأسبوع», and «الأسبوع التالي», without a long date-range sentence beside it.
- **Subject timetable**: the timetable opened from one group, one teacher, one room, or one student.
- **Regular timetable**: the recurring weekly schedule of the school shown under «النسخ والمسوّدات».
- **Prepared draft**: a private copy of the timetable being prepared for Ramadan, exams, or a new term before publication.

## The problem

After feature 066, the office week view forces one day wide whenever any time slot holds three or more concurrent lessons, collapsing the other six days into narrow strips. Staff lost the ability to scan the full week at once.

The product also presents timetables inconsistently across screens. Editing works on the office week and prepared drafts, while group, teacher, room, regular, and family timetables use separate read-only or table layouts. Finally, the week navigation bar mixes arrow buttons with a long bilingual Gregorian and Hijri date sentence that repeats what the day headers already show.

## Clarifications

### Session 2027-01-01 (mockup rounds 1 and 2, founder)

- **Default calendar mode**: The whole-week overview opens first on every timetable screen so staff see all seven days immediately. Day focus stays one tap away via the toolbar switch or any day header.
- **Cluster card click action**: Clicking a cluster card opens a centered modal (bottom sheet on narrow screens) listing every lesson in that slot. Each row opens the standard lesson action menu directly, and a dedicated button zooms that day.
- **Week selector bar**: Remove the long Gregorian and Hijri week-range sentence beside the segmented week bar. Rely on short dates inside each day header, and show a small month and year tag only when viewing a week other than the current week.
- **Group timetable version selector** (round 1 decision): When a draft exists alongside the current schedule, the version picker («الجدول الحالي» / «مسوّدة رمضان») sits inside the toolbar dropdown slot where the global timetable displays its group, teacher, and room picker. It does not appear as pills above the panel.
- **Regular timetable edits**: Edits made on the regular timetable save directly as recurring weekly changes («كل أسبوع») without asking «هذه المرة فقط». Past lessons and registers stay untouched through effective-dated history.
- **Read-only role views**: Teachers, guardians, and students see the exact same proportional scale calendar and compact week selector in read-only mode. Teachers retain their action to add an extra session from the header.
- **Mobile layout**: Android and iPhone apps keep the single-day lesson list for readability and adopt the compact segmented week selector and seven-day strip with lesson counts.

Round 2 of the mockup review was approved with zero annotations. No open clarification markers remain.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the whole week at a glance and focus on any day (Priority: P1)

Nabila, the director, opens «الجدول» on a busy Friday where five groups meet from 14:00 to 16:00 and four meet from 18:00 to 19:30. All seven days appear side by side at equal width. Single and paired lessons appear as readable cards. The five concurrent Friday afternoon lessons appear as one cluster card showing the count («5 حصص»), the time range, the first two group names, «+3 أخرى», and small status dots if any lesson inside is modified, cancelled, or extra. She clicks the cluster card to open a centered list of all five lessons, edits one right away, or clicks «تكبير يوم الجمعة» to zoom Friday wide with all five lessons side by side and the other six days beside it as narrow preview strips. She can also switch between «الأسبوع» and «تركيز يوم» from the toolbar or click any day header to zoom in and back out.

**Why this priority**: Restoring the whole-week overview while preserving on-demand day zoom is the core problem the founder reported.

**Independent Test**: Open the office weekly timetable in the demo school on a week with at least three concurrent lessons. Verify all seven days share equal width, the busy slot shows a cluster card, clicking it opens all lessons with direct editing and a zoom button, and toggling «تركيز يوم» or clicking a day header zooms that day and returns to the full week.

**Acceptance Scenarios**:

1. **Given** a school week where one slot has three or more concurrent lessons, **When** an office member opens «الجدول», **Then** all seven days appear at equal width in the whole-week overview and the crowded slot renders as a cluster card.
2. **Given** a cluster card holding five lessons including one modified and one extra lesson, **When** the office member views it, **Then** the card shows the count, time range, first group names, remaining count, and dots signalling changed states without clipping text.
3. **Given** the same cluster card, **When** the office member clicks it, **Then** a centered cluster window lists every lesson with its group, time, teacher, room, and state label, each selectable to open the lesson action menu, plus a button to zoom that day.
4. **Given** the whole-week overview, **When** the office member clicks «تركيز يوم» or any day header, **Then** that day opens wide showing overlapping lessons side by side while the other six days remain visible as narrow preview strips showing day, date, lesson count, and proportional bars.
5. **Given** day focus is active, **When** the office member clicks «الأسبوع» or the currently zoomed day header, **Then** the calendar returns to the equal-width whole-week overview.
6. **Given** a school week where no slot exceeds two concurrent lessons (or a filtered single teacher), **When** the office member opens the whole-week overview, **Then** every lesson displays directly as a card with zero cluster cards.

---

### User Story 2 - Step between weeks with a compact week selector (Priority: P1)

Nabila steps forward to next week to inspect an upcoming change. Every dated timetable screen displays the compact three-part segmented selector («الأسبوع السابق», «هذا الأسبوع», «الأسبوع التالي») at the end of the toolbar, without any long date-range sentence beside it. When she is on the current week, «هذا الأسبوع» carries the school tint. When she moves to next week, the tint clears so «هذا الأسبوع» acts as a one-click jump back, the day header dates update, and a small month and year tag appears beside the view toggle.

**Why this priority**: The compact week selector saves horizontal space and removes visual clutter across every timetable page, matching the pattern the founder approved on the group timetable.

**Independent Test**: Open the office week, a group timetable, a teacher timetable, and the guardian timetable. Verify each uses the compact segmented week selector with no long Gregorian/Hijri sentence, correct directional arrows for RTL reading order, active tint only on the current week, and a compact month and year tag when leaving the current week.

**Acceptance Scenarios**:

1. **Given** the viewer is on the current week, **When** any dated timetable opens, **Then** the toolbar shows «الأسبوع السابق», «هذا الأسبوع» (tinted in the school colour), and «الأسبوع التالي» with arrows pointing right for previous and left for next in Arabic RTL, and no long date-range sentence.
2. **Given** the viewer steps forward or backward to another week, **When** the page updates, **Then** the day headers show the new short dates, «هذا الأسبوع» drops its active tint, and a compact month and year tag appears.
3. **Given** the viewer is on a different week, **When** they click «هذا الأسبوع», **Then** the calendar returns immediately to the week containing today.

---

### User Story 3 - View and edit group, teacher, and room timetables in the same calendar (Priority: P1)

Nabila opens the page for group الأولى أ and switches to its «الجدول» tab. She sees the exact same proportional calendar and compact week selector as the main office week. Because a Ramadan draft exists, a dropdown in the toolbar lets her switch between «الجدول الحالي» and «مسوّدة رمضان», sitting in the same spot as the subject picker on the global table. She taps a lesson and gets the same four choices from 066 (move time, change teacher, change room, cancel) plus the link to the lesson page and register. She performs the same flow on teacher أمينة بن علي's timetable (where unavailable hours are diagonally hatched) and on room قاعة 1's timetable. When she clicks «إضافة حصة» from any of those pages, the form pre-fills the group, teacher, or room she is viewing.

**Why this priority**: Unifying view and edit behavior across every office timetable removes the need to jump back to the global week to make a change.

**Independent Test**: Open one group timetable (with a draft present), one teacher timetable, and one room timetable as director. Verify all three render the unified calendar, the group page places the version picker in the toolbar dropdown, teacher unavailable hours are shaded, and clicking a lesson opens the 066 edit flow and persists changes.

**Acceptance Scenarios**:

1. **Given** a group with an active schedule and an open draft, **When** an office member opens the group's «الجدول» tab, **Then** the toolbar displays a version dropdown («الجدول الحالي» / «مسوّدة رمضان») in the same slot as the global subject picker, and no version pills appear above the panel.
2. **Given** a group with no open draft, **When** an office member opens its «الجدول» tab, **Then** the version dropdown is hidden.
3. **Given** an office member is on a group, teacher, or room timetable, **When** they click or drag a lesson, **Then** the exact same 066 action choices, live clash checks, swap suggestions, confirmation dialog, and undo flow operate in place.
4. **Given** an office member opens a teacher's timetable, **When** the teacher has recorded unavailable hours, **Then** those hours display with a distinct hatched pattern separate from school-wide off-hours.
5. **Given** an office member clicks «إضافة حصة» on a group, teacher, or room timetable, **When** the add-lesson form opens, **Then** the viewed group, teacher, or room is pre-filled and editable.

---

### User Story 4 - View and edit the regular timetable and prepared drafts in the same calendar (Priority: P2)

Under «النسخ والمسوّدات», Nabila opens «الجدول المعتاد». Instead of a flat legacy table, she sees the same proportional seven-day calendar with whole-week overview, day focus, and the subject filter dropdown. Because the regular timetable repeats every week, no date stepper appears; instead the toolbar shows the total recurring lesson and group count. When she clicks a lesson to move it, change its teacher or room, or cancel it, the confirmation dialog omits the «هذه المرة فقط» choice and saves directly as a recurring weekly change effective from the chosen start date while keeping earlier weeks untouched. When she opens a prepared Ramadan draft, she gets the same overview/focus toggle, subject filter, and bulk lesson-hour adjustment control in the toolbar.

**Why this priority**: Bringing the regular timetable and drafts onto the same layout eliminates the last legacy table editor on the office side.

**Independent Test**: Open the regular timetable and a prepared draft as director. Verify neither shows the legacy static table, the regular timetable omits the date stepper and «هذه المرة فقط» option, and editing a lesson inside either view applies with full history preservation.

**Acceptance Scenarios**:

1. **Given** an office member opens «الجدول المعتاد», **When** the page loads, **Then** it renders the seven-day proportional calendar with subject filter, whole-week overview and day focus switch, and a recurring summary count instead of a date stepper.
2. **Given** an office member edits a lesson on «الجدول المعتاد», **When** the confirmation dialog opens, **Then** it scopes the change to «كل أسبوع» without asking «هذه المرة فقط» and preserves prior weeks and submitted registers as effective-dated history.
3. **Given** an office member opens a prepared draft timetable, **When** the page loads, **Then** it renders the same calendar with the subject filter, overview/focus toggle, and bulk lesson-hour control in the toolbar, and clicking any lesson edits only that draft.

---

### User Story 5 - Unified read-only timetables for teachers, guardians, students, and mobile parity (Priority: P2)

Teacher أمينة opens «جدولي» and sees her week on the same proportional scale calendar with the compact segmented week selector and no editing controls, keeping «إضافة حصة إضافية» in the header. Guardian مريم opens «الجدول», switches between children آدم and سارة, and views each child's week with the same visual style and modified/cancelled marks. Student and office student timetables follow the same read-only calendar. On Android and iPhone, office staff, teachers, and guardians see the same compact segmented week selector and a seven-day strip displaying lesson counts per day above the single-day lesson list, and office staff can open the existing edit bottom sheets from group, teacher, room, and regular timetables.

**Why this priority**: Visual consistency across roles and platforms lowers cognitive load and fulfills mobile parity (constitution Principle VII and feature 017).

**Independent Test**: Open teacher «جدولي», guardian timetable, student timetable, and the Android and iPhone office group, regular, and guardian screens. Verify consistent compact week selector, read-only guards for non-office roles, and working edit sheets for office staff on mobile.

**Acceptance Scenarios**:

1. **Given** a signed-in teacher, guardian, or student on the web, **When** they open their timetable, **Then** it displays the proportional scale calendar, overview/focus toggle, and compact segmented week selector with zero edit handles, drag grips, or edit actions.
2. **Given** a guardian linked to multiple children, **When** they switch children, **Then** the calendar updates to show only that child's published lessons and change marks.
3. **Given** an office member opens a group or regular timetable on Android or iPhone, **When** the screen loads, **Then** the top area shows the compact segmented week selector (omitted on the recurring regular timetable) and a seven-day strip showing lesson counts per day above the day's lesson list, with lesson taps opening the 066 edit sheet.
4. **Given** a teacher or guardian opens their timetable on Android or iPhone, **When** the screen loads, **Then** it shows the same compact segmented week selector and read-only cards with change and cancellation labels.

---

### Edge Cases

- **Empty school or empty subject week**: No time is hatched as closed, the calendar spans standard school day hours (08:00 to 17:00), and office staff see a clear prompt to add a lesson.
- **More than eight concurrent lessons in day focus**: The focused day column scrolls sideways so every lesson card keeps a readable width and name.
- **Rest days, holidays, and closures**: All seven days remain visible in school order. Rest days without lessons remain softly shaded; holidays and closures display their reason label inside the day header.
- **Cluster containing mixed statuses**: A single cluster card displays distinct small dots when lessons inside are modified, cancelled, or extra; clicking the card shows the exact chip label on each row inside the cluster window.
- **Narrow web viewport**: When the browser container becomes too narrow for seven equal columns, the calendar falls back to the single-day picker with lesson counts and the same compact segmented week selector.
- **Group with a single weekly lesson or zero overlaps**: Overview cards use full column width and show group, time, teacher, and room with no cluster cards.
- **Browsing past or future weeks and jumping back**: Moving forward or backward several weeks updates all day headers and shows the month/year tag (including cross-month spans such as December / January). Clicking «هذا الأسبوع» returns to today's week and clears the tag.
- **Unauthorised edit attempts**: A teacher, guardian, or student who manually targets edit endpoints or opens a subject timetable URL cannot read drafts or modify any lesson, and receives no hint that a draft or other school's record exists.
- **Concurrent edits from two office users**: Confirming a stale move or cluster-row edit fails cleanly with an explanation of what changed and refreshes the current state.
- **Second fixture school**: A school with different weekend days, operating hours, digit style (Arabic-Indic vs Western), palette, and timezone displays and edits every unified timetable accurately.

## Requirements *(mandatory)*

### Functional Requirements

**Whole-week overview, clustering, and day focus**

- **FR-001**: Every timetable calendar on desktop web MUST default to the whole-week overview, displaying all seven school-ordered days at equal column width beside the proportional time axis.
- **FR-002**: Within the whole-week overview, one or two overlapping lessons in a time span MUST render directly as individual cards sharing the column width.
- **FR-003**: Within the whole-week overview, three or more overlapping lessons in a time span MUST collapse into one proportional cluster card spanning from the earliest start to the latest end of that overlap group.
- **FR-004**: Each cluster card MUST show the total lesson count, the time range, up to two group names (depending on card height), the remaining count («+N أخرى»), and small indicators when any lesson inside is modified, cancelled, or extra. Full details remain available via tooltip and inside the cluster window.
- **FR-005**: Clicking a cluster card MUST open a centered modal on desktop (bottom sheet on narrow web and phones) listing every lesson in that overlap group in uniform rows with group name, time, teacher, room, and state label.
- **FR-006**: Each row inside the cluster window MUST open the 066 lesson action menu directly for authorised office viewers (read-only details otherwise). The modal footer MUST offer a button to zoom that day («تكبير يوم [اليوم]») on desktop alongside a close action.
- **FR-007**: Every desktop timetable toolbar MUST include a segmented view toggle switching between «الأسبوع» (whole-week overview) and «تركيز يوم» (day focus). Active segments MUST use the school tint colour, never solid black. Clicking any day header MUST toggle day focus for that day; clicking the currently zoomed day header MUST return to the whole-week overview.
- **FR-008**: In day focus mode, the selected day MUST expand wide enough to show concurrent lessons side by side in full detail (scrolling sideways above eight concurrent lessons), while the other six days remain beside it as narrow preview strips showing day name, short date, lesson count, and proportional lesson bars. Narrow preview strips remain valid click targets to switch focus and valid drop targets for dragging.

**Compact week selector and unified toolbar**

- **FR-009**: Every dated timetable screen (office week, group, teacher, room, student, teacher self-view, teacher group week, and guardian) MUST display the compact three-part segmented week selector containing «الأسبوع السابق», «هذا الأسبوع», and «الأسبوع التالي».
- **FR-010**: The long Gregorian and Hijri date-range sentence next to the week selector MUST be removed from every timetable view. Day headers MUST show the concise date (day number and month name) for each day of the displayed week.
- **FR-011**: On the current week, «هذا الأسبوع» MUST carry the school tint. On any other week, «هذا الأسبوع» MUST appear untinted as a jump-back control and a compact month and year tag (showing both months when the week crosses a month boundary) MUST appear in the toolbar.
- **FR-012**: In Arabic RTL, «الأسبوع السابق» MUST appear at the start side (right) with a right-pointing arrow, and «الأسبوع التالي» MUST appear at the end side (left) with a left-pointing arrow.
- **FR-013**: Every timetable toolbar MUST keep its controls in one clean row on desktop (subject or version dropdown, «الأسبوع» / «تركيز يوم» toggle, optional month tag, and compact week selector or recurring summary).

**Unified editing across office timetable screens**

- **FR-014**: The office group, teacher, room, regular, and prepared-draft timetable screens MUST render with the exact same proportional scale calendar component as the main office week.
- **FR-015**: On any office subject timetable (group, teacher, room, or office student view), when one or more open drafts exist, the version selector («الجدول الحالي» and each open draft) MUST render as a dropdown in the toolbar slot where the global table displays its subject picker. Version pills MUST NOT appear above the calendar panel. When no draft exists, or for non-office viewers, the dropdown is omitted.
- **FR-016**: Clicking or dragging any editable lesson on an office group, teacher, room, or main week timetable MUST launch the exact same 066 edit experience (action menu, live clash checks, teacher/room pickers with search, swap proposals, confirmation dialog, and undo toast).
- **FR-017**: Clicking «إضافة حصة» (or dragging an empty time range) on a group, teacher, or room timetable MUST pre-fill that viewed group, teacher, or room in the form while keeping all fields editable.
- **FR-018**: On a teacher's timetable viewed by the office, hours outside that teacher's recorded availability MUST display with a hatched pattern visually distinct from school-wide closed hours.
- **FR-019**: The regular timetable («الجدول المعتاد») MUST render as a recurring seven-day proportional calendar with the subject filter, overview/focus toggle, and a recurring lesson and group summary in place of the date stepper.
- **FR-020**: Editing a lesson on the regular timetable MUST confirm as «كل أسبوع» without showing the «هذه المرة فقط» choice. Confirmed edits MUST create effective-dated records so past weeks, submitted registers, and audit history are never rewritten (Constitution IV).
- **FR-021**: Prepared drafts (such as Ramadan or exam timetables) MUST display the same overview/focus switch, subject filter dropdown, and bulk lesson-hour control in the toolbar. Changes apply only inside that private draft until published.

**Unified read-only role timetables**

- **FR-022**: Teacher «جدولي», teacher group week, guardian child timetable, student timetable, and office student timetable MUST render with the same proportional scale calendar, overview/focus toggle, and compact segmented week selector.
- **FR-023**: Non-office role views MUST hide all drag grips, edit menus, cluster edit actions, and version dropdowns (office student views retain the read-only version dropdown of FR-015 when open drafts exist). Teachers keep their action to add an extra session in the header band (039).
- **FR-024**: Guardians linked to multiple children MUST keep the child switcher above the unified calendar panel, showing only the selected child's published schedule and change/cancelled indicators.

**Android and iPhone parity**

- **FR-025**: The Android and iPhone apps MUST update their office week, group, teacher, room, regular, teacher self-view, and guardian timetable screens together (017 FR-003) to adopt the compact segmented week selector (omitted on the recurring regular timetable) and a seven-day strip showing lesson counts per day above the single-day lesson list.
- **FR-026**: On Android and iPhone, tapping a lesson on an editable office group, teacher, room, or regular timetable MUST open the existing 066 edit bottom sheet. Read-only roles remain read only.

**Access, privacy, notifications, and delivery**

- **FR-027**: Access rules remain strictly enforced and re-checked at read and write time (Constitution II and III). Only authorised director and administrator roles may open drafts, see the group version dropdown, view room or teacher occupancy conflicts, or invoke any timetable change. Automated tests MUST cover: cross-school isolation on every unified route; teacher, guardian, and student refused from editing on group, teacher, room, and regular URLs; non-office viewers refused from drafts; and ended roles/assignments losing access.
- **FR-028**: **Privacy**: This feature introduces no new personal-data fields. Guardian and student timetables never disclose other pupils' names, teacher phone numbers, or room occupancy details outside authorised office views.
- **FR-029**: **Notifications (Constitution VII)**: This feature adds no new push or email notification events and no new outbound senders. Edits initiated from group, teacher, room, and regular timetables reuse 066's existing delayed notice flow, recipients, demo mailbox port, and guardian Home change card (never placed in «الرسائل»).
- **FR-030**: **Demo data**: The demo school MUST include at least one day and time slot with three or more concurrent lessons (ideally five or more) and a mix of normal, modified, cancelled, and extra sessions so cluster cards, the cluster modal, and day focus can be demonstrated and tested directly.
- **FR-031**: All visible strings MUST live in the shared translation catalog, Arabic first and RTL by default, honouring school digit styles (Arabic-Indic or Western), weekend days, palettes, and timezones across a second fixture school. Every request MUST stay within the pilot budget (10 ms CPU, 50 subrequests, under 30 KB compressed JavaScript).
- **FR-032**: This feature amends the following existing specifications, which MUST be updated when each part is implemented:

| Spec | What changes |
|---|---|
| 066 FR-004 | Replaces forced single-day collapse with whole-week overview plus cluster cards as default and on-demand day focus |
| 066 FR-006 | Replaces the verbose bilingual week sentence and arrow circles with the compact segmented week selector |
| 066 FR-016 | Allows starting a permanent recurring edit (`Scope::Weekly`) from a past, started, or marked recurring session, taking effect from the first upcoming unstarted week without altering past records |
| 013 FR-001, FR-006, FR-007 | Standardizes every timetable view onto the unified proportional calendar with cluster cards on desktop and single-day count strip on narrow screens |
| 019 FR-007, FR-013 | Moves group, teacher, room, and student timetables to the unified calendar with direct office editing and places the group version picker inside the toolbar dropdown |
| 027 FR-006 | Replaces the legacy occupied-interval table overview with the unified proportional calendar and cluster modal |
| 048 FR-014 | Aligns the teacher page timetable tab with the unified calendar and compact week selector |

- **FR-033**: Authorised office members clicking or dragging a recurring session (`slot_key IS NOT NULL`) whose dated occurrence has already started, passed, or has a marked or locked register MUST be able to edit its permanent recurring schedule (`Scope::Weekly`), taking effect from the first upcoming unstarted week (`rules::first_date`, strictly after any marked or locked occurrence). The one-off «هذه المرة فقط» choice (`Scope::Once`) MUST be hidden and refused if submitted directly. Past sessions, submitted registers, and audit history remain untouched (Constitution IV). Non-recurring extra sessions that have already started or been marked remain read only.

### Key Entities

- **Timetable view mode**: Either whole-week overview (default, seven equal columns) or day focus (one expanded day plus six narrow preview strips), paired with the selected focused day.
- **Lesson cluster**: A transient grouping of three or more overlapping lessons in the same day and time span within the whole-week overview, carrying its total count, combined time span, preview names, and status dot flags.
- **Timetable version selection**: On the office group timetable, the active choice between the published schedule and an open draft timetable, presented via the toolbar dropdown when drafts exist.
- **Recurring schedule edit**: A change applied from the regular timetable, always scoped to «كل أسبوع» with effective-dated history and zero mutation of past records.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a week containing five or more overlapping lessons in one slot, 100% of office staff can identify the busiest days of the week within 3 seconds on the default landing screen without clicking or scrolling sideways.
- **SC-002**: Opening and starting an edit on a lesson inside a 5-lesson cluster takes at most two clicks (cluster card, then lesson row), and zooming that day takes at most two clicks (or one click on its day header).
- **SC-003**: Across all desktop timetable pages (office week, group, teacher, room, regular, draft, teacher self-view, guardian, student), 100% share the same proportional calendar geometry, compact week selector (where dated), and visual tokens; zero legacy flat timetable tables remain.
- **SC-004**: On a 1280px desktop screen, all seven columns, toolbar controls, cluster cards, and the legend fit inside the viewport width with zero horizontal overflow or clipped cluster text.
- **SC-005**: An office member can edit a lesson directly from a group, teacher, room, or regular timetable in under 30 seconds without leaving that page.
- **SC-006**: Switching the group timetable between «الجدول الحالي» and an open draft takes one dropdown selection inside the toolbar, with zero version pills above the panel.
- **SC-007**: Zero regression in access boundaries: 100% of automated negative access and cross-school isolation tests pass across every unified route and edit action.
- **SC-008**: Android and iPhone screens match in layout, copy, week navigation, lesson-count strip, and edit-sheet availability across all timetable entry points.

## Assumptions

- Feature 066's clash checking, swap suggestions, confirmation dialog, delayed notification queue, undo rules, and drag-and-drop gestures are already built and reused across the newly unified office screens.
- The founder confirmed that the version dropdown belongs inside the toolbar dropdown slot (round 1 decision); all office subject timetables (group, teacher, room, and office student views) follow the same pattern when open drafts exist.
- Desktop web users default to whole-week overview on load; remembering a user's last toggled mode across sessions can be added later if requested.
- Regular timetable edits require choosing or defaulting to an effective start date (today or the next unstarted occurrence, matching 066 FR-016) so past weeks stay intact.

## Out of Scope

- Changing who has permission to edit timetables (teachers, guardians, and students remain read only beyond 038 and 039).
- Multi-week or monthly calendar views.
- Showing a proportional 7-column grid on narrow phones (phones stay single-day list with a 7-day count strip).
- Automatic timetable generation or alternating A/B week schedules.
- New push or email notification event categories.

## Dependencies

- Feature 003 (timetables, versions, slots, effective dating)
- Feature 013 (seven-day school-ordered week and rest-day shading)
- Feature 017 (Android and iPhone parity)
- Feature 019 (group, teacher, room, and student timetable access and permissions)
- Feature 027 (office redesign and group week surfaces)
- Feature 038 and 039 (cancellation and extra-session flows reused from lessons and teacher header)
- Feature 048 (teacher record page layout)
- Feature 066 (proportional scale calendar, drag-and-drop, lesson action dialogs, delayed notices, undo)
