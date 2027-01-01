# Feature Specification — Office redesign and student card attendance

**Feature branch** `codex/026-office-redesign` (renumbered 027 on merge, 026 was taken by the MCP server) · **Created** 2026-12-15 · **Status** Draft for review · **Amended** 2026-12-20: one shared "needs attention" card list on the office home (FR-028 to FR-033, SC-006), used by 038, 039 and 040

**Input** Staff, including retired teachers with limited computer experience, need to run the school day without learning separate paths for each task. Open a dated session wherever it appears. Let authorised staff scan a pupil's card at the entrance without choosing a session, or inside a specific register. Support real cameras on the web wherever available. Android and iPhone are built in a later spec on the server contract defined here.

[Screen contract and walkthrough](screens.md) · [Frozen interactive prototype](../../design/mockups/027-office-redesign/index.html) · [11 screen references (PDF)](../../design/mockups/027-office-redesign/screens.pdf)

Open the downloaded HTML locally to try the interactions. The PDF follows the order in the screen contract. The prototype is the visual reference for the fictional school. This specification governs production behaviour where the prototype simulates time, people, permissions, scanning, storage or delivery.

## Clarifications

### Session 2026-12-20

- Q: How do presence requests (038), extra sessions (039) and behaviour notes (040) show up on the office home? → A: In one shared "needs attention" card list on the office home, on web and phone, instead of each feature's own strip, banner or row. (Founder decision in the Plannotator Inbox, thread "Specs 038–040 · cross-check"; FR-028 to FR-033.)

## User Scenarios & Testing

### User Story 1 — Find the next task and open the correct class (Priority P1)

A director sees what needs attention before scanning the timetable. The same occurrence always opens the same register. This prevents a common mistake when several groups meet at once.

**Independent test** Use the [Tuesday fixture](screens.md#reference-day) with no scanner. Navigate from home to a late register, then back. Compare the same lesson in each view.

1. **Given** four overdue registers and two ongoing sessions, **when** home opens, **then** the warning counts four, Today lists six once each, and every row identifies its group and time.
2. **Given** four simultaneous lessons, **when** staff select the weekly count, **then** all four appear with full names, teachers and rooms. Choosing one opens its dated page. A single lesson opens directly.
3. **Given** a filtered result or another week, **when** staff return from a lesson, **then** their query, group, dates, selection and scroll position are restored. Changes made to that lesson are visible.
4. **Given** the last outstanding register, **when** it is submitted, **then** the count disappears and the office sees a clear all-done message. Sending a reminder alone leaves the count unchanged.

### User Story 2 — Take and review attendance (Priority P1)

A teacher, current substitute or authorised office marker needs to finish a roster without overwriting work by another member of staff.

**Independent test** Open one dated session, record one absence and one late arrival, mark the rest present, undo, repeat, submit and correct one mark.

1. **Given** the roster on the session date, **when** staff mark individuals and then the remainder, **then** only blank marks change. The count, summary and undo action agree.
2. **Given** one blank, **when** the marker chooses to finish, **then** focus moves to the first blank. Once complete, review shows the group, date, time, totals and named exceptions. Back preserves the draft.
3. **Given** a submitted register, **when** an authorised correction is confirmed, **then** the original, change, reason, actor and time remain readable. A different occurrence of the group is unaffected.
4. **Given** a room conflict, expired cover or cancellation, **when** a stale page attempts a change, **then** it cannot write through. Display the current situation and a safe next action.

### User Story 3 — Scan at the gate or in class (Priority P1)

A designated receptionist can begin at the entrance without knowing the pupil's group. A classroom operator can restrict scanning to one register. Both need an immediate, unambiguous result.

**Independent test** On the web, use an authorised operator and printed and digital student cards. Repeat the matching examples in [the decision table](#matching-and-results). Include simultaneous scans from two devices.

1. **Given** exactly one eligible register, **when** a pupil presents a card at the entrance, **then** the operator sees the pupil, group and room, the blank mark becomes present and the scanner is ready for the next pupil.
2. **Given** two eligible registers, **when** the card is read, **then** no mark or alert is created until one choice is confirmed. Dismissing the choice changes nothing.
3. **Given** a session scanner, **when** a valid card belongs only to another group, **then** reject it without disclosing a name or switching register.
4. **Given** a manual mark or previous accepted scan, **when** a second device scans the same card for the same register, **then** preserve the mark and send no second arrival alert.
5. **Given** an entrance-only grant, **when** scanning succeeds, **then** the operator can continue scanning without receiving general roster, correction, contact or finance access.

### User Story 4 — Manage the office from familiar pages (Priority P2)

Office staff find a pupil, check membership on a date, review the group week, communicate with families and maintain the calendar. Routine work must remain reachable after navigation changes.

**Independent test** Run the group, messages and calendar walkthroughs in the screen contract using fictional data and no attendance records.

1. **Given** a dated transfer, **when** viewing both groups either side of the change, **then** the pupil appears on the correct roster for each date.
2. **Given** an empty inbox, **when** an author saves, reopens and reviews an announcement, **then** the audience and text are visible before sending. Cancelling review sends nothing.
3. **Given** a school year with three terms, **when** staff select each calendar tab, **then** its add action names the selected item. An invalid range retains input and explains the correction.

### Edge Cases

- A daily register has several linked lessons. A timetable change, holiday or exceptional period may replace the normal lesson. Resolve effective sessions before matching.
- A pupil has two similar namesakes, a future transfer, or a withdrawn enrolment. Identify by school card and effective membership. Never match by spelling or family.
- A camera may be unavailable, busy, blocked or disconnected. Recovery must leave confirmed marks intact. A network timeout can occur after acceptance.
- A staff member can lose a grant while the camera is open. An authorised substitute can lose a teaching assignment while choosing between sessions.
- A class can have no pupils, no room, several concurrent neighbours, a long Arabic name, or a changed teacher. Keep headings and available actions intelligible in each case.

## Requirements

### Functional Requirements

#### Office navigation and sessions

- **FR-001** Follow [screens.md](screens.md) for all eleven views and the two scanner contexts. Arabic RTL is primary. Honour school branding, vocabulary, date, digit and week preferences. Translate all labels, isolate mixed-direction values and support keyboard, touch, visible focus, screen readers and zoom. Never rely on colour, audio or an icon alone.
- **FR-002** Keep the current school, role and selected destination visible. Preserve access to every existing authorised destination, including global search, cover, absence, release, settings, directories and fees. A shorter mock navigation list cannot remove capabilities.
- **FR-003** Home and Today must share current school-day counts and one chronological table per day. Count distinct expected, unsubmitted registers strictly past their school deadline. Respect per-session grace or daily cutoff. Exclude cancelled and withdrawn occurrences. Surface uncovered classes even if registers are also overdue.
- **FR-004** Provide overdue filters, per-teacher reminder review and a sent indication. Show only authorised recipients. Use existing delivery and audit rules. A reminder never marks or submits attendance. Reconcile all affected counts on return and after another operator submits.
  *Amended 2026-12-29*: the office home shows late registers as a row of the decision block (012 FR-044, FR-045) on web, Android and iPhone. There is no separate strip.
- **FR-005** Search defaults to today. Accept an inclusive 1–31 day range, Arabic-tolerant group or teacher search as the user types, room and status filters, reset and no-result recovery. Apply the latest query. Additional sessions affect the selected date only.
- **FR-006** In the office weekly overview and group week, show the seven school-ordered days, real times and only occupied intervals, retaining closed-day reasons and changes. Distinguish the published recurring schedule from dated exceptions. Display a count and full selectable details for overlaps, including partially overlapping times. Never truncate names or silently select the first lesson. *(Amended 2026-12-29.)* An overview cell with two or three lessons lists each group and teacher; with four or more it shows a count. *(Amended 2027-01-01, Amended by 067.)* The legacy occupied-interval table overview is replaced by the unified proportional scale calendar (`week_axis`). Desktop opens on the equal-width whole-week overview with cluster cards for three or more overlapping lessons and a centered cluster modal with direct lesson rows and a day zoom button; the regular timetable omits the date stepper and shows a recurring count summary instead (067 FR-001 to FR-008, FR-019, FR-020).
- **FR-007** Home, Today, overdue registers, session results, weekly overview and group week must open one canonical dated session, including after refresh or direct navigation. Resolve recurring previews to an explicit week and date before attendance. Draft-only slots cannot open a live register. Preserve the return context.
- **FR-008** Show group, local day, date, start and end, assigned teacher or cover, room or unassigned label, session changes and register state. Keep due status separate from draft progress. Cancelled lessons show the reason and no attendance actions. Future lessons show the roster to authorised readers and the opening time where relevant. A row whose register is late offers «تذكير» to the office *(amended 2026-12-29)*.
- **FR-009** Offer authorised room change, substitute assignment and cancellation with target, reason and explicit confirmation. Recheck availability, conflicts and authority at confirmation. Reflect the result in all affected views, keeping history. Do not silently change a recurring series or erase submitted attendance.

#### Register

- **FR-010** Use the school's daily or per-session mode. In daily mode indicate that the register is shared, identify its group and date, and reuse it across linked sessions. In per-session mode never copy a mark between occurrences. Resolve the roster at the register date.
- **FR-011** Offer present, absent, late and excused absence, initially blank. Mark remaining present fills blanks only. Undo reverses the operator's last draft marking action without rolling back another operator's work or an accepted scan. Preserve draft progress across navigation. Retain 004 offline manual marking and distinguish pending synchronisation from received work.
- **FR-012** Display unmarked count and counts by status. Require a complete nonempty roster, review and explicit confirmation before submission. No automatic absence for blanks. Protect against double submission and conflicting changes during review. A successful submission is read-only except for a separately attributed correction under 004 FR-017.
- **FR-013** Show manual or scanned origin, operator, local mark time and entrance or classroom context to authorised readers. Keep teacher, submitter and correction history distinct. A changed scanned mark retains its original scan history. A mark time does not establish exact physical arrival time.

#### Camera and access

- **FR-014** Offer real camera scanning on the **web** wherever a camera is available. Android and iPhone scanning is out of scope for this spec and follows in a later one that reuses the server rules and API contract here (`contracts/entrance-scan.md`). Provide an entrance action directly from home and Today with no group or session prerequisite, and a scoped action inside an eligible register. Both accept the existing printed or digital pupil card. Never display a session QR.
- **FR-015** Apply 020's per-school scanning switch and current school membership. Directors and administrators retain school scanning. The teacher of record and effective cover may scan only registers they currently teach. Other staff, including reception, require an explicit school-scoped scanning grant. A job title alone conveys no grant. Students and guardians cannot scan.
- **FR-016** Check rights on entry, result display, choice and acceptance. Separate scanning from viewing an entire roster, manual marking, submission, correction, assigning cover and reading recent arrivals. Limit an entrance-only operator to the minimum result and authorised choices. Never reveal another school's records, unrelated pupils or hidden alternatives. Revoke access on expiry or context change.
- **FR-017** Request camera permission when scanning begins. Provide framing guidance, a visible stop/back action, preferred rear camera on phones and a camera choice when several exist. Stop capture on exit, backgrounding or loss of authority. Provide retry, permission guidance and manual fallback where permitted. Do not retain camera footage.
- **FR-018** Scans require connectivity. Never queue offline scans or display success before acceptance. On uncertain outcome explain that confirmation is pending, reconcile before retry, and prevent duplicate effects. Keep manual draft work safe.

#### Matching and results

- **FR-019** At the entrance, resolve the reusable card in the current school. Find effective roster memberships and scheduled occurrences using the school's clock, including one-off changes, substitutions and additional lessons. Apply the existing 020 scan window, including configured lead time, daily anchor and cutoff, plus the 24 hours after it closes (020 FR-007, amended 2026-12-18). Exclude cancelled, withdrawn, submitted and inaccessible registers. Deduplicate by actual register identity. Within a session consider only its own register.
- **FR-020** Apply the following decision table. Include already-marked eligible registers when resolving ambiguity so a repeat never silently marks a second class. Revalidate the chosen target before writing. If the set changes while choosing, refresh choices or explain closure. Never redirect a stale choice to another register.

| Condition | Operator experience | Effect |
| --- | --- | --- |
| Unknown, invalid or foreign card | بطاقة غير معروفة | No pupil details, mark or alert |
| Outside selected roster | البطاقة خارج قائمة الحصة | No name or alternate class |
| No eligible register | لا توجد حصة متاحة لهذه البطاقة | No mark, offer to check time or contact office |
| Known authorised cancelled or submitted target | الحصة ملغاة or سبق إرسال سجل الحضور | No write |
| One eligible register | Resolve automatically | Check existing mark before recording |
| Several eligible registers | أيّ حصة يحضرها الطالب؟ Show group, teacher, time and room | Wait for one choice. Dismissal has no effect |
| Existing mark or earlier accepted scan for that register | سبق تسجيل البطاقة أو الحالة | Preserve mark and alert history |
| Blank, eligible, confirmed target | تم تسجيل حضور followed by pupil, group and room | One draft present mark and one attributable scan |

- **FR-021** Give visible Arabic feedback for every result and an optional audible cue. Resume automatically after definitive results. Pause while choosing. Holding a card in frame, replay, retries and simultaneous devices must never duplicate acceptance for a pupil and register.
- **FR-022** An accepted entrance scan records its entrance origin and marks only the resolved draft register present. It provides no evidence of attending later classes. Retain actor, time, school, mode, target and outcome under 020, including refused attempts without false attribution. Respect flagged linked guardian arrival alerts once per accepted scan and existing release rules. Scanning never submits a register.
- **FR-023** Show authorised recent entrance acceptances newest first on Today and the entrance scanner. Scope classroom history to the selected register. Count accepted events only. Reflect confirmed marks on other open authorised rosters without manual re-entry. Recheck access before offering فتح الحصة.

#### Related office tasks

- **FR-024** Provide dated roster search, add, transfer, end membership, teacher assignment, group details, timetable and archive with permissions, effective dates, review and retained history. Preserve original names, student profile access and capacity checks.
- **FR-025** Separate incoming, sent, drafts, private conversations and archive from settings. Show meaningful empty states. Allow draft recovery and review of audience, recipient count and message before confirmation. Retain 005 audience, delivery and privacy rules.
- **FR-026** Separate year and terms, closures, programmes and rooms. Present current dates, state, edit and contextual add actions. Reject invalid dates and conflicts with a specific field-level explanation. Keep earlier years and published history accessible.
- **FR-027** Demonstrate both scanner modes with fictional cards, overlap, no match, duplicate, offline, cancellation, submission, role changes and an isolated second school. Simulated camera, clock, roles, connection and start controls belong only in the prototype or demo. Demo messages stay in the demo mailbox.

#### Needs-attention list *(amended 2026-12-20)*

- **FR-028** The office home has one block, «يحتاج انتباهك», listing cards for items that need an office member's action. It is the first block on the office home. The decision block (012 FR-045) follows it, with the late registers as one of its rows; Today keeps its own rules. The block is hidden when it has no card for the viewer. The same block appears on the director's and administrator's phone Home (033 FR-020).
- **FR-029** Every card has the same shape and height: a kind icon with its word (never the icon alone, FR-001), a title, one status line and one primary action. There is no secondary action and no side drawer: the action opens a centred modal on desktop or a bottom sheet on narrow screens and phones, or opens a page.
- **FR-030** Open urgent presence requests come first, escalated ones before the rest; every other card follows, newest first by the time its item started needing attention. The block shows at most five cards, and «عرض الكل (n)» expands it in place.
- **FR-031** Each card type follows its own feature's visibility rules, computed for the viewer at every read from current role, grants and relationships. The block never shows a card, count, name or total that the viewer could not open in the feature itself.
- **FR-032** A card leaves when its item no longer needs attention, as its feature defines (answered, handed over, seen, acknowledged, cancelled), or when the viewer loses access. There is no separate dismiss.
- **FR-033** Features add card types to this list and MUST NOT add their own strip, banner, row or widget to the office home. The one exception is the decision block of 012 FR-045, whose rows (uncovered sessions, late registers, pupils to contact, enrolment requests) are the school's daily work and are listed there only. Each card type is specified by its feature: what makes it appear, its title and status line, its action, who sees it and when it leaves. Card types today: 038 FR-046, 039 FR-045, 040 FR-044. The web, Android and iPhone show the same card types, order and labels, delivered in the same change (017 FR-003).

### Key Entities

| Concept | Meaning |
| --- | --- |
| Dated session | One occurrence of a group lesson, its time, place, assignment and exceptions |
| Register | One expected attendance record in the school's mode, with dated roster, deadline, progress and submission history |
| Student card | Existing opaque school-specific identifier shown on paper or phone |
| Scanning authority | Current school role, active assignment or explicit grant, with permitted scope and lifetime |
| Scan attempt | Attributed outcome and context, linked to a pupil and register only when established |
| Draft mark and correction | Current attendance decision, original evidence and subsequent attributed corrections |

## Success Criteria

### Measurable Outcomes

- **SC-001** In a first-use trial with five representative Arabic-speaking staff including retired teachers, at least four independently find the oldest delayed register, open the correct class and return to the same list within one minute.
- **SC-002** At least four of five complete a 13-pupil register with one absence and one late arrival in under two minutes, preserving both exceptions. All can tell whether it was submitted.
- **SC-003** On the web, an authorised receptionist can start entrance scanning in one action after sign-in and camera permission. In a connected trial with 20 single matches, at least 19 show a result within two seconds of recognition and all resolve correctly.
- **SC-004** Every decision-table case passes in both attendance modes where applicable. Zero unauthorised disclosures, wrong-register marks, duplicate arrivals or overwritten marks across the two-school, concurrency, revocation and offline cases.
- **SC-005** All eleven reference views pass an Arabic review at desktop and narrow phone widths with long names, keyboard navigation and 200% zoom. No clipped action or inaccessible student. At least four of five trial participants distinguish the entrance scanner from the class scanner without prompting.
- **SC-006** *(amended 2026-12-20)* In the demo school, each card type of FR-033 appears for the roles its feature allows and for no other role, in the same order on web, Android and iPhone, and leaves once its item is handled.

## Assumptions

- Scope covers the nine office views, dated session and scanner. The desktop visual reference is Waha with Sidr. Other school styles retain their identity. The remaining page redesign targets the web office. Android and iPhone screens, including the scanner and register journeys, are out of scope here and are specified separately; the 017 FR-003 parity obligation moves with them, and the server API they need ships in this spec. Until that spec lands, scanning and the redesigned pages are web-only, which the plan records as the reason constitution "Parity" requires.
- 001–005, 009–015, 017–020, 024 and 025 provide school context, records, access, scheduling, attendance, messaging, style, demo and search. Finance remains governed by 006. Unshown tools, existing exports and school-specific behaviour remain available to authorised users.
- This draft extends 020 FR-001, FR-005 and FR-017 for delegated staff, automatic register resolution and web cameras. It refines 011/013 overlap presentation for these office views. Existing 004/020 deadlines, windows and correction rules apply even when the fixture uses simpler examples.
- Proposed defaults for review are a separate scan-only grant, eligibility limited to current assignments for teachers, and immediate draft presence at the entrance. No separate building-access ledger, facial recognition, pupil self-scanning or automatic submission is proposed.
- Trial thresholds are design targets. No staff study or production camera validation has been completed.
