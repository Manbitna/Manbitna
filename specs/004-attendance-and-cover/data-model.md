# Data Model: Teacher Absence, Cover and Student Attendance

**Feature**: 004-attendance-and-cover | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

## Conventions

Everything in 001 data-model "Conventions" applies and is not repeated: PostgreSQL 17, UUIDv7 keys
generated in Rust, `timestamptz` in UTC with `date` for calendar days, `school_id` on every tenant
table, `ENABLE` + `FORCE ROW LEVEL SECURITY` with the policy `school_id = app.current_school_id()`,
`UNIQUE (school_id, id)` and composite foreign keys `(school_id, x_id)`, no hard deletes, and an
`audit_events` row written by `crates/db/src/audit.rs` in the same transaction.

004 adds:
- **No `DELETE` is granted** to `manbitna_app` on any 004 table. The only deletion is the daily purge of
  `register_syncs`, done by the `SECURITY DEFINER` function `app.purge_register_syncs()`.
- **Immutable tables** are protected three ways: column-level `UPDATE` grants (listed per table), a
  `BEFORE UPDATE OR DELETE` trigger that raises an error, and tests that try to break them as
  `manbitna_app` (research R17).
- **School-local dates.** `register_date`, `session_date` and `starts_on` are the school's calendar days
  (001 `schools.timezone`). The correction window and cutoff are evaluated in that zone.
- **Marks** are the enum `attendance_mark`; labels shown to people are Fluent strings, optionally
  renamed per school (FR-013), and never stored on marks.
- **Free text** (`reason`, `note`) is at most 280 characters and shown with a hint not to write health
  details (constitution, data minimisation).

## Enumerations

| Type | Values |
|---|---|
| `attendance_mark` | `present`, `absent`, `late`, `excused` |
| `register_status` | `in_progress`, `submitted` |
| `register_scope` | `session`, `day` |
| `release_policy` | `on_submission`, `office_review` |
| `release_kind` | `automatic`, `manual` |
| `absence_status` | `reported`, `confirmed`, `withdrawn` |
| `cover_decision_kind` | `assigned`, `cancelled`, `uncovered` |
| `cover_end_cause` | `replaced`, `absence_withdrawn`, `absence_amended`, `removed` |
| `override_flag` | `busy`, `outside_availability` |
| `contact_purpose` | `absence_follow_up`, `other` (005 may add `urgent_notice`) |
| `contact_outcome` | `reached`, `no_answer`, `wrong_number`, `left_message` |
| `outbox_kind` | `absence.reported`, `absence.confirmed`, `absence.withdrawn`, `cover.decided`, `register.reminder`, `attendance.visible` |

Derived display states (not stored): register **untouched / in progress / submitted** (R1) and cover
**desk state** `pending_confirmation`, `pending`, `assigned`, `cancelled`, `uncovered` (R8).

## Dependencies on other features

004 references these tables and columns. Names are what 004 needs; a sibling plan that names them
differently changes only the SQL in `crates/db`.

| From | Needed |
|---|---|
| 001 | `schools` (`timezone`, `attendance_mode`), `memberships (id, person_id, role)`, `persons (name_ar, name_latin)`, `permission_grants` (scope `{group_id}`), `invitations`, `audit_events`, `app.begin_request`, `crates/db/src/audit.rs`, `RelationshipProvider` (T060) |
| 002 | `students (id, person_id, status)`, `guardians`, `guardian_links (id, student_id, guardian_id, relationship, contact_priority, receives_attendance, starts_on, ends_on)`, `contact_numbers (id, guardian_id, verified_at)`; a function that returns a guardian's callable number only to a holder of `guardian_contacts` |
| 003 | `staff (id, person_id, kind, active_from, active_to)`, `staff_availability (staff_id, weekday, starts_at, ends_at)`, `groups (id, label)`, `group_enrolments (student_id, group_id, starts_on, ends_on)`, `teaching_assignments (staff_id, group_id, starts_on, ends_on)`, `sessions (id, group_id, session_date, starts_at, ends_at, teacher_staff_id, status)`, `app.next_teaching_day(school, date)`, `db::sessions::{materialise, cancel, reinstate}` |
| 005 | the `manbitna-events` queue consumer and the `attendance-visible` inbox item |
| 009 | components #14, #22, #24, #25, #31, #33, #34, #35, #36, #37, #38, #39 |

## Entities

### Attendance settings (`attendance_settings`, tenant, one row per school)

Created with defaults by a trigger when a school is inserted (and by the migration for existing
schools). Edited by the director or an administrator; audited as `attendance_settings.updated`.

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | PK (and FK to `schools`) |
| release_policy | release_policy | Default `on_submission` (spec assumption) |
| correction_window_teaching_days | smallint | 0–5; default 1 (end of the next teaching day) |
| daily_cutoff_time | time | Daily mode: a register is due at this local time; default 10:00 |
| session_grace_minutes | smallint | Per-session mode: due at session end + this; 0–240; default 15 |
| excuse_conversion_roles | role[] | Subset of `{administrator, teacher}`; default `{administrator}`; the director is always allowed (FR-025) |
| mark_labels | jsonb? | Optional per-school wording `{present, absent, late, excused}`, each at most 24 characters; keys limited to the four marks (FR-013) |
| updated_at, updated_by | | |

### Attendance mode period (`attendance_mode_periods`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| mode | attendance_mode | Value from 001 |
| starts_on | date | Unique per school; a mode change starts the **next** school-local day (research R14) |
| created_at | timestamptz | |

Written only by the trigger on `schools`. `app.mode_on(school, date)` returns the mode of the latest
period with `starts_on ≤ date`. The migration seeds one period per school starting `0001-01-01`.

### Cover coordinator (`cover_coordinators`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| membership_id | uuid | FK `(school_id, membership_id)`; must be active staff (any role except guardian and student) |
| starts_on | date | |
| ends_on | date? | Set when replaced or ended |
| designated_by | uuid | Membership of a director or administrator |
| ended_by, ended_reason | | Reason required when ended |

At most one row with `ends_on IS NULL` per school (partial unique index). The coordinator gets the
cover desk for the period and nothing else (research R10).

### Teacher absence (`teacher_absences`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| staff_id | uuid | FK `(school_id, staff_id)` to 003 `staff` |
| starts_at, ends_at | timestamptz | `ends_at > starts_at`; at most 60 days; entered in school time |
| reason | text? | At most 280 characters; optional (FR-001) |
| status | absence_status | Default `reported` |
| reported_by | uuid | Membership of the reporter (the teacher, or the office) |
| reported_at | timestamptz | |
| on_behalf | boolean | True when the reporter is not the absent person (US1 scenario 2) |
| entered_after_start | boolean | True when `reported_at > starts_at` |
| late_reason | text? | **Required** when `on_behalf AND entered_after_start` (FR-011) |
| confirmed_by, confirmed_at | uuid?, timestamptz? | Office membership |
| withdrawn_by, withdrawn_at, withdrawn_reason | | Reason required |
| replaces_absence_id | uuid? | Self FK; set on the replacement created by an amendment |
| created_at | timestamptz | |

- **No overlap**: `EXCLUDE USING gist (school_id WITH =, staff_id WITH =, tstzrange(starts_at, ends_at) WITH &&)
  WHERE (status <> 'withdrawn')`. An overlapping report is refused with `absence_overlaps` and the
  existing absence id.
- **State**:

  ```text
  reported ──(office confirms)──▶ confirmed ──(withdrawn: reason)──▶ withdrawn
     └───────(withdrawn: reason)──────────────────────────────────▶ withdrawn
  confirmed ──(amended, administrator, reason)──▶ withdrawn  + new row (replaces_absence_id) in `reported`/`confirmed`
  ```

- **Editing**: while `reported`, the reporter or the office may change `starts_at`, `ends_at` and
  `reason` (audited with the field diff). From `confirmed` on, the times and reason are immutable: a
  change is an **amendment** (a linked replacement with a dated reason, FR-011).
- **Grants**: `UPDATE (starts_at, ends_at, reason, status, confirmed_by, confirmed_at, withdrawn_by,
  withdrawn_at, withdrawn_reason)`; a trigger enforces the transitions above and freezes the times once
  `status <> 'reported'`.
- **Absences never change pay or create charges** (FR-003): no column or key links to 006 or 007.

### Cover decision (`cover_decisions`, tenant, append-only)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| session_id | uuid | FK `(school_id, session_id)` to 003 `sessions` |
| absence_id | uuid | FK `(school_id, absence_id)`; must be `confirmed` when the decision is taken |
| kind | cover_decision_kind | |
| note | text? | Required when `kind = uncovered` |
| change_reason | text? | **Required** when it supersedes a decision or when `late` |
| late | boolean | True when decided after the session's `starts_at` (FR-011) |
| decided_by | uuid | Membership holding cover-desk access |
| decided_at | timestamptz | |
| supersedes_id | uuid? | The decision this one replaces |
| superseded_at | timestamptz? | Set once, with `end_cause` |
| end_cause | cover_end_cause? | `replaced` (a newer decision), `absence_withdrawn`, `absence_amended` |

- **One current decision per session**: unique `(school_id, session_id) WHERE superseded_at IS NULL`.
- **Privileges**: `INSERT`, and `UPDATE (superseded_at, end_cause)` only; a trigger allows those columns
  to change once, from `NULL`.
- **Concurrency**: the writer states `expected_decision_id`; a mismatch is `cover_conflict` (R9).
- **State** of a session at the desk:

  ```text
  pending ──decide──▶ assigned | cancelled | uncovered
  assigned | cancelled | uncovered ──decide again (reason)──▶ assigned | cancelled | uncovered
  any ──absence withdrawn or amended──▶ pending (history kept)
  ```

### Cover assignment (`cover_assignments`, tenant)

A substitute's time-limited responsibility for one session. One row per `assigned` decision.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| decision_id | uuid | FK `(school_id, decision_id)`; unique |
| session_id | uuid | FK to `sessions`; copied from the decision |
| substitute_staff_id | uuid | FK `(school_id, staff_id)` to 003 `staff` |
| published_at | timestamptz | Equal to the decision time: assigning publishes at once (R9) |
| override_flags | override_flag[] | Empty when the substitute was a suggested (free) teacher |
| override_reason | text? | **Required** when `override_flags` is not empty |
| invitation_id | uuid? | FK to 001 `invitations` when the substitute was invited for the window (R11) |
| announcements_grant_id | uuid? | FK to 001 `permission_grants` when the office allowed announcements (FR-010) |
| ended_at | timestamptz? | |
| ended_by | uuid? | Membership; null when ended by a supersession |
| ended_cause | cover_end_cause? | |

- **One active assignment per session**: unique `(school_id, session_id) WHERE ended_at IS NULL`.
- **Constraint trigger** (concurrency backstop): refuses an assignment whose substitute is the absent
  person, has a confirmed absence overlapping the session, or is not active on the session date.
- **Privileges**: `INSERT`, and `UPDATE (ended_at, ended_by, ended_cause)` once, from `NULL`.
- **Reach**: while active, the substitute may open the session's roster and take or submit its register;
  after it ends they keep access only to a register they submitted, until the window closes (R7).

### Register (`registers`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | Server-generated; clients address a register by its session |
| session_id | uuid | FK `(school_id, session_id)`; **unique** per school. The session itself (per-session mode) or the day's anchor session (daily mode) |
| group_id | uuid | FK `(school_id, group_id)`; copied from the session |
| register_date | date | School-local date of the session |
| scope | register_scope | `session` or `day`, from `app.mode_on` at creation |
| status | register_status | Default `in_progress` |
| revision | integer | Starts at 1; increased by every applied batch (R3) |
| created_at, created_by | | First sync or submit |
| roster_size | smallint? | Set at submit |
| submitted_at | timestamptz? | Server time of the accepted submit |
| submitted_by | uuid? | Membership |
| submitted_batch_id | uuid? | The batch that submitted it (idempotency, conflict detection) |
| late_reason | text? | Required when submitted after the window (by an administrator or director) |
| released_at | timestamptz? | Null until released to families (R12) |
| release_kind | release_kind? | |
| released_by | uuid? | Membership for `manual`; null for `automatic` |

- **Daily uniqueness**: unique `(school_id, group_id, register_date) WHERE scope = 'day'`.
- **State** (R1):

  ```text
  (no row = untouched) ──first sync──▶ in_progress ──submit──▶ submitted ──release──▶ (released_at set)
  ```

  There is no way back from `submitted`; a trigger rejects it and any change to `submitted_*`.
- **Privileges**: `INSERT`; `UPDATE (status, revision, roster_size, submitted_at, submitted_by,
  submitted_batch_id, late_reason, released_at, release_kind, released_by)`; the trigger limits each
  column to its legal transition.
- Due time and "outstanding" are derived (R1), not stored.

### Attendance mark (`attendance_marks`, tenant)

One row per pupil per register.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| register_id | uuid | FK `(school_id, register_id)` |
| student_id | uuid | FK `(school_id, student_id)` to 002 `students`; unique with the register |
| mark | attendance_mark? | `NULL` = cleared draft; **never null on a submitted register** |
| marked_by | uuid | Membership that last wrote it |
| marked_at | timestamptz | Device clock at the tap (kept for audit) |
| received_at | timestamptz | Server time of the batch that last wrote it |
| device_id | text? | Install id of the writing device, at most 40 characters |
| batch_id | uuid | The batch that last wrote it |
| added_after_submit | boolean | True only for a pupil added by an administrator correction |

- Draft rows are updated in place by sync under the last-write rule (below); after submission the row is
  frozen by trigger and corrections go to `attendance_corrections`.
- Index: unique `(school_id, register_id, student_id)`; plus `(school_id, student_id)` for pupil history.

### Attendance correction (`attendance_corrections`, tenant, append-only)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| mark_id | uuid | FK `(school_id, mark_id)` |
| register_id, student_id | uuid | Denormalised for reads and isolation checks |
| seq | integer | 1, 2, … per mark; unique with `mark_id` |
| from_mark | attendance_mark? | The effective mark the corrector saw; `NULL` only for a pupil added after submission |
| to_mark | attendance_mark | Not null; differs from `from_mark` |
| reason | text | Required, at least 3 characters |
| corrected_by | uuid | Membership |
| corrected_at | timestamptz | Server time |
| marked_at | timestamptz | Device time of the correction |
| batch_id, op_id | uuid | `op_id` unique per school (idempotent replay) |

- **Compare-and-set**: inserted only if `from_mark` equals the current effective mark; otherwise
  `mark_changed` (R2, R3).
- **Authorisation** per correction (policy crate): teacher of record inside the window; administrator
  or director any time; `absent → excused` only for `excuse_conversion_roles` and directors (R6).
- **Privileges**: `INSERT`, `SELECT`; a trigger rejects `UPDATE` and `DELETE`.
- Written with an `attendance.corrected` audit event carrying actor, mark change and reason.

### Register sync receipt (`register_syncs`, tenant)

| Field | Type | Rules |
|---|---|---|
| school_id, batch_id | uuid | PK; the client's id |
| session_id | uuid | |
| kind | text | `marks` or `corrections` |
| request_hash | bytea | SHA-256 of the canonical body; a different body with the same `batch_id` is `batch_id_reused` |
| response | jsonb | Stored response, returned unchanged on replay |
| received_at | timestamptz | |
| received_by | uuid | Membership |

Purged after 30 days by `app.purge_register_syncs()` (daily cron). They are operational receipts, not
records; the marks, corrections and audit events carry the history.

### Family contact attempt (`family_contact_attempts`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | `id` is client-generated for idempotent logging (the web beacon may fire twice) |
| student_id | uuid | FK `(school_id, student_id)` |
| guardian_link_id | uuid | FK `(school_id, guardian_link_id)` to 002; must be current when the attempt is created |
| contact_number_id | uuid | FK to 002 `contact_numbers`; **a reference, never the digits** |
| purpose | contact_purpose | |
| attendance_mark_id | uuid? | The absence entry it follows up |
| started_by, started_at | | Membership holding `guardian_contacts` |
| outcome | contact_outcome? | Set once, from `NULL` |
| outcome_by, outcome_at | | |
| note | text? | At most 280 characters |

- **Privileges**: `INSERT`; `UPDATE (outcome, outcome_by, outcome_at, note)` only while `outcome IS NULL`.
- Never joined to notice acknowledgements (005): a call and an acknowledgement are different events.
- Audited as `contact.attempted` (not the number).

### Attendance outbox (`attendance_outbox`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | outbox_kind | |
| dedupe_key | text | Unique per school, e.g. `attendance.visible:{register}:{student}:{mark_or_seq}` |
| payload | jsonb | **Ids only**; no names, no numbers |
| created_at | timestamptz | |
| enqueued_at, processed_at | timestamptz? | Set by the Worker and the consumer |
| attempts | smallint | For the sweep |

- Partial index on `processed_at IS NULL`. `UPDATE` is limited to `(enqueued_at, processed_at,
  attempts)`. Rows are kept (small) as the record of what was emitted.

## Views and functions

All views are `WITH (security_invoker = true)` so RLS applies to the caller.

| Name | Purpose |
|---|---|
| `session_teacher_of_record` | `(school_id, session_id, staff_id, source)`: the active cover assignment's substitute with `source = 'cover'`, else the session's planned teacher with `source = 'regular'` (R7). 003 reads it for teachers' timetables and for "sessions without a teacher" (003 FR-020) |
| `student_attendance_effective` | `(school_id, register_id, session_id, group_id, register_date, scope, student_id, mark_id, submitted_mark, effective_mark, corrected, released_at)` for **submitted** registers of **non-cancelled** sessions only. **The only read path for attendance** (R2) |
| `absence_evidence_v` | For 007: `(school_id, absence_id, staff_id, starts_at, ends_at, status, on_behalf, entered_after_start, affected_session_count)` |
| `cover_given_v` | For 007: `(school_id, assignment_id, session_id, session_date, substitute_staff_id, absent_staff_id, published_at, ended_at, ended_cause)` |
| `app.expected_registers(from, to)` | Set-returning: `(session_id, group_id, register_date, scope, due_at)` for the expected registers in the range (R1) |
| `app.affected_sessions(absence_id)` | Sessions affected by an absence, with their current decision (R8) |
| `app.correction_window_end(school, date)` | Instant the correction window closes (R6) |
| `app.mode_on(school, date)` | Attendance mode on a date (R14) |
| `app.purge_register_syncs()` | Deletes receipts older than 30 days; the only delete in 004 |

## Sync rules (implemented once in `crates/domain/src/attendance`)

1. **Roster** for a register = pupils with a `group_enrolments` row effective on `register_date` for the
   register's group, in the school's name order.
2. **Apply** (in-progress register): for each op, `effective_time = min(marked_at, received_at)`; apply if
   the pupil is on the roster and `effective_time` is later than the stored `(marked_at)` or equal with a
   greater `batch_id`. Otherwise report a conflict with the stored mark.
3. **Submit**: succeeds only if every roster pupil has a non-null mark after applying; sets `status`,
   `submitted_*`, `roster_size`, `released_at` (policy `on_submission`) and writes `register.submitted`
   (with counts per mark) and, if released, the `attendance.visible` outbox rows, in one statement.
4. **Replay**: same `batch_id` and hash returns the stored response; a different hash is
   `batch_id_reused`.
5. **Submitted already** by another batch: `register_submitted`, nothing applied.
6. **Correction**: authorise (policy), check the window at `min(marked_at, received_at)` with a 3-day
   offline grace, compare `from_mark` with the effective mark, insert, audit, and write `attendance.visible`
   if the register is released and the effective mark changed.

## Relationships

```text
School 1─1 AttendanceSettings
School 1─* AttendanceModePeriod
School 1─* CoverCoordinator *─1 Membership
Staff(003) 1─* TeacherAbsence 1─* CoverDecision *─1 Session(003)
CoverDecision 1─0..1 CoverAssignment *─1 Staff(003, substitute)
Session(003) 1─0..1 Register 1─* AttendanceMark *─1 Student(002)
AttendanceMark 1─* AttendanceCorrection
Register 1─* RegisterSyncReceipt (by batch)
AttendanceMark 0..1─* FamilyContactAttempt *─1 GuardianLink(002)
School 1─* AttendanceOutbox
```

Features 005 and 007 read `attendance_outbox`, `absence_evidence_v`, `cover_given_v` and
`student_attendance_effective`; they never write 004 tables.
