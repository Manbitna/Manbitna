# Feature Specification: Exceptional Extra Session (حصة إضافية)

**Feature**: `039-exceptional-session`

**Created**: 2026-12-20

**Status**: Draft

**Input**: Founder-approved mockups `design/mockups/039-exceptional-session/index.html` and `NOTES.md`
(Plannotator rounds 1 and 2), plus "Decided in review" and "Founder design rules" in
`design/mockups/038-040-review/index.html` (2026-12-20). A teacher, or the direction, adds one session
outside the weekly timetable: a make-up class, extra revision before an exam, a Qur'an recitation
catch-up. The session is live at once, the direction is told, and the families get a notice.

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) replaces the generic push wording of FR-028 and FR-034, and adds email. Not built yet.

## Relation to 003: a new feature that extends 003

003 FR-014 already lets the office add an extra one-off session, as a draft published from
«مسودّات للنشر» or applied at once with «تأكيد التغيير». 003 FR-012 blocks double-booking and flags
overlapping pupils, FR-015 drops cancelled sessions from expected registers, and FR-019 shows the child's
published sessions to families. 039 reuses those dated sessions and adds a new actor (the
teacher writes timetable data for the first time), a session type and a note, a live availability check,
a visible mark in every week view, a review place for the direction, and family notices.

039 is written as a new spec rather than an amendment of 003 for three reasons. It gives a non-office role
write access to the timetable, which changes 003's access model. It adds notices and pushes (005, 037)
that 003 never sends. And it is a slice the founder can see and ship on its own. 039 changes 003 in the
places listed in "Changes to 003" below, which 003 records as its 2026-12-20 amendment.

## Clarifications

### Session 2026-12-20

- Q: After families got the first notice, which edits send them an update notice and push? → A: A change
  of date, time or room; a change of type or note does not.
- Q: When a teacher or the office edits or cancels an extra session, is a reason required? → A: Optional,
  as on the add form.
- Q: May a teacher add a session on the school's weekly rest day, or on a day the group's programme does
  not teach? → A: Yes, the teacher is allowed to, like the office; the check shows it as a warning.
  Published holidays and closures stay blocked for everyone.
- Q: Should staff get a push? → A: Yes, the direction and the teacher: the director and administrator for
  each session a teacher adds, edits or cancels, and the teacher when someone else adds, changes or cancels
  a session she teaches, in a new optional staff category (added to 037 as FR-022).
- Q: How do extra sessions show on the office home? → A: As card types in the office home's shared "needs attention" list (027 FR-028 to FR-033, 033 FR-020), on web and phone; the strip beside the late-registers warning and the separate phone card go away. (Founder decision in the Plannotator Inbox, thread "Specs 038–040 · cross-check"; FR-045.)
- Q: Is the session type list fixed, or can each school edit it? → A: School-editable. Every school starts
  with the five default types and can rename, add and hide them.

## Terms

- **The direction** (الإدارة), also **the office** or **office member** in this spec: the people holding the
  Director or Administrator role (001 FR-011) in the school. It never includes teachers, the finance
  officer, guardians or students.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A teacher adds an extra session for her group (Priority: P1)

Amina teaches «الأولى أ». Sunday's session was lost to a staff meeting, so she adds a make-up session on
Wednesday afternoon from her week («جدولي») or from the group's page, on the web or her phone. The form
checks availability while she types: her own sessions, the group's sessions, the room if she picks one,
the calendar and the group's activity period. A taken room is refused on the field with the free rooms one
tap away; pupils who already have another session at that time are a warning she can continue past. She
saves, the session appears in her week with the «حصة إضافية» mark, and it has a register like any other
session.

**Why this priority**: The teacher's own entry point is the core of the feature. Without it, only the
office can add sessions, which 003 already allows.

**Independent Test**: Sign in as the demo teacher, add a session for one of her groups for tomorrow with no
room and no reason, and check her week, the group's week, the expected registers and the audit trail.
Then try a group she does not teach, a date in the past, a holiday, and a room that is taken.

**Acceptance Scenarios**:

1. **Given** a teacher assigned to «الأولى أ» on Wednesday, **When** she adds a session for that group on
   Wednesday 13:30–14:30 in a free room with type «حصة تعويضية» and no reason, **Then** the session is
   live at once, appears in her week, the group's week and the pupils' weeks with the «حصة إضافية» mark,
   and counts as an expected register.
2. **Given** the room she picks is held by another session at that time, **When** the check runs,
   **Then** the room field says the room is taken, names no other group, teacher or session, offers the
   free rooms and «بلا غرفة», and saving is refused until she changes it.
3. **Given** two of her pupils are in another session at that time, **When** the check runs, **Then** it
   warns with those two pupils' names only, does not name the other session, and lets her save.
4. **Given** she leaves the room as «بلا غرفة», **When** the check runs, **Then** no room check is made,
   its line reads «لم تُختر غرفة» in a neutral state, and the session shows with no room line anywhere.
5. **Given** a date on a published holiday or closure, before today, after the end of the current term, or
   outside the group's activity period, **When** she picks it, **Then** saving is refused with a message
   at the date field.
6. **Given** she starts from the group page, **When** the form opens, **Then** the group is prefilled and
   locked, and the teacher is always herself.
7. **Given** a group she is not assigned to on that date, **When** she tries to add a session for it by any
   channel, **Then** the request is refused and nothing about that group is revealed.

---

### User Story 2 - The direction is told and reviews extra sessions (Priority: P1)

Nabila, the director, sees a card «حصتان إضافيتان جديدتان» in the office home's «يحتاج انتباهك» list,
on the web and on her phone Home (FR-045; amended 2026-12-20, replacing a strip beside the late-registers
warning). It opens the
«الحصص الإضافية» list: this week, this month or all, filtered by "not reviewed", "added by teachers",
"added by the direction" and "cancelled". A row opens the session's details in a centred modal on desktop
or a bottom sheet on narrow screens and phones: date, time, room, teacher, type, reason (or «لم يذكر المعلّم
سببًا»), the full availability check with names, and the history. From there she marks it seen
(«اطّلعت»), edits it, cancels it or opens its dated session page.

**Why this priority**: With no approval step, the direction has to learn about every session a teacher
adds.

**Independent Test**: With two teacher-added sessions not yet seen, sign in as director and administrator
in turn, check the card on web and phone for each, mark one seen as the director, and check that the
administrator's card still counts two.

**Acceptance Scenarios**:

1. **Given** two teacher-added sessions the director has not marked seen, **When** she opens the office
   home, **Then** a card in the «يحتاج انتباهك» list names the count, with the teachers and groups on
   its status line, and opens the list (FR-045).
2. **Given** the director marks one session seen, **When** the administrator opens the office home,
   **Then** the administrator's card still counts both; seen is recorded per office member.
3. **Given** all teacher-added sessions are seen by the director, **When** she opens the office home or
   her phone Home, **Then** the card does not show for her.
4. **Given** a session a teacher added with no reason, **When** the director opens it, **Then** the reason
   line reads «لم يذكر المعلّم سببًا».
5. **Given** a seen session that its teacher then edits or cancels, **When** the director opens the office
   home, **Then** the session counts as not seen again for every office member.
6. **Given** the «الحصص الإضافية» staff category is on, **When** a teacher adds a session, **Then** the
   director and every administrator get a generic push that opens the session's sheet, and the teacher who
   added it gets none.

---

### User Story 3 - Families are told (Priority: P1)

Fatima, Yassine's mother, gets a push and an inbox notice in «رسائل المدرسة»: «حصة إضافية للأولى أ», with
the date, time, room, type, teacher and the note to pupils. The session also shows in Yassine's week with
the «حصة إضافية» mark. When the session is cancelled she gets a short follow-up notice and push, and the
block in the week turns into the existing cancelled style.

**Why this priority**: Pupils miss a session their families have not heard about.

**Independent Test**: Add a session for a group with two linked guardians and one unlinked guardian, then
cancel it; check both demo mailboxes, the inbox, the child's week and that the unlinked guardian gets
nothing.

**Acceptance Scenarios**:

1. **Given** a session goes live, **When** the notice is sent, **Then** every guardian with an active link
   to a pupil in the group on that date receives it in the inbox, with a push in 037's optional «school
   notices» category (037 FR-020) for those who have push enabled.
2. **Given** a notice, **When** a guardian reads it, **Then** it shows date, time, room (or nothing when
   no room), type, teacher and the note to pupils, and never the reason, the availability check, or any
   other pupil's name.
3. **Given** a sent notice, **When** the session is cancelled for any reason, **Then** a follow-up notice
   and push go to the guardians who received the first notice and are still linked, and the follow-up
   states no cancel reason.
4. **Given** an office draft, **When** it is saved but not published, **Then** no notice is sent; the
   notice goes when it is published.
5. **Given** a guardian who turned off the «school notices» push category, **When** a session goes live,
   **Then** no push is sent to that guardian and the notice is still in the inbox.

---

### User Story 4 - Edit or cancel before it starts (Priority: P2)

Until the session starts, the teacher who added it and the office can change its date, time, room, type
and note, or cancel it. After it starts, only its register can change, through 004's corrections. A cancel
keeps the record; nothing is deleted.

**Why this priority**: Plans change, though adding alone already covers most of the need.

**Independent Test**: Edit a teacher-added session's room, then its time, then cancel it; check the
history, the expected registers, the notices sent and that a second teacher cannot edit it.

**Acceptance Scenarios**:

1. **Given** a session that has not started, **When** its teacher changes the room, **Then** the
   availability check runs again, the change is recorded as a new history entry, and the direction's
   review state is reset.
2. **Given** a session whose start time has passed, or whose register holds a mark, **When** anyone tries
   to edit or cancel it, **Then** the request is refused and the dated session page points to the register
   and to 004's corrections.
3. **Given** a cancelled session, **When** the director checks outstanding registers, **Then** it is not
   counted (003 FR-015).
4. **Given** another teacher, **When** she tries to edit or cancel a session she did not add, **Then** the
   request is refused.

---

### User Story 5 - The direction adds a session itself (Priority: P2)

The director adds an extra session for any group and any teacher from the «الحصص الإضافية» tab, the
existing 003 page, or her phone's «الجدول» tab. She sees the same live check with names, a teacher picker
that lists free teachers first with the reason others are not free, and she applies it at once
(«تأكيد التغيير») or saves a draft (003's «حفظ المسودّة»).

**Why this priority**: The office can already do this through 003; 039 adds the type, note, check, phone
entry points and notices.

**Independent Test**: As director, add a session for a teacher outside her weekly availability with no room
and no reason, apply it, and check the warning, the teacher's week and the family notice.

**Acceptance Scenarios**:

1. **Given** a teacher outside her weekly availability at that time, **When** the director picks her,
   **Then** the check warns and lets the director save.
2. **Given** the director applies the session at once, **When** it is saved, **Then** families are
   notified as in User Story 3, and the session does not count in anyone's "not seen" card.
3. **Given** the director saves a draft, **When** she has not published it, **Then** only the office sees
   it (003 FR-021), and no notice is sent.
4. **Given** the director applies a session for Nadia, **When** it is saved, **Then** Nadia gets a generic
   push that opens her dated session page, and the director gets none.
5. **Given** the director renames «مراجعة إضافية» and hides «نشاط أو تقييم», **When** a teacher opens the
   add form, **Then** the renamed label is offered and the hidden type is not, while sessions that already
   use either type keep showing it.

---

### Edge Cases

- **Same day**: allowed when the start time is still ahead; the families' notice goes at once.
- **Between terms**: when today falls between two terms, the window runs to the end of the next term.
- **The teacher's assignment ends** before a future extra session she added: the session stays and is
  flagged in the direction's list as needing a decision; the office keeps it with another teacher or
  cancels it. She loses access to it from the end date (constitution III).
- **A holiday or closure is published later** over the session's date: 003's holiday handling cancels it
  and the families' follow-up is sent.
- **The teacher reports an absence** covering the session: 004 cover applies like any session.
- **A pupil joins the group after the notice**: the session shows in the pupil's week; no notice is sent
  late.
- **A pupil leaves the group before the session**: the pupil's guardians get no follow-up for it; their
  copy of the first notice stays in their inbox, as 005 keeps sent notices.
- **Two pupils in another session**: both blocks carry 019's overlap mark in the pupils' weeks; which one
  they attend is the family's and the school's call.
- **Burst of edits**: every date, time or room change after the first notice sends one update; the
  direction sees one "not seen" entry per session, not per edit.
- **Second school**: a school with a different weekend and terms gets its own window, rest days and session
  types.
- **Weekly rest day**: allowed for everyone with a warning; a published holiday on that date still blocks.
- **A type is hidden** after sessions used it: those sessions keep their type; it is no longer offered in
  the form.
- **MCP or phone offline**: adding needs a connection; the phones do not queue an add offline.

## Requirements *(mandatory)*

### Functional Requirements

**Who may add**

- **FR-001**: Every teacher MUST be able to add an extra session for a group she is assigned to on the
  session's date (effective-dated, 003 FR-008 and FR-021), with herself as the session's teacher. She
  MUST NOT pick another teacher or a group she is not assigned to on that date.
- **FR-002**: The director and the administrator MUST be able to add an extra session for any group of
  their school with any teacher, either applied at once or saved as a 003 draft that is published later.
- **FR-003**: No school setting turns the teacher's entry point on or off.

**The form**

- **FR-004**: The form MUST take group, date, start time, end time, an optional room («بلا غرفة»), a
  session type, an optional reason and an optional note to pupils. Reason: up to 500 characters, seen by
  the direction and kept in the history, never shown to families. Note: up to 300 characters, shown with
  the session in the pupils' and families' weeks and in the families' notice. Both free-text fields show a
  hint under the field not to write health details or pupils' names, since the reason concerns minors and
  the note reaches every family of the group.
- **FR-005**: The session type MUST be one of the school's active session types. Every school starts with
  five default types whose labels come from the translation catalog: «حصة تعويضية», «مراجعة إضافية»,
  «استدراك الحفظ والتلاوة», «نشاط أو تقييم», «أخرى».
- **FR-005a**: The director and the administrator (school settings belong to these roles in 001; there is
  no separate settings permission) MUST be able to
  rename a type, add a type, hide a type and show it again, on the web, Android, iPhone and MCP. A school
  keeps at least one active type and at most 12. A renamed or added type is stored as the school typed it;
  a default type that was never renamed keeps showing in the reader's language. Hiding never removes a type
  from sessions that already use it; those sessions keep showing it. Every change is a history record with
  actor and time.
- **FR-006**: Entry points: for teachers, the «جدولي» header band and each group page on the web, a «+»
  on her week and a button on each group page on the phones; starting from a group prefills and locks it.
  For the direction, the «الحصص الإضافية» tab and its header action and the existing 003 page on the web,
  and a «+» on the «الجدول» tab on the phones. No new navigation item is added.
  *Amended 2026-12-31 by 064: the office also adds an extra session from the timetable week and from Spotlight (064 FR-027, FR-041).*

**When**

- **FR-007**: The session MUST be one-off: one date, one time range. There is no repeat option.
- **FR-008**: The date MUST be from today (with a start time still ahead) to the last day of the current
  term, and inside the group's activity period (003 FR-008a). Past dates are refused.
- **FR-009**: The date MUST NOT fall on a published holiday or closure that covers the group's programme.
- **FR-010**: A teacher and the office MAY add a session on the school's weekly rest day or on a day the
  group's programme does not teach; the check shows either as a warning (FR-012).

**Availability check**

- **FR-011**: The form MUST check availability while the user types, on every channel, and MUST re-check
  on save. Hard blocks: the teacher has another session; the group has another session; the room, when
  chosen, has another session; the date breaks FR-008 or FR-009. With no room chosen, no room check runs.
- **FR-012**: Warnings, which the user can save past: pupils of the group with another session at that
  time; a time outside the teacher's weekly availability; the school's weekly rest day; a day the group's
  programme does not teach. They apply to teachers and the office alike.
- **FR-013**: For a teacher, a taken room is shown as taken without naming the session, group or teacher
  holding it, together with the free rooms; a pupil warning names only pupils of her own group and does
  not name their other session. The office sees all names.
- **FR-014**: The office's teacher picker MUST list free teachers first, then the others with the reason
  they are not free. *(Amended 2026-12-29.)* It preselects the group's teacher on the chosen date, and an extra
  session is saved only with a teacher. Time is chosen with a time control on every channel. A notice about a
  session that has lost its teacher leaves the teacher out of the sentence.

**Live session and registers**

- **FR-015**: A teacher's add and an office add applied at once MUST make the session live immediately, with
  no approval step. The session is a dated 003 session for that date only and never changes the weekly
  timetable.
- **FR-016**: The session MUST have a register like any dated session (004): it counts in expected and
  late registers, can be scanned into (027 FR-019), and is found by session search (027 FR-005).

**Marking in every week**

- **FR-017**: Wherever sessions are drawn (the teacher's week and group pages, the office's today and
  session search, the director's phone schedule, the pupils' and families' weeks, the register header and
  the dated session page), an extra session MUST carry the «حصة إضافية» mark: the school palette's accent
  colour as fill and border (gold in the demo palette), a plus icon, and the word «حصة إضافية», so colour
  is never the only signal. The type shows as the sub-line.
- **FR-018**: A cancelled extra session MUST use the existing cancelled style; an extra session without a
  room shows no room line.

**The direction's review**

- **FR-019**: The office MUST have a «الحصص الإضافية» daily tab listing extra sessions of this week, this
  month or all time, with filters «لم تُراجَع», «أضافها المعلّمون», «أضافتها الإدارة» and «ملغاة», a
  week summary (count, how many by teachers, total time), and an action to add one. Rows have one uniform
  height.
- **FR-020**: Opening a row MUST show the session in a centred modal on desktop web and a bottom sheet on
  narrow web and phones (never a side drawer): facts, reason or «لم يذكر المعلّم سببًا», the full check
  with names, the history, and the actions «اطّلعت», «تعديل», «إلغاء الحصة» and «فتح الحصة».
- **FR-021**: "Seen" («اطّلعت») MUST be recorded per office member and clear only that member's count. The
  list MUST offer «اطّلعت على الكل». A session that its teacher edits or cancels becomes not seen again
  for every office member. Sessions the office added never count as not seen.
- **FR-022** *(superseded 2026-12-20 by FR-045; kept for history)*: The office home MUST show a calm strip counting the teacher-added sessions the viewer has not
  seen, naming the teachers and groups, linking to the list, and hidden when the count is zero. With the
  late-registers strip present they share one row, half each; alone it is full width; on narrow screens
  they stack.
- **FR-023** *(superseded 2026-12-20 by FR-045; kept for history)*: The director's and administrator's phone Home MUST show a card with the same count, after the
  outstanding-registers card (033 FR-009), opening the list; hidden when the count is zero.
- **FR-024**: A teacher-added session whose teacher is no longer assigned to the group, or has left the
  school, on its date MUST appear in the list flagged as needing a decision.

**Edit and cancel**

- **FR-025**: The teacher who added a session (while still its teacher and assigned to the group) and the
  office MUST be able to change its date, time, room, type and note, or cancel it, until its start time and
  as long as its register holds no mark. The office may also change its teacher. The group cannot change;
  a different group needs a new session. Every edit re-runs the check.
- **FR-026**: Cancelling MUST keep the session as a cancelled record (003's cancel path), drop it from
  expected registers (003 FR-015), and send the families' follow-up. A reason is optional when editing or
  cancelling, as on the add form; when given it is kept in the history and shown to the direction, never
  to families.
- **FR-027**: After the start time, only the register changes, through 004's corrections.

**Families**

- **FR-028**: When a session goes live (teacher add, office apply, or publication of an office draft), the
  school MUST send an automatic 005 notice, from the school, to every guardian with an active link to a
  pupil who is a member of the group on the session's date (005 FR-029's per-pupil audience, the pupils
  being the group's members on that date, used for an ordinary notice as 005 FR-036 allows). It is a non-urgent group announcement in
  «رسائل المدرسة»; it is not a child-specific item, so the 038/040 rule that keeps those out of الرسائل
  does not apply. Acknowledgement and private reply follow 005's settings for a non-urgent notice.
  *Amended 2026-12-31 by 064: its notice may wait five minutes, or leaves at once when the lesson starts within two hours (064 FR-030).*
- **FR-029**: The notice MUST state date, time, room when chosen, type, teacher and the note to pupils, and
  link to the child's week. It MUST NOT contain the reason, the availability check, or any other pupil's
  name.
- **FR-030**: A cancelled session MUST send a follow-up notice, linked to the first, to the guardians who
  received the first notice and are still linked. It states the cancellation only.
- **FR-031**: After the first notice, a change of date, time or room MUST send an update notice, linked to
  the first, and its push to the guardians who received the first notice and are still eligible. When a
  date change makes a guardian newly eligible, that guardian gets the first notice as it now reads; when it
  makes a guardian who got the first notice no longer eligible, that guardian gets the cancel follow-up. A change of type, note or teacher sends no update; the
  child's week shows the new values.
- **FR-032**: No add, edit or cancel form has a switch to skip the families' notice.

**Push notifications (constitution VII)**

- **FR-033**: The families' notice, any update and the cancel follow-up MUST each send a push to eligible
  guardians in 037's existing optional «school notices» category (037 FR-020), with only the school name, a generic
  translated prompt and an opaque link (037 FR-005). A guardian with the category off still has the notice
  in the inbox.
- **FR-034**: The director and the administrator MUST get a push when a teacher adds, edits or cancels an
  extra session, and the session's teacher MUST get a push when someone else adds, changes or cancels a
  session she teaches. Both use the optional staff category «الحصص الإضافية» (037 FR-022), on by default
  (037 FR-002). The push carries only the school name, a generic prompt and an opaque link (037 FR-005); it opens the session's sheet in the direction's list, or the teacher's dated
  session page. The actor never gets a push for their own action. The «يحتاج انتباهك» card (FR-045), the list and the week
  stay the place of record; a staff member with the category off loses nothing but the push.

**History**

- **FR-035**: Every add, edit, cancel, "seen" and notice sent MUST be a new history record with actor,
  time, reason when given, and channel (web, Android, iPhone, MCP). Nothing is rewritten or deleted
  (constitution IV). The history shows in the direction's modal and on the dated session page.
- **FR-035a**: Extra sessions, their reasons and notes, the history and the seen marks are kept with no
  automatic removal in v1, and removed only through the school's exit process (008). The legal retention
  period under Law 18-07 MUST be settled in the plan before any real school data is imported; if it
  requires a limit, this requirement is amended.

**Access (constitution III)**

- **FR-036**: Access is re-checked on every read and write. A teacher sees and changes only her own
  sessions; she never learns who holds a room or which session her pupils are in; she sees names only of
  pupils in groups she is assigned to. Guardians and students see published extra sessions of the child's
  own groups only (003 FR-019). Drafts are office-only. Nothing crosses schools.
- **FR-037**: Access tests MUST cover: a teacher adding for a group she is not assigned to, or was assigned
  to only before the date; a teacher editing a colleague's session; a teacher reading the holder of a taken
  room; a teacher seeing a pupil name outside her groups; a teacher changing session types; a guardian of an unrelated child; an ended
  guardian link; and a user of another school. They live in a new module of the single access test binary
  (`mod <name>;` in `tests/access/tests/main.rs`, no new test target).

**Parity and channels**

- **FR-038**: Android and iPhone MUST ship every screen of this feature in the same change (017 FR-003):
  the teacher's add, edit and cancel, the direction's list, sheet, attention cards (FR-045) and add, the session-type
  settings, and the families' notice and week mark. `cargo run -p tokens -- parity` passes.
- **FR-039**: The director's MCP server (026) MUST offer add, list, view, edit, cancel, mark seen and mark
  all seen, and list, rename, add, hide and show session types, with the same rules, checks and history.
  Read tools carry the read-only hint, the others the state-changing hint, and cancel carries the
  destructive hint (026 FR-017), as decided for 038, 039 and 040 alike.

**Product rules**

- **FR-040**: Every visible string, notice and push text MUST come from the translation catalog in Arabic,
  French and English, with Arabic as the source. No selected tab, segment or filter uses a solid ink fill;
  they use the school tint.
- **FR-040a**: Adding, editing or cancelling a session MUST fit one request's budget (10 ms of CPU, 50
  subrequests, constitution). Creating the families' notice and its per-guardian delivery, and the staff
  pushes, MUST run through the queue in small idempotent chunks (005 and 037 delivery), never inside the
  request that saved the session.
- **FR-041**: New database functions are revoked from `PUBLIC`; `EXECUTE` is granted to `manbitna_app` only
  where the app calls them, and each is added to the `APP_CALLABLE_FUNCTIONS` allowlist test in the same
  change.
- **FR-042**: The demo seed (`tools/seed/src/demo/`) MUST include, in the same change, the default session
  types plus one renamed type, one extra session added by the demo teacher, one added by the demo director, and one cancelled, with
  their notices; the template coverage test passes.
- **FR-043**: The demo build MUST send the families' notices and pushes, and the staff pushes, through its
  own implementation of the sender port, which stores them in the demo mailbox (`crates/app/tests/demo_mailbox.rs`); no demo build
  wires a real sender.
- **FR-044**: The feature MUST work for a second fixture school with different weekend days, terms and
  palette, and tests MUST prove a user of one school cannot read, add, edit or mark seen an extra session of
  the other, nor read or change its session types.
- **FR-045** *(amended 2026-12-20)*: Extra sessions add these card types to the office home's
  «يحتاج انتباهك» list (027 FR-028 to FR-033; phone: 033 FR-020), shown to the director and
  administrators only, with "seen" counted per office member (FR-021). They replace FR-022 and FR-023:
  there is no strip beside the late-registers warning and no separate phone card. The late-registers
  warning (027 FR-003, FR-004; 033 FR-009) is not part of the list and keeps its own place.

  | Card | Appears when | Title · status line | Action | Leaves when |
  |---|---|---|---|---|
  | New extra sessions | The viewer has at least one teacher-added session not marked seen | «حصتان إضافيتان جديدتان» (count) · teachers and groups | Opens «الحصص الإضافية» filtered to not reviewed | The viewer has none left unseen |
  | Extra session needing a decision | FR-024 flags a session | Group and date · the reason it needs a decision | Opens the session's sheet | The session is edited, reassigned or cancelled |

### Changes to 003

Applied on 2026-12-20 as a dated amendment of 003 (spec FR-014 and FR-021; `data-model.md`
`session_changes.reason`, `cancel_reason` value `teacher` and `cancel_note`; `contracts/web-routes.md`
"Reasons" and weekend days shown when a session falls on them). For the record:

- **003 FR-021**: add "a teacher may add, edit and cancel extra one-off sessions for a group she is assigned
  to, with herself as teacher, as specified in 039".
- **003 FR-014**: add "an extra session added by a teacher, or applied at once by the office, goes live
  without a draft (039 FR-015)".
- **003 data model**: `session_changes.reason` is "Required, 3–500 characters" today; for an extra session it
  becomes optional (039 FR-004).
- **003 contracts** (`contracts/web-routes.md`, "Reasons"): every cancel opens a dialog with a required
  reason today; for an extra session the edit and cancel reason becomes optional (039 FR-026).

### Changes to 037

Applied on 2026-12-20 as 037 FR-022 and two inventory rows for the optional staff category
«الحصص الإضافية». A teacher adds, edits
or cancels an extra session: eligible are the current director and administrators, excluding the actor. An
office member adds, changes or cancels an extra session for a teacher: eligible is that teacher while
currently assigned, excluding the actor. Both rows cite 039 FR-034.

### Key Entities

- **Extra session**: a 003 dated session of source one-off, for one group, date and time range, with a
  teacher, an optional room, a type from the school's session types, an optional reason, an optional note to pupils, who
  added it and from which channel, and its status (live, cancelled, taught).
- **Session type**: a school's list of extra-session types: the five defaults plus any the school added,
  each with a label (catalog label for an unrenamed default, or the school's own text) and an active or
  hidden state.
- **Extra session history entry**: one record per add, edit, cancel, seen and notice sent: actor, time,
  reason when given, channel, and the values before and after for an edit.
- **Seen mark**: an office member, an extra session and when that member marked it seen; reset by a
  teacher's later edit or cancel.
- **Family notice**: the automatic 005 notice and its follow-ups, linked to the extra session and to the
  guardians who received it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A teacher adds an extra session for one of her groups on a phone in under 1 minute without
  help.
- **SC-002**: In tests, 100% of attempts by a teacher to add for a group she is not assigned to on that date,
  or to edit a colleague's session, are refused, and no response reveals who holds a taken room.
- **SC-003**: Every session a teacher adds counts in every office member's «يحتاج انتباهك» card (FR-045),
  on web and phone, the next time they open the office home, until that member marks it seen.
- **SC-004**: Within 1 minute of a session going live or being cancelled, 100% of linked guardians of the
  group's pupils have the notice in their inbox, and no other guardian has it.
- **SC-005**: No notice, push, log or teacher-facing view in the tests contains the reason, the room holder or
  a pupil name outside the reader's reach.
- **SC-006**: Cancelled extra sessions are never counted as missing registers.

## Assumptions

- Teachers add only for groups they are assigned to on the date (founder assumption confirmed in the
  2026-12-20 review: "every teacher (own groups)").
- "Current term" is the term containing today, or the next term when today falls between terms.
- The teacher who added a session edits and cancels only her own sessions; a session the office added for
  her is changed by the office.
- The direction gets no inbox message, since the inbox holds notices and a busy week would flood it.
- Push notifications open the item; marking seen or acknowledging happens in the app, not from a button on
  the notification itself (037 FR-005 keeps pushes to a generic prompt and a link).
- The family notice is non-urgent in the sense of 005 FR-020, which is why its push sits in the optional
  «school notices» category.
- A pattern hint in the office list (the same group and time added several weeks running) is not in 039.

## Out of Scope

- Approval of teacher-added sessions by the direction (deferred by the founder; may come later).
- Repeating extra sessions; a recurring change stays a timetable change or a 003 temporary timetable.
- Teacher pay for extra sessions (007).
- Adding a session in the past; a session held but never recorded goes through the office and 004
  corrections.
