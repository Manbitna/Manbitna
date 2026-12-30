# Research: Staff, Groups and Weekly Timetable

**Feature**: 003-staff-groups-timetable | **Date**: 2026-11-30 | **Plan**: [plan.md](plan.md)

Feature 001's stack decisions (runtime, RLS, per-request context, web and Android approach,
infrastructure) are inherited, not repeated: see [001 research](../001-school-workspace-access/research.md)
R1–R15. This file records only what 003 adds. No `NEEDS CLARIFICATION` remains in the spec
(FR-014 was settled on 2026-11-30: a separate timetable for a special period). Each item is
**Decision / Rationale / Alternatives considered**.

Vocabulary used below:
- **today** is the current date in the school's timezone (`schools.timezone`, 001).
- **E** is an *effective date* chosen by the office.
- **Version** is one row of `timetables`.

---

## R1. Sessions are stored rows, kept in school-local time

**Decision**:
- `sessions` holds one row per dated class meeting. Rows are generated from the published
  timetable (R4), plus one-off sessions the office adds (R6).
- A row stores `session_date` (a `date`) and `start_time` / `end_time` (a `time`), all in school-local
  time. It has no `timestamptz`.
- "Now" for ordering and "has started" checks is computed in SQL as `now() AT TIME ZONE
  schools.timezone`.
- Each row has `UNIQUE (school_id, id)`, so feature 004's `registers` and `cover_assignments`
  point at one session with a composite foreign key.
- In all three plans `sessions` means these class meetings. 001's sign-in table is `auth_sessions`.
- A session's `group_id` never changes after creation. This is what keeps a past register
  attributable to its original group when a student moves (SC-004).
- Rows are never hard-deleted. A session that disappears from the schedule becomes
  `withdrawn` (hidden everywhere, never counted).

**Rationale**:
- Registers, cover, pay evidence and notices all need a stable id for "this Wednesday's
  Arabic session". A computed schedule has no such id.
- Local time is what the school means. A daylight-saving change (Europe/Paris for the Nour
  fixture) then cannot shift a 08:00 class, which is the spec's edge case. Algeria has none.
- Volumes are small. Estimate for the founding school: 25–40 groups, 100–200 weekly slots, so
  about 1,600–3,200 sessions per 16-week term and 5,000–10,000 a year. At about 400 bytes per
  row with indexes, a year is under 5 MB of the 1 GB Neon Free storage.

**Alternatives considered**:
- **Compute sessions from slots on every read**: no id for registers, and a past schedule
  would change when the timetable changes, which breaks FR-016.
- **`timestamptz` start and end**: wrong after a school's timezone setting changes or a
  daylight-saving shift unless regenerated, and it adds a second source of truth.
- **Materialise only a rolling window (for example 8 weeks)**: families would not see a
  Ramadan timetable until the window reached it, and a window needs a second mechanism to
  extend. The whole term (bounded by the group's term) is simpler; chunking (R4) handles the size.

---

## R2. Timetable versions are full copies; slots keep a stable `slot_key`

**Decision**:
- `timetables` rows are versions of two kinds:
  - **`regular`**: the school's normal week. A newly published regular version applies from
    its `effective_from` forward and closes the previous one by setting that version's `effective_to`
    to the new `effective_from` (half-open: the old version does not govern on that day).
  - **`special`**: a separate timetable for a date range (Ramadan, exams), per the FR-014
    decision. While it is published it *replaces* the regular timetable for those dates.
    From `effective_to` on (exclusive) the regular timetable governs again, unchanged.
- A draft is created blank or by **cloning** a timetable (usually the current regular one).
  A clone copies every slot and keeps each slot's `slot_key`, a UUID naming the slot across
  versions.
- A published version and its slots are immutable. Any edit means a new draft.
- Non-overlap is enforced by the database: published `regular` versions cannot overlap, and
  published `special` versions cannot overlap (partial `EXCLUDE USING gist` on
  `daterange(effective_from, effective_to)`, half-open).
- At most one draft `regular` version exists per school (partial unique index). Special drafts
  can be several.
- A published timetable that has not started can be withdrawn with a reason. If it was a
  regular version, its predecessor's end date is reopened. Once started it can only be
  superseded (regular) or left to end (special).
- `effective_from` must be today or later (R6), so the past is never rewritten (FR-016).

**Rationale**:
- Copy-on-write versions give "edited from next week" and "regular resumes unchanged" with no
  special-casing: the past version is simply still there.
- `slot_key` lets the reconcile step (R4) recognise that Sunday 08:00 Arabic in the Ramadan
  clone is the *same* slot as in the regular timetable. Unchanged slots then keep their
  session rows, one-off changes and registers; only genuinely changed slots change.
- At 100–200 slots a clone is one `INSERT … SELECT`.

**Alternatives considered**:
- **One slot set with per-slot effective dates**: no draft/preview unit, and "publish
  everything together" needs another grouping record anyway.
- **Special period as overrides on regular slots**: a Ramadan timetable usually changes every
  start and end time. Overrides would be a second, worse timetable model.
- **Per-programme special timetables**: not asked for in FR-014 and not needed by the pilot.
  The office clones the regular timetable and edits only the programmes that change.
- **A/B rotating weeks**: out of scope (spec Assumptions).

---

## R3. Double-booking is blocked by the database; overlaps are flagged by a query

**Decision**:
- Create a range type `timerange` over `time` (needs no extension). The `btree_gist` extension, needed
  for the exclusion constraints, is created by 001's first migration (available on Neon).
- **Slots**: three exclusion constraints on `timetable_slots`, each over
  `(timetable_id, weekday, <resource>, timerange(start_time, end_time))`, for `group_id`,
  `room_id` and `teacher_id`, restricted to rows where `removed_at IS NULL` and the resource is
  not null. Ranges are half-open, so 08:00–09:00 and 09:00–10:00 do not clash.
- **Sessions**: the same three constraints on `sessions` over `(school_id, session_date,
  <resource>, timerange)` for active rows (`scheduled`, `changed`, `taught`), declared
  `DEFERRABLE INITIALLY DEFERRED` so a reconcile that swaps two sessions' times in one
  statement is checked once, at commit.
- A violation (SQLSTATE `23P01`) is mapped to the problem `slot_clash` (HTTP 409) with a `clashes`
  list. The handler fetches the clashing rows with one extra query, only on failure.
- **Student overlaps (FR-012)** are *flagged*, not blocked. A query joins slots on the same
  weekday with overlapping times, then joins students enrolled in both groups on dates that
  overlap the timetable's range. The slot save returns the result as warnings; the check
  endpoint and the publish preview return the full list.
- **Availability** and **assignment** are rules in the same save statement:
  - a teacher outside their weekly availability is a *warning* (US2: "warns");
  - a teacher with no teaching assignment to the group is *blocked* (`teacher_not_assigned`)
    so that teacher sessions and teacher reach (R8) can never disagree.
- A day outside the programme's teaching days is blocked (`outside_teaching_days`).

**Rationale**:
- A database constraint is correct under concurrent editors, costs no Worker CPU and needs no
  extra round trip on the happy path.
- Student overlaps depend on dates and memberships, so a constraint cannot express them, and
  the spec says the school may intend them.
- Expected cost of the overlap query for a whole draft: about 100 overlapping slot pairs on a
  weekday set × about 25 students per group, so roughly 2,500 joined rows inside Postgres,
  returned as a short list.

**Alternatives considered**:
- **Check clashes in Rust before inserting**: two round trips and a race between two office
  staff editing at once.
- **Block student overlaps**: contradicts the spec's edge case.
- **Warn instead of block when the teacher is not assigned**: leaves a teacher with sessions
  but no roster access.

---

## R4. Generating sessions: one reconcile statement, run in small idempotent chunks

**Decision**:
- **The whole term is generated; 004 never asks for it.** Sessions exist for every date of the affected
  groups' terms once the chunked generation below has finished. Feature 004 (absences, registers,
  cover) only reads sessions; it never calls a "materialise" function.
- **One idempotent rule.** `app.desired_sessions(from date, to date)` is a `STABLE` SQL function
  (security invoker, so RLS applies) returning what *should* exist:
  - for each date in range, the governing timetable is the published `special` version covering
    the date, otherwise the published `regular` version covering it;
  - each of its slots on that weekday becomes a desired session, for groups whose term contains
    the date;
  - the desired status is `cancelled` (reason `holiday` or `closure`) if a published calendar
    exception covers the date and the group's programme, otherwise `scheduled`.
- **Reconcile** is two statements over a date window, both inside the publishing transaction
  or the queue job:
  1. Upsert the desired rows on `UNIQUE (school_id, slot_key, session_date)`. A conflicting
     row is updated only in the fields not pinned (R5), and only if the session is *reconcilable* (R7):
     editable, or cancelled by a holiday or closure (so withdrawing the exception can restore it), and in
     both cases not locked, not `taught` and not started. A session cancelled by the office or by an
     absence is never touched.
  2. Mark existing timetable-sourced rows in the window that are no longer desired as
     `withdrawn`, with the same editable guard.
- **Chunking.** A publish reconciles the first **14 days** (from `max(effective_from, today)`)
  synchronously, so tomorrow is right when the office sees the confirmation. It enqueues one
  Queue message per further 14-day window up to the end of the affected terms. Each message
  carries `{school_id, from, to}` and reruns the same two statements. The publication row
  records `materialised_until` so the page can show "جارٍ التوليد" until the last window ends.
- **Daily catch-up.** The job `timetable.catch_up` is registered in the scheduled-handler dispatch table
  (`crates/worker/src/schedule.rs`) and runs in the 02:00 UTC tick of the single `*/10 * * * *` cron
  trigger (R17). It lists schools with `app.active_school_ids()` and enqueues one message per school on
  `TIMETABLE_QUEUE` in a single batch send; it does no reconcile work itself. The message
  covers `today … end of the furthest term`, but its consumer reconciles only the first 14-day window of
  that range and re-sends the remainder as one follow-up message, so no handler run touches more than
  one window (~300 rows, the budget of R14). It repairs anything that missed a message,
  and picks up a change to the school's weekend days or timezone (001 settings) within a day.
- **Expected sizes.** Pilot: ≤ ~300 rows per 14-day window (≈150 sessions a week × 2). A
  100-group school: ≤ ~1,200. A 16-week term is 8 windows, so at most 8 queue messages per
  publish.

**Rationale**:
- Constitution: work that cannot fit the 10 ms CPU or 50 subrequests must run through queues in
  small idempotent chunks. The Worker does almost no per-row work here (the SQL is
  set-based), so the real constraint is keeping each transaction short on a shared database.
  Fourteen days keeps it short, and the first window gives instant feedback.
- A single source of truth for "what should exist" (`desired_sessions`) is shared by publish,
  the preview counts (R9), the queue job and the daily catch-up job, so they cannot disagree.
- Idempotence means a duplicated or retried queue message is harmless.

**Alternatives considered**:
- **One statement for the whole term**: about 2,400 rows is fine for Postgres, but one long
  transaction holds locks during the publish and would not scale to a larger school.
- **Per-session inserts from Rust**: thousands of round trips, over the 50 subrequest cap.
- **Scheduled job only (no sync window)**: the office would publish tomorrow's change and see nothing
  until the next run (breaks SC-002 and SC-003).

**Needs from 001**: `app.begin_job(school_id)`, a security-definer function that sets the
transaction-local school context for a Queue or scheduled handler and records `actor_kind =
'system'`; and `app.active_school_ids()` for the cron fan-out. Every `TIMETABLE_QUEUE` message handler
enters the database through `app.begin_job(school_id)`, and jobs stay inside one school
(constitution II).

---

## R5. One-off changes and holidays are drafts that publish on their own

**Decision**:
- A one-off change is a row in `session_changes` with `status = draft`. Its kinds are `room`,
  `time`, `teacher`, `cancel`, `restore` and `add` (an extra one-off session). It carries the
  new values and a required reason. Drafts are visible only to the office.
- A **calendar exception** (holiday or closure, optionally for one programme) is also a draft
  until published.
- A **changes publication** takes the chosen drafts (any mix) and applies them in one
  transaction, creating one `timetable_publications` row. This satisfies "each change can be
  published on its own".
- Applying a change updates the session row, records `overridden` (a set of `room`, `time`,
  `teacher`) and `status = changed`; a cancel sets `status = cancelled` with reason `office`.
  The reconcile step (R4) never touches an overridden field, and never resurrects an
  office-cancelled session. Every cancel and restore goes through `db::sessions::cancel` and
  `db::sessions::reinstate`, which feature 004 also calls for a cover decision (cancel reason
  `teacher_absence`); `cancel` refuses a session that has register marks, asking the port
  `RegisterMarksPort::has_marks`, which 003 stubs as always false and 004 implements.
- Sessions keep a link to their current slot, so "the usual room" is read from the slot and
  the change is marked in the UI (FR-019) with no extra copy of the original.
- A change is allowed only on an editable session (R7). A cancel is also allowed on a session
  whose date has passed if it was never taught, so the office can clear an outstanding register
  for a session that did not happen (FR-015).
- Cancelled sessions are excluded from expected attendance by status (FR-015). Holiday and
  closure cancellations are hidden from family lists and shown as a calendar banner instead.

**Rationale**:
- Per-field pinning lets a room change for one Wednesday survive a later regular timetable
  that moves the group's other times, and lets "the following Wednesday shows the usual room"
  hold without special cases (US5 scenario 1).
- A change that is only a draft cannot leak to teachers or guardians (US4 scenario 3).

**Alternatives considered**:
- **Edit the session directly with no draft**: no preview, no "publish on its own".
- **Store every override as a new slot version**: one-off changes would bloat versions and
  collide with the one-active-draft rule.

---

## R6. Effective dating and late teaching assignments

**Decision**:
- These effective-dated changes in 003 take an effective date **E ≥ today**:
  - staff end dates, teaching assignment end dates, group enrolments (start, end, transfer);
  - timetable `effective_from`.
- Ranges are half-open, `[starts_on, ends_on)`, as in 001, 002 and 004: `ends_on` is the first day not
  covered. Ending "from E" stores `ends_on = E`, so "ended today" removes access today and a
  successor can start on the same date with no gap or overlap.
- A withdrawal from 002 may be dated in the past; `end_enrolments_for_student` then ends the
  enrolments at `max(effective_on, today)`, never earlier, so a past roster is not rewritten.
- FR-008c allows an earlier start for a new teaching assignment when the teacher's staff stint
  covers both the start date and today. This inserts an audited assignment and leaves existing
  session and register records intact. Other dates covered by this rule are refused with
  `effective_date_in_past` (HTTP 422) when they precede today. A start date in the future may be
  corrected until it takes effect.
- FR-008d allows any past start for a **new** staff stint: it has no history to rewrite, and a year
  limit would block staff before the first academic year exists. Changing the start or the end of an
  existing stint keeps E ≥ today.
- A staff member who returns after leaving gets a **new `staff` row**, a new "stint". Rows for
  the same person cannot overlap (exclusion constraint), so earlier assignments and sessions
  keep pointing at the earlier stint.
- Rosters, schedules and teacher reach evaluate effective dates against the **session date** (or
  the date asked for), never against "now".

**Rationale**: FR-009 and FR-016 protect past rosters, registers and charges. The office can record
an existing teaching relationship late because recording the new assignment does not change those
records. A late pupil placement is entered from today, and any money effect is entered explicitly
in feature 006.

**Alternatives considered**:
- **Apply the exception to enrolments too**: this would change past student rosters. A correction
  model for past enrolments is deferred.
- **One staff row, clear `ends_on` on return**: rewrites the gap in the person's history.

---

## R7. Past and used sessions are protected by the database

**Decision**:
- A session is **editable** only if all hold: `status` is `scheduled` or `changed`;
  `locked_at IS NULL`; its start (`session_date + start_time`) is later than now in school
  time. One-off changes and withdrawals touch only editable sessions. (The cancel
  exception in R5 applies.) A session the office cancelled (`cancelled`, reason `office`), not
  locked and not started, also accepts one change: its restore to `scheduled` (US5, recorded
  2026-12-01 from the implementation).
- A session is **reconcilable** (the guard of R4) if it is editable, or if it is `cancelled` with reason
  `holiday` or `closure`, is not locked and has not started. This is what lets a withdrawn exception
  restore its sessions to `scheduled`; a session cancelled by the office (`office`) or by an absence
  (`teacher_absence`) is never reconcilable.
- Feature 004 calls `app.lock_session(session_id, taught boolean)`, the only locking mechanism: with
  `false` when the register row is first created (a first sync, or the office starting a register),
  with `true` when the register is submitted. The second call sets `status = 'taught'`. Neither call
  can be undone, and there is no nightly job that marks sessions taught.
- A trigger on `sessions` rejects any update to `group_id`, `session_date`, `start_time`,
  `end_time`, `room_id` or `teacher_id` when `locked_at IS NOT NULL` or `status = 'taught'`.
  It also rejects any status change out of `taught`.

**Rationale**: constitution IV and FR-016. A rule in application code alone can be bypassed by
a bug; the trigger makes "taught sessions are never altered" a database fact, which the
negative tests (R15) try to break.

**Alternatives considered**:
- **A foreign-key check against registers**: 003 is built before 004, so it cannot reference
  `registers`. A lock column owned by 003 keeps the dependency one-way.

---

## R8. Access: relationships first, contact numbers behind the contact permission

**Decision**:
- **Teacher reach** is implemented in 003 from `teaching_assignments`:
  - `teacher_reaches_group(person, group, on)`: the person has a `staff` stint whose assignment
    to the group covers `on`.
  - `teacher_reaches_student(person, student, on)`: some such group has an enrolment for the
    student covering `on`.
  - Both are evaluated at read time against the date asked for, so an ended assignment removes
    access immediately (constitution III).
  - These are the teacher side of 001's `RelationshipProvider` (`teacher_reaches_group`,
    `teacher_reaches_student`), implemented in `crates/db/src/relationships/teacher.rs`, and
    003 replaces 002's stub of `app.student_ids_in_reach` with the same assignment reach.
    004 extends the function with cover reach for the covered session only.
- **Who sees what**:

  | Data | Director, administrator | Teacher | Student, guardian |
  |---|---|---|---|
  | Calendar, programmes, rooms | read and manage | read | none |
  | Staff directory | read and manage | own record only | none |
  | Staff phone number | only with `contact_visibility` | own record only | none |
  | Groups and rosters | all | groups they are assigned to (names only) | none |
  | Draft timetables and drafts of changes | all | none | none |
  | Published sessions | all | own sessions | own or linked child's sessions only |

- **The contact permission** is 001's `contact_visibility` grant, which reveals any phone number,
  guardian or staff (FR-005). A staff member always sees their own number. No second permission exists.
- **Staff phone numbers live in 002's `contact_numbers`**, keyed by `person_id`, not in a 003 table, so a
  list query or export can never carry one by accident and the same permission function guards both
  kinds of number: 003 reads the number only through 002's `app.reveal_contact_number(person_id, on)`
  and writes it through 002's `db::numbers` (`change_number`). 003 therefore depends on 002 for numbers.
  A separate work email is not stored: the staff email is `persons.email`.
- **No compensation field exists** on any 003 table (FR-007). A contract test asserts that
  no 003 response schema contains one.
- **Student and guardian reach** comes from 002 through `RelationshipProvider` (guardian link
  or the student's own account, re-checked on each read).

**Rationale**:
- Reusing the existing contact grant avoids a second contact permission that the director
  would have to explain.
- A teacher's roster shows names only; numbers stay behind 002's rules.

**Alternatives considered**:
- **A `staff_contacts` table in 003**: a second place for phone numbers with its own verification and
  permission code; 002's person-keyed table already serves it.
- **Teachers see the whole staff directory (names only)**: not needed by any story, so
  not granted (constitution III, VIII).

---

## R9. Publish preview, audience and hand-off to the inbox

**Decision**:
- The **preview** (FR-013) is computed by the same `desired_sessions` function (R4) in dry-run:
  - the **slot diff** against the version being replaced, matched by `slot_key`: added, removed,
    changed (day, time, room, teacher), with before and after;
  - the **teachers** (previous and new) and **groups** whose slots changed;
  - **counts** of students and guardians: students enrolled in those groups on the affected
    dates, and guardians with an active link to those students (002 `guardian_links`);
  - the **session counts** to create, update, withdraw, and the one-off changes that would be
    kept or become orphaned (the office must confirm orphans);
  - **blocking** items (a clash, a teacher without assignment) and **warnings** (availability,
    student overlaps, a teacher whose employment ends inside the period).
- A publication stores the counts plus `affected_group_ids`, `affected_staff_ids` and its date
  range. Feature 005 derives the exact audience from these when it sends notices; 003 sends
  nothing itself (spec Assumptions).
- **Visibility needs no message**: teachers and families read published `sessions` directly,
  so they see a change the next time they open the app (SC-003).

**Rationale**: one query path for the preview and the real apply means "what you saw is what
you published". Storing ids, not person lists, keeps personal data out of the publication row.

**Needs from 002**: a read of `guardian_links (school_id, student_id, guardian_id, starts_on, ends_on)` with the
half-open "current on D" predicate, used only to count guardians. 002 defines exactly these column names
(plan, "What 003 needs from other features").

---

## R10. Web timetable editing: forms first, one small island

**Decision**:
- **Without JavaScript** (and on phones), the editor is a day-by-day list. Each slot is a row
  (#22); choosing it opens a form (#4, #8; the day tabs are #18). Every change is a normal form POST.
  Over htmx, the server replies with the updated day fragment.
- **With JavaScript**, one island `static/js/timetable-grid.js` (target ≤ 4 KB gzip) adds, on
  desktop only:
  - drag a slot to another time or day, and drag its bottom edge to resize, snapping to
    5 minutes (pointer events);
  - Arrow keys move a focused slot and Shift+Arrow resizes it.
  Each gesture sends the same request as the form (`PATCH` with the slot's `revision`), and the
  server's answer, including a clash, replaces the grid fragment. The island holds no timetable
  rules.
- **Budget**: the editor page loads htmx (~15 KB), the date-picker island (~2 KB), the toast
  island (~1 KB) and this island (≤ 4 KB): about 22 KB, under 30 KB. The offline register
  island (004) never loads on this page.
- **Week order** follows the school: the week starts on the day after the weekend block
  (Sunday for a Fri–Sat weekend, Monday for Sat–Sun), and weekend days are hidden unless a
  programme marks them as teaching days (`domain::calendar::week_order`).
- The grid is a feature-local composition of 009 tokens (`ui::week_grid`), not a new 009
  component; see the plan's request to 009.

**Rationale**: constitution VII and "small JS islands only where needed (timetable editing)".
Drag and drop is a convenience; the form path is the tested, accessible baseline.

**Alternatives considered**:
- **A drag-and-drop library**: size and a build step.
- **Grid editing as the only path**: breaks no-JS, keyboard-only use and phones.

---

## R11. Android: a phone-sized timetable editor with stated limits

**Decision**:
- Every web function has an endpoint in `contracts/openapi.yaml` and an Android screen
  (plan, "Android screens").
- The **timetable editor** on a phone:
  - Tabs (#18) for the days, starting from the school's first teaching day.
  - A time-ordered list per day (#22), with a gap shown between sessions.
  - A bottom sheet (#36) to add or edit a slot: group, teacher, room, start and end time.
  - Server problems (`slot_clash`, `teacher_not_assigned`) are shown inline from the
    problem's localised `title` and `errors`; no rule is re-implemented in Kotlin (001 R11).
- **Limits**, stated so they are not a surprise:
  - no drag or resize on phones; times are typed or picked with 5-minute steps;
  - tablets (≥ 600 dp) additionally show the read-only week grid for orientation;
  - cloning, the publish preview and publishing work in full on phones; a long preview is a
    scrolling list.
- This is acceptable under the parity rule because the function (create, change, check,
  publish) is complete; only the gesture differs.

**Alternatives considered**:
- **Android drag-and-drop editor**: a large, hard-to-test surface for the pilot; the office
  edits on a desktop.
- **WebView of the web editor**: against the founder's native-Android decision (001 R11).

---

## R12. Calendar, teaching days and weekends

**Decision**:
- A school's teaching days are the complement of `schools.weekend_days` (001). A programme may
  set `teaching_days` to an explicit list, which replaces the default for that programme and
  may include weekend days (US1 scenario 1). A programme without the list uses the default.
- Terms never overlap inside a school (exclusion constraint) and belong to an academic year.
  A group belongs to one term, so sessions are only generated inside the group's term.
- **Calendar exceptions** (holiday or closure) cover a date range, all programmes or one. They
  are drafts until published (R5).
- Shortening a term or a term-date edit applies forward only: it is refused if a session
  already `taught` would fall outside it, and reconcile (R4) withdraws the editable sessions
  that fall outside.
- A change to `schools.weekend_days` affects slots created later; existing slots on a day
  that has become a weekend remain and are flagged in the check as `outside_teaching_days`.

**Rationale**: constitution VI (per-school configuration), with the second fixture school
(Sat–Sun weekend, Europe/Paris) as the proof.

**Alternatives considered**:
- **A separate "teaching days" table per school**: duplicates the weekend setting.
- **Campus-specific closures**: the pilot has one campus; deferred.

---

## R13. Concurrency and stale edits

**Decision**:
- Slot rows carry a `revision`; an update must send the revision it read, otherwise the
  problem is `stale_revision` (409).
- Slot writes first take `FOR SHARE` on the timetable row and check it is still a draft;
  publish takes `FOR UPDATE`. So a slot edit cannot slip in during a publish.
- Publish checks that the version it replaces is still the one that was previewed
  (`timetable_stale`, 409).
- Two people editing the same draft simply see each other's changes on reload; the exclusion
  constraints (R3) keep the draft consistent.

**Alternatives considered**: pessimistic edit locks ("someone else is editing"): friction for
a two-person office with no benefit given the constraints.

---

## R14. Query budget and indexes

**Decision**: each hot request is one query after `begin_request` (001 R2).

| Request | Round trips (incl. `BEGIN`, `begin_request`, `COMMIT`) | Rows |
|---|---|---|
| Teacher home: next session and today | 4 | ≤ ~10 |
| Teacher week | 4 | ≤ ~25 |
| Guardian or student schedule, one week | 4 | ≤ ~30 |
| Office "today" | 4 | ≤ ~60 |
| Timetable editor load (one version) | 4 | ≤ ~250 slots |
| Slot create, update or remove | 5 (validation, write and warnings in one statement; audit insert) | 1 |
| Enrolment create (capacity check inside) | 5 | 1 |
| Publish | ≈ 9, with 1 queue batch send | statement-bound |
| Queue chunk job | 4 | ≤ ~300 |

Indexes (all lead with `school_id`): `sessions (session_date)`, `(teacher_id, session_date)`,
`(group_id, session_date)`; `group_enrolments (student_id, starts_on)` and `(group_id)`;
`teaching_assignments (staff_id)`; `timetable_slots (timetable_id, weekday)`;
`staff (person_id)`.

**Rationale**: every normal read is at or under the 5-query target. Publish is the one rare
exception, still far under 50 subrequests. At pilot volume, 100k Hyperdrive queries a day is
several thousand office and teacher requests.

---

## R15. Tests, fixtures and what proves the plan

**Decision**:
- **Fixtures** are added to `tools/seed` by 003's own tasks (not by 001's seed task), on top of the
  002 people. Dates are relative to the seed day so the "from today" rules hold on any day. The cast is
  shared with the 002 and 004 quickstarts.
  - **مدرسة السدر** (Fri–Sat weekend, Africa/Algiers): one academic year with three terms; a
    holiday of five days; programmes full-time classes (default teaching days, Sunday–Thursday), Arabic
    (Saturday and Monday) and Qur'an circle (Wednesday and Saturday); rooms غرفة ١ to ٣ and قاعة القرآن.
    - Staff: Amina (regular); a second regular teacher, who has no `contact_visibility` and a session
      at 08:00; the **morning teacher**, available Sunday–Tuesday mornings only; the **leaving
      teacher**, whose employment ends on a set date; an **afternoon teacher** (13:00–17:00); Yusuf
      (occasional, with an end date); and an **external substitute** with no account.
    - Five groups: «الأولى أ» (full-time, Amina, 08:00–09:00, 25 students), «الثانية ب» (full-time, the
      second teacher, 12 students including سلمى, Amina's daughter), «الثالثة أ» (full-time, Amina,
      10:00–11:00, 10 students), «العربية للمبتدئين» (Arabic, 8 students) and «حلقة القرآن» (Qur'an, 8
      students). A published regular timetable and no draft.
  - **مدرسة النور** (Sat–Sun weekend, Europe/Paris): two terms, one programme, two groups (the first
    meets four times a day, Monday–Friday), Yusuf as a regular teacher, and a special timetable across
    the next daylight-saving change of Europe/Paris after the seed day (late March or late October).
  - Students come from the 002 fixtures (32 active students at Sidr); 003 creates none.
- **Negative tests** (constitution III and II), in `tests/access/tests/timetable.rs`:
  an unrelated child's schedule; a guardian whose link ended; a sibling under another guardian;
  a teacher's ended assignment; a teacher reading an unassigned group's roster; a teacher of
  group A reading group B's roster; a teacher reading a colleague's staff record or contact
  number; an administrator without `contact_visibility` reading a staff phone number; a family member
  asking for a draft; and the same set against the second school.
- **Property and unit tests** in `domain`: week order for each weekend shape, overlap
  detection, effective-date rules, the desired-session rule.
- **SQL tests**: exclusion constraints, the session trigger (R7), reconcile idempotence (run
  twice, same rows), a publish that swaps two slots, and the special-timetable round trip
  (regular → special → regular resumes unchanged, same session ids for unchanged slots).
- **Timing**: a budget test runs the 14-day reconcile on a 200-slot fixture and fails above
  the stated row and query counts.

**Rationale**: constitution requires tenant isolation, relationship access, audit entries and
RTL screenshots for any feature touching school data. The timetable-specific risks (history,
clashes, chunking) get their own tests.

---

## R16. What is audited

**Decision**:
- Audited through `crates/db/src/audit.rs` in the same transaction (001 R8): staff create,
  change and end; assignment and enrolment create, end and transfer (with reasons); capacity
  overrides; term, programme, room and calendar-exception changes; timetable create from
  clone, discard, publish and withdraw; every session change when it is published, with its
  reason; and the queue job's summary counts.
- **Not** audited one by one: slot edits inside a draft. A draft is scratch work and is
  invisible to everyone else. Each slot keeps `created_by`, `updated_by` and `updated_at`, and
  the publish audit event records who published which version and what changed.

**Rationale**: the audit trail answers "who changed this, when and why" for anything that took
effect, without a flood of draft keystrokes.

**Alternatives considered**: auditing every draft edit: noisy, and useless once a draft is
published or discarded.

---

## R17. Scheduled work and queues

**Decision**:
- 003 adds **no cron trigger**. Each Worker has exactly one, `*/10 * * * *` (Cloudflare Free allows five
  per account and staging and production share them). The scheduled handler dispatches jobs by time from
  one table, `crates/worker/src/schedule.rs`; 003 registers one job in it: `timetable.catch_up`, a daily
  job that runs in the 02:00 UTC tick, lists schools with `app.active_school_ids()` and sends one message
  per school to `TIMETABLE_QUEUE` in a single batch (R4). It does no reconcile work in the tick.
- 003's queue is the binding `TIMETABLE_QUEUE`, queue name `<prefix>-timetable`, with a dead-letter queue
  `<prefix>-timetable-dlq`. 003's own tasks add both to `infra/modules/cloudflare` and to the rendered
  `wrangler.jsonc`; nothing is created by hand. Its consumer (`timetable.materialise`) enters the database
  through `app.begin_job(school_id)`.
- Feature 004 and 005 use a different queue (`EVENTS_QUEUE`); 001 has `EMAIL_QUEUE`.

**Rationale**: one dispatch table keeps the account within the free cron limit and lets every feature add a
job without touching the trigger list.

**Alternatives considered**: a cron trigger per feature (exceeds the account limit once staging and
production both have them).

## R18. Staff onboarding retries

Derive the staff primary key from the submitted key, school and membership. The existing advisory transaction lock
pattern (`crates/db/src/inbox/dispatch.rs`) serializes the same school and ID before any
person or invitation write. A lookup scoped to the school and creating membership recognizes
the committed result even when the first HTTP response was lost. Keep mail outside the
transaction: an enqueue error can occur after acceptance by the queue. A replay must not
guess whether mail was sent. Use the existing Resend control to replace an invitation link
only when the operator explicitly chooses to retry delivery. No new outbox or token storage.
