# Feature Specification: UI Ergonomics (Week Tables, Readable Records, Reachable Actions)

**Feature Branch**: `013-ui-ergonomics`

**Created**: 2026-12-04

**Status**: Draft

**Input**: User description: "Founder review of the Waha web UI, 2026-12-04, six problems:
(1) rework all timetables to show an actual table and never a list like the teacher's 'جدولي',
and include weekends, as many courses are done on weekends; (2) many lists are unreadable (the
office register view puts each pupil's name and status on separate lines), find a better way to
present that kind of data; (3) the weekly timetables page is not understandable; (4) in the demo the
side rail scrolls despite having enough space, and the person card at its foot should stay pinned;
(5) to add a student to a group or a person to the school you have to scroll all the way down, and
the same is true elsewhere, find a more ergonomic way; (6) on the people page, what is the list of
per-person email and form-of-address cards? Approved mockups: design/mockups/013-ui-ergonomics/
(01 to 06). Founder decisions 2026-12-04."

## Clarifications

### Session 2026-12-04

- Q: Which weekend columns do timetables show? → A: Always all seven days; a day without teaching
  is shown shaded with its reason (weekly rest day, holiday), never hidden.
- Q: Timetables on phones? → A: One day at a time on a time axis, with a seven-day switcher; today
  is selected by default.
- Q: What does a new timetable start from? → A: A copy of the timetable in force, labelled as
  such; starting blank stays possible.
- Q: Where is a person edited on the people page? → A: In an edit dialog opened from the person's
  row, with one save for every field.
- Q: May an existing email be corrected? → A: Yes, by someone allowed to edit people. (Plan
  research, same day: the address a person signs in with is a cross-school identity the school
  cannot change; the school edits its own contact email, and for a person who already has an
  account the dialog says that the sign-in address does not change. Changing a sign-in address
  needs its own spec.)
- Q: Where do header actions sit? → A: At the end edge of the header band (left in RTL, right in
  LTR), like the existing header actions.
- Q: Which mockups are approved? → A: All six (01 to 06), with the header-action alignment above
  for 05.

## Relation to other features

- **003 (staff, groups and timetable)** keeps its rules: weekend days are offered for recurring
  slots only when the school marks them as teaching days, drafts, publication and special-period
  timetables are unchanged. This feature changes how timetables are **shown**, not which slots may
  exist.
- **004 (attendance and cover)** keeps its registers, corrections and release rules. This feature
  changes how a register, its corrections and family attendance are **presented**. It adds no
  office "take over the register" action.
- **011 (UI/UX cohesion)** FR-012 (desktop data tables) is extended to the record lists audited in
  mockup 02; FR-014 (people administration) is **replaced** by FR-031 to FR-036 below; FR-020
  (concurrent lanes in the week grid) stays and now applies to every timetable.
- **012 (Waha)** keeps its look. FR-014 (desktop rail) is restated precisely by FR-037 to FR-039
  because the demo build breaks it today. FR-032 (button roles) applies to the new header actions.
- **001 and 002** keep their access rules. Who may see an email, a phone number or a grant does not
  change; the people directory only shows what the viewer may already see.
- **Approved references**: `design/mockups/013-ui-ergonomics/01-timetables.html`,
  `02-readable-lists.html`, `03-timetables-index.html`, `04-rail-before.html` and
  `04-rail-after.html`, `05-add-actions.html`, `06-people-page.html`. Screenshots of the screens as
  they were are in `design/mockups/013-ui-ergonomics/today/`. The mockups are the visual source of
  truth for these screens; their open questions are settled by the clarifications above.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every timetable is a week table, weekends included (Priority: P1)

Amina Bouzid teaches at Al-Nour from Sunday to Thursday and runs an Arabic class on Saturday
morning. She opens "جدولي" on her laptop and sees her week as a table: seven day columns from the
school's first day of the week, a time axis, each session a block with group, time and room. Today's
column is highlighted. Friday is shaded "عطلة أسبوعية". A cancelled session is struck through, a
room change shows its pencil mark, a cover she gives shows its cover mark. She moves to next week
with the arrows and back with "الأسبوع الحالي". On her phone she sees today's sessions as one
column on the same time axis, and taps "السبت" to see Saturday. Guardians and students see their
child's or their own week the same way, and the office sees the published timetable in the same
table with all seven days.

**Why this priority**: Timetables are read every day by every role; the list form hides the shape
of the week and weekend classes disappear from the office grid.

**Independent Test**: In the demo, open the teacher's "جدولي", a guardian's child timetable and the
office's published timetable on desktop and on a 390 px phone; verify each shows a week table with
seven day columns (desktop) or one day with a seven-day switcher (phone), that the Saturday demo
session appears in all three, and that no timetable is rendered as a day-by-day list.

**Acceptance Scenarios**:

1. **Given** a school whose weekly rest days are Friday and Saturday and one programme that teaches
   on Saturday, **When** any role opens a timetable, **Then** all seven days are columns, the
   Saturday session appears, and Friday is shaded with its reason.
2. **Given** a dated week with a holiday on Monday, **When** the teacher opens that week, **Then**
   Monday's column is shaded with the holiday's name and shows no sessions.
3. **Given** two sessions overlap in the same day and hour, **When** the table is shown, **Then**
   they sit side by side, each readable and selectable.
4. **Given** a 390 px phone, **When** the teacher opens "جدولي", **Then** today is selected, the
   seven-day switcher shows each day's full name and date, and choosing a day shows its sessions on
   the time axis without horizontal scrolling of the page.

---

### User Story 2 - Records are readable at a glance (Priority: P1)

Samir Bouchama in the office opens the register of "العربية المتقدمة" for today. Under the header
(group, time, room, teacher, number of pupils) a banner states the register's state in one line:
not started, in progress, or sent by Nadia Hamdi at 15:05. Counts per state follow (4 present,
1 absent, 1 late, 2 excused, 0 not recorded). Then a table: pupil, state chip (colour, icon and
word), time recorded, correction note, and the correction action. The corrections history is a
compact table: pupil, before and after, who and when, reason. On a phone each pupil is one row with
the name and the state on the same line.

**Why this priority**: The office acts on registers many times a day; today a name and its state
sit on different lines and cannot be matched reliably.

**Independent Test**: Open an office register in each state (not started, in progress, sent) on
desktop and phone; verify every pupil's name and state are in the same row, the state banner names
who sent it and when, and the counts equal the rows. Repeat on the other screens listed in the
audit of mockup 02.

**Acceptance Scenarios**:

1. **Given** a register not started, **When** the office opens it, **Then** the banner says it has
   not started and names the teacher, and every pupil row shows "لم يُسجَّل" on its own row.
2. **Given** a pupil marked late, **When** the late minutes were not recorded, **Then** the row says
   so and never derives arrival time from the time the mark was recorded.
3. **Given** a correction, **When** the history is shown, **Then** it shows before and after states,
   who corrected, when, and the reason, and the original mark is preserved.
4. **Given** a guardian viewing the child's attendance, **When** the page lists sessions, **Then**
   each session and its state are on the same row.

---

### User Story 3 - "Add" is at the top, the form opens beside the list (Priority: P2)

The director opens the group "الأولى أ" with 16 pupils. "إضافة طالب" is a labelled button at the end
edge of the header band. She presses it; a side panel opens over the page with the student search,
the student, the joining date and "إضافة الطالب". She adds the pupil, the panel closes and the roster
shows the new row. On the people page "إضافة شخص" and "دعوة" sit at the same place and open their
forms the same way. On a phone the panel is a bottom sheet. Without JavaScript the button still
opens the same form.

**Why this priority**: Adding is a frequent task and today it requires scrolling past every row.

**Independent Test**: On the group page and the people page with long lists, verify the add action
is visible without scrolling, opens the form in a panel (desktop) or bottom sheet (phone), keeps
entered values and focus when validation fails, and works without JavaScript.

**Acceptance Scenarios**:

1. **Given** a group with 40 pupils, **When** the page opens, **Then** "إضافة طالب" is visible in the
   header band at its end edge without scrolling.
2. **Given** the panel is open, **When** the form is submitted with a missing field, **Then** the
   panel stays open with the entered values, the error is shown next to the field and focus moves
   to it.
3. **Given** a person without permission to add, **When** the page opens, **Then** the action is not
   shown.
4. **Given** JavaScript is off, **When** the button is pressed, **Then** the same form opens and
   returns to the list after saving.

---

### User Story 4 - The people page is one clear directory (Priority: P2)

Nabila Haddad, the director, opens "الأشخاص". She sees one table: person (Arabic and Latin name),
relation to the school, access state (account linked, invited, no account and why), email when she
may see it, form of address, and "تعديل". Filters show counts: all, without email, form of address
not set, invited. She presses "تعديل" on Ikram Tahri; one dialog holds the email and the form of
address and one save. Saving an email does not create an account or send an invitation; the dialog
says so.

**Why this priority**: The current page repeats every person as a card with two separate saves and
no explanation; directors cannot tell what it is for.

**Independent Test**: Open the people page as the director; verify there is exactly one list of
people, the filter counts match the rows, editing a person saves both fields at once or neither,
and a viewer without the right to see guardian emails does not see them or count them.

**Acceptance Scenarios**:

1. **Given** a person with no email, **When** the director saves an email and a form of address in
   the dialog, **Then** both are saved together and audited, and no invitation is sent.
2. **Given** a person who already has an account, **When** the director changes the email,
   **Then** the dialog says that this changes the school's contact address only and that the
   person keeps signing in with the address of their account.
3. **Given** the save fails, **When** the dialog returns, **Then** nothing was saved and the entered
   values are kept.
4. **Given** a filter and a page of results, **When** an edit is saved, **Then** the list keeps its
   filter, page and scroll position.

---

### User Story 5 - The weekly timetables page explains itself (Priority: P2)

Samir opens "الجداول الأسبوعية". The first card is the timetable in force this week, with its name,
since when, its numbers (28 weekly sessions, 8 groups) and a compact seven-day preview, and "عرض
الجدول الكامل". Below, "قيد الإعداد" shows the open draft (copied from the current timetable),
what it would change and "معاينة قبل النشر". Then the special periods of the year on a simple
timeline (e.g. Ramadan from 8 February to 9 March 2027) with their state. One primary action
prepares a new timetable. Past timetables and the publication log are folded at the bottom. When
there is no draft or special period, a single line says so with its action.

**Why this priority**: Administrators prepare timetables a few times a year; the page must still
make the lifecycle obvious to someone who rarely sees it.

**Independent Test**: Open the page in the demo (only a current timetable) and in a state with a
draft and a special period; verify a first-time administrator can say which timetable is in force,
what is being prepared and what is scheduled, without opening another page.

**Acceptance Scenarios**:

1. **Given** a published timetable whose dates have not started, **When** the page opens, **Then**
   it appears as scheduled, not as in force.
2. **Given** no draft, **When** the page opens, **Then** a one-line empty state offers to prepare a
   new timetable, with no large illustration.
3. **Given** the administrator prepares a new timetable, **When** the form opens, **Then** "copy of
   the timetable in force" is preselected and labelled, and "blank" is available.
4. **Given** a draft, **When** the administrator wants to publish, **Then** publishing happens
   from its preview, never directly from this page.

---

### User Story 6 - The rail fits and the person stays pinned (Priority: P3)

In the demo, on a 1440×900 laptop, the director's rail shows the school, the search, every
navigation section and her own card at the foot, without a scrollbar. On a short window only the
navigation scrolls; the school, the search and her card stay in place.

**Why this priority**: A visible defect in the demo, which is the product's showroom; small fix.

**Independent Test**: In the demo at 1440×900, verify the page has no vertical scrollbar caused by
the rail and the person card's bottom edge is inside the viewport; at 1440×640 verify the person
card stays visible while the navigation scrolls.

**Acceptance Scenarios**:

1. **Given** the demo strip is shown, **When** the rail content fits, **Then** neither the page nor
   the rail scrolls because of the rail.
2. **Given** a viewport too short for the navigation, **When** the user scrolls the navigation,
   **Then** the school identity, the search and the person card do not move.
3. **Given** a school outside the demo, **When** the same pages open, **Then** the rail is unchanged.

---

### Edge Cases

- A school with teaching on all seven days: no column is shaded; the table still fits a 1280 px
  screen without horizontal page scroll.
- A week crossing two special periods (e.g. Ramadan starts on Wednesday): each day uses the
  timetable in force that day.
- Sessions earlier or later than the usual hours: the time axis extends to the earliest and latest
  session of the week shown.
- More concurrent sessions in one slot than fit side by side: each stays selectable and the cell
  shows how many there are.
- A register with no pupils, or a pupil who left the group after the session: the row shows the
  pupil with their state at that session.
- A people search with no result, or a filter count of zero: one line says so; the filter stays
  selectable.
- A guardian email the viewer may not see: shown as hidden, and excluded from "without email"
  counts for that viewer.
- Phone with text at 200 %: the day switcher wraps or scrolls on its own row, every target stays at
  least 44 px.

## Requirements *(mandatory)*

### Functional Requirements

**Week tables (US1)**

- **FR-044**: Office staff authorised to view schedules MUST have an all-groups dated weekly
  calendar, initially showing the current school week, with previous, next and current-week
  navigation. It MUST show actual sessions including one-off changes, cancellations and cover;
  every session opens its own dated detail page, including past and cancelled sessions. The
  recurring timetable and draft editing remain available. Existing school and role access applies.
- **FR-045**: Web dialogs and sheets MUST have comfortable, consistent internal spacing on desktop
  and phone, without a browser-default black outline around the surface. Keyboard focus MUST remain
  visible on interactive controls, and content and actions MUST remain accessible when scrolling.
- **FR-046**: The all-groups calendar MUST present a clear, compact time grid with readable session
  cards and overlaps, inspired by calendar applications. Its time axis MUST fit the earliest and
  latest sessions in the displayed week, without clipping any session; an empty week has a usable
  default range. The phone day view, RTL, focus visibility and 44 px targets remain usable.

- **FR-001**: Every timetable shown to any role (teacher's week, teacher's group, guardian's child,
  student, office published timetable, draft editor, publication preview) MUST be a week table
  with a time axis; no timetable may be shown as a day-by-day list. A teacher's group timetable
  shows that teacher's own sessions of the group (003 access unchanged). Home-page summaries of
  "today" and operational queues are not timetables and are out of scope.
- **FR-002**: Week tables MUST show all seven days in the order of the school's week, starting on
  the school's first day of the week.
- **FR-003**: A day without teaching MUST be shown shaded with its reason (weekly rest day, holiday,
  closure); a weekly rest day on which some programme teaches MUST show that programme's sessions,
  and a closure that concerns only some programmes MUST be labelled with its scope without hiding
  the sessions it does not cancel.
- **FR-004**: Dated week tables MUST offer previous week, next week and current week, and MUST
  highlight today.
- **FR-005**: Sessions MUST show group, time and room, and MUST mark a cancellation, a room or time
  change, and a cover with an icon and a word, never colour alone.
- **FR-006**: Overlapping sessions MUST sit side by side as in 011 FR-020, for every timetable;
  when more overlap than fit, or sessions are too short to keep a 44 px target, each MUST stay
  selectable and the cell MUST show how many there are.
- **FR-007**: Below 600 px, week tables MUST show one day on the time axis with a switcher of the
  seven days, each with its full day name (and its date in dated weeks); today MUST be selected by
  default in dated weeks, and a shaded day MUST look shaded in the switcher.
  When the navigation rail leaves a tablet's timetable too narrow for the week, the same
  day view may be used. In the full week, use FR-006's count and selection rather than clipping
  lesson details in narrow overlap lanes (015 FR-005).
- **FR-008**: Whether a recurring slot may be created on a weekly rest day stays governed by 003;
  showing a day MUST NOT make it a teaching day.
- **FR-009**: The demo school MUST include a programme that teaches on a weekly rest day, with a
  session taught by the demo teacher and attended by a demo guardian's child, so the weekend column
  is visibly used in the teacher, family and office views.

**Readable records (US2)**

- **FR-010**: Record lists where each item has an identity and one or more values (state, time,
  note) MUST show the identity and its values in the same row: a table on desktop, and on phones a
  row with the identity and its deciding value on the same line. This applies to the screens listed
  in the audit of mockup 02 and extends 011 FR-012.
- **FR-011**: The office view of a register MUST show the session (group, date, time, room,
  teacher, pupil count), one state banner (not started, in progress, sent, with who sent it and
  when; its text may wrap), counts per attendance state (provisional until the register is sent;
  an unmarked pupil is never counted absent), and a table of pupils with state, time recorded,
  note and the correction action.
- **FR-012**: The time a mark was recorded MUST be labelled as such and MUST NOT be presented as
  arrival time; a late mark MUST NOT show a duration, since none is recorded.
- **FR-013**: Who sent a register MUST be shown separately from the teacher of record.
- **FR-014**: Register corrections MUST be listed as a table: pupil, state before and after, who,
  when, reason; the original mark stays visible as history.
- **FR-015**: Family attendance and the cover desk's affected sessions MUST follow FR-010.

**Reachable add actions (US3)**

- **FR-016**: A page whose main content is a list MUST place its primary add action (and any
  sibling action such as invite or import) in the header band, labelled with an icon and a word,
  at the end edge of the band (left in RTL, right in LTR), as existing header actions are.
- **FR-017**: Short add forms MUST open in a side panel over the page on desktop and in a bottom
  sheet below 600 px, using the existing sheet pattern; long creation flows keep their own pages.
- **FR-018**: When a panel form fails validation, the panel MUST stay open with the entered values,
  the error next to its field and focus on the first error.
- **FR-019**: Without JavaScript, the add action MUST still open the same form (as a panel targeted
  by the link, or on a page of its own for forms not rendered with the list) and submitting MUST
  return to the list.
- **FR-020**: Add actions MUST be shown only to people allowed to perform them; nothing about
  who may add changes.
- **FR-021**: The group roster's per-row actions (transfer, end membership) MUST NOT expand forms
  inside table rows; they open in the same panel pattern.
- **FR-022**: The invite form MUST preselect no permission.
- **FR-023**: Every page listed in the audit of mockup 05 MUST follow FR-016 to FR-019.

**Weekly timetables page (US5)**

- **FR-024**: The page MUST classify timetables by their dates and state, using the school's
  date: in force today, being prepared (draft), scheduled (published, not started), and past.
- **FR-025**: The timetable in force MUST be shown first with its name, start date, weekly session
  count, group count, a compact seven-day preview (each day of the preview using the timetable in
  force that day) and a link to the full table; when none is in force, the page MUST say so and
  offer to prepare one.
- **FR-026**: An open draft MUST show its source (copy of which timetable, or blank), its intended
  start and a link to its preview; publishing MUST happen from the preview only.
- **FR-027**: Special-period timetables MUST be shown on a timeline of the academic year with
  their dates and state.
- **FR-028**: Preparing a new timetable MUST be the page's single primary action, with "copy of the
  timetable in force" preselected and labelled and "blank" available; while a regular draft is open
  (003 allows one), the form says so, links to it and still offers special-period timetables.
- **FR-029**: Empty sections MUST be one line with their action, without large illustrations.
- **FR-030**: Past timetables and the publication log MUST be folded by default and distinctly
  named.

**People directory (US4)** — replaces 011 FR-014

- **FR-031**: The people page MUST show one list of people, each once: Arabic and Latin name,
  relation to the school, access state, email (when the viewer may see it), form of address, and an
  edit action.
- **FR-032**: Access state MUST be one of: account linked, invited (an invitation pending), or no
  account with its reason (no email, not invited, invitation expired or revoked); it MUST be derived
  from the person's actual account link and invitations, not from the presence of an email.
- **FR-033**: Filters MUST show counts for all, without email, form of address not set, and
  invited. "All" counts every person the viewer can list; "without email" counts only people whose
  email the viewer may see and who have none.
- **FR-034**: Editing MUST happen in one dialog opened from the row (bottom sheet on phones), with
  the email and form of address saved together in one action, all or nothing, and audited as
  today.
- **FR-035**: People who may edit people MUST be able to set or correct a person's email (the
  school's contact address). Saving it MUST NOT create an account, send an invitation or change the
  address an existing account signs in with, and the dialog MUST say so; for a person with an
  account it MUST say that sign-in stays on the account's address.
- **FR-036**: After saving, the list MUST keep its search, filter and page; when the edited person
  no longer matches the filter, a confirmation names them with a link to their row.

**Rail (US6)** — restates 012 FR-014

- **FR-037**: On desktop the rail MUST fit the viewport below any banner shown above the shell
  (such as the demo strip), so the rail never makes the page scroll.
- **FR-038**: The person card MUST stay pinned at the foot of the rail and the school identity and
  search at its top; only the navigation scrolls when the viewport is too short.
- **FR-039**: Pages without a banner and phone layouts MUST be unchanged.

**Cross-cutting**

- **FR-040**: All new copy MUST go through the translation catalogues (Arabic, French, English);
  layouts MUST mirror for LTR; times, dates and IDs MUST stay legible in RTL.
- **FR-041**: Tap targets MUST be at least 44 px on phones, reading text at least 15 px, contrast
  WCAG AA, and attendance states colour plus icon plus word (012 FR-035, FR-036).
- **FR-042**: Pages MUST stay within the constitution's budgets (012 FR-039): no new dependency, and
  no added per-row server requests.
- **FR-043**: The Android app MUST follow FR-001 to FR-007 and FR-010 to FR-015 for the screens it
  has; it may ship after the web.

### Key Entities

- **Day of the school week**: a weekday with its place in the school's week and whether it is a
  weekly rest day; programmes may teach on rest days (003).
- **Timetable (version)**: regular or special-period; draft, published or past; dates of effect;
  source when copied (003).
- **Register and corrections**: a session's marks with who recorded and sent them and when, and
  append-only corrections with before, after, who, when and reason (004).
- **Person and access state**: a person's names, email, form of address, account link and
  invitations (001, 012).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: No screen in the app shows a timetable as a day-by-day list (0 of the timetable
  screens inventoried in mockup 01).
- **SC-002**: A weekend session created in the demo appears in 100 % of the timetable views of the
  people it concerns.
- **SC-003**: On every screen in the audit of mockup 02, every item's identity and deciding value
  are on the same row at 390 px and 1440 px.
- **SC-004**: On the group page with 40 pupils and on the people page with 30 people, the add action
  is visible without scrolling at 1280×800 and at 390×844.
- **SC-005**: Adding a pupil to a group takes at most 4 interactions from opening the group page
  (open the panel, search, choose the pupil, submit; the default joining date accepted).
- **SC-006**: In a hallway test, 4 of 5 office staff who have never used the timetables page say
  correctly which timetable is in force, what is being prepared and what is scheduled within
  30 seconds.
- **SC-007**: The people page lists each person exactly once, and updating a person's email and form
  of address takes one save.
- **SC-008**: In the demo at 1440×900 the page shows no scrollbar caused by the rail and the person
  card is fully visible; at 1440×640 it stays fully visible while the navigation scrolls.
- **SC-009**: Automated accessibility checks report zero violations on the changed screens, and the
  page budgets of 012 still pass.

## Assumptions

- The school's first day of the week and its weekly rest days already exist in the school calendar
  (003); this feature only displays them.
- The office does not get a new action to take a register in place of the teacher; the banner only
  informs.
- Pupil notes beyond correction reasons are out of scope; the register table's note column shows
  correction reasons.
- An unset form of address is not an error; it keeps the existing fallback (masculine wording,
  012 R11) and is only a filter.
- Long creation flows that already have their own page (new student, import) keep it; their entry
  buttons follow FR-016.
- Daftar (012 M3) will reuse these patterns; this feature is delivered in the Waha style.
- The demo's fictional data is extended only with the weekend programme and session of FR-009.
  Drafts, special periods and published-but-not-started timetables used for screenshots and tests
  are created in isolated test fixtures, never published in the demo template.
- Changing the address a person signs in with is out of scope (cross-school identity).

## 2026-12-14 amendment: web navigation and record targets

**FR-047**: A disclosure shows a readable down chevron when collapsed and an up chevron when
expanded, at the end of its heading in Arabic and Latin interfaces. Directional navigation icons
point in the direction of travel in RTL and LTR. The demo’s “Things to try” cards use the shared
disclosure affordance.

**FR-048**: The sidebar and phone navigation list top-level school areas. Each area's tabs
MUST stay within that area and identify the current page or panel. School Settings contains
General, Campuses, Attendance Settings and Tuition Settings according to the active role's
permissions. People and its access-management pages have their own tabs. Tuition, Calendar
and Structure, Today, and Inbox offer their own related views. Existing URLs and access
requirements apply.

**FR-049**: When a web table row has a primary record-opening link, tapping or clicking a
non-interactive part of the row opens the same record or editor. The primary link remains a native
keyboard and screen-reader target. Secondary links, controls, text selection and informational rows
keep their existing behavior.

**FR-050**: Peer destinations in an area's tab strip MUST use the same standard title size
and header band baseline. Header Back is reserved for records and focused workflows.
The band may grow when a title, subtitle or action needs more space, and home pages use their
display title size.

**Acceptance**: Follow the Settings tabs for campuses, attendance and tuition without leaving
the Settings section. Open People from school navigation and verify its own tabs. Follow Tuition
→ Fee Schedules → Reconciliation and Calendar and Structure → Programmes on desktop and phone,
and check their active tabs. Compare the Attendance Settings and Tuition Settings headers, then
open a record and use Back. Check the demo disclosure, whole-row navigation and secondary controls
in Arabic and a left-to-right locale. Verify the settings tab strip with a role lacking the general
settings or tuition settings grant.
