# Feature Specification: School Styles Redesign (Waha and Daftar)

**Feature Branch**: `012-school-styles-redesign`

**Created**: 2026-12-03

**Status**: Draft

**Input**: User description: "012 school styles redesign: replace the 009/011 visual language across
web and Android with a new design system. Two selectable styles over the same screens and
information architecture: Waha (واحة, warm and calm, the default) and Daftar (دفتر, crisp
workspace). The director picks the style in school settings; Waha ships first, Daftar is a later
milestone but the token architecture supports both from the start. The eight existing named
palettes stay and are re-tuned; the typeface choice is replaced by the style. New information
architecture for every role: homes open on what the person needs today, director navigation
regrouped into labelled sections with global search, children are a switcher not tabs, one-tap
register. Approved mockups: design/mockups/012-redesign/direction-a.html (Waha) and
direction-b.html (Daftar); direction C rejected. Founder decision 2026-12-03."

## Clarifications

### Session 2026-12-03

- Q: How much of 009 may change? → A: Everything visual (colour, type, surfaces, components,
  information architecture); Arabic-first RTL, the mark and per-school colour as a concept stay.
- Q: Which clients? → A: Web and Android, implemented in parallel once shared values exist.
- Q: Which direction? → A: Waha (A) as the default; Daftar (B) as a second style directors may
  choose, built later; direction C rejected as "too much".
- Q: Register control per pupil? → A: Four visible states, one tap each (as in mockups A and B).

### Session 2026-12-09

- Q: Do schools pay for Manbitna? → A: No. Manbitna is a charity project (constitution 1.8.0);
  other independent schools are onboarded free, with no subscription, pricing or sales. Founder
  decision 2026-12-09.

### Session 2026-12-10

A design critique of the director home (24/40, `.impeccable/critique/`) found that its most
urgent count was inflated, that facts repeated, and that the calm state could never appear.
Directors are not very comfortable with technology, so the home must be plain and trustworthy.

- Q: Which registers count as "not sent"? → A: Only registers past their due time under 004
  (the session's end plus the school's grace, or the daily cut-off for a day register), from the
  past seven days to now. Registers not yet due are not counted.
- Q: How are the decision rows ordered and emphasised? → A: By urgency: overdue first, then
  waiting, and rows with nothing to do are not rows at all. Only the first overdue row has a
  filled action.
- Q: Notice reach and contracts ending never reach zero, so "nothing needs you now" never shows.
  → A: They are for information, not decisions. They no longer count towards the calm state and
  show as one quiet line under the decision block.
- Q: The page stays open all day; how does it stay current? → A: Its blocks refresh on their own
  every 5 minutes while the page is visible and when the director comes back to it.
- Q: May the director act from the home? → A: Yes, for one thing: remind the teacher of the
  oldest overdue register, using the reminder that the outstanding-registers page already sends.
  Reminding every teacher at once would be a new action and is out of scope (FR-042).
- Q: In what order do group tiles appear? → A: In the school's own level order. Groups have no
  such order today; storing one is a new value outside this feature (FR-042), so it needs its own
  specification. Until then tiles keep their current order.
- Q: Do these rules apply to the apps? → A: Yes. The Android and iPhone director homes follow the
  same counts, order, calm state and reminder (017 FR-003).

## Relation to other features

- **009 (design system and brand)** set a flat, monochrome, hairline-only visual language with
  eight two-colour palettes and a choice of two typefaces. The founder judged the result not
  presentable (browser review of 2026-12-03, summarised in
  `design/mockups/012-redesign/BRIEF.md`). This feature **replaces** 009's visual foundations
  (surfaces, elevation, radius, type, iconography weight, component look) and its typeface choice.
  It **keeps** from 009: the book-and-arch mark and its lockups, the rule that schools choose only
  from a curated catalog, the eight palette names, fixed attendance colours paired with an icon and
  a word, light and dark mode, RTL mirroring, contrast minimums and the print stylesheet's purpose.
- **011 (UI/UX cohesion)** made every screen use 009 and added desktop data tables that fall back
  to phone lists, the WebKit demo entry and the Arabic-first entrance. Its behaviours stay; its
  look is replaced by this feature's styles.
- **001 to 007 and 010** keep their access rules, data, tenant isolation and append-only history.
  This feature changes what screens show first and how they look; it never changes who may see
  what. Its only new stored values are the school's style and a person's form of address (FR-042).
- **Approved references**: `design/mockups/012-redesign/direction-a.html` (Waha) and
  `direction-b.html` (Daftar) show the director home on desktop, the teacher register on a phone
  and the parent's child view on a phone. They are the visual source of truth for those screens;
  every other screen follows the same system.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The director sees her day at a glance (Priority: P1)

The director of Al-Nour opens Manbitna on her laptop in the morning. Under a header band in the
school's main colour, with a fine eight-point star lattice drawn in the school's accent colour, she
is greeted by name with today's date. The first block lists what needs her decision, each with a
count and one action, the most urgent first: 28 registers overdue this week, then 3 enrolment
requests (one with an unverified guardian number). Nothing is listed for uncovered sessions,
because every session has a teacher. Beside it,
today's attendance appears as numbers (87 present of 98 expected, 6 absent, 3 late, 2 excused).
Below, the afternoon is a short timeline with a "now" marker, and the eight groups are summary
tiles with capacity bars. Long lists never appear inline; each block ends with "view all".

**Why this priority**: The director decides whether her school adopts Manbitna and is the person the founder
shows the product to first, so her home is the first impression of the whole product.

**Independent Test**: Open the demo as the director on a 1280×800 screen; verify the decision
block, attendance numbers, afternoon timeline and group summary are all visible without
scrolling past one screen height, and that each count matches the underlying screen it links to.

**Acceptance Scenarios**:

1. **Given** the demo school on Thursday 3 December 2026, **When** the director opens her home,
   **Then** she sees a greeting with her name, the date, a decision block with counts for
   outstanding registers, enrolment requests and uncovered sessions, and today's attendance as
   four labelled numbers out of the expected total.
2. **Given** zero uncovered sessions, **When** the home renders, **Then** no uncovered-sessions
   row is shown; **given** nothing needs a decision, **Then** the block shows the calm "nothing
   needs you now" state (FR-045).
3. **Given** 28 outstanding registers, **When** the home renders, **Then** at most the oldest one
   is named inline and the rest are reached through one "review registers" action.
4. **Given** a finance officer (who may not see student records), **When** she opens her home,
   **Then** she sees only finance blocks and no student or attendance counts.

---

### User Story 2 - A teacher takes the register in a few taps (Priority: P1)

Amina opens today's 13:30 session on her phone. The register is a focused screen with no tab bar:
a header in the school colour with the group, room, time and pupil count, then a progress card
("7 of 10 marked") with a bar that shows each mark's state. Unmarked pupils come first. Each
pupil's row shows the four states (present, absent, late, excused) with their icons and words, and
one tap sets any of them. "The rest are present" finishes the common case in one tap, and a
sticky "send register" button stays in thumb reach.

**Why this priority**: Registers are the most frequent action in the product and the teacher's
whole experience of it.

**Independent Test**: Open a 10-pupil register as the teacher on a 390×844 phone; mark two
exceptions and send; count taps and verify the stored marks.

**Acceptance Scenarios**:

1. **Given** a register of 10 unmarked pupils with no exceptions, **When** the teacher taps
   "the rest are present" then "send register", **Then** all 10 are stored present in 2 taps.
2. **Given** one pupil arrives late, **When** the teacher taps "late" on that pupil's row,
   **Then** the mark is stored late and the progress card updates its count and bar.
3. **Given** a partly marked register, **When** it renders, **Then** unmarked pupils appear first
   and marked pupils are grouped after them with absences and lates listed before presents.
4. **Given** any attendance state on any screen, **When** it is shown, **Then** it carries its
   fixed colour, its icon and its word.

---

### User Story 3 - A parent knows at once whether their child is fine (Priority: P1)

Lina opens the app. The header shows the school, a greeting and a switcher with her two children,
Ilyes and Souad. With Ilyes selected, the first card answers "was my child at school today?":
present, arrived on time for the 08:00 session. Below it, the week as five days each with a mark
(icon and word), then quick actions (call the school, message the school), the school's latest
notice, the next school day's sessions and the month's fees with the receipt number.

**Why this priority**: Families are the largest group of users and the ones who judge the school
through the app.

**Independent Test**: Open the demo as the guardian on a 390×844 phone; verify today's status for
the selected child is readable without scrolling, switching to the other child takes one tap and
changes every block, and the bottom navigation has at most four entries with no child names.

**Acceptance Scenarios**:

1. **Given** a guardian of two children, **When** she opens her home, **Then** the children appear
   in a switcher at the top and not as navigation tabs.
2. **Given** the selected child was present today, **When** the home renders, **Then** the first
   card states "present" with the arrival session and time.
3. **Given** a week with one late arrival, **When** the week strip renders, **Then** that day shows
   the late icon and the word "late", and the summary reads "4 present · 1 late".
4. **Given** the school has a phone number in its settings, **When** the guardian taps "call the
   school", **Then** her phone's dialler opens with that number.

---

### User Story 4 - Every screen speaks the same calm language (Priority: P1)

Whatever screen anyone opens, in any role, on phone or desktop, light or dark, it uses the Waha
style: warm paper background, soft cards with very diffuse shadows, generous radius, Kufi headings
and figures, a calm readable UI face, filled primary buttons in the school colour and secondary
buttons as outlined or tinted controls (never bare underlined links for actions). The director's
eleven navigation entries are grouped under three labelled sections with a search box at the top
of the navigation. Office lists (students, staff, groups, people) open with a row of summary
numbers and a well-spaced table that becomes a list on phones. Forms are grouped into titled
sections in two columns on desktop. The demo strip is one compact line. Titles agree with the
person's gender.

**Why this priority**: The founder's complaint is about the product as a whole. Three good homes
next to old-looking inner screens would still not be presentable.

**Independent Test**: Walk every route listed in the 011 audit as each demo persona on desktop and
phone, in light and dark; verify each uses the new style's surfaces, type, buttons and navigation,
that no action is styled as a bare underlined link, and that no visual regression baseline still
shows the 009 look.

**Acceptance Scenarios**:

1. **Given** the director on desktop, **When** any page renders, **Then** the navigation shows
   three labelled sections (اليوم والتخطيط، المجتمع المدرسي، الإدارة), the school identity and a
   search box at its top, and the signed-in person at its foot.
2. **Given** a female director, **When** the shell shows her role, **Then** it reads "المديرة" (and
   the feminine form of every role title for every woman).
3. **Given** the students list on desktop, **When** it renders, **Then** it opens with summary
   numbers (for example current, needing follow-up, awaiting enrolment) above a table; on a phone
   the same data becomes a list of rows.
4. **Given** the demo on a phone, **When** any page renders, **Then** the demo strip takes at most
   one line (about 48 px) and opens its options in a sheet.
5. **Given** dark mode, **When** any page renders, **Then** it uses the style's dark surfaces with
   the same hierarchy, and the school colour still marks primary actions and the header band.

---

### User Story 5 - Each school still looks like itself (Priority: P2)

A director opens school settings and sees the eight named palettes re-tuned for the new style,
each previewed as a small header band with the star lattice in the palette's accent over its main
colour, a primary button and an attendance chip. She keeps the palette she already chose. The
choice of typeface is gone: the style defines the type. A school with its own logo sees it in the
navigation and header; otherwise the book-and-arch mark appears in its colours.

**Why this priority**: Per-school identity is a constitutional promise and the reason a second school
can adopt Manbitna as its own, but the first impression (US1 to US4) comes first.

**Independent Test**: Give two fixture schools different palettes; open the same screens in both
and verify each shows only its own main colour, accent lattice and mark colours, and that every
palette passes the contrast checks in light and dark.

**Acceptance Scenarios**:

1. **Given** a school that chose "الزيتون" under 009, **When** this feature ships, **Then** the
   school still uses "الزيتون", rendered with its re-tuned values.
2. **Given** school settings, **When** the director looks for a typeface choice, **Then** there is
   none; the style determines the typefaces.
3. **Given** any of the eight palettes, **When** the header band renders, **Then** the lattice is
   drawn in that palette's accent and stays decorative (it never carries meaning and never lowers
   text contrast below the minimum).

---

### User Story 6 - The Android app matches (Priority: P2)

Teachers and parents who use the Android app see the same Waha style, homes, one-tap register and
child switcher as on the web, from the same colour and type values.

**Why this priority**: Teachers and families are phone-first; a redesigned web next to an old app
would split the product in two. It can be built in parallel with the web once the shared values
exist.

**Independent Test**: Open the teacher register and the parent home in the Android demo build and
on the web phone layout side by side; verify the same structure, colours, type and attendance
marks.

**Acceptance Scenarios**:

1. **Given** the same school palette, **When** the teacher opens a register on Android and on the
   web, **Then** both show the same header, progress card, mark controls and send action.
2. **Given** a change to a shared colour or type value, **When** both clients are rebuilt,
   **Then** both pick it up without a hand edit in either client.

---

### User Story 7 - The director can switch to the Daftar style (Priority: P3)

A director who prefers a denser, more neutral workspace opens school settings and picks "دفتر"
instead of "واحة". Every screen for everyone in her school switches to the Daftar style: cool grey
canvas, white panels, a near-black navigation rail on desktop, the school colour for actions and
selection, one UI typeface with tabular figures and tighter spacing. The screens, their blocks,
their order and every action stay exactly the same as in Waha. Daftar is a restyling of the Waha
screens: `direction-b.html` is the reference for its look (colours, surfaces, type, density), not
for its layout, so the Daftar director home keeps Waha's blocks rather than mockup B's arrangement.

**Why this priority**: Daftar is a quality-of-life choice the founder wants, but the first showing
does not need it. It ships after Waha, and nothing built for Waha may have to be redone to add it.

**Independent Test**: Switch a fixture school from Waha to Daftar; walk the director home, the
register and the parent home; verify the look changes everywhere, nothing else changes, and every
palette still passes contrast in Daftar light and dark.

**Acceptance Scenarios**:

1. **Given** a school on Waha, **When** the director selects Daftar and saves, **Then** the next
   page anyone in that school opens uses Daftar.
2. **Given** a school on Daftar, **When** a parent of that school opens the app, **Then** the
   parent sees Daftar too; the style is a school choice, not a personal one.
3. **Given** any screen, **When** compared in Waha and Daftar, **Then** the same blocks, links and
   actions are present in the same order.

---

### Edge Cases

- A school with very long names (school, groups, people) or Latin names in an Arabic screen: text
  truncates with an ellipsis only in dense tables and lists, never in headings or the register.
- A home with nothing to decide (0 registers, 0 requests, 0 uncovered): the decision block shows a
  single calm "nothing needs you now" state rather than three zeros. Notice reach and contracts
  ending do not prevent it (FR-045).
- Early morning, before any register is due: the registers row is absent and today's attendance
  shows the expected total with "no register sent yet", not a large zero.
- More names than a row shows (12 enrolment requests, 3 names): the row says how many others
  there are.
- An area the release does not offer yet (for example tuition follow-up): the home does not link
  to it.
- A parent with one child: no switcher, just the child's name. A parent with more than three
  children: the switcher scrolls horizontally.
- A register with 40 pupils: the progress card and send button stay visible while scrolling.
- A session with no pupils enrolled yet: the register explains why it is empty and links to the
  group.
- Low-end phone on a slow connection before fonts arrive: system Arabic fallback with similar
  metrics so nothing shifts or clips when the webfont loads.
- A school with its own logo that is wide or dark: it sits on a light plate in the header band so
  it stays legible over the main colour.
- French or English interface: the same layouts mirror to LTR; the Kufi display face is used only
  for Arabic text and figures, Latin text uses the UI face.
- Printed documents (receipts, statements): keep the print layout's purpose from 009 (school
  identity, no decorative lattice, black text).

## Requirements *(mandatory)*

### Functional Requirements

**Styles and tokens**

- **FR-001**: The product MUST support named **styles**, each a complete set of visual values
  (surfaces, text colours, elevation, radius, spacing scale, typefaces, type scale, component
  shapes) applied over the same screens. Two styles are defined: **Waha (واحة)**, the default, and
  **Daftar (دفتر)**.
- **FR-002**: Every screen, component and state MUST take its look only from the active style and
  the school palette; no screen may hard-code a colour, typeface, radius or shadow.
- **FR-003**: The style MUST be a school setting chosen by the director in school settings, with
  a live preview; it applies to everyone in the school on web and Android. People keep their own
  light/dark preference.
- **FR-004**: Waha MUST match the approved reference: warm paper canvas, soft layered cards with
  low-opacity diffuse shadows, radius between 10 and 20 px by element size, Noto Kufi Arabic for
  headings and large figures, IBM Plex Sans Arabic for UI and body text, and a header band in the
  school's main colour with an eight-point star lattice drawn in the school's accent colour.
- **FR-005**: Daftar MUST take its look from the approved reference (`direction-b.html`): cool
  light-grey canvas, white panels with hairline borders, a near-black navigation rail on desktop,
  radius 8 to 10 px, IBM Plex Sans Arabic for all text with tabular figures, tighter spacing, the
  school colour for primary actions, selection and data accents. Its screens, blocks and their
  order MUST be the Waha screens; the reference's different home arrangement is not adopted.
- **FR-006**: Both styles MUST provide light and dark variants. Dark grounds are neutral
  near-black, never navy.
- **FR-007**: The colour and type values for both styles and all palettes MUST come from one
  shared source that generates the web and Android values, so a value changes in one place.

**Palettes and identity**

- **FR-008**: The eight named palettes (السدر، النور، الزيتون، الرمّان، البحر، الليل، الطين،
  الخزامى) MUST remain, each re-tuned to a main colour and an accent colour that work in both
  styles, light and dark. Schools keep the palette they chose.
- **FR-009**: Each palette keeps its own accent (its 009 second colour, re-tuned): gold for السدر
  and الزيتون, sand for البحر, peach for الرمّان, coral for النور, sky blue for الليل, sage for الطين
  and lilac for الخزامى. The accent draws the lattice, small highlights and badges, and MUST never
  be the only carrier of meaning.
- **FR-010**: Every palette MUST meet, in each style and mode: white text on the main colour at
  4.5:1 or more; the main colour as text or icon on the style's surfaces at 4.5:1 (text) or 3:1
  (icons and boundaries) or more.
- **FR-011**: The typeface choice (Readex Pro / Rubik) MUST be retired: schools no longer choose a
  typeface, and any stored typeface choice is ignored.
- **FR-012**: The book-and-arch mark and its lockups MUST stay. Inside a school the mark takes the
  school's main and accent colours; a school logo replaces it where 009 said so. Manbitna's own
  screens (entrance, sign-in before a school, operator) use Waha with Manbitna's neutral palette
  (ink main, sand accent).
- **FR-013**: The demo school MUST use the السدر palette (deep green with gold), the closest to the
  approved Waha reference.

**Shell and navigation**

- **FR-014**: The desktop shell MUST show a navigation column at the inline start (right in RTL)
  with the school identity and a search box at its top, entries grouped under labelled sections,
  and the signed-in person (name and role) at its foot opening the context switcher.
- **FR-015**: The director's entries MUST be grouped as: الرئيسية and صندوق الرسائل on their own;
  **اليوم والتخطيط** (اليوم، الجداول الأسبوعية، التقويم والبنية); **المجتمع المدرسي** (الطلاب،
  المجموعات، الموظفون، الأشخاص); **الإدارة** (الرسوم الدراسية، إعدادات المدرسة). Other roles keep
  only the entries their access allows, grouped the same way.
- **FR-016**: The search box MUST find students and guardians by name, phone or school ID, and
  staff by name, with the existing Arabic-tolerant matching, and return only people the viewer may
  already see (phone matching only where the viewer may already see phone numbers).
- **FR-017**: On phones the bottom bar MUST have at most five entries, "more" included where
  needed; labels MUST never be cut. Children MUST NOT be navigation entries.
- **FR-018**: Focused tasks (taking a register, enrolling a student, writing a notice) MUST hide
  the bottom bar and show a back action and a sticky primary action.
- **FR-019**: Role titles and other gendered words MUST agree with the person wherever the person
  is named (for example المديرة / المدير، المعلّمة / المعلّم). Students already have a recorded
  gender; staff and other adults do not, so each person record MUST gain a grammatical form of
  address (feminine or masculine), set when the person is added or edited, defaulting to masculine
  forms only when it has not been set.
- **FR-020**: The demo strip MUST fit one line (about 48 px) on every screen size and open role
  change, mailbox, things to try and start over from a single menu.

**Homes**

- **FR-021** (on the phone apps the order and blocks are those of 028 FR-025; this list applies to the web): The director home MUST show, in this order: greeting with name and date (and a
  primary "new notice" and "enrol a student" action); a decision block with counts for outstanding
  registers, enrolment requests, uncovered sessions and, where the viewer may see them, overdue
  tuition, with families who have not read the latest notice and contracts ending within 120 days
  as information under it (FR-045). The decision block also shows today's absent, late and excused
  pupils whose families have not been contacted;
  today's attendance as present/absent/late/excused out of expected; today's remaining sessions as
  a timeline with a "now" marker; a summary of groups with capacity. Each block links to its full
  screen. Today's session table shows each session's register state (sent, in progress, not started,
  late, cancelled); a session closed by a holiday or closure is left out. On every home the greeting
  turns from morning to evening at 12:00 in the school's time zone. *(amended 2026-12-29)*
- **FR-022** *(amended 2026-12-29)*: The teacher home MUST show first the registers she has to take
  (late first, then oldest first, at most five, each one tap from the register), then her next session
  that is not cancelled (time, group, room), then her unread announcements, latest first. The registers
  block is hidden when there is none. A register to take is a started session, not submitted, that she
  may still write; the range is the one of 004 FR-028. Her «جدولي» count uses the same rule.
- **FR-023**: The guardian home MUST show, for the selected child: today's attendance status with
  arrival session and time; the current week as one mark per school day; the latest notices; the
  next school day's sessions; the current month's fees and last receipt where the guardian may see
  fees; and quick actions to call the school (its phone from settings) and to message it (opens a
  new private enquiry, feature 005 US5). A guardian with several children has one selected child,
  shared by Home, «الحضور» and «الأسبوع»; a child no longer linked falls back to the first. On the web
  the last child opened is remembered in a cookie of the school's host. The order is: greeting and
  child switcher, open urgent presence requests, the selected child's day and week, quick actions, the
  person's own supervisions, items waiting for an answer, answered invitations as one line each, the
  latest announcement, the next school day. *(amended 2026-12-29)*
- **FR-024**: Student and adult-learner homes MUST follow the guardian layout for their own record.
- **FR-025**: Finance officer and administrator homes MUST follow the director layout restricted
  to blocks their access allows. The finance officer's home starts with «تسجيل دفعة», then
  outstanding, overdue and collected this month, today's receipts by payment method, and the last five
  payments. *(amended 2026-12-29)*
- **FR-026**: Homes MUST summarise: a list block (rows of records such as registers, requests or
  notices) shows at most 5 rows inline, the rest behind a "view all" link with the total count; the
  group summary shows at most 8 tiles; the timeline shows only today's remaining sessions.
- **FR-027**: Every count and figure on a home MUST be computed only from data the viewer may
  already read under 001's access rules, at read time.
- **FR-044**: The outstanding-registers count on a home MUST include only registers past their
  due time (004: session end plus grace, or the daily cut-off) and not submitted, from the past
  seven days up to now. The row names
  the oldest of them.
- **FR-045**: The decision block MUST list only rows that need the director's action, ordered
  overdue first, then waiting. A row whose count is zero is not shown. Only the first overdue row
  has a filled action; other rows have plain actions. The order is uncovered sessions, late registers,
  pupils to contact, enrolment requests; the pupils row waits, it is never overdue. Notice reach and contracts ending are
  information, not decisions, like the pupils announced absent today (059 FR-010): they never count
  towards the calm state and show as one quiet line
  under the block. When no row is left, the block shows the calm "nothing needs you now" state.
- **FR-046**: Each fact on the director home MUST appear once. A block below the decision block
  MUST NOT repeat a count, name or sentence the decision block or the header band already shows.
- **FR-047**: While the home is visible it MUST refresh its blocks at least every 5 minutes and
  when the director returns to it, without a full page reload; the "now" marker and the next
  session follow.
- **FR-048**: The outstanding-registers row MUST offer a reminder to the teacher of the oldest
  overdue register, the same reminder (and audit entry) as on the outstanding-registers page,
  confirmed with a toast.
- **FR-049**: A row that names people or groups MUST say how many more there are when it shows
  fewer than its count; a cut quotation ends with an ellipsis.
- **FR-050**: A home MUST NOT link to an area the release does not offer.
- **FR-051**: The labels of a home's links MUST name where they lead, with one wording pattern
  for "see all" links. Terms a director may not know ("expected", "unverified number", the
  120-day contract window) carry a one-line explanation where they appear.
- **FR-052**: The Android and iPhone apps MUST show the same office home as the web: the decision
  block, today's attendance, the afternoon timeline with its "now" marker, the group tiles with
  capacity, the latest notice and its reach, contracts ending within 120 days, and (for whoever may
  view tuition) the fee figures with recent payments, plus the two quick actions. A JSON summary
  (`GET /api/v1/m/{membershipId}/home/summary`, `contracts/openapi.yaml`) carries it, built by the
  same code as the web page so counts, order, which rows exist, the filled action, the calm state and
  the reminder (FR-044 to FR-051) are the web's and no client re-derives them.
- **FR-053**: The summary MUST leave out, not zero, every block the viewer may not see (FR-027): a
  finance officer receives only the fee figures, never a student, attendance, group, notice or staff
  figure. Each action is a named destination the apps already offer, with the web path as a fallback
  (FR-050).
- **FR-054**: The apps' search box MUST find students, guardians and staff exactly as FR-016 does,
  through `GET /api/v1/m/{membershipId}/search`, with at most five people per kind and a way to open
  the full directory.
- **FR-055**: Every block of the apps' home MUST have a row in `specs/017-ios-app/contracts/parity.md`,
  checked by `cargo run -p tokens -- parity` for both apps, as must the shell (navigation model,
  header band, back pattern).

**Register**

- **FR-028**: The register MUST show a progress card (marked of total, a bar with each mark's
  state, counts per state), list unmarked pupils first, then marked pupils with absences and lates
  before presents.
- **FR-029**: Each pupil's row MUST show all four states (حاضر، غائب، متأخر، بعذر) as visible
  controls, each set with one tap and each showing its icon and word; "the rest are present" MUST
  mark every unmarked pupil present in one tap; the send action MUST stay visible while scrolling.
- **FR-030**: The register's offline behaviour, sync, corrections and audit rules from 004 MUST be
  unchanged.

**Lists, tables and forms**

- **FR-031**: Students, staff, groups and people screens MUST open with up to four summary numbers
  above the list, keep 011's desktop table with sticky header and phone-list fallback, and show
  status as tinted chips with icon and word.
  *(Amended by 046 FR-003: views with counts replace the summary numbers above lists.)*
- **FR-032**: Primary actions MUST be filled buttons in the school colour; secondary actions
  outlined or tinted buttons; links MUST be used only for navigation.
- **FR-033**: Forms MUST group fields into titled sections, use two columns on desktop where
  fields are short, labels at least 14 px above the field, and a sticky footer with the primary
  action.
- **FR-034**: Empty states MUST say what is missing and offer the action that fills it.

**Accessibility, language and performance**

- **FR-035**: Text MUST be at least 15 px for reading and at least 12 px for meta labels; tap
  targets at least 44×44 px; focus always visible; contrast at least WCAG AA in every style,
  palette and mode.
- **FR-036**: Attendance states MUST always pair their fixed colour with their icon and word.
- **FR-037**: Layout MUST be RTL first and mirror to LTR for French and English; times, IDs,
  amounts and phone numbers MUST keep their natural direction inside Arabic text.
- **FR-038**: No user-facing string may be hard-coded; all new copy goes through the translation
  layer in Arabic, French and English.
- **FR-039**: Web pages MUST stay within the constitution's budgets (30 KB compressed JavaScript,
  usable within 2 seconds on a low-end Android phone over a slow connection). Webfonts MUST be
  subset and limited to the weights in use, and MUST not block first render.
- **FR-040**: Home summaries MUST fit the request budget (target 5 ms of CPU and 5 database round
  trips; never more than 10 ms and 50 subrequests).
- **FR-041**: The Android app MUST stay under 15 MB download and open to a usable home in
  2 seconds on a low-end phone with the new fonts.

**Scope guard**

- **FR-042**: This feature MUST NOT add new permissions or new domain actions. Its only new
  stored values are the school's style (FR-003) and a person's form of address (FR-019). The parent
  "report an absence" action shown in both mockups is specified by 059-announced-absence.

**Demo school**

- **FR-043**: The demo school's fictional data MUST fill every home block for every persona at any
  hour of a visit: today's sessions that already ended have submitted registers with a realistic
  mix of present, absent, late and excused; some earlier registers stay outstanding; enrolment
  requests wait (one with an unverified number); the latest notice is read by most but not all
  families; at least one staff contract ends within 120 days; each demo person has a form of
  address that matches their name. The template coverage test MUST cover the new values.

### Key Entities

- **Style**: a named, complete set of visual values (Waha, Daftar), each with light and dark
  variants. Shared configuration, like palettes.
- **Palette**: one of eight named pairs (main colour, accent colour) with light and dark values
  re-tuned for both styles. Schools reference a palette by name.
- **School appearance setting**: the school's chosen style and palette (and optional logo). Replaces
  the previous palette-and-typeface setting.
- **Form of address**: on each person record (staff, guardians, other adults), feminine or
  masculine, used only to agree titles and wording; students keep their existing gender field.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a hallway test with 5 people who have not used Manbitna, at least 4 can say what
  needs the director's attention today within 10 seconds of the director home appearing.
- **SC-002**: A teacher marks a 10-pupil register with no exceptions in 2 taps and with two
  exceptions in 4 taps (one per exception, "the rest are present", send), measured on the demo.
- **SC-003**: On a 390×844 phone, a parent can read whether the selected child was at school today
  without scrolling, on first open.
- **SC-004**: All 8 palettes pass the automated contrast checks in both styles, light and dark
  (32 combinations), with zero failures.
- **SC-005**: Every route in the 011 audit passes the new visual baselines in Waha light and dark
  on desktop and phone, with zero screens still showing the 009 look.
- **SC-006**: Switching a fixture school between Waha and Daftar changes no route, link, action or
  text on any audited screen (structural comparison of the two renderings).
- **SC-007**: Web pages stay within 30 KB compressed JavaScript and become usable within 2 seconds
  on the constitution's reference phone and connection; the Android download stays under 15 MB.
- **SC-008**: The founder shows the demo (director on desktop, teacher and parent on phone) to the
  founding school's director and records that he is comfortable presenting it, with any remaining
  objections listed as follow-ups.

## Assumptions

- Waha is the default for every existing and new school; no school is switched to Daftar
  automatically.
- Daftar is built after Waha (US7, P3). The shared values, components and screens are written so
  Daftar is a new set of values plus the few component variants the reference shows (KPI row,
  dark navigation rail), not a second set of screens.
- The re-tuned palette values are chosen during planning against FR-010 and reviewed against the
  approved mockups; the السدر palette is tuned to match the Waha reference (deep green with gold).
- Noto Kufi Arabic and IBM Plex Sans Arabic are free for commercial use and self-hosted like the
  current fonts, so the demo keeps working offline once built. Noto Kufi Arabic is a variable
  font; IBM Plex Sans Arabic ships one file per weight, so Waha loads two families and three UI
  weights at most where the current pages load one variable file. Planning measures the subset
  sizes against the page and app budgets (FR-039, FR-041).
- Global search (FR-016) reuses the existing student, guardian and staff searches and their access
  rules; it adds no new index of people.
- Data behind every home block already exists in features 002 to 007; blocks for features not yet
  built for a school (for example tuition) are hidden, not shown empty.
- The constitution (principle VI) names Readex Pro and Rubik as the catalog typefaces. It must be
  amended through `/speckit-constitution` (catalog of styles with their typefaces) before this
  feature's typeface changes are implemented.
- Web and Android are implemented in parallel once the shared style and palette values (FR-007)
  are in place; the web is the first to reach the founder's showing.
- The 009 and 011 specs remain the history of earlier decisions; their visual requirements that
  conflict with this spec are superseded here, and the spec index records that.
