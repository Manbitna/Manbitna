# Feature Specification: Student behaviour notes

**Feature directory**: `specs/040-behaviour-notes` · **Created**: 2026-12-20 · **Status**: Draft (from approved mockups)

**Input**: Teachers write short behaviour notes about a pupil (praise, concern or incident) from the
register, the student page or the group page, for the direction, the pupil's guardians or both. The
direction acknowledges, replies, forwards to guardians, calls a guardian or follows up. Guardians see
the note on Home and on the child's page, acknowledge it and reply privately. Corrections and
withdrawals keep the full history.

**Source of truth for the design**: the approved mockups
[`design/mockups/040-behaviour-notes/index.html`](../../design/mockups/040-behaviour-notes/index.html)
and their [`NOTES.md`](../../design/mockups/040-behaviour-notes/NOTES.md), and the 038–040 review page
[`design/mockups/038-040-review/index.html`](../../design/mockups/038-040-review/index.html) ("Decided in
review" and "Founder design rules", 2026-12-20). Where this spec and the mockups differ, this spec wins.

**Depends on the 2026-12-20 amendments**:

- **005 FR-029 to FR-036**: per-pupil guardian audience; a behaviour note is a child-specific item
  (005 FR-032), shown to guardians on a Home card and the child's page, never in «الرسائل» (005 FR-033).
- **037 FR-019 and FR-021**: the optional «ملاحظات المعلّمين» category, and the push that opens the item.

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) replaces the generic push wording of FR-035, and adds email; note text and kind still never show. Not built yet.

## Clarifications

### Session 2026-12-20

Questions put to the founder; the recommended answer came from `NOTES.md`.

- Q: Who can a teacher send an incident to? → A: The teacher chooses, as for every kind: direction, guardians or both (recommended was direction only; not taken).
- Q: Is there a per-school setting «مراجعة الإدارة قبل الإرسال للأسرة» that routes every note through the direction first? → A: No setting in v1.
- Q: What does a teacher see of other teachers' notes about a pupil she teaches? → A: Her own notes only; the direction sees everything.
- Q: How long can the author correct or withdraw her own note? → A: Until the note is first acknowledged; after that only the direction can withdraw.
- Q: How long are notes kept? → A: Indefinitely for now; no automatic removal in v1. Removal only through the school's exit process, and the legal retention period still has to be settled in the plan before real data is imported (constitution, Data Protection).
- Q: Do notes feed the 029 term progress reports? → A: Not in v1.
- Q: Is there a maximum number of motives per note? → A: No maximum.
- Q: Can a school edit its motive list? → A: No; the list is fixed by the product in v1.
- Q: Can the director export note text? → A: Yes, a logged export for current directors only; note text stays out of every other export (FR-031a). Asked in the Plannotator Inbox.
- Q: Is the teacher pushed when the direction or a family acknowledges or replies to her note? → A: Yes, a generic push in the optional «ملاحظات المعلّمين» category, which she can switch off (FR-035). Asked in the Plannotator Inbox.
- Q: How do notes show on the director's home? → A: As card types in the office home's shared "needs attention" list (027 FR-028 to FR-033, 033 FR-020), on web and phone, instead of a decision row of their own. (Founder decision in the Plannotator Inbox, thread "Specs 038–040 · cross-check"; FR-044.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Note a pupil from the register mid-lesson (Priority: P1)

أمينة بوزيد is taking the register of الثانية أ on her phone. A pupil helped a classmate. She taps the
«ملاحظة» button on that pupil's row, picks «إشادة», ticks «ساعد زميله», chooses who receives it, checks
the family's copy and sends. She is back on the same row of the register, with her marks untouched.

**Why this priority**: the register is where teachers already are, many times a day. If writing a note
takes more than a few taps there, teachers will not use the feature.

**Independent Test**: on Android, iPhone and the web register, write one note of each kind from a row,
online and offline, and check that the register's unsent marks are never lost and that the note arrives
once.

**Acceptance Scenarios**:

1. **Given** a teacher with a current teaching or cover assignment for the lesson, **When** she taps
   «ملاحظة» on a pupil's row, **Then** the compose sheet opens with that pupil already chosen, with no menu
   in between.
2. **Given** the compose sheet, **When** she picks a kind, **Then** the kind shows its icon and its word,
   and the motives offered are that kind's presets plus «أخرى», worded for the pupil's recorded sex.
3. **Given** she ticks «أخرى», **When** the text is empty, **Then** she cannot send, and focus moves to the
   text field, which is now required.
4. **Given** a complete note, **When** she moves to the audience step, **Then** no audience is pre-selected;
   she must choose «الإدارة فقط», «أولياء الأمور فقط» or «الإدارة وأولياء الأمور», and if guardians are
   included she sees exactly what the family will read.
5. **Given** the phone has no connection, **When** she sends, **Then** the note is queued with the register,
   the row shows it as waiting, and it is delivered once when the connection returns.
6. **Given** a note was sent, **When** she is back on the register, **Then** a toast confirms it and the row's
   button shows how many notes she wrote for that pupil in this lesson.

---

### User Story 2 - A guardian reads, acknowledges and replies (Priority: P1)

A guardian gets a generic push. Tapping it opens the note itself. They read it, tap «أؤكّد الاطّلاع» and
write a private reply to the teacher under the note.

**Why this priority**: a note is only useful if the family reads it in a calm, private place and the
teacher knows it was read.

**Independent Test**: send a note to guardians, then as a linked guardian open it from the push, from the
Home card and from the child's page; acknowledge, reply, and check that nothing appears in «الرسائل».

**Acceptance Scenarios**:

1. **Given** a note addressed to guardians, **When** it is sent, **Then** each guardian in the note's saved
   audience (005 FR-029) gets a push (if the optional category is on, 037 FR-019) whose text names only
   the school and a generic prompt.
2. **Given** an unacknowledged note, **When** the guardian opens Home, **Then** an action card for it sits
   above the child's day until they acknowledge it; praise uses a calmer tint and a secondary button.
3. **Given** the child's page, **When** the guardian opens «ملاحظات المعلّمين», **Then** notes awaiting
   acknowledgement come first, then past notes, newest first.
4. **Given** the note detail, **When** the guardian taps «أؤكّد الاطّلاع», **Then** the note is acknowledged,
   the Home card goes away, and the teacher sees the acknowledgement. Opening alone does not acknowledge.
5. **Given** the note detail, **When** the guardian writes «ردّ خاص», **Then** a private thread with the
   note's author opens under the note, and it never appears in «الرسائل».

---

### User Story 3 - The direction handles notes (Priority: P1)

نبيلة حداد, the director, sees «ملاحظات السلوك» with an unread badge. She opens a concern addressed to
the direction, acknowledges it, replies to the teacher, forwards it to the guardians with a short word
of her own, or calls a guardian.

**Why this priority**: notes addressed only to the direction need a place to be seen and acted on, or
teachers stop writing them.

**Independent Test**: as the director on web and phone, filter the feed, open a direction-only note, and
perform each action; check each becomes an event on the note and that the teacher sees the outcome.

**Acceptance Scenarios**:

1. **Given** new notes, **When** the director opens the feed, **Then** she sees an unread count, summary
   figures and filters (unread, kind, follow-up, group, teacher) over a table with one row height.
2. **Given** a note, **When** she acknowledges it, **Then** the teacher sees «اطّلعت المديرة» (worded for the
   director's sex) on the note.
3. **Given** a direction-only note, **When** she forwards it, **Then** she chooses which eligible guardians
   receive it, may add a separate signed word, may request acknowledgement and sees the family's copy;
   the teacher's text is sent unchanged.
4. **Given** a note and the contact permission, **When** she taps call, **Then** the 002 call sheet opens with
   the guardian's name and relationship, and the call's 004 contact outcome is linked to the note.
5. **Given** a note, **When** she sets «متابعة لاحقًا» with a date, **Then** the note appears under the
   follow-up filter and, when due, as a card in her «يحتاج انتباهك» list (FR-044), and nobody else is notified.

---

### User Story 4 - Note several pupils at once (Priority: P2)

At the end of a lesson a teacher ticks three pupils on the group page and writes one praise for all of
them. Each family receives only its own child's note.

**Why this priority**: saves time for class-wide events, but the register path already covers single
notes.

**Independent Test**: tick a boy and a girl, write one note with two motives, and check two separate
records exist, each family's copy is worded for its own child and names no other pupil.

**Acceptance Scenarios**:

1. **Given** several ticked pupils, **When** the teacher sends «ملاحظة سلوك للمحدَّدين (3)», **Then** one note
   is recorded per child.
2. **Given** the audience step, **When** guardians are included, **Then** the preview switches child by child,
   and each preset motive agrees with that child's sex.
3. **Given** the compose sheet for several pupils, **When** it is shown, **Then** a warning says not to name
   other pupils in the text.

---

### User Story 5 - Correct or withdraw a note (Priority: P2)

A teacher picked the wrong motive. She corrects the note with a reason; the family sees «تصحيح مهم» and
is asked to acknowledge again. Another note was sent by mistake; she withdraws it with a reason.

**Why this priority**: mistakes about children must be fixable without rewriting history.

**Independent Test**: correct a note before anyone acknowledged it, check the author can no longer correct
an acknowledged note, and withdraw another the family has
opened and a third it never opened; check what each party sees and that the audit keeps every version.

**Acceptance Scenarios**:

1. **Given** a sent note nobody has acknowledged yet, **When** the author corrects it, **Then** a reason is
   required, the original stays visible in the history, and a warning says the family will see «تصحيح مهم».
2. **Given** a guardian has opened but not acknowledged the earlier version, **When** a correction is sent,
   **Then** the Home card shows «تصحيح مهم» and asks to acknowledge the new version.
3. **Given** the note has been acknowledged, **When** the author opens it, **Then** correct and withdraw are no
   longer offered to her; only the direction can withdraw it.
4. **Given** a note the family has opened, **When** it is withdrawn with a reason, **Then** the child's list
   keeps one quiet line «سحبت المعلّمة هذه الملاحظة» with the reason, and the Home card goes away.
5. **Given** a note the family never opened, **When** it is withdrawn, **Then** it disappears for the family.
6. **Given** any withdrawal, **When** the direction opens the note, **Then** it is marked «سُحبت» and every
   version and event stays in the history.

---

### User Story 6 - Follow a pupil and one's own notes over time (Priority: P3)

A teacher opens «ملاحظاتي» to see what happened to each note. The direction opens a pupil's «السلوك» tab to
see every teacher's notes on a timeline with the term's counts by kind.

**Why this priority**: useful context, but the feature works without it.

**Independent Test**: after several notes and actions, check the teacher's list and the direction's timeline
show the right states and counts, and nothing else.

**Acceptance Scenarios**:

1. **Given** a teacher's notes, **When** she opens «ملاحظاتي», **Then** each shows its fate: read by the
   direction, forwarded, opened, acknowledged, replied, corrected or withdrawn.
2. **Given** the student record, **When** the direction opens «السلوك», **Then** it sees every note on a
   timeline, call outcomes inline, corrections marked, and a per-term count by kind, with no score,
   ranking or automatic alert.

### Edge Cases

- **Teacher loses the assignment** between writing offline and syncing: the server refuses the queued
  note, the teacher is told why, and the text stays in the phone's outbox so it is not lost silently.
- **Double tap or retried sync**: one note only (idempotent send).
- **Pupil leaves the group or school** after a note: existing notes stay readable by those still
  authorised; teachers who no longer teach the pupil lose access at read time.
- **Guardian link ends** after delivery: that guardian loses access, including from an old push or saved
  link. A guardian linked later receives only notes sent after the link starts.
- **Person without a current verified link** to the pupil (payer only, relative, ended link): never a
  recipient; the direction cannot add them when forwarding (005 FR-029, FR-030).
- **Separated parents**: each eligible guardian has their own read and acknowledgement state; one
  guardian's acknowledgement or reply is not shown to the other.
- **Teacher who is also a parent**: as a guardian she sees only her own child's notes addressed to
  guardians; as a teacher, only what her teacher access allows. The two contexts never mix.
- **Sibling under another payer**: a guardian sees only the notes of children they are linked to.
- **Pupil with no eligible guardian**: flagged before sending, as in 005 FR-030; the note can still go to
  the direction.
- **Correction after withdrawal**, or **two directors acting at once**: the stale action is refused and the
  newer state is shown.
- **200 % text size and the smallest Android phone**: the register row keeps the four marks and the
  «ملاحظة» button usable without truncating the pupil's name.
- **Second school** with other days, terms and branding: notes, counts per term and presets behave the
  same.

## Requirements *(mandatory)*

### Functional Requirements

**Writing a note**

- **FR-001**: A teacher MAY write a note about a pupil only while she has a current teaching or cover
  assignment for that pupil's group. A director MAY also write notes. Access is re-checked when the note
  is sent and again when it syncs from an offline queue.
- **FR-002**: Every register row (web, Android, iPhone) MUST show a visible «ملاحظة» button beside the
  pupil's name. The button may be an icon with the accessible name «ملاحظة» *(amended 2026-12-29)*. One tap opens the compose sheet with that pupil chosen; closing it returns to the same
  place in the register. There is no row menu. After a note is sent the button shows the number of notes
  written for that pupil in this lesson.
- **FR-003**: Writing a note from the register MUST never lose unsent register marks. While offline, a note
  is stored on the device and queued with the register; it is sent once when the connection returns.
- **FR-004**: The student page MUST offer a «السلوك» tab and a «ملاحظة سلوك» header action; the group page
  MUST let a teacher tick several pupils and write «ملاحظة سلوك للمحدَّدين (N)».
- **FR-005**: A note has exactly one kind: «إشادة» (praise), «تنبيه» (concern) or «حادثة» (incident). Praise
  is offered first. Wherever a kind is shown it MUST show both its icon (thumbs-up, circle-alert,
  triangle-alert from the existing icon set) and its word, never colour alone.
- **FR-006**: Each kind offers a fixed list of preset motives plus «أخرى». Motives are multi-select with no maximum; the
  label counts the selection. The list is fixed by the product; schools cannot edit it in v1. At least one motive is required. Ticking «أخرى» makes the text required and
  moves focus to it. Initial presets:
  - praise: ساعد زميله، شارك بفاعلية، أتقن الحفظ، رتّب مكانه
  - concern: الكلام أثناء الدرس، لم يُحضر الواجب، لم يُحضر أدواته، تشتّت الانتباه
  - incident: شجار بسيط مع زميل، إتلاف أدوات، خروج دون إذن
- **FR-007**: Each preset MUST be worded for the pupil's recorded sex (002 FR-002), through the translation
  layer, both on screen and in the family's copy. Free text is never rewritten; the compose screen says
  so and suggests wording that needs no agreement.
- **FR-008**: The text is optional (unless «أخرى» is ticked), at most 280 characters after trimming, with a
  visible counter and the 029 hint not to write health details.
- **FR-009**: Notes about several pupils MUST be stored as one record per child. Each family's copy and
  preview concerns only its own child. The compose sheet warns not to name other pupils in the text; the
  product does not scan or rewrite free text.

**Audience and delivery**

- **FR-010**: The author MUST choose the audience for every note, of every kind (incidents included), with no
  default: the direction only, guardians only, or both. There is no per-school direction-review setting in
  v1: the author's choice applies.
- **FR-011**: When guardians are included, the author MUST see a preview of exactly what the family will
  read (kind, motives worded for the child, text, author and date; «أخرى» itself is not shown to the family),
  the number of recipients per pupil (005 FR-030), and a line saying the push is generic.
- **FR-012**: Guardian recipients follow 005 FR-029's default (every guardian with a current verified link
  to that pupil); 040 does not narrow it. A teacher cannot add or untick guardians (005 FR-030). Each copy
  is per pupil (005 FR-031); recipients are saved at send time and re-checked at read time (005 FR-006).
- **FR-013**: A note to guardians is a child-specific item of 005 (FR-032 to FR-035): 005's tracking,
  reminders to outstanding recipients, private reply and audit apply; it never appears in «الرسائل»; it
  reaches guardians only, never students; and there is no email fallback (005 FR-034).

**Guardian side**

- **FR-014**: The Home action card (005 FR-033) reads «قراءة الملاحظة» («قراءة الإشادة» for praise, calmer
  tint, secondary button). It shows the kind word, the child and the sent date, so that two notes are told
  apart, and never the text or a motive (FR-031). A note closes, and leaves Home, when the guardian acknowledges it.
- **FR-015**: On the child's page (005 FR-033) the list is titled «ملاحظات المعلّمين» and sits right under
  038's «طلبات المدرسة».
- **FR-016**: The note detail opens from the push (037 FR-021), the Home card or the child's list. It shows the
  kind, motives, text, author, date and any correction history, and offers «أؤكّد الاطّلاع» and «ردّ خاص».
  Only the explicit action counts as acknowledgement; opening is recorded separately (005 FR-012).
- **FR-017**: «ردّ خاص» opens a private thread under the note between the family and the note's author. This
  holds for a forwarded note too: for behaviour notes, 005 FR-032's "sender" is the note's author, never the
  director who forwarded it. The author answers in the same thread. The direction's private reply to the
  author (FR-020) is a separate thread under the note, between the direction and the author. Each thread is
  visible only to its participants; a director may open a family thread only after recording a reason
  (005 FR-014); administrators who are not directors cannot open it. A family cannot reply to a note it
  never received.
- **FR-018**: Students do not see notes (005 FR-035).

**Direction**

- **FR-019**: "The direction" means the school's members who currently hold the Director role (001 FR-011,
  مدير المدرسة). Administrators, finance officers and other office staff are not the direction and see no
  notes. The direction sees every note in the school in
  «ملاحظات السلوك» (web rail under التواصل والإدارة with an unread badge; cards in the office home's «يحتاج انتباهك» list, FR-044; the School hub on the phone), with summary figures, filters (unread, kind, follow-up, group,
  teacher) and uniform table rows that show at most two motive chips each.
- **FR-020**: On any note the direction can: acknowledge (the author sees it); reply privately to the author;
  forward to guardians; call a guardian; set a follow-up date. Each action is an event on the note with
  actor and time.
- **FR-021**: Forwarding sends the author's words unchanged. The director reviews the recipients as in
  005 FR-030 (all linked guardians ticked by default; may untick or tick), may add a separate signed word,
  may request acknowledgement, and sees the family's copy before sending. A forward is a new record (who,
  when, which guardians).
- **FR-022**: Calling uses the 002 call sheet (002 FR-011), only for staff holding the contact permission
  (002 FR-012), and records the 004 contact outcome linked to the note.
- **FR-023**: A follow-up is a reminder for the direction only; it notifies nobody else.

**Teacher follow-up and records**

- **FR-024**: «ملاحظاتي» (School hub on the phone, المجتمع المدرسي on the web) lists the teacher's own notes
  with their state: read by the direction, forwarded, opened, acknowledged, replied, corrected, withdrawn.
- **FR-025**: The student record's «السلوك» tab shows the direction every note on a timeline, call outcomes
  inline, corrections marked, and a per-term count by kind. There is no score, ranking or automatic alert, and notes do
  not appear on 029 progress reports.
- **FR-026**: A teacher sees only the notes she wrote herself, never those of other teachers, and only
  while she still teaches or covers the pupil (re-checked at read time). The direction sees every note.
  After her teaching or cover assignment ends, while she still holds an active teacher role in the school,
  she keeps read access to her own notes and their threads and can still answer a family's reply, as 005's
  Access Boundaries allow for her own past threads; she can no longer write, correct or withdraw notes
  about that pupil (pending founder answer in the Plannotator Inbox).

**Corrections and withdrawals**

- **FR-027**: A note is never edited in place. A correction is a new version with a required reason; it may
  change the kind, motives and text, not the pupil or the audience (a wrong pupil is a withdrawal plus a new
  note). The author may correct or withdraw her note until it is first acknowledged: by any guardian
  for a note sent to guardians, or by the direction for a direction-only note (or when the direction
  forwards it). After that only the direction can withdraw it. The direction never edits the author's text.
- **FR-028**: Families see a corrected note with «تصحيح مهم», its current text and its history including the
  first version. The Home card stays (or comes back) with «تصحيح مهم» until the current version is
  acknowledged.
- **FR-029**: A withdrawal is a new record with a required reason, by the author (within the FR-027 window) or the
  direction (any time). It removes the Home card. If the family had opened the note, the
  child's list keeps one line «سحبت المعلّمة هذه الملاحظة» with the reason; otherwise the note disappears for
  the family. The note stays in the direction's history and the audit, marked «سُحبت».
- **FR-030**: Every version and event (written, forwarded, read by the direction, opened, acknowledged,
  replied, corrected, withdrawn, called, follow-up set) is kept with actor and time and shown to the direction
  in the note's history. The school audit (001) records each state-changing event (sent, corrected,
  withdrawn, forwarded, acknowledged by the direction, called, follow-up set or cleared, exported) with actor
  and time but holds no note text or motives; reads, opens and replies stay in the note's history, so administrators who are not directors learn only that an event happened. Opening a note is recorded but changes nothing.

**Privacy and access**

- **FR-031**: Note text, motives, correction and withdrawal reasons, the direction's word and staff messages MUST be excluded from general search (025), MCP search, inbox and list
  previews, push, email, exports (except FR-031a) and server logs. They are shown only on the note itself,
  on the screens this spec names and in the director's export.
- **FR-031a**: Current directors MAY export notes with their text, from the feed (with its filters) or a
  pupil's «السلوك» tab. No other role can. Each export is written to the audit trail with actor, time and
  which notes it contained, and stays within the director's current school. The director gives a short
  purpose for each export, recorded with it, and the file opens with a confidentiality line. Who may
  receive exported files and how long the school keeps them are agreed with the school and recorded
  before real data is imported (constitution, Data Protection; pending founder answer in the Plannotator
  Inbox).
- **FR-032**: Access is re-checked at every read and action, including when a push or a saved link is
  opened: school membership, role, current teaching or cover assignment, and a current verified guardian
  link (005 FR-029). Ending any of these removes access.
- **FR-033**: No family may ever see another child's note, name or existence through this feature, including
  for notes written for several pupils at once.
- **FR-034**: Notes, including withdrawn ones, are kept with no automatic removal in v1. They are removed
  only through the school's exit process (008). The legal retention period under Law 18-07 MUST be
  settled in the plan before any real school data is imported; if it requires a limit, this requirement
  is amended.

**Notifications** (constitution VII)

- **FR-035**: Push events and recipients:

  | Event | Recipients | Category |
  |---|---|---|
  | Note sent or forwarded to guardians, a correction asking for a new acknowledgement, or a reminder while unacknowledged | Guardians in the note's saved audience still linked to the pupil | «ملاحظات المعلّمين», optional, on by default (037 FR-019) |
  | Note or incident addressed to the direction | Current directors, excluding the actor | Same (037 FR-019) |
  | Withdrawal | none | Withdrawal never alerts a family |
  | Direction acknowledgement or reply, guardian acknowledgement or private reply | The note's author while she still teaches or covers the pupil; never the actor | «ملاحظات المعلّمين» (037 FR-019) |
  | The author's answer in a note's thread | The other participants of that thread still authorised (the family's guardians still linked, or the directors); never the actor | «ملاحظات المعلّمين»; not also the private-messages category |

  Every push about a note, including any message in a note's thread, uses the «ملاحظات المعلّمين» category
  only, carries 037's generic line only (037 FR-005, FR-019) and opens the note (037 FR-021).

**Platforms, parity and demo**

- **FR-036**: Every screen in this spec exists on the web, Android and iPhone, delivered together
  (017 FR-003), with the same strings from the shared catalog.
- **FR-037**: Forms that open over a page use a centred modal from 600 px wide and a bottom sheet below that,
  never a side drawer. Tables keep one row height. Selected chips, segments and filters use the school tint
  with main-colour text; the danger tint is used only for the «حادثة» kind. Kind colours never reuse the
  attendance marks' green or red.
- **FR-038**: The director MCP server (026) MUST offer the feed with its filters, reading a note and its
  history, writing a note, correcting and withdrawing the director's own notes, withdrawing any note,
  acknowledge, reply to the author, forward (with the family's preview), set a follow-up and record a
  contact outcome, under 026's rules (FR-004, FR-005, FR-015). Tool annotations follow 026 FR-017: reading
  tools carry the read-only hint; withdraw, and any tool that sends a note to guardians (write with guardians
  in the audience, forward), carry the destructive hint, since what a family has received cannot be
  unsent. Excluded under 026 FR-019: dialling a call (a phone action) and the director export of FR-031a
  (a file download; over MCP the director reads notes through the reading tools, each read recorded in the
  note's history as on the web).
  Demo copies route everything to the demo mailbox (026 FR-018).
- **FR-039**: The demo school MUST include fictional, mild notes of each kind with each state (sent to the
  direction, forwarded, acknowledged, replied, corrected, withdrawn, follow-up due), added in
  `tools/seed/src/demo/` so the template coverage test passes.
- **FR-040**: Every push a note would send MUST, in demo builds, go through the demo-mailbox
  implementation of the sending port and appear in the visitor's demo mailbox; no demo build sends one
  (005 FR-027, FR-034; 037 FR-021; 010 FR-012).
- **FR-041**: Automated tests MUST cover: tenant isolation; no cross-child disclosure (multi-pupil note,
  sibling under another payer); teacher visibility re-checked at read time (ended assignment, expired
  cover, teacher who is also a parent); guardian link ended and person without a verified link; push
  bodies free of names, kinds and text; note text absent from search, previews, non-director exports and logs; the director
  export limited to directors and audited;
  audit entries for corrections and withdrawals; RTL rendering of the main screens; a second fixture
  school.

- **FR-042**: New database functions are revoked from `PUBLIC`; `EXECUTE` is granted to `manbitna_app` only
  where the app calls them, and each is added to the `APP_CALLABLE_FUNCTIONS` allowlist test in the same
  change. The school context comes only from 001's request context, never from settings. The FR-041 access
  tests live in a new module of the single access test binary (`mod <name>;` in
  `tests/access/tests/main.rs`, run with `cargo test -p access-tests --test access -- <name>::`), with no
  new test target.
- **FR-043**: Every request MUST fit the free-tier budget (10 ms of CPU, 50 subrequests). A note for several
  pupils is accepted in one request that stores one record per child; the per-child delivery to guardians,
  the direction's pushes and every other fan-out run through the queue in small idempotent chunks
  (037 FR-007), so a note for a whole group never does its fan-out inside the request.
- **FR-044** *(amended 2026-12-20)*: Notes add these card types to the office home's «يحتاج انتباهك»
  list (027 FR-028 to FR-033; phone: 033 FR-020), shown to directors only (FR-019). Praise and concerns
  get no card; they stay in «ملاحظات السلوك» with its unread badge.

  | Card | Appears when | Title · status line | Action | Leaves when |
  |---|---|---|---|---|
  | Incident to the direction | An incident addressed to the direction that no director has acknowledged | Pupil · author and time | Opens the note | A director acknowledges it, or it is withdrawn |
  | Follow-up due | A follow-up date she set has come (FR-020) | Pupil · follow-up date | Opens the note | She marks the follow-up done, clears it or moves the date, or the note is withdrawn |

  The card never shows the note's text or motives. This replaces the decision row on the director's home.
- **FR-045**: The direction MUST be able to close a follow-up as done («تمّت المتابعة»). Done and cancelled are
  different events in the history, and both end the follow-up. Cancelling asks for confirmation.
- **FR-046**: The family's copy, its preview and the in-app cards MUST sign the note with the author's role at
  the time of writing (director or teacher), worded for their sex. A withdrawn note names the role of the
  person who withdrew it. The preview's lock-screen line names the school.
- **FR-047**: A note's page MUST show at most two actions in one row, with the others behind «⋮», withdraw last
  and marked as destructive; the row keeps its places after an action. The direction sees «اطّلعت» (then
  «إرسال إلى الأسرة») and the call; the author sees «تصحيح». Each action confirms with its own words.

### Key Entities *(include if feature involves data)*

- **Behaviour note**: belongs to one school and one pupil; references the author and her role, the lesson or
  group it was written from, the chosen audience and the time. Justification: the pupil and author are
  needed to route, attribute and re-check access; the lesson gives the author and the direction context.
- **Note version**: the kind, selected motives (preset keys plus «أخرى»), optional text (≤ 280) and, for a
  correction, its reason, actor and time. Justification: kind and motives are the note itself; the text is
  the minimum free field and carries the no-health-details hint, because it is personal data about a minor.
- **Note event**: forwarded (guardians chosen, direction's word, acknowledgement requested), read by the
  direction, opened, acknowledged, replied, called (link to the 004 contact event), follow-up set,
  withdrawn (reason). Justification: accountability and the audit.
- **Staff message**: a message in the direction↔author thread under a note (FR-017, FR-020): sender, text,
  time. Justification: the direction's private reply to the author needs a place that is not the family
  thread; it is staff text about a minor, so it gets the same exclusions as the note (FR-031).
- **Motive preset**: a fixed, translated, gender-aware list per kind; not school data.
- No new contact, health or family fields.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A teacher writes and sends a single-motive note from the register in under 20 seconds on a
  low-end Android phone, and returns to the same row.
- **SC-002**: In testing, no register mark is lost when a note is written mid-register, online or offline,
  and every note queued offline arrives exactly once.
- **SC-003**: Zero cross-child or cross-school disclosures in the access test suite, including multi-pupil
  notes and every negative case in FR-041.
- **SC-004**: 100 % of push bodies for notes contain no pupil name, kind, motive or text.
- **SC-005**: A guardian reaches the note from the push in one tap and acknowledges it in one more.
- **SC-006**: Every correction and withdrawal is traceable to its actor, time and reason months later.
- **SC-007**: In the pilot's first term, praise is at least half of all notes written (sign that the feature
  is used for encouragement, not only discipline).

## Assumptions

- Decided in clarify (see Clarifications): no link with 029 reports in v1; no maximum number of motives;
  the motive list is fixed by the product in v1.
- The mockup `t-web-student` shows colleagues' praise on the teacher's «السلوك» tab; FR-026 removes it.
- "The direction" is defined in FR-019 (Director role only). This differs from 039, where it includes
  administrators; behaviour notes about children are kept to directors on purpose.
- The register's offline queue already exists on Android and iPhone (constitution, 028 FR-008); the web
  register's offline island is reused.
- Anonymous notes, notes visible to students, scores and automatic pattern alerts are out of scope.
- The product-wide fix of the shipped `.seg` selected style (ink fill) is a separate design-system change,
  not part of 040.
- 038's "flag to office" action from the register row is 038's concern; this spec adds only «ملاحظة».
- Proposed Arabic strings (NOTES.md) need review by an Arabic-speaking school user before release.

## Amendment (2026-12-29): teachers on paper

Takes effect when [061](../061-paper-teachers/spec.md) is built.

- **FR-001**: a director may enter a note in the name of a teacher who could have written it. The teacher is the
  author; the record keeps the director who entered it (061 FR-018, FR-036). Administrators still cannot.
