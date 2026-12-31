# Feature Specification: Spotlight search and actions

- **Feature Branch**: `codex/044-spotlight`
- **Created**: 2026-12-22
- **Status**: Draft · full V3 scope
- **Input**: Let anyone in a school find people, places and services or start an authorised task in one Arabic-first field, including commands with dates, amounts and audiences.

[Interactive design](../../design/mockups/044-spotlight/index.html) · [Design decisions and research](../../design/mockups/044-spotlight/NOTES.md) · [Phone surface, approved 2026-12-23](../../design/mockups/045-spotlight-surface/index.html) ([notes](../../design/mockups/045-spotlight-surface/NOTES.md))

The [playground](../../design/mockups/044-spotlight/overview.png) demonstrates role comparison and ranking. This specification also covers behaviour beyond the playground. Story priorities express user impact. All stories belong to the target experience. Delivery boundaries remain open.

## Clarifications

### Session 2026-12-23 (phone surface)

- Q: Where does the field sit on phones? A: Directly above the keyboard, with a close button beside it.
- Q: What closes search besides the close button and Back? A: Pulling down at the top of the results, and tapping the empty space below them.
- Q: Must search show the school and role? A: No. Search combines every role the person holds in the current school.
- Q: Is there an app bar or tab bar while searching? A: No. Search covers both.
- Q: How are actions offered? A: On the best hit, with «المزيد» for the rest, and action first then the person.

### Session 2026-12-22 (stage 2)

- Q: After choosing a dated lesson for «غياب مريم أمس», how far does the register go? A: It opens with the pupil highlighted and "absent" suggested. One tap records the mark. Nothing is marked before that tap, because registers save each mark at once.
- Q: Which commands read a typed date? A: Attendance, timetables, lesson cancellation, rescheduling and cover, and reporting a teacher's absence.
- Q: What does "third year" mean in an audience? A: The groups whose name matches, each one and all of them together. No year-level field is added.
- Q: How is stage 2 delivered? A: One pull request covering server, web, Android and iPhone.

## User Scenarios & Testing

### User Story 1 - Find the right person or task (Priority: P1)

A school member can start with the words they know without learning the navigation or a command syntax.

**Independent test** — Search as four members of the same fictional school, including two pupils called Maryam and a guardian linked to only one.

1. **Given** a director with attendance and tuition grants, **when** they type مريم, **then** the two pupils appear with distinguishing class labels before inferred actions. Choosing either pupil reveals that pupil's available actions.
2. **Given** a teacher assigned both classes, **when** they choose إضافة ملاحظة then a pupil, **then** the same draft opens as for ملاحظة مريم بن سالم or مريم بن سالم ملاحظه. Back restores the preceding choice.
3. **Given** the linked guardian, **when** they search مريم, **then** they see only their child and permitted tasks. An unrelated pupil produces the ordinary no-match state.
4. **Given** a finance officer with tuition access only, **when** they search غياب مريم then دفع مريم, **then** the first returns no attendance operation and the second offers eligible payment workflows.

### User Story 2 - Describe a dated task (Priority: P1)

A teacher can reach the correct occurrence of a lesson, even when working after midnight or correcting a previous register.

**Independent test** — Use a school whose local date differs from the device date. Give the only eligible Maryam two lessons yesterday, one with a submitted register.

1. **When** the teacher enters غياب مريم أمس, **then** show yesterday's school date and the eligible lessons with times. Choosing the open register highlights Maryam and suggests her absence. Nothing is recorded until the teacher taps the mark; other rows and submission state stay unchanged.
2. **When** they choose the submitted register, **then** offer the existing attributed correction if allowed. Outside the correction window, offer only permitted viewing or escalation.
3. **When** a member types جدول أحمد غدا, **then** open the authorised timetable for tomorrow with its date visible. A holiday shows an empty day without moving to another date.

### User Story 3 - Record money against the right account (Priority: P1)

A finance officer can carry a pupil and amount into payment entry without retyping either.

**Independent test** — Use two eligible payers for Ahmed, a sibling with another payer and a school with a different currency precision.

1. **When** the officer enters دفعة أحمد 5000 or ٥٠٠٠ دفعة احمد, **then** show the same amount in school currency and require a payer choice. Selecting Ahmed alone allocates nothing.
2. **When** the officer chooses a payer, **then** show only eligible charges, require payment details and preview allocations and unapplied credit. Cancelling leaves the ledger and receipt sequence unchanged.
3. **When** the amount has excess precision or conflicts with another amount, **then** ask for a corrected amount while retaining Ahmed. A repeated confirmation after an interrupted response must yield at most one payment.

### User Story 4 - Reach the intended audience (Priority: P1)

An authorised publisher can prepare a message to guardians without building the audience class by class.

**Independent test** — Use two third-year groups with one shared guardian and one ended relationship.

1. **When** the publisher types رسالة لأولياء الثالثة, **then** show eligible matching groups and require a choice between individual groups and the whole eligible year when ambiguous. Show selected labels, school and unique reach. The shared guardian counts once for an ordinary notice and the ended relationship counts zero.
2. **When** they enter رسالة الثالثة, **then** ask which recipient type they mean. Never silently broaden the audience or create a discussion room.
3. **When** membership changes after preview, **then** require a fresh review before sending, even if the total is unchanged. Cancelling sends nothing.

### User Story 5 - Make frequent work faster (Priority: P2)

A member can reach a common task without typing and can override the suggested context.

**Independent test** — Give a teacher two active assignments and a pending register. Use a second account with no prior use.

1. **When** the teacher opens Spotlight, **then** surface the current register. For غياب مريم, changing the active lesson from Third A to Fourth B reverses the order of the two equivalent matches. Neither absence is recorded.
2. **Given** Ahmed's profile, **when** an authorised officer enters دفع, **then** offer Ahmed's payment form. Adding مريم replaces Ahmed. Removing the name restores the visible profile context.
3. **When** a member pins a permitted task, **then** it appears on their other signed-in devices in that school and role. Unpinning, resetting usage and losing access each remove the corresponding influence. No preference transfers to the second account.

### User Story 6 - Search and act from the bottom of the phone (Priority: P1)

A member opens search on a phone and can type, read results and start a task with one hand, without the keyboard jumping.

**Independent test** — As a director on an iPhone and an Android phone, with enough results to scroll.

1. **When** they open search, **then** the keyboard and suggestions appear at once: up to four tiles, then a list, with the field above the keyboard, a close button beside it and no app bar or tab bar.
2. **When** they type a pupil's name, **then** the best hit shows that pupil with up to three permitted actions and «المزيد».
3. **When** they choose a task first, **then** it shows as a removable choice in the field and the eligible people are listed.
4. **When** they drag the results, **then** the keyboard closes once, the field and close button stay visible, and the keyboard returns only when they tap the field.
5. **When** they use the close button, **then** search closes; **when** they use Android Back, **then** search unwinds one step at a time. Either way they finally return to the previous page at the same scroll position.
6. **Given** a person who is a teacher and a parent in this school, **when** they type a name in either role, **then** entries from both appear, those from the other role labelled, and choosing one switches role before opening. A person with one role sees no labels.

### Edge Cases

- A teacher who is also a parent changes roles while a search is pending. Late results, drafts, counts and suggestions cannot cross the switch.
- A cover assignment expires between selection and review. Remove the inaccessible target and block the operation without revealing its current details.
- A name differs by one letter from another valid name. Keep the exact match first. A spelling suggestion always requires selection.
- A group number, receipt number or date could be an amount. Keep the number unresolved until its meaning is clear.
- The connection drops after confirmation. Show pending or unknown status and check the outcome before offering a retry. Never replay a command automatically.

## Requirements

### Functional Requirements

#### Entry and interaction

- **FR-001** Provide one school-scoped field on desktop and responsive web, Android and iPhone. Reuse the web rail and School search. Add a visible phone Home entry and a reachable search control from school pages. Keep school and role visible throughout. Preserve local page filters and manual web search.
  *Amended 2026-12-23*: the search surface itself need not show school or role; the pages it opens do.
- **FR-002** Open a centred desktop dialog or a bottom sheet on narrow screens and phones. Focus the field on explicit opening. Support Ctrl/⌘ K where available, arrows to highlight, Enter to open, a visible way to browse a record's actions and Tab as a shortcut to them. Keep keyboard exit possible. Escape, Back and dismissal gestures unwind one step, then restore focus, scroll and prior work. Protect unsaved edits. On phone homes the entry is a search button at the end of the school header; the school name alone then opens the account and school switcher, without a chevron. The desktop rail is unchanged.
  *Amended 2026-12-23*: on Android and iPhone, search covers the whole screen, with no app bar, title or tab bar. On phones and narrow web the field sits below the results, above the keyboard when it is open, with a close button beside it that always closes search; clearing the typed words is the field's own clear button. Narrow web stays a bottom sheet; the desktop dialog is unchanged. Pulling down at the top of the results while the keyboard is closed, or tapping the empty space below them, also closes search. A first drag only closes the keyboard.
- **FR-003** Apply school branding, Arabic RTL reading and focus order, translated copy, isolated mixed-script values and school date and digit preferences. Support enlarged text, screen readers, keyboard-only use and one-handed touch. Keep input and first result reachable above the keyboard. Announce loading, count, selection, failure and empty states without moving typing focus.
  *Amended 2026-12-23*: dragging the results on a phone closes the keyboard once. The field and close button stay in place, and nothing but a tap on the field or choosing a task that needs typing brings the keyboard back. Scrolling never takes focus.
- **FR-004** Refresh record matches after a brief pause starting by two characters. Show task and page matches from the first character. Only the latest query and context may populate results. Clearing restores shortcuts. Distinguish no results from unavailable search, provide retry and retain permitted input. Offline, keep safe navigation available and require fresh access before showing protected records or acting.

#### Coverage and matching

- **FR-005** Search the following records and offer the listed actions whenever the owning school workflow permits them. Preserve service, family, staff, room, announcement and directory coverage from 025 and 033. Replace the separate people-search handoff in 033 FR-007 with inline matches and a route to the full directory carrying the query.

| Target | Discoverable destinations and actions |
|---|---|
| Pupil | Profile, timetable, attendance, behaviour note, guardian presence request, guardian contact, memorisation progress, payment, receipts |
| Family, guardian or payer | Profile, linked children, permitted call or conversation, account and statement |
| Guardian, for their own family | Progress, attendance and week of a child, writing to the school about a child they may ask about, statement (payers only) |
| Teacher or staff member | Profile, timetable, absence, cover assignment, message |
| Group or year | Roster, register, extra session, timetable, audience selection |
| Dated lesson | Register, cancellation, rescheduling, cover |
| Room | Schedule and availability |
| Payment or receipt | View, reprint, initiate linked correction |
| Announcement or conversation | Open permitted item, view acknowledgements, reply through the existing channel |
| School | Enrol pupil, invite staff, create group, publish notice, open authorised services including Messages, notifications, settings and finance |

*Amended 2026-12-31 (066 FR-041 to FR-043)*: the director and administrator are also offered adding an extra lesson and changing the timetable, alone or on a group or a teacher. A group, teacher, day and typed time fill the new lesson.

*Amended 2026-12-22 (038 FR-052)*: cancellation is also offered on a group and on a teacher, then asks which dated lesson. Teachers get it for lessons they may cancel (038 FR-049). It opens the cancel confirmation directly, not the change form.

- **FR-006** Each action must have a localised verb, recognised synonyms, eligible target kinds, required information, availability rules, destination and confirmation behaviour. A new school workflow must declare its searchable entry or document why it cannot be launched here. Selecting an action with missing information opens the next relevant choice. Never ask again for an unambiguous valid value.
- **FR-007** Accept names, actions, destinations and combinations in either order. Preserve entered spelling. Match with or without Arabic diacritics, tatweel, common alef, ya and ta marbuta variants and either digit set. Recognise school vocabulary and aliases including غايب / غياب / absence, خلاص / دفع / paiement and جدول / emploi du temps. Recognise attached prepositions in لأولياء without changing stored names.
- **FR-008** Show a proposed correction for a single inserted, deleted, substituted or transposed letter in a word of at least four letters when no complete direct match exists. Label it and require explicit choice. Never correct numbers, identifiers, dates or amounts this way.
- **FR-009** Retain recognised parts as editable choices. Resolve missing or conflicting action, person, group, session, date, amount and audience in place. Never silently drop an unrecognised qualifier, combine multiple write commands or pick a duplicate by rank. Show full name and permitted distinguishing details. If still indistinguishable, require further identification.

#### Ordering and personalisation

- **FR-010** Exclude unavailable candidates before ranking, counting, suggesting spellings or offering more results. Order complete exact matches, complete alias or prefix matches, partial matches, then spelling suggestions. Within a tier, rank by the following points. Break ties by direct record before inferred action, then school-language alphabetical order and stable identity. Keep a direct name match ahead of actions inferred from that name alone.

| Signal | Proposed acceptance baseline |
|---|---|
| Text, 50 | Average the strongest match per typed word, rounded to the nearest whole point. Exact 50, alias 46, prefix 41, contained fragment 30, unmatched 0. Cap inferred name-only action text at 39. |
| Intent, 20 | All supplied terms accounted for 20, action inferred from name alone 10, unresolved qualifier 0. |
| Context, 15 | One boost for the current pupil, active class or relevant finance task. An explicit conflicting target removes the implied choice. |
| Use, 10 | The four most frequently opened eligible tasks receive 10, 8, 6 and 4 respectively. Break frequency ties by most recent opening. Unused tasks receive zero. |
| Urgency, 5 | Pending attendance for the active lesson receives 5. |

- **FR-011** With no query show the current pending register if applicable, then pinned tasks in chosen order, then frequent and role-relevant shortcuts without duplicates. Start with attendance and notes for teaching, payment and receipts for finance, child progress and communication for families, enrolment and school operations for directors. With a query, label the best match and group remaining matches by kind in order of each group's strongest match. Initially show at most three records, three actions and two pages including the best match. Offer all permitted matches.
  *Amended 2026-12-23*: with no query, up to eight entries show; on phones the first four are tiles and the rest a list. «عرض الكل» adds the other results to the same list, with no back row. A task or person chosen is left through its removable choice in the field, or Back. When the best match is a person, it carries up to three of that person's permitted actions, in FR-010 order, and «المزيد» for all of them; these are the actions counted in the initial limit. When the words name both a task and a person, that task is the best match. A task chosen before its target, or a person being browsed, shows as a removable choice in the field.
  *Amended 2026-12-29*: a page row is left out when a task row of the answer opens the same thing, and a child is named, never called «ابني».
  *Amended 2026-12-29*: on Android and iPhone the receipts task is not offered until those apps show receipts (006). A tuition holder who may not search guardians finds payers, and the row opens the payer account.
  *Amended 2026-12-31 (066 FR-041)*: before typing, the office sees «إضافة حصة استثنائية» and «تغيير الجدول» first, after a register waiting and pinned tasks.
- **FR-012** Allow pinning, reordering and removing task types, disabling usage ranking and clearing usage across devices. Remove these preferences and usage records on membership retirement under the school retention policy. Keep only task preferences, counts and last-opened times per member, school and role to support ordering. Count intentional task openings only. Never store targets with pins. Disabling usage stops collection and removes its influence. Clearing deletes counts and times.

#### Expressive commands and review

- **FR-013** Resolve أمس, اليوم, غدا and explicit school-format dates in the school timezone. Show the absolute date and weekday before acting. Typed dates apply to attendance, timetables, lesson cancellation, rescheduling and cover, and teacher absence; a date on any other task stays visible as unresolved. Explicit dates are Gregorian: day/month, day/month/year, year-month-day or day and month name. Ask about ambiguous, invalid or conflicting dates. Keep a resolved date fixed across midnight and require renewed review if its relative meaning changes. Missing dates follow the destination's visible default.
- **FR-014** For attendance resolve the dated enrolment, daily or lesson register, assignment and correction rights under 004, 027 and 028. Offer eligible occurrences with group, subject and time. The register opens with the pupil highlighted and the mark suggested, and records nothing until the person taps it. Never invent a session, overwrite a mark or submit the rest of the register. A submitted mark requires a linked correction with actor, time and reason.
- **FR-015** Interpret an unqualified payment amount in major units of the school's currency. Accept Western and Arabic-Indic digits and unambiguous school-format separators. Show the exact value and currency. Reject zero, negative, out-of-range, over-precision and conflicting currency values without rounding or conversion. Ask about ambiguous separators. Never infer a payment from a bare number.
- **FR-016** For a payment show pupil, eligible payer, date, method, reference, amount, explicit allocations and remaining unapplied credit under 006. Require an explicit payer choice where several qualify. Preserve closed-period rules, separate teacher pay, original receipts and linked reversals. Recording a payment never initiates a transfer.
- **FR-017** Distinguish private conversation, ordinary announcement and child-specific workflow. Ask when ambiguous. For a group notice resolve year, groups and recipient type. A year is the set of permitted groups whose name matches the typed words; offer each and all of them, listed by name. A notice prepared from the field is saved only when the person saves or sends it in the composer. Display removable selections, school, group labels and deduplicated reach under 005. Recheck recipients at send time, review changes and preserve the sent audience. Never merge child-specific items across pupils or route them into ordinary Messages. Preserve 031 conversation privacy.
- **FR-018** Navigation opens directly. A draft opens with editable selections. Before a consequential operation, show the exact target, effect and relevant values in the owning workflow, then require its explicit confirmation. Enter in search, opening a result, dismissing and reconnecting never commit, acknowledge or dial. Preserve existing call confirmation, audit and correction rules. Show success or recoverable failure and prevent duplicate effects on retry.

#### Access, privacy and parity

- **FR-023** *(added 2026-12-23, constitution III)* Search covers every role the signed-in person holds in the current school, on all surfaces. Each candidate, count and action is checked under the single role that grants it; no role's grant widens another's. An entry from a role other than the active one carries that role's label, and for a family role the child's name. The same person found through two roles appears once per role. Choosing such an entry switches the active role, which the destination shows, then opens it; if the role or grant has ended, nothing opens. Within an FR-010 tier the active role's entries come first. Idle shortcuts start with the active role's and then add the others'. Pins and usage stay per role. No entry, count or hint from another school appears. Director search through 026 stays limited to the director role.

- **FR-019** Restrict every result, hint, count, preview and action to the active school, role, current verified relationships and separate grants. Recheck on search, selection, review and execution. Directory access alone grants no contact, tuition or salary visibility. Never combine a teacher's assignments with their family access, except as FR-023 lists them side by side. On revocation or context change discard obsolete results, inferred choices and pending responses. Preserve only drafts allowed by the destination's isolation rules.
- **FR-020** Keep queries and temporary selections within the active search journey. Do not retain raw searches, names, amounts, contacts or query-derived history in logs, personalisation, shared links, device-wide search or the idle screen. Preserve required business records and audit history. Access failures for hidden records must reveal no more than an unknown record.
- **FR-021** Provide equivalent actions, ranking, access checks, error recovery and review on web, Android and iPhone. Respect 017 parity and 033 return navigation. Director search through 026 must support the same authorised discovery and interpretation. Keep existing execution permissions and confirmations. Personal shortcuts and interactive focus controls belong to the signed-in school interface.
- **FR-053** *(added 2026-12-29)* A phone app MUST NOT show a search row whose destination it has no screen for, or that the person may not open there. This covers results, tiles and quick actions.
- **FR-022** Searching, pinning and previewing generate no push, email or inbox event. A confirmed task retains only the owning feature's recipients, preferences, delivery, deduplication and demo mailbox behaviour under 037–041. Include fictional demo scenarios for ambiguous names, pending registers, role-specific usage and payer and audience boundaries. No new outbound channel.

### Key Entities

- **Search context** — one signed-in membership, role, school, visible destination and any current authorised selection or lesson.
- **Candidate** — a permitted record, destination or action with distinguishing display information and a match tier.
- **Proposed task** — one action with supplied, inferred and unresolved values. It expires with its search journey unless explicitly handed to a permitted draft.
- **Task preference** — a member's ordered pins, usage choice and resettable task-level usage within one school and role.

## Success Criteria

### Measurable Outcomes

- **SC-001** In a moderated Arabic usability test with at least four participants per role across the four example roles, at least 90% of assigned eligible tasks reach the correct record or prepared workflow within 15 seconds unaided. At least 80% rate ease of finding the task 4 or 5 out of 5.
- **SC-002** For every unambiguous example in stories 1–4, the intended result ranks first and opens in one selection after typing. All ambiguous examples require disambiguation before commitment. Zero wrong-person, wrong-day, wrong-amount or wrong-audience commitments in these scenarios.
- **SC-003** Across 100 trials per surface on representative pilot devices, at least 95% show a usable field within 100 ms of opening from a loaded page, shortcut changes within 50 ms and fresh record matches within one second of the last keystroke on a 150 ms round-trip connection. No outdated response replaces a newer query.
- **SC-004** All access tests pass across two schools, including an unrelated child, a sibling with another payer, expired cover, a dual-role member, revoked contact access and a switch during a pending request. For a member with several roles, every combined entry is one that some single role of theirs in this school already permits. Zero hidden results, counts, hints, preferences or unauthorised effects.
- **SC-005** The same eligible examples produce the same top result and review values across desktop, narrow web, Android and iPhone using both school styles and a second school's vocabulary, timezone, digits and currency. Complete the primary journeys by keyboard and screen reader, and at 320 CSS pixels with enlarged text without losing controls.
- **SC-006** In every cancellation, duplicate confirmation and interrupted-response scenario, the owning workflow records zero or one intended change, with no duplicate communication or receipt. Every correction preserves the original and its attribution.
- **SC-008** On iPhone and Android, across 20 open, type, drag and tap cycles, the keyboard never reopens without a tap or a chosen task, and the field and close button are never off screen.
- **SC-007** In the two-class fixture, switching active lessons reverses the two equivalent absence matches. With the second-most used task, the active match scores 98 and the other 78. Disabling usage removes eight points from each. Reset and pin changes survive reopening on another device without affecting a different role.

## Assumptions

- The [constitution](../../.specify/memory/constitution.md), 001–006, 010, 012, 017, 025–029, 031, 033 and 037–041 govern existing workflows. This feature changes discovery and preparation only. A listed task requires an eligible underlying workflow. Missing destinations must be identified during planning before claiming coverage.
- The [playground registry](../../design/mockups/044-spotlight/registry.js) illustrates grants and habits. Actual eligibility follows the destination. Proposed ranking weights and usability thresholds are acceptance targets pending pilot validation. The score inspector and simultaneous role comparison are design tools only.
- Scope includes structured combinations of supported words, names, dates, numbers and audiences. Free-form advice, chained operations, automatic execution, new business permissions, cross-school queries, online money collection and operating-system indexing are excluded.
- Review Arabic wording and local synonyms with school users. Planning will decide delivery slices, performance validation and technical design.
