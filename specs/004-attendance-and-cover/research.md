# Research: Teacher Absence, Cover and Student Attendance

**Feature**: 004-attendance-and-cover | **Date**: 2026-11-30 | **Plan**: [plan.md](plan.md)

All Technical Context unknowns are resolved below, in the format **Decision / Rationale /
Alternatives considered**. Decisions already taken by feature 001 are cited, not repeated (for
example "001 research R2" is the per-request transaction and query budget).

Names of columns and functions owned by 002 and 003 are the ones 004 **needs**; they are listed
under "Needs from other features" in the final report of this plan and in data-model.md
"Dependencies". If a sibling plan names something differently, only the SQL in `crates/db`
changes.

---

## R1. What a register is, and how "expected" is derived

**Decision**:
- A register is identified by **one session** (003 `sessions`):
  - `per_session` mode: the register's session is the session itself;
  - `daily` mode: one register per group per day, **anchored on the group's first non-cancelled
    session of that date**. The anchor is fixed when the register row is first created.
- The API addresses a register by that session id (`/sessions/{sessionId}/register`). Clients never
  invent register ids, so two devices cannot create two registers for the same session.
- **Expected registers are derived, not stored.** A SQL function `app.expected_registers(from, to)`
  returns, for each date, the sessions (or group-days) that need a register: not cancelled, group
  with at least one enrolled pupil on that date, mode taken from `attendance_mode_periods` for that
  date (R14). A `registers` row is created lazily by the first sync or submit.
- Status as the person sees it:
  - **untouched**: no `registers` row (or none with a mark);
  - **in progress**: a row exists, `status = in_progress`;
  - **submitted**: `status = submitted`.
- The register is **due** at `session end + grace` (per-session) or at the school's daily cutoff time
  (daily), both school settings (data-model `attendance_settings`). Past due and not submitted is
  **outstanding**.
- Only a session on or before today (school timezone) may have a register opened for taking marks
  (`session_in_future` otherwise).

**Rationale**:
- Deriving "expected" from the timetable means a cancelled session (003) drops out by itself (FR-021,
  SC-005) and a later timetable edit never leaves orphaned expectations.
- Keying by session gives a natural idempotency key for the offline protocol (R3).
- Anchoring on the first session is the simplest rule that gives exactly one register per group per
  day (US7). A designation UI is not needed for the pilot (constitution VIII).

**Alternatives considered**:
- **Materialise a `registers` row for every expected register each night**: needs a cron, creates
  thousands of empty rows, and goes stale when the timetable changes.
- **Client-generated register ids**: two devices (or a teacher and the office) would race to create
  two registers for one session.
- **A school-chosen "register session" flag on timetable slots (003)**: richer, but a 003 change and a
  UI for a rule the pilot does not need. Recorded as a possible later extension. Known limit: in daily
  mode, if the anchor session has no teacher present (uncovered), the office takes the register
  (administrators may always write).

---

## R2. How marks are stored, corrected and read

**Decision**:
- `attendance_marks`: one row per pupil per register.
  - While the register is `in_progress` the row is a **draft** and is updated in place by sync
    (the pupil's current mark, or `NULL` when the teacher cleared it).
  - When the register is submitted the rows become **immutable**: a trigger refuses any `UPDATE` or
    `DELETE` on marks of a submitted register, and `DELETE` is never granted.
- Corrections are **`attendance_corrections`**: append-only rows with `from_mark`, `to_mark`, reason,
  actor, server time, device time and a per-mark sequence. A correction is a compare-and-set: it
  states the mark the corrector saw (`from_mark`) and is refused with `mark_changed` if the effective
  mark is different.
- The **effective mark** is the latest correction's `to_mark`, else the submitted mark. It is
  produced by one view, `student_attendance_effective`, which returns rows only for
  `registers.status = 'submitted'` and `sessions.status <> 'cancelled'`.
  **Every** read of attendance (family, office, reports, 007 evidence) goes through this view.
- A submit requires every pupil on the roster to carry a mark. "Mark remaining present" (FR-014) is a
  deliberate aid that sets only unmarked pupils; nothing is ever defaulted to present or absent.
- Pupils appear on a roster by 003 `group_enrolments` effective on the **session date**. A pupil who
  starts tomorrow is not on today's roster; a pupil who left yesterday is not on today's.
- A pupil added to a submitted register later (back-dated enrolment) is a correction with
  `from_mark = NULL`, by an administrator only, which also creates the mark row.

**Rationale**:
- Drafts are not history: mutating them in place avoids a row per tap, which would multiply storage
  by about 4 for no benefit. The moment a register is submitted it becomes a record, and constitution
  IV applies.
- A single read path makes SC-005 ("zero cancelled or unsubmitted counted as absence") a property of
  one view that one test can prove, instead of a rule every query must remember.

**Alternatives considered**:
- **Append-only mark versions for drafts too**: about 3 to 4 times the rows, noisy history.
- **Corrections editing the mark and relying on `audit_events` for history**: it violates "a
  correction is a new linked record", and the original would only be recoverable from a JSON diff.
- **Allowing submit with unmarked pupils and treating them as "not recorded"**: leaves ambiguous
  registers and invites silent defaults.

---

## R3. The offline sync protocol

**Decision**: one protocol, used identically by Android and the web island.

- **Batch.** A client sends operations in a **batch** with a client-generated `batch_id` (UUIDv7):
  `POST /sessions/{sessionId}/register/sync`.
  - Each op is `{op_id, student_id, mark | null, marked_at}`; `marked_at` is the device clock.
  - A batch may end with a `submit` object carrying the `student_ids` the device believed to be the
    roster.
- **Sealed batches.** The client seals a batch when it first tries to send it and never changes it
  afterwards. Retries resend the same body with the same `batch_id`. Taps made while a batch is in
  flight go into the next batch.
- **Idempotency.** The server stores a receipt `(school_id, batch_id)` with a hash of the request and
  the response. A replay with the same hash returns the stored response byte for byte; the same id
  with a different body is `422 batch_id_reused`. Applying marks twice is therefore impossible.
- **Per-pupil last-write rule** (drafts only): an op is applied if its effective time is later than the
  stored one, where effective time is `min(marked_at, received_at)` (a fast device clock cannot win
  against the server) with ties broken by `batch_id`. An op that loses is reported in `conflicts`
  with the server's mark, who set it and when; the client adopts the server value and tells the
  teacher.
- **Revision.** The register carries an integer `revision` increased by every applied batch. The
  client sends `base_revision`; it is advisory, used to tell the client "someone else changed this
  register since you last looked".
- **Submit.**
  - Accepted if every pupil currently on the roster has a mark after applying the batch. Marks for
    pupils not on the roster are ignored and listed in `rejected` (`not_on_roster`).
  - If a pupil is missing (roster grew while offline): `422 roster_incomplete` with `missing` and the
    current roster; the register stays in progress and the teacher marks the new pupil and resubmits.
  - If the register is **already submitted** by a different batch (for example the office submitted it
    while the teacher was offline): `409 register_submitted` with the submitted register. The device
    keeps its differing marks and offers them as **proposed corrections** (the teacher adds a reason).
    Nothing is overwritten.
  - If the session was cancelled meanwhile: `409 session_cancelled`; local marks are kept but not sent.
- **Corrections** use `POST /sessions/{sessionId}/register/corrections` with the same batch and receipt
  mechanism and a per-op compare-and-set on the mark the corrector saw. A stale op is returned as
  `rejected` with `mark_changed` and the current effective mark.
- **The window for offline corrections** is judged at `min(marked_at, received_at)`, and a batch is
  accepted for up to 3 days after the window closes (offline grace). Beyond that the answer is
  `423 correction_window_closed` and the teacher is told to ask the office.
- **Indicator states** (009 #39):
  - `saved_local`: ops exist that the server has not acknowledged (offline, or not yet tried);
  - `sending`: a batch is in flight;
  - `sent`: the latest batch was acknowledged; the text shows the server's `received_at` in school time;
  - `failed`: a non-retryable answer (4xx other than 401, 408, 429) or three consecutive failures; the
    queue is kept and the text offers "إعادة المحاولة".
  - A register the teacher submitted but the server has not acknowledged shows as **submitted on this
    phone, not yet received by the school**; it never shows as `sent` before the 200.
- **401 while offline-queued** (session expired): the queue is kept, the indicator shows `failed` with a
  sign-in action, and the queue is flushed after sign-in. A 403 for a removed membership drops the
  queue only after the person confirms (the app says what will be discarded).

**Rationale**:
- Whole-register sync with sealed, replayable batches is the smallest design in which a lost response
  cannot lose or duplicate a mark, and where "did it reach the school" has one answer: a stored receipt.
- Server-authoritative time prevents a wrong phone clock from overwriting a newer mark.
- Treating a second submission as proposed corrections respects constitution IV even for races.

**Alternatives considered**:
- **CRDTs or operational transforms**: far more machinery than a 4-value-per-pupil register needs.
- **Server-assigned sequence numbers per device**: needs a handshake before the first offline tap.
- **Optimistic "last submit wins" on whole registers**: silently discards a teacher's marks.
- **Sending each tap as its own request**: dozens of requests per register, and each one can fail on
  its own.

---

## R4. Android offline store and background sync

**Decision**:
- **Local store (Room)**: tables `local_register` (session id, status, revision, roster json,
  fetched-at), `local_mark` (session id, student id, mark, marked-at, dirty), `outbox_batch` (batch id,
  session id, sealed body, attempts, state). All writes for one tap happen in one Room transaction.
- **Sync (WorkManager)**: one unique work per session (`APPEND_OR_REPLACE`), constraint `CONNECTED`,
  exponential back-off from 30 s to 1 h, expedited when the teacher taps "إرسال السجل". The app also
  flushes when it comes to the foreground and on connectivity change.
- **Prefetch**: when the teacher opens the app and every 6 hours (periodic work), the app calls
  `GET /registers/mine?from=today&to=<next 2 teaching days>` and fetches each register view. Cover
  sessions published later arrive with the next prefetch or push (005); the teacher can always pull to
  refresh.
- **Privacy and purge**: the store lives in the app's private storage (Android file-based encryption
  on 8+). It holds names and marks only. Rosters are deleted 72 hours after their date, on sign-out and
  when the membership ends. **Unsent operations are never purged silently**: if one is older than 72 h
  the screen says so and asks the teacher to send or discard it.
- **No SQLCipher**: it would add several MB (the app must stay under 15 MB) for data that the platform
  already encrypts at rest and that holds no contact or health data.

**Rationale**: matches the constitution (stored on the phone, synced in the background) with
standard, well-supported components that survive process death on low-end devices.

**Alternatives considered**:
- **DataStore or JSON files**: no transactions, so a crash between "mark" and "queue" can lose a tap.
- **Foreground service for sync**: battery-hostile, often killed on cheap phones.
- **SQLCipher**: size and complexity against a low residual risk (see above).

---

## R5. Web offline: one island, IndexedDB, a service worker

**Decision**:
- **Page**: the register page is server-rendered with real radio inputs and a normal form, so it works
  without JavaScript (the whole register posts in one request). The island (`static/js/register.js`,
  at most 6 KB gzip) enhances it:
  - saves each change to IndexedDB at once (`marks`, `batches`);
  - seals and sends batches to the **web sync route** `POST /s/{slug}/teacher/sessions/{id}/register/sync`
    (the same handler as the API operation);
  - drives the sync indicator (009 #39), "الباقون حاضرون" with its undo toast (#34), and the submit;
  - applies queued local marks on top of the server-rendered state when the page loads offline.
- **Service worker** (`static/sw.js`, at most 3 KB for the register module):
  - precaches the shell (CSS, fonts, the island) from the static manifest;
  - on the teacher's home and on the "my registers" page, the island asks the worker to cache the HTML
    of today's and tomorrow's register pages (`caches.open('registers-v1')`); the worker serves them
    network-first with a cache fallback;
  - evicts cached register pages after 72 hours and on a `signed-out` message from the page.
- **Flush triggers**: `online` event, `visibilitychange`, a 30 s timer while the page is open, and
  Background Sync (`sync` event, tag `register-flush`) where the browser supports it (Chrome on
  Android). Safari on iPhone has no Background Sync: the queue is flushed the next time the page or the
  installed app opens, and the indicator says `saved_local` until then. This limit is shown in the
  quickstart (V9).
- **CSRF**: 001 uses an `Origin` check, not tokens, so a cached page never carries a stale token.
- **JS budget**: page total at most 30 KB gzip (constitution): htmx about 15, 009 base about 4,
  register island 6, service worker 3 (loaded separately), headroom 2. The 001 budget check counts the
  island and the worker.
- **`sw.js` is shared with 005** (web push). 004 creates a dispatcher that `importScripts` one module
  per feature (`sw/register.js`; 005 adds `sw/push.js`) so the two features never edit the same code.

**Rationale**: keeps the no-framework, no-build web stack, and still gives office staff and iPhone
users an installed web register that survives a dropped connection.

**Alternatives considered**:
- **Render the register client-side from JSON**: needs a client template layer, more JS than the
  budget allows.
- **Workbox**: larger than the whole register budget.
- **Cache pages by the HTTP cache**: pages are `private, no-store` (they hold pupil names), so the
  worker keeps its own, time-limited, sign-out-purged copy instead.

---

## R6. The correction window and the teaching calendar

**Decision**:
- The window is a school setting, `correction_window_teaching_days` (0 to 5, default 1): it closes at
  the **end of the N-th teaching day after the session date** in the school timezone (default: end of
  the next teaching day, as the spec assumes). Computed by `app.correction_window_end(school, date)`,
  which uses 003's `app.next_teaching_day(school, date)` so weekends, holidays and closures are skipped.
- Inside the window the **teacher of record** may correct marks (with a reason). After it, only the
  administrator and director may, with a reason, at any time (FR-017).
- The window also bounds **late submission by a teacher**. After it, an unsubmitted register can be
  submitted only by an administrator or director, with a reason stored on the register
  (`late_reason`), and the audit event is `register.submitted_late`.
- Converting **absent to excused** by correction is restricted to the roles in
  `excuse_conversion_roles` (default `{administrator}`; the director is always allowed) (FR-025). The
  teacher's own first mark may be "excused" without restriction; only the later conversion is gated.

**Rationale**: counts in teaching days, not clock hours, so a Thursday register is correctable on
Sunday in a Friday–Saturday-weekend school (Sidr) and on Monday in Nour. Re-evaluated on every
read, so changing the setting takes effect at once (constitution III: re-checked at read time).

**Alternatives considered**:
- **A fixed number of hours**: breaks across weekends and holidays.
- **Storing the window end on the register**: goes stale when the school changes the setting or the
  calendar.

---

## R7. Teacher of record, and cover access that ends on time

**Decision**:
- A SQL view `session_teacher_of_record` yields, per session, the person responsible:
  the **active cover assignment's substitute** if one exists, else the session's planned teacher (003).
  The absent teacher is therefore not the teacher of record for a session once cover is published, and
  the absent teacher's other (future) sessions are untouched (FR-008).
- **Roster and write access** (`policy::can(OpenRoster | WriteRegister, session)`):
  1. the teacher of record, while `now ≤ correction_window_end(session date)`;
  2. the person who **submitted** the register, for corrections until the window closes, even if the
     cover assignment was removed after they submitted (spec edge case);
  3. director and administrator roles (any time, corrections with reason).
- A **removed** substitute who did not submit has no access from the moment the assignment ends. A
  substitute whose assignment ended normally keeps access to the register they submitted until the
  window closes, then loses it (FR-009, SC-006).
- Teachers with a current `teaching_assignments` row for the group (003) may **read** its registers
  (not write), because they teach the group (constitution III).
- Access is evaluated per request in one query (`relationships/cover.rs`), never cached.
- A substitute's membership (when created for the cover window, R11) ends on the date the window closes,
  so even a bug in the register query would meet the membership guard in `begin_request` (001 R2).

**Rationale**: "who may open this roster" has one definition, in one place, tested with the
expired-substitute case from the constitution.

**Alternatives considered**:
- **Updating `sessions.teacher_staff_id` in 003's table when cover is published**: it would alter 003's
  record and lose the planned teacher (and would break "the absent teacher's timetable is untouched").
  003's views read `session_teacher_of_record` instead.
- **Time-boxed tokens for substitutes**: duplicate access logic outside `domain::policy`.

---

## R8. Affected sessions, materialised sessions, and cancelling

**Decision**:
- **Affected sessions are derived**: `app.affected_sessions(absence_id)` returns the sessions whose
  *current* teacher of record (planned or cover) is the absent person and whose time overlaps the
  absence range, not cancelled. A substitute who reports an absence therefore also affects the sessions
  they were covering.
- Before computing, 004 asks 003 to **materialise** session rows for the range
  (`db::sessions::materialise(school, from, to)`, idempotent). Registers, decisions and assignments
  reference real `sessions` rows through composite foreign keys.
- The desk shows, per affected session, a **state**: `pending` (no decision), `assigned`, `cancelled`,
  `uncovered` (decided). A reported but unconfirmed absence shows its sessions as
  `pending_confirmation` to the office and the director, read only (US1 scenario 3); decisions can be
  taken only on **confirmed** absences.
- **Cancelling**: a `cancelled` decision calls 003's `cancel` in the same transaction
  (`db::sessions::cancel(session, cause = teacher_absence, reason)`), so the session's own status stays
  the single truth that families, rosters and counts read. Changing a cancelled decision to cover calls
  `reinstate`. 003 refuses to cancel a session whose register already has marks, using the port
  `registers::has_marks(session)` that 004 implements.
- **Withdrawing an absence** supersedes all its current decisions in one transaction (assignments end
  with cause `absence_withdrawn`, cancelled sessions are reinstated).
- **Amending a confirmed absence** (a late change, FR-011; administrator only, reason required) creates
  a replacement absence linked by `replaces_absence_id` and withdraws the old one the same way; sessions
  that are still affected are shown as pending again, with their previous decision visible in history.

**Rationale**: derived sets cannot drift from the timetable; one source of truth for a session's
cancelled status.

**Alternatives considered**:
- **Stored absence–session link rows**: stale as soon as the timetable is republished.
- **Treating "cancelled by absence" as 004's own flag**: 003's views, guardians' schedules and the
  expected-register function would all have to learn a second cancellation source.

---

## R9. Cover decisions, concurrency, overrides

**Decision**:
- **Append-only.** `cover_decisions` holds every decision; a new decision for a session marks the
  previous one superseded. A partial unique index allows **one current decision per session**.
  `cover_assignments` is the child of an `assigned` decision and carries the substitute, the override
  details and the end of responsibility.
- **Concurrency (two office users).** The request carries `expected_decision_id` (the current decision
  the client saw, or `null`). If it differs, the answer is `409 cover_conflict` with the current
  decision, so the second user "is told and sees the current assignment". The unique index is the
  backstop.
- **Reason rules.** A reason is required when changing an existing decision, or when the session has
  already started (a late change, FR-011), and then only an administrator, director or the coordinator
  may decide. A first decision before the session starts needs only an optional note. "Uncovered,
  decided" always needs a note (US2 scenario 3).
- **Eligibility** (FR-006), computed by one query and a pure function:
  - **suggested**: staff active on the date, within weekly availability, no overlapping session as
    teacher of record, no confirmed absence overlapping, not the absent person;
  - **needs override** (selectable with an override reason; recorded as `override_flags`):
    outside availability, or has an overlapping session (for example one substitute taking two groups
    together);
  - **blocked** (never selectable): the absent person (during their absence), anyone with a
    confirmed absence overlapping the session, anyone not active on that date. Enforced again by a
    constraint trigger on `cover_assignments`.
- Publishing is **immediate**: assigning creates an active assignment, updates the substitute's and the
  office's timetable (through `session_teacher_of_record`), and writes the `cover.decided` outbox event.
  There is no draft state.

**Rationale**: cover is an emergency action (SC-004: under one minute); a draft state would let an
undecided session look decided. Overrides stay possible because real schools combine classes.

**Alternatives considered**:
- **Pessimistic locks on the session**: complicated and unneeded for two office users.
- **Hard-blocking an overlapping session**: forbids a legitimate combined class.
- **Draft then publish**: extra step in the most time-critical flow.

---

## R10. The cover coordinator

**Decision**:
- `cover_coordinators` is an **effective-dated designation** of one membership, set in school settings by
  the director or an administrator, with a reason when it ends. At most one is current (partial unique
  index).
- The coordinator gains the **cover desk** (view absences, confirm, decide cover, see options) for that
  period **even if their role is teacher**; it grants nothing else. `RelationshipProvider` gets
  `is_cover_coordinator(actor, at)`; `domain::policy` treats cover-desk access as
  `director ∨ administrator ∨ coordinator`.
- **Routing of `absence.reported`** (FR-004): to the current coordinator if there is one, otherwise to
  all active administrators; **always** also to all directors (the backup, who may also assign cover).
- It is not a new `permission_grants` permission: the 001 enum stays unchanged, and a designation has a
  start, an end and a reason, which a grant does not need to model.

**Rationale**: matches the founder's decision ("a named person, the director as backup") with the
smallest model, and a timetable manager who is a teacher needs no extra role.

**Alternatives considered**:
- **A `cover_desk` permission grant**: a 001 change, and a second place to learn who the coordinator is.
- **A column on `attendance_settings`**: loses the history of who coordinated when.

---

## R11. External and occasional substitutes; announcement rights

**Decision**:
- Substitutes are 003 `staff` rows (kind `occasional` or `external`) with limited active dates
  (003 FR-006). The cover request may include `invite_email` for a substitute with no account: 004 calls
  001's invitation function to create a `teacher` membership with `starts_on` = the session date and
  `ends_on` = the date the window closes. Such a person has no teaching assignments, so their teacher
  reach is the covered session only. They are never added to 003 groups.
- **Announcement rights** (FR-010): the office may tick "السماح بإرسال إعلانات لهذا الفوج". 004 then
  creates a 001 `permission_grants` row (`cover_announcements`, scope `{group_id}`, `ends_at` = window
  end, reason "cover") and revokes it when the assignment ends. This needs a small 001 policy change:
  that grant may be created by the cover desk (director, administrator, coordinator), not only by a
  holder of `manage_roles`. By default nothing is granted.

**Rationale**: the cover window defines both membership and grant, so nothing outlives it and nothing
needs a manual clean-up.

**Alternatives considered**:
- **Cover-only role**: a new role in 001 for what is a narrow teacher membership.
- **Permanent grant removed by hand**: exactly the kind of leftover the constitution forbids.

---

## R12. Family visibility, notifications, and the outbox

**Decision**:
- **Release.** `registers.released_at` (with `release_kind` `automatic` or `manual`).
  - Policy `on_submission` (pilot default): set in the same statement that submits.
  - Policy `office_review`: set by an office user (`POST …/release`, or the release queue).
  - A release cannot be undone; a wrong release is corrected like any mark. A policy change does not
    unrelease anything.
- **Who sees what.** A guardian reads `student_attendance_effective` for children they are linked to by
  a **current** `guardian_links` row (002), only where `released_at IS NOT NULL`; a student reads their
  own. The response carries the effective mark, the session or day, and a `corrected` flag, never the
  reason, the teacher or other pupils.
- **Events** are written to `attendance_outbox` in the same transaction as the change; payloads carry
  ids only, never names or numbers:

  | `kind` | Written when | Intended audience (resolved at delivery by 005) |
  |---|---|---|
  | `absence.reported` | an absence is reported or entered | coordinator (else administrators) + directors |
  | `absence.confirmed` | the office confirms | the teacher |
  | `absence.withdrawn` | an absence is withdrawn or replaced | the teacher, the substitutes concerned |
  | `cover.decided` | a decision is taken, changed or revoked | the substitute; families only if the office chooses, through 005 notices |
  | `register.reminder` | the office taps "remind" | the teacher of record |
  | `attendance.visible` | a register is released, or a released mark is corrected | guardians flagged `receives_attendance` on each child's link, **checked at delivery** |

- **Delivery.** After commit, the Worker enqueues `{school_id, outbox_ids[≤25]}` on the shared queue
  `manbitna-events`; a 10-minute cron enqueues rows older than 2 minutes that have no `processed_at`.
  Rows are unique per `(school_id, dedupe_key)` so a replayed batch or release cannot notify twice.
  The consumer belongs to 005; 004 provides `attendance_outbox` and the message schema.
- `attendance.visible` is emitted for effective marks of `absent`, `late` and `excused`, and for a
  correction on a released register whenever the effective mark changes (including back to present, so
  a family who was told "absent" is told it was corrected).

**Rationale**: the request stays within budget (one multi-row insert, one queue message); delivery
re-checks the link and the flag at send time (constitution III); push is an accelerator and the
inbox record (005) is the source of truth (constitution VII).

**Alternatives considered**:
- **Enqueueing from the request without an outbox**: loses events if the Worker dies after commit.
- **Notifying on `absent` and `late` only**: simpler, but an excused absence is an absence under
  FR-023; easy to narrow later without a schema change.
- **A Postgres `LISTEN/NOTIFY` consumer**: no long-lived process exists on Workers.

---

## R13. Reaching a family: contact attempts

**Decision**:
- `family_contact_attempts` records a staff member's call from an absence entry: who, when, which
  guardian link, **a reference to the number dialled** (`contact_number_id`, never the digits),
  purpose, outcome (`reached`, `no_answer`, `wrong_number`, `left_message`) and a short note.
- **Two steps**, because the system does not place calls (002 assumption): tapping the call button
  creates the attempt (`started_at`, outcome empty) and returns the `tel:` URI; after the call the
  staff member records the outcome (set once; a mistake is a new attempt). On the web a tiny handler
  in the register island logs the attempt with `navigator.sendBeacon` when the `tel:` link is tapped; without
  JavaScript the same record is made by the "سجّل اتصالًا" form, which carries the outcome in the same post.
- **Two taps**: the absent pupil's row opens a sheet (tap 1) showing the guardians in priority order,
  each with name and relationship above a Call button (tap 2). Name and relationship are visible before
  dialling (002 FR-011).
- **Access**: the operation requires the `guardian_contacts` grant (001); the number is read through
  002's reveal function, not duplicated here. Unverified numbers show a badge (002 FR-008).
- The table is **separate from notice acknowledgements** (005): different table, different event. 005
  can reuse it for urgent notices by adding a nullable `notice_id` and the purpose `urgent_notice`;
  004 defines `purpose` so that is an additive change.

**Rationale**: urgent follow-up never depends on the app (spec US6) and the distinction from an
acknowledgement is structural, not a label.

**Alternatives considered**:
- **Storing the number dialled**: another copy of a guardian number to protect and keep in sync.
- **Recording only after the call returns**: loses attempts when the app is killed during the call.

---

## R14. Attendance mode is effective-dated; 004 settings table

**Decision**:
- 001 holds the *current* `schools.attendance_mode`. 004 adds `attendance_mode_periods(school_id, mode,
  starts_on)`, written by a trigger on `schools` (insert, and update of `attendance_mode`). A change
  takes effect **the next calendar day** in the school timezone, so today's expectations never shift.
  `app.mode_on(school, date)` returns the mode for any date; `app.expected_registers` uses it.
- Other attendance settings live in `attendance_settings` (one row per school, created by the same
  trigger with defaults): release policy, correction window, cutoff time, grace, excuse-conversion
  roles, optional mark label overrides. They are edited by the director or an administrator and
  audited. 001's `schools` table is not changed.

**Rationale**: a school that switches from daily to per-session mode in March must still see
January's expectations as they were (constitution IV).

**Alternatives considered**:
- **Adding settings columns to `schools`**: a 001 change for feature-specific fields.
- **Reading the mode from `audit_events` history**: fragile.

---

## R15. Evidence for teacher pay (007)

**Decision**: 004 exposes two read-only views, `absence_evidence_v` and `cover_given_v`
(data-model "Views"), with absence ranges, status, affected-session counts, entered-late flags, covered
sessions, substitutes and assignment end causes. 007 reads them under its own `salary_visibility`
permission. There is **no** pay column, foreign key, trigger or function in 004 that touches pay, and
an automated test asserts that no 004 migration references a 007 table (FR-003).

**Rationale**: absence and cover are evidence, never adjustments (constitution V, FR-003).

**Alternatives considered**: 007 querying 004 base tables directly (couples it to storage details).

---

## R16. Budgets: CPU, queries, storage, queue operations, JS

**Decision**:
- **Per-request queries** (round trips, with `query_typed` and statements pipelined where independent):
  - register fetch: `begin_request`, one query for session + register + access + settings + teacher of
    record, one for roster and marks (one `array_agg` row set) → 3 to 4 round trips;
  - sync batch: `begin_request`, one query for the same context plus the receipt lookup, one CTE that
    upserts the register and all marks with `unnest` arrays, and on submit one CTE that checks the roster,
    submits, writes the audit row, the receipt and the outbox rows → 4 round trips, about 7 statements;
  - cover options: `begin_request`, one query returning every active staff member with flags for
    availability, overlapping sessions and absences → 3 round trips;
  - cover decision: `begin_request`, one CTE (supersede, insert decision, insert assignment, audit,
    outbox) plus 003's cancel when needed → 3 to 4 round trips;
  - outstanding list: `begin_request` + `app.expected_registers` joined to registers → 3 round trips.
- **CPU**: JSON for at most 60 ops, one 25-row roster and one hash; well below 5 ms. The first
  implementation task of 004 repeats 001's spike measurement on the register fetch and a 25-pupil submit
  and fails the build above 5 ms or 5 round trips.
- **Pilot estimate**: 20 teachers × (1 list + 1 fetch + about 4 syncs) ≈ 120 requests/day, plus prefetch
  (about 60), office about 150, families about 300 reads → under 700 requests and under 3,500 queries a
  day: 0.7% and 3.5% of the free caps.
- **Queue**: about 30 messages a day (about 90 operations) against 10,000.
- **Storage**: marks about 250 bytes with indexes; 270k rows a year in per-session mode ≈ 70 MB. Receipts
  (about 500 bytes) are purged after 30 days by the daily cron. Neon Free's 1 GB holds many years of the
  pilot, and the 70% alert (001 R14) fires well before a limit.
- **Indexes**: only those the queries need: `registers (school_id, register_date)`,
  `attendance_marks (school_id, register_id)` (unique with student), `attendance_corrections (mark_id,
  seq)`, `cover_decisions` and `cover_assignments` partial unique on the current row,
  `teacher_absences (school_id, staff_id, starts_at)`, `attendance_outbox` partial on unprocessed.

**Rationale**: constitution budgets are requirements; designing the statements around them now avoids
a rewrite after the spike.

**Alternatives considered**: row-per-tap storage (more writes and rows); computing cover options in
Rust from several queries (more round trips).

---

## R17. Testing, negative cases and fixtures

**Decision**:
- **Access matrix** (extends 001 T-suite) with these negative cases, each asserted on both web and API:
  1. a teacher of another group, and a teacher with a teaching assignment but not of record, cannot write;
  2. an **expired substitute** (assignment ended and window closed) cannot open the roster; a substitute
     whose assignment was removed before they submitted cannot open it at all (SC-006);
  3. the **absent teacher** cannot take the register of a session once cover is published;
  4. a guardian sees **no** mark of a child whose link ended, of an unlinked sibling, or from an unreleased
     register; a guardian never sees another pupil's mark;
  5. **teacher-who-is-a-parent** (Amina): in her teacher context she cannot read her own child's attendance
     unless she is the teacher of record or teaches that group, and in her guardian context she sees only
     released marks of her child;
  6. a **cancelled session** and an **unsubmitted register** appear as absences nowhere (SC-005);
  7. the call operation without `guardian_contacts` is refused and never returns a number;
  8. another school's ids return 404 on every path (isolation).
- **Immutability tests**: SQL attempts to update or delete a submitted mark, a correction, a decision, an
  assignment's identity fields and a contact attempt's outcome after it is set; each must fail for
  `manbitna_app`.
- **Offline tests**: a recorded scenario (mark, go offline, submit, replay the request, lose the response,
  duplicate submit from a second device, correct after the window) runs against the devserver through the
  protocol, then through Playwright with the browser offline and through an Android instrumented test.
- **Fixtures** extend 001 T014 (details in quickstart): Sidr (daily, release on submission, window 1
  teaching day) and Nour (per session, office release, window 0, Europe/Paris with daylight saving), a
  cover coordinator at Sidr, Amina's two sessions, an external substitute with no account, and Yusuf as an
  occasional substitute in both schools.

**Rationale**: the constitution names the negative cases the plan must test; the offline path is the
riskiest new code and needs a scripted, replayable scenario.

---

## R18. Contract with 005 (events) and what 004 needs elsewhere

**Decision**: the event table and message schema above are the whole contract with 005. 004 does not send
push or email, does not render notices, and does not read inbox tables. 005 provides:
- a consumer for `manbitna-events` that handles the six kinds, re-resolving recipients and flags at
  delivery;
- an inbox item type for attendance (`attendance-visible`) so the family sees the notification in the app
  even without push (constitution VII).

The exact requests to 001, 002, 003, 005 and 009 are in the report that accompanies this plan and, for
data shapes, in data-model.md "Dependencies".

**Rationale**: one narrow, durable seam keeps both features independently testable.
