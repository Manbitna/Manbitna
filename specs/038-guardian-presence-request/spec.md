# Feature Specification: Guardian Presence Request

**Feature**: 038-guardian-presence-request
**Created**: 2026-12-20
**Status**: Draft
**Input**: The office asks a pupil's guardian to come to the school, urgently (teacher absent and
session cancelled, medical emergency, pupil finished and must leave) or not (a meeting with proposed
slots). Includes a group request from the 004 cancel flow, guardian answers, escalation to a call and
the hand-over. Source of truth: the approved mockups `design/mockups/038-guardian-presence-request/`
(index.html, NOTES.md) and the review page `design/mockups/038-040-review/index.html` ("Decided in
review" and "Founder design rules", 2026-12-20).

## Clarifications

### Session 2026-12-20

Eight answers from the founder: six asked in this session (one more than the usual clarify cap,
because the review left six decisions open) and two in the Plannotator Inbox (a follow-up that refines
the fourth, and the MCP reason after the 038–040 cross-check).

- Q: What is stored and shown for the medical-emergency reason? → A: Keep «حالة صحية طارئة». It is
  health data about a named child (GDPR Art. 9), so it carries a written justification, a retention
  limit and restricted visibility (FR-003, FR-035).
- Q: Do urgent request pushes ignore the guardian's in-app notification switches? → A: Yes. Urgent
  requests are a mandatory category with no in-app off switch; operating-system settings still apply.
  Non-urgent follows preferences (FR-029).
- Q: Do co-guardians see each other's answer? → A: Yes: name, answer and arrival time, never phone
  numbers (FR-016).
- Q: Are some pupils left out of the group request because they may go home alone? → A: Only adults
  are left out automatically; every other pupil without another session that day is included
  (FR-012). Superseded in part by the next answer, which defines "adult".
- Q: Does "skip only the adults" mean 002's adult-learner indicator or age 18+ from the date of
  birth? → A: Both: a pupil is left out when either the adult-learner indicator is set or they are
  18 or over on the day (Plannotator Inbox, founder, 2026-12-20) (FR-012).
- Q: Who may send? → A: Director and administrators only; the urgent follow-up owner and backup
  may track, call and hand over when they hold one of those roles (FR-005 request handlers). A cover coordinator without one of those
  roles cancels without the group request option; teachers never send (FR-005).
- Q: When does an urgent request escalate? → A: After 10 minutes without any answer by default, a
  school setting bounded 5–30 minutes; the backup after the same delay again; «اتصلوا بي» escalates at
  once (FR-027).
- Q: Does the director's AI connection (MCP) get the reason of an urgent request? → A: No, for every
  urgent request, so the medical label never reaches an outside AI service; the director reads it on
  the web or phone (Plannotator Inbox, founder, 2026-12-20) (FR-039).
- Q: How do requests show on the office home? → A: As card types in the office home's shared "needs attention" list (027 FR-028 to FR-033, 033 FR-020), on web and phone, instead of this feature's own pattern (Plannotator Inbox, founder, 2026-12-20) (FR-046).

## User Scenarios & Testing *(mandatory)*

Story used throughout (fictional demo school «مدرسة النور النموذجية»): Sunday 20 December 2026,
10:05. Teacher أمينة بوزيد is absent; the office cancels «الأولى أ» (10:30–12:00) and asks the
guardians of its 18 pupils to come. آدم خليفي (الثالثة أ) has a medical emergency; his mother opens
the request but does not answer, and after 10 minutes the urgent follow-up owner سمير بوشامة is
prompted to call. The director invites لينا عمراني to a meeting about إلياس's memorisation; she picks
a slot.

### User Story 1 - Urgent request for one pupil (Priority: P1)

From a pupil's page (guardians tab), the office sends an urgent presence request with one preset
reason: teacher absent and session cancelled, medical emergency, or pupil finished their programme
and must leave. An optional note may say where the pupil waits. Each selected guardian gets a
reason-free push and, once in the app, the request detail with the reason and three answers:
«أنا قادم/ة» with an arrival time, «سيأتي شخص آخر», «اتصلوا بي». The office follows answers on the
tracking page, calls when needed, and records «سُلِّم» when the pupil is collected, which closes
the request.

**Why this priority**: an unattended pupil in an emergency is the case the school cannot handle
today except by phoning one number after another.

**Independent Test**: In the demo school, send an urgent request for آدم خليفي, answer «أنا قادمة ·
30 د» as زينب خليفي on a phone, record the hand-over, and check every step in the request history.

**Acceptance Scenarios**:

1. **Given** a pupil with two linked guardians, one receiving attendance updates and one not,
   **When** the office opens the compose screen, **Then** the guardian receiving attendance updates is
   selected, the other can be added, and each shows their 002 flags (verified number, app active).
2. **Given** an urgent request is sent, **When** the push reaches the guardian's lock screen,
   **Then** it shows only the school name and «طلب عاجل: نرجو حضوركم إلى المدرسة» (037 FR-017),
   with no reason and no child name.
3. **Given** the guardian opens the push, **When** the app opens, **Then** it shows the request
   detail directly (never the الرسائل tab), with the reason, the waiting place, the three answers and
   a one-tap call to the school.
4. **Given** the guardian answers «أنا قادمة» with 30 minutes, **When** the office views tracking,
   **Then** the row shows «قادمة · خلال 30 د» and the request history records the answer, its actor
   and time.
5. **Given** a guardian answered and then changes the answer, **When** the office views tracking,
   **Then** the latest answer shows and the earlier one stays in the history.
6. **Given** the pupil is collected, **When** the office records «سُلِّم» with who collected the pupil,
   **Then** the request closes, the guardian's Home card disappears, and the request moves to
   «السابقة» on the child's page.

---

### User Story 2 - Group request from a cancelled session (Priority: P1)

When the office cancels a session in the 004 cover flow, the confirmation offers, ticked by default,
"ask the guardians to come and collect their children". Pupils who still have another session that
day, and adult pupils (FR-012), are left out and counted. An optional waiting place defaults to «مكتب الإدارة». The office sees
the message as guardians will read it, then confirms the cancellation and the request together. The
cancelled row on «حصص اليوم» keeps one line with the «ملغاة» chip and one link «ردود الأولياء 13/18»
that opens the group tracking page.

**Why this priority**: teacher absence is the most frequent reason pupils must be collected early,
and 004 FR-010 currently sends families nothing when a session is cancelled.

**Independent Test**: Cancel «الأولى أ» in the demo school with the option ticked, answer as three
guardians with different answers, and check the counts, the order of rows and the hand-overs on the
tracking page.

**Acceptance Scenarios**:

1. **Given** the cancel confirmation for «الأولى أ», **When** it opens, **Then** the request option is
   ticked, shows the pupil count, the guardian count, the guardians without the app, and the pupils
   excluded (another session later today, or adult per FR-012) with the reason.
2. **Given** the waiting place is left empty, **When** the request is sent, **Then** guardians are
   told to come to «مكتب الإدارة»; **Given** the office types another place, **Then** that place is
   shown instead.
3. **Given** the office unticks the option, **When** it confirms, **Then** the session is cancelled
   exactly as in 004 and nothing is sent to families.
4. **Given** a group request is running, **When** the office opens «حصص اليوم», **Then** an urgent
   strip lists running requests above the sessions table, the rail shows a badge, and the cancelled
   row stays one line with «ردود الأولياء» followed by answered/total.
5. **Given** the group tracking page, **When** it loads, **Then** rows are sorted by what needs
   action (asked to be called, not reached, no answer, then on the way, someone else, handed over),
   with counts by answer at the top, one line per pupil.

---

### User Story 3 - Escalation to a call (Priority: P1)

When nobody answers an urgent request within the escalation delay, or a guardian answers
«اتصلوا بي», the urgent follow-up owner (005 FR-021) is alerted to call, and the backup after a
further delay. Guardians who cannot receive a push (no app, no active device) appear on the call
list from the start. Calls use the existing 002/004 call sheet and are logged with their outcome.

**Why this priority**: push is an accelerator, never the only channel (constitution VII); the call
is what guarantees someone is reached.

**Independent Test**: Send an urgent request in the demo, answer nothing, advance the clock past the
delay, and verify the follow-up owner's alert, the call from tracking and the logged outcome.

**Acceptance Scenarios**:

1. **Given** an urgent request with no answer after the delay, **When** the delay passes, **Then**
   the urgent follow-up owner gets a push and the request's card is first in the office home's
   «يحتاج انتباهك» list (027 FR-030) with «اتصال» as its action (FR-046).
2. **Given** a guardian answers «اتصلوا بي», **When** the answer is recorded, **Then** escalation is
   immediate for that guardian.
3. **Given** a guardian has no app, **When** the request is sent, **Then** the tracking row shows
   «لم يصله إشعار» with a call button immediately.
4. **Given** a staff member without the contact permission, **When** they view tracking, **Then**
   they see answers but no numbers and no call action.
5. **Given** a call is made from tracking, **When** the outcome is recorded (تم الرد، لا رد، رقم
   خاطئ، تُركت رسالة), **Then** it appears in the request history with actor and time.

---

### User Story 4 - Guardian finds and answers requests (Priority: P2)

A guardian sees an open request as an action card on Home (urgent until hand-over, non-urgent until
answered or past its reply-by date), and every request for a child under «طلبات المدرسة» on that
child's page (current first, then past). A request never appears in الرسائل. «سيأتي شخص آخر» asks
for the person's name, relationship to the child and arrival time, and warns that the person will be
asked for ID at hand-over.

**Why this priority**: the guardian must be able to find an open request again after dismissing the
push; without a place to live, an unanswered request is lost.

**Independent Test**: As لينا عمراني on Android and iPhone, open a request from its push, from the
Home card and from the child's page, answer «سيأتي شخص آخر», and check nothing appears in الرسائل.

**Acceptance Scenarios**:

1. **Given** an open urgent request, **When** the guardian opens Home, **Then** it is pinned above the
   child's day with its state («ينتظر ردّكِ» or «ردّكِ: قادمة خلال 30 د») and a «تغيير الرد» action.
2. **Given** the request is handed over, **When** the guardian opens Home, **Then** the card is gone
   and the child's day shows who collected the child and when.
3. **Given** a guardian of two children, **When** they open each child's page, **Then** «طلبات
   المدرسة» lists only that child's requests.
4. **Given** «سيأتي شخص آخر», **When** the guardian sends name, relationship and arrival time, **Then**
   the tracking row shows «سيأتي: يوسف بلقاسم (العم)».

---

### User Story 5 - Non-urgent request with slots (Priority: P2)

The office invites a guardian to the school with a subject, free text, and either proposed slots or
"the guardian proposes a time", plus a reply-by date. The guardian picks a slot, proposes another, or
replies privately. After the reply-by date without an answer, the request gets a card in the office
home's «يحتاج انتباهك» list (FR-046). No escalation applies.

**Why this priority**: useful and frequent, but never time-critical.

**Independent Test**: Send a meeting request to لينا عمراني with three slots, choose one on the
phone, and check the office sees the chosen slot.

**Acceptance Scenarios**:

1. **Given** a non-urgent request with three slots, **When** the guardian opens it, **Then** they can
   pick one slot, propose another (if the office allowed it), or reply privately (005 FR-013).
2. **Given** the reply-by date passes without an answer, **When** the office opens its home,
   **Then** the request has a card in the «يحتاج انتباهك» list (FR-046).
3. **Given** a non-urgent request, **When** its push arrives, **Then** it follows the guardian's
   optional-category preference and opens the request detail.

---

### User Story 6 - Office on the phone (Priority: P2)

On the office phone app (033 layout), Home shows the shared «يحتاج انتباهك» list (033 FR-020): an
escalated request first with a direct call action, and a group request as one progress card (FR-046). The tracking page per request shows each
guardian's state, call buttons, the history, and «سُلِّم التلميذ».

**Independent Test**: As سمير بوشامة on Android and iPhone, open the escalated request from the push,
call the mother, record the outcome and the hand-over.

**Acceptance Scenarios**:

1. **Given** an escalated request, **When** the follow-up owner opens office home, **Then** it is the
   first card, with the pupil, the time without answer and «اتصال بالأم».
2. **Given** the same actions on Android and iPhone, **When** compared, **Then** screens, order,
   labels and outcomes match (017 FR-003).

---

### Edge Cases

- Guardian link ended, pupil archived or transferred while the request is open: the guardian loses
  access at once (re-checked at read time) and the office sees the row as no longer reachable.
- Both guardians answer «أنا قادم/ة»: both answers are kept; the office sees both on the row.
- A guardian answers after the hand-over: the answer is refused with "already collected" and nothing
  changes.
- The office cancels a request (wrong pupil, situation resolved): a reason is required, guardians see
  «أُلغي الطلب» on the detail, the Home card disappears, history keeps everything.
- The session cancellation is itself reversed: the request is not withdrawn automatically; the office
  is prompted to cancel it with a reason.
- A second urgent request for the same pupil while one is open: the office is shown the open one and
  cannot create a duplicate.
- Push fails, no permission, or app not installed: the request detail is still on Home and the child's
  page when the guardian opens the app, and the guardian is on the call list.
- Lock-screen quick reply «أنا قادم/ة» records "coming, no arrival time" and needs the phone unlocked.
- A pupil whose guardians are all unreachable (no app, unverified number): the compose screen warns
  before sending; the request is still recorded so calls are logged against it.
- A teacher who is also a guardian of the pupil: they receive the request as a guardian and still cannot
  send one as a teacher.
- Adult pupil (FR-012) in a cancelled group: left out of the group request and listed as such; the office can
  still send a single request to their guardians from the pupil page if any are linked.
- A cover coordinator who is not director or administrator cancels a session: the cancel confirmation
  shows no request option, exactly as in 004.
- A school assigned the urgent follow-up to a teacher: for presence requests that teacher gets no
  escalation and sees no request or reason; an administrator, then the director, is alerted instead
  (FR-005, FR-027).
- Demo build: every push goes to the visitor's demo mailbox; nothing is sent externally.

## Requirements *(mandatory)*

### Functional Requirements

**Request and reasons**

- **FR-001**: A presence request MUST concern exactly one pupil and be either urgent or non-urgent. A
  group request is a set of per-pupil requests created together and tracked on one page.
- **FR-002**: An urgent request MUST carry exactly one preset reason: teacher absent and session
  cancelled; medical emergency; pupil finished their programme and must leave. There is no free-text
  reason. An optional note (max 280 characters) MAY add where the pupil waits, with the existing hint
  «لا تكتب تفاصيل صحية أو طبية.».
- **FR-003**: The medical-emergency reason MUST be stored and shown as «حالة صحية طارئة». Because it
  is health data about a named child (GDPR Art. 9; Algerian Law 18-07 sensitive data), it MUST be
  visible only to the request handlers (FR-005) and the recipient guardians of that pupil; never to
  teachers, finance officers or other families, and never in a push, lock screen, log, printed list,
  export or MCP result (FR-025, FR-039). This spec is the separate spec that 002's Assumptions require
  before any health information is stored; it justifies one preset label and nothing more. The plan
  MUST record the written justification (families react faster when told it is a health emergency)
  and a retention limit for this label, no longer than FR-035's period. No medical detail beyond the preset label is stored:
  no free text reason, and the note keeps its «لا تكتب تفاصيل صحية أو طبية.» hint.
- **FR-004**: A non-urgent request MUST carry a subject, a message, and either up to five proposed
  slots (with or without "guardian may propose another") or "guardian proposes", and a reply-by date.

**Senders and recipients**

In this spec "the office" means the director and administrators. 038 does not use "the direction".

- **FR-005**: Only the director and administrators MAY send or cancel a request. The group request
  from a cancellation is sent by whoever confirms the cancellation, if they hold one of those roles.
  Teachers MUST NOT send. Sending needs no contact permission. The **request handlers** are the
  director and administrators, which always includes the urgent follow-up owner and backup when they
  hold one of those roles (the 005 FR-021 default). If a school assigned the urgent follow-up to a
  person holding neither role, that person is not a request handler for presence requests, and FR-027
  escalates to an administrator, then the director, instead. Request handlers MAY see requests and their reasons, track answers, send reminders,
  call (with the contact permission, FR-024), record call outcomes and record the hand-over. No other
  role sees a presence request, its banner, strip, badge or reason; in particular teachers and
  finance officers see none of them on the pupil page or anywhere else.
- **FR-006**: Urgent: every currently linked guardian flagged to receive attendance updates (002
  FR-005) MUST be selected by default, in contact-priority order; the office MAY add the other linked
  guardians. Non-urgent: the first-priority guardian is selected; others are optional. This narrows
  the default of 005 FR-029; adding and unticking guardians, the per-pupil check and the no-recipient
  flag follow 005 FR-030, and per-pupil copies follow 005 FR-031. Recipients are guardians only
  (005 FR-035).
- **FR-007**: Guardians without the app or an active device MUST still be selectable and MUST appear
  on the call list from the moment the request is sent.
- **FR-008**: At most one open urgent request per pupil.

**Group request from a cancellation (004)**

- **FR-009**: The 004 cancel-session confirmation MUST offer the group request, ticked by default,
  showing pupil count, recipient count, guardians without the app, and the pupils excluded (another
  session later that day, or adult per FR-012), who receive nothing.
- **FR-010**: The group request MUST offer an optional waiting place; when empty, guardians are told
  to come to «مكتب الإدارة». It MUST show a preview of the guardian's in-app text before confirming.
- **FR-011**: Unticking the option MUST leave the 004 cancellation unchanged and send nothing.
- **FR-012**: An adult pupil MUST be left out of the group request automatically. A pupil is adult
  when 002's adult-learner indicator is set (002 FR-001) or when they are 18 or over on the day of the
  request, computed from the stored date of birth in the school's timezone; a pupil with no date of
  birth is adult only by the indicator. No other pupil is left out for going home alone; 038 adds no
  "may leave alone" flag. Every excluded pupil MUST be listed on the confirmation with the reason
  (adult learner, 18 or over, or another session later that day), so the office can spot a wrong birth
  date before confirming.

**Guardian answers**

- **FR-013**: Urgent answers MUST be: «أنا قادم/ة» with an arrival time of 15 min, 30 min or 1 hour;
  «سيأتي شخص آخر» with full name, relationship to the child and arrival time; «اتصلوا بي». Strings are
  gendered by the guardian's sex.
- **FR-014**: Non-urgent answers MUST be: pick a proposed slot; propose another day and time (when
  allowed); reply privately to the office (005 FR-013).
- **FR-015**: Each guardian has one current answer per request. Changing it adds a new answer record;
  earlier answers stay in history. No answer is accepted after the request is closed.
- **FR-016**: Each recipient guardian MUST see, on the request detail, the other recipient guardians
  of the same pupil with their current answer and arrival time (e.g. «زكرياء: قادم · خلال 15 د»),
  never their phone number. Guardians of other pupils in a group request see nothing of each other.
- **FR-017**: The guardian MUST be able to call the school from the request detail in one tap.

**Where the guardian sees it (founder option A)**

- **FR-018**: A presence request is a child-specific item type (005 FR-032). Its Home card (005
  FR-033) stays open: urgent until hand-over or cancellation, non-urgent until answered, cancelled or
  past its reply-by date.
- **FR-019**: The child's page list (005 FR-033) is titled «طلبات المدرسة» and shows each request's
  outcome (who collected the child, chosen slot, cancelled).
- **FR-020**: Never in الرسائل (005 FR-033); the push opens the request detail (005 FR-034, 037
  FR-021). No guardian- or office-facing copy may say the request goes to or sits in the inbox or the
  school mailbox.

**Office tracking, calls and hand-over**

- **FR-021**: The office MUST see per request and per group: counts by answer (on the way, someone
  else, asked to call, no answer, not reached, handed over) and one row per pupil sorted by what needs
  action. Rows are one line (guardian name and relationship, answer, time since); opened times, calls
  and co-guardians are on the request history.
- **FR-022**: The action that opens tracking MUST read «ردود الأولياء» followed by answered/total
  (e.g. «ردود الأولياء 13/18») on the Today row, the Today strip, the pupil-page banner and the office
  phone home.
- **FR-023**: «حصص اليوم» MUST show an urgent strip above the sessions table and a rail badge while
  any urgent request is open; each row stays one line.
- **FR-024**: Calling from tracking MUST use the 002/004 call sheet, require the contact permission
  (002 FR-012), show name and relationship before dialling, and record the outcome as a 004 FR-024
  contact event linked to the request.
- **FR-025**: «سُلِّم» MUST record who collected the pupil (a recipient guardian, or the person named
  in «سيأتي شخص آخر», or another person named by the office), the time and the staff member, and
  close that pupil's request. The office MAY print the group's collection list: pupil, guardians asked,
  answer and collector, never the reason. Each print is recorded in the request history with actor
  and time.
- **FR-026**: The office MAY close a settled non-urgent request (the meeting took place or was
  arranged). The office MAY cancel an open request with a required reason; guardians see it as
  cancelled and, for an urgent request, get a push (FR-028).

**Escalation**

- **FR-027**: An urgent request with no answer from any recipient after the escalation delay, or any
  «اتصلوا بي» answer (immediately), MUST alert the urgent follow-up owner (005 FR-021), then the backup
  after the same delay again if no call has been logged; an owner or backup who is not a request
  handler (FR-005) is replaced by an administrator, then the director. The delay is a school setting, default 10
  minutes, bounded 5–30 minutes. Non-urgent requests never escalate.

**Push and notification categories (constitution VII; 037)**

- **FR-028**: Push events, recipients and categories:

  | Event | Recipient | Category |
  |---|---|---|
  | Urgent request sent, or office reminder while unanswered | Saved recipients still linked, with an active device | «طلبات الحضور العاجلة» (mandatory) |
  | No answer after the escalation delay, or answer «اتصلوا بي» | Urgent follow-up owner, then backup | «طلبات الحضور العاجلة» (mandatory) |
  | Urgent request cancelled by the office | Saved recipients still linked | «طلبات الحضور العاجلة» (mandatory) |
  | Non-urgent request sent, or office reminder while unanswered | Saved recipients still linked | School notices (optional) |

  These are 037's inventory rows for 038. Other answers produce no push to the office; they update
  tracking. Private replies use 037's private-messages row.
- **FR-029**: Urgent pushes use the mandatory category «طلبات الحضور العاجلة» with no in-app off
  switch (037 FR-015) and its platform presentation (037 FR-016). Non-urgent pushes follow the
  school-notices preference (037 FR-018).
- **FR-030**: Push wording follows 037 FR-017 (urgent, guardian, staff escalation and cancellation) and 037 FR-018
  (non-urgent, «لديك تنبيه جديد من المدرسة.»): no reason, child name, note, waiting place or slot.
- **FR-031**: Lock-screen quick replies («أنا قادم/ة», «اتصلوا بي») MUST require the phone to be
  unlocked; «أنا قادم/ة» from the lock screen records "coming, no arrival time".

**History, access and data**

- **FR-032**: Each request MUST keep an append-only history: sent (by whom, to whom, reason), each
  delivery attempt and open, each answer and change of answer, each call and its outcome, escalations,
  hand-over, cancellation with reason. Nothing is edited in place; a correction is a new record with
  actor, time and reason (constitution IV).
- **FR-033**: A guardian MUST see only requests for children they are currently linked to; another
  family MUST NOT see, open or answer a request, nor learn of it through counts or names. Access is
  re-checked when the request is read and answered (constitution III).
- **FR-034**: All data is scoped to one school; a user of school A MUST NOT read or affect requests of
  school B (constitution II).
- **FR-035**: New personal data, justified: the "someone else" name and relationship (needed to check
  identity at collection), the collector at hand-over (needed to answer "who took the child, when"),
  and the medical-emergency label (FR-003). All are kept with the request, with no automatic removal
  in v1, and removed only through the school's exit process (008); the medical label keeps its own
  shorter limit (FR-003). The legal retention period under Law 18-07 MUST be settled in the plan
  before any real school data is imported; if it requires a limit, this requirement is amended. They
  are visible only to the request handlers (FR-005) and the recipient guardians of that pupil.
- **FR-036**: The product MUST NOT keep an authorised pick-up list or custody restriction in this
  feature; the office checks ID at hand-over.

**Clients, parity, demo**

- **FR-037**: Office screens MUST exist on web and on the Android and iPhone office apps. Guardian
  screens MUST exist on Android, iPhone and the guardian web pages (including the installed web app),
  each with the same placement: Home card while open and «طلبات المدرسة» on the child's page (005
  FR-033), never الرسائل. Every Android
  screen ships with its iPhone screen in the same change; the parity check passes (017 FR-003).
- **FR-038**: Web dialogs MUST be a centred modal on desktop and a bottom sheet on narrow screens; no
  side drawer. Tables keep one uniform row height. Selected tabs, segments and filters use the school
  tint, the danger tint only for «عاجل», never ink.
- **FR-039**: The director's MCP server (026) MUST offer: list and read requests and their history,
  compose and send, send a reminder, record a call outcome (with contact permission), record a
  hand-over, cancel with reason. MCP results carry no reason for any urgent request, only "urgent"
  (a code per reason would still reveal the medical one); the director reads the reason on the web or
  phone. Non-urgent subjects and messages are returned. Send, reminder, call outcome and hand-over are
  marked state-changing and cancel is marked destructive (026 FR-017); all
  re-check permissions on each call (026 FR-004), and in a demo copy route everything to the demo
  mailbox (026 FR-018).
- **FR-040**: The demo school MUST include fictional requests covering the story above (group request
  with mixed answers, an escalated urgent request, a non-urgent request with slots, a closed past
  request), added with the demo seed in the same change and covered by the demo template test.
- **FR-041**: The demo build MUST use its own mailbox-backed implementation for every push this feature
  sends (005 FR-027, 037 FR-010); no demo build wires a real sender.
- **FR-042**: All copy goes through the translation catalog, Arabic first and RTL; new terms («طلب
  حضور», «سُلِّم», «أنا قادم/ة», «سيأتي شخص آخر», «اتصلوا بي», «ردود الأولياء», the three reasons) are
  reviewed by an Arabic-speaking school user before done.

**Engineering obligations (AGENTS.md, constitution)**

- **FR-043**: New database functions are revoked from `PUBLIC`; `EXECUTE` is granted to `manbitna_app`
  only where the app calls them, and each is added to the `APP_CALLABLE_FUNCTIONS` allowlist test in
  the same change.
- **FR-044**: The access tests of SC-006 live in a new module of the single access test binary
  (`mod <name>;` in `tests/access/tests/main.rs`, no new test target).
- **FR-045**: Every request fits the Workers free limits (10 ms CPU, 50 subrequests). Work that cannot
  fit runs through queues or cron in small idempotent chunks: the per-pupil requests and push fan-out a
  group request creates on one confirm, reminders, and the escalation check (a scheduled sweep of
  urgent requests past their delay).
- **FR-046** *(amended 2026-12-20)*: Presence requests add these card types to the office home's
  «يحتاج انتباهك» list (027 FR-028 to FR-033; phone: 033 FR-020), shown to request handlers only
  (FR-005). No card shows the reason; it stays on the tracking page.

  | Card | Appears when | Title · status line | Action | Leaves when |
  |---|---|---|---|---|
  | Urgent request | An urgent request is open | Pupil, or group for a group request · «ردود الأولياء 13/18» or time since sent | «ردود الأولياء» opens tracking | Every pupil is handed over, or the request is cancelled |
  | Escalated urgent request (first, 027 FR-030) | FR-027 escalates it, or a guardian answers «اتصلوا بي» | Pupil · time without answer or «طلب الاتصال» | «اتصال» opens the call sheet (FR-024); without the contact permission, «ردود الأولياء» | A call is logged or the request closes |
  | Non-urgent request to follow up | The reply-by date passed without an answer | Pupil · reply-by date | Opens the request | Answered, cancelled or closed |

  This replaces the escalated card and the "needs follow-up" listing as this feature's own office-home
  patterns. The Today strip and rail badge (FR-023) are on «حصص اليوم», not the office home, and stay.

### Key Entities *(include if feature involves data)*

- **Presence request**: one pupil (never an adult pupil, FR-012, in a group request), urgency, reason (urgent) or subject, message, slots and reply-by
  (non-urgent), optional note or waiting place, sender, time, optional link to a cancelled session
  and its group, state (open, handed over for urgent, closed for non-urgent, cancelled).
- **Request recipient**: a guardian linked to the pupil at send time, with delivery state (sent, not
  reached, opened). Access is re-checked at read time.
- **Answer**: append-only; guardian, kind (coming + arrival time, someone else + name, relationship,
  arrival time, call me, slot, proposed slot), time.
- **Contact event**: 004's call record, with purpose "presence request", linked to the request.
- **Hand-over**: who collected the pupil, time, staff member. Closes the request.
- **Request event**: the history entry for each send, delivery, open, answer, call, escalation,
  hand-over and cancellation.
- **School setting**: escalation delay (5–30 minutes, default 10).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The office sends an urgent request for one pupil in under 30 seconds from the pupil page.
- **SC-002**: Cancelling a session and asking its guardians to come takes one extra confirmation, no
  more than the 004 cancel flow alone.
- **SC-003**: Within 10 minutes of an urgent request, every recipient guardian has either answered or
  is on the follow-up owner's call list; no unanswered urgent request goes without an alert.
- **SC-004**: A guardian answers an urgent request in two taps from the push.
- **SC-005**: No push, lock screen or log of this feature contains a child name, reason or note, and
  no printed list, export or MCP result contains an urgent reason (checked by automated tests with
  marker values).
- **SC-006**: Access tests pass: a teacher cannot send, and a teacher or finance officer opening the
  pupil page or Today sees no request and no reason; another family cannot see, open or answer a
  request; calling and seeing numbers need the contact permission; school A cannot reach school B's
  requests.
- **SC-007**: Every state change of a request is in its history with actor and time; no record is
  edited in place.
- **SC-008**: The feature works for the second fixture school with different days, palette and
  escalation delay.

## Assumptions

- Builds on 002 (guardian links, flags, call sheet, contact permission), 004 (cancel flow, contact
  events), 005 (delivery, per-recipient tracking, reminders, urgent follow-up owner) and 037 (push).
  Relies on the 2026-12-20 amendments: 005 FR-029–FR-036 (per-pupil audience, child-specific items)
  and 037 FR-015–FR-018 and FR-021 (presence-request categories, presentation, wording, opening).
- A presence request is a 005 child-specific item type (005 FR-032): it reuses 005's snapshot,
  re-check, tracking, reminders, private reply, corrections and audit trail, and adds its own answers,
  states and closing rule. How it is stored is decided in the plan.
- No SMS and no email for any presence request (005 FR-034); the fallback is the call list and the
  in-app request.
- Lock-screen quick replies need unlock; arrival time is not asked there.
- Waiting place default «مكتب الإدارة»; schools can type another place per request.
- Hand-over does not change attendance; a cancelled session already counts no absence (004 FR-021).
- Number reveals stay unaudited as today (002); calls are audited as contact events.
- Deferred, no owner yet: "flag to office" from a register row (a teacher asks the office to send a
  request). Neither 038 nor 040 includes it; it needs its own spec when the school asks for it. Until
  then a teacher tells the office in person or by phone.
- Stale mockup copy to replace during planning (FR-020): the cancel confirmation says the request
  «يظهر في صندوق رسائلهم» and the compose screen says «إشعار فوري + صندوق الرسائل».
- The shared `.seg` segmented control still fills the selected segment with ink; fixing it is a
  design-system change outside 038 (009/012).

## Amendment (2026-12-23): server PDFs

Since [feature 045](../045-printable-documents/spec.md) the collection list is printed from a PDF the server builds, not from
a web page. Where this spec describes a printable web page or HTML document, 045 applies.
