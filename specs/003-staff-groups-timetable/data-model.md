# Data Model: Staff, Groups and Weekly Timetable

**Feature**: 003-staff-groups-timetable | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

Everything here follows the [001 data-model Conventions](../001-school-workspace-access/data-model.md#conventions):
PostgreSQL 17, UUIDv7 keys, tenant tables with `school_id`, `ENABLE` + `FORCE ROW LEVEL SECURITY` on
`school_id = app.current_school_id()`, `UNIQUE (school_id, id)`, composite foreign keys
`(school_id, x_id)`, no hard deletes, and an audit event in the same transaction through
`crates/db/src/audit.rs`. Those rules are not repeated per table; every table below is a tenant table.

## Conventions specific to 003

- **Dates and times**: calendar dates are `date` and class times are `time`, both in school-local time
  (`schools.timezone`). 003 stores no `timestamptz` except audit-style stamps (`created_at`, …).
  See research R1.
- **Weekdays** are ISO numbers 1 (Monday) to 7 (Sunday), as `schools.weekend_days` in 001.
- **Ranges are half-open**: `[starts_on, ends_on)` (the same convention as 001, 002 and 004).
  `ends_on` is the first day **not** covered; no `ends_on` means open. "Current on D" is
  `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`. This covers academic years, terms,
  calendar exceptions, staff stints, teaching assignments, group enrolments, and timetable
  `effective_from` / `effective_to`. Overlap checks use `daterange(starts_on, ends_on)` (PostgreSQL's
  default `[)`). Screens ask for and show the last covered day ("حتى"); the form handlers and the
  Android date-range field send `ends_on = last day + 1` (`domain::calendar::exclusive_end`), so a
  range ending on 14 March is stored with `ends_on = 15 March`.
- **Effective dates** are today or later, with the exceptions of R6: a late teaching assignment (FR-008c) and the start of a new
  staff stint (FR-008d).
  Ending "from E" stores `ends_on = E`.
- **Types** (migration `NNNN_calendar_types.sql`): `CREATE TYPE timerange AS RANGE (subtype = time)`.
  The `btree_gist` extension is created by 001's first migration; 003 relies on it and does not
  create it.
- **Naming**: in this feature, and in 002 and 004, `sessions` always means the dated class meetings
  defined below. 001's sign-in table is `auth_sessions`. Nothing in 003 refers to sign-in sessions.
  The spec's "group membership" is the table `group_enrolments` ("enrolment" in the API and the code);
  001's `memberships` are a person's roles in a school and are a different thing.
- **Depends on 002** for `students`, `guardian_links` (preview counts) and the person-keyed
  `contact_numbers` (staff phone numbers); see "Other features' use of these tables". Build order:
  001, 002, 003, 004.
- **Migrations** (numbers assigned at implementation): `NNNN_calendar_types`,
  `NNNN_calendar_programmes_rooms`, `NNNN_staff`, `NNNN_groups_enrolments`,
  `NNNN_timetables_slots`, `NNNN_sessions`, `NNNN_changes_publications`, `NNNN_timetable_functions`.

## Enumerations

| Type | Values |
|---|---|
| `staff_kind` | `regular`, `occasional`, `external` |
| `exception_kind` | `holiday`, `closure` |
| `publishing_status` | `draft`, `published`, `withdrawn` (used by `calendar_exceptions`) |
| `timetable_kind` | `regular`, `special` |
| `timetable_status` | `draft`, `published`, `superseded`, `discarded`, `withdrawn` |
| `session_status` | `scheduled`, `changed`, `cancelled`, `taught`, `withdrawn` |
| `session_source` | `timetable`, `one_off` |
| `cancel_reason` | `holiday`, `closure`, `office`, `teacher_absence`, `teacher` (*amended 2026-12-20, 039 FR-025, FR-026*: a teacher cancels an extra session she added) |
| `override_field` | `room`, `time`, `teacher` |
| `change_kind` | `room`, `time`, `teacher`, `cancel`, `restore`, `add` |
| `change_status` | `draft`, `published`, `discarded` |
| `publication_kind` | `timetable`, `changes` |

`teacher_absence` is set only through `db::sessions::cancel` by feature 004's cover decision; it is
defined here so 004 needs no enum migration. `withdrawn` (sessions) is internal: a session removed from the schedule by a timetable change. It is
hidden from every list and count and kept only so that history and foreign keys stay intact.

## Entities

### Academic year (`academic_years`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| label | text | School's words, for example "2026/2027"; unique per school |
| starts_on, ends_on | date | Half-open; `starts_on < ends_on` |
| created_by | uuid | Membership |

### Term (`terms`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| academic_year_id | uuid | FK `(school_id, academic_year_id)` |
| label | text | Unique within the year |
| starts_on, ends_on | date | Half-open; inside the year's range (checked on save) |

- **Constraint**: `EXCLUDE USING gist (school_id WITH =, daterange(starts_on, ends_on) WITH &&)`.
  Terms never overlap inside a school.
- **Rule**: moving `ends_on` earlier is refused if a `taught` session of a group in the term would fall
  outside it (research R12).

### Programme (`programmes`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| name | text | School-chosen; unique among enabled programmes |
| teaching_days | smallint[]? | `NULL` = the school default (every day except `weekend_days`). Otherwise an explicit set of 1–7, which may include weekend days (US1 scenario 1) |
| enabled | boolean | Default true; a disabled programme takes no new groups; existing groups continue |

### Calendar exception (`calendar_exceptions`)

A holiday or closure covering a date range. It stays a draft until a changes publication includes it.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | exception_kind | |
| label | text | School's words |
| starts_on, ends_on | date | Half-open; `starts_on < ends_on`, `starts_on` not before today when drafted |
| programme_id | uuid? | `NULL` = all programmes; else FK `(school_id, programme_id)` |
| status | publishing_status | |
| publication_id | uuid? | Set on publish |
| reason | text? | Required on withdraw |
| created_by | uuid | Membership |
| created_at, updated_at | timestamptz | |

- **State**: `draft ──publish──▶ published ──withdraw (reason)──▶ withdrawn`; `draft ──discard──▶ withdrawn`.
- **Effect**: sessions of the covered dates and programme become `cancelled` with reason `holiday` or
  `closure` (research R4); withdrawing the exception lets reconcile restore them, because a session cancelled
  for a holiday or closure is *reconcilable* (research R7), unlike one cancelled by the office or an absence.

### Room (`rooms`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| campus_id | uuid? | FK `(school_id, campus_id)` to 001 `campuses`; `NULL` when the school has no campuses |
| name | text | Unique per `(school_id, coalesce(campus_id), name)` among non-archived rooms. The same name on two campuses is allowed |
| archived_at | timestamptz? | An archived room is not offered for new slots; history keeps it |

### Staff member (`staff`)

A person who works for the school, for one stint. A returning person gets a new row (research R6).

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| person_id | uuid | FK `(school_id, person_id)` to 001 `persons` |
| kind | staff_kind | |
| title | text? | School's label for the job, for example "معلّمة القرآن"; shown as entered |
| starts_on | date | |
| ends_on | date? | Exclusive. Required when `kind` is `occasional` or `external` (FR-006: limited active dates) |
| ended_reason | text? | Required when `ends_on` is set |
| created_by | uuid | Membership |
| created_at | timestamptz | |

- **Constraint**: `EXCLUDE USING gist (school_id WITH =, person_id WITH =, daterange(starts_on, ends_on) WITH &&)`.
- **No compensation field.** Pay lives in feature 007, which references `staff (school_id, id)` (FR-007).
- **System roles are not stored here.** Whether the person can sign in as a teacher comes from 001
  `memberships`. The directory shows both.
- **Active on date D**: `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`.
- **Ending** (`ends_on` set with a reason) also ends the person's open teaching assignments on the same
  date, in the same transaction. Sessions on or after `ends_on` keep the teacher id and are reported as
  `teacher_ended` in "needs a teacher" lists (they are not rewritten).

### Staff contact numbers (no table in 003)

003 has no contact table. A staff member's phone number is a row of 002's person-keyed
`contact_numbers` (`person_id` = `staff.person_id`; the current number is the row with `ends_on`
null), written through 002's `db::numbers` functions and `domain::phone`, with 002's verification
stamp columns. 003 therefore depends on 002 for numbers.

- **Read** only through 002's `app.reveal_contact_number(person_id, on)`, which returns the number
  only to a holder of the `contact_visibility` permission (001) or to the person themselves
  (research R8). It is never joined by list queries or exports.
- **Email**: the staff member's address is `persons.email` (the sign-in address). A separate work
  email is not needed in the pilot and is not stored.
- Justification for the personal-data field: FR-004 asks for contact details; the phone number is the
  only contact detail collected.

### Staff availability (`staff_availability`)

Weekly windows in which a staff member can teach. No rows means "not declared" and gives no warnings.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| staff_id | uuid | FK `(school_id, staff_id)` |
| weekday | smallint | 1–7 |
| start_time, end_time | time | `start_time < end_time` |
| removed_at | timestamptz? | Replacing the weekly set marks the old windows removed |
| created_by, created_at | | |

- **Constraint**: windows of one staff member on one weekday do not overlap
  (`EXCLUDE … WHERE removed_at IS NULL`).
- **Use**: a slot outside the windows gives the warning `teacher_outside_availability` (US2); it never
  blocks.

### Group (`groups`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| programme_id | uuid | FK `(school_id, programme_id)`; FR-008 |
| academic_year_id | uuid | FK `(school_id, academic_year_id)`; FR-008 |
| term_id | uuid? | Legacy FK `(school_id, term_id)`; retains the original term for historical groups and older clients |
| active_from, active_until | date | Nonempty date range with an exclusive end. New groups default to their year's dates. Legacy groups take the term dates at migration or creation. |
| label | text | School-chosen, for example "العربية للمبتدئين"; unique per programme and year among active year-based groups. Legacy groups retain uniqueness within their original terms. |
| capacity | integer? | Advisory; `> 0` (FR-008, Assumptions) |
| archived_at | timestamptz? | Refused while the group has sessions on or after today whose status is not `withdrawn` (`group_in_use`) |
| created_by, created_at | | |

- **Immutable after creation**: programme, year, legacy term and activity dates.
- Members and staff continue with the same group across terms while their effective-dated records apply.

### Teaching assignment (`teaching_assignments`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| group_id | uuid | FK `(school_id, group_id)` |
| staff_id | uuid | FK `(school_id, staff_id)`; the stint must be active on `starts_on` |
| starts_on | date | May be earlier than today if the staff stint also covers today (R6, FR-008c) |
| ends_on | date? | Exclusive |
| ended_reason | text? | Required with `ends_on` |
| created_by | uuid | |

- **Constraint**: `EXCLUDE … (school_id, group_id, staff_id, daterange(starts_on, ends_on))` so assignments of
  one teacher to one group never overlap.
- **Reach**: this table is what gives a teacher access to a group, its roster and its students
  (constitution III, research R8). 003 replaces 002's stub of `app.student_ids_in_reach` with this
  reach; feature 004 extends it with cover reach for the covered session only.

### Group enrolment (`group_enrolments`)

A student's effective-dated membership of a group (FR-009, FR-010).

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| group_id | uuid | FK `(school_id, group_id)` |
| student_id | uuid | FK `(school_id, student_id)` to 002 `students` |
| starts_on | date | ≥ today when created |
| ends_on | date? | Exclusive; set by an end, a transfer or a withdrawal |
| ended_reason | text? | Required with `ends_on` |
| transferred_from_id | uuid? | Self-reference `(school_id, transferred_from_id)`: the membership this one replaced (002 FR-016) |
| capacity_override_reason | text? | Required when the add exceeded the group's capacity and the office chose to proceed |
| created_by | uuid | |
| created_at | timestamptz | |

- **Constraint**: `EXCLUDE … (school_id, group_id, student_id, daterange(starts_on, ends_on))`: no overlapping
  memberships of one student in one group. A student in several groups at once is several rows (FR-010).
- **Roster on date D**: rows with `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`, for students whose
  002 status is `enrolled`.
- **Moving a student** (`db::groups::transfer`, the only transfer action; 002 calls it and never writes
  this table) ends the old row at `ends_on = E` and creates the new row from `E` in one transaction,
  with `transferred_from_id`. Past sessions still belong to the old group, so their registers and any
  charges stay attributable (SC-004).
- **Withdrawal** (`db::groups::end_enrolments_for_student(student_id, effective_on, reason)`, called by
  002's status change in the same transaction): every open enrolment ends at
  `ends_on = max(effective_on, today)` (a withdrawal dated in the past never rewrites a past roster); an
  enrolment that has not started yet is ended at its own `starts_on` (an empty period kept for history).
- **Capacity**: counted on the roster at `starts_on`. If adding would exceed `capacity`, the first call
  is refused with `capacity_exceeded` (`can_override`); the office repeats it with a reason.

### Timetable (`timetables`)

A version of the weekly schedule: regular, or a separate timetable for a date range.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | timetable_kind | |
| label | text | School's words, for example "رمضان ١٤٤٨" or "الأسبوع العادي" |
| status | timetable_status | |
| effective_from | date | ≥ today when published |
| effective_to | date? | Exclusive (the first day the version no longer governs). Required for `special`. For `regular`: `NULL` while current; set to the next version's `effective_from` when superseded |
| based_on_id | uuid? | The version this draft was cloned from |
| replaces_id | uuid? | For a published `regular` version: the version whose end it closed (so withdrawal can reopen it) |
| created_by | uuid | |
| created_at | timestamptz | |
| published_by, published_at | uuid?, timestamptz? | |
| publication_id | uuid? | |
| closed_reason | text? | Required on `withdrawn` |

- **Constraints**:
  - `EXCLUDE USING gist (school_id WITH =, kind WITH =, daterange(effective_from, effective_to) WITH &&) WHERE (status = 'published')`:
    published versions of one kind never overlap.
  - `UNIQUE (school_id) WHERE kind = 'regular' AND status = 'draft'`: one draft regular version at a time.
  - `CHECK (kind <> 'special' OR effective_to IS NOT NULL)`.
- **State**:

  ```text
  draft ──publish──▶ published ──(newer regular published)──▶ superseded
    │                    └──(not yet started: withdraw + reason)──▶ withdrawn
    └──discard──▶ discarded
  ```

  A published `special` version needs no state change when its dates pass: from `effective_to` on, the
  regular version governs again, unchanged.
- **Governing version for a date**: the published `special` covering the date if one exists, otherwise
  the published `regular` covering it (research R2, R4).

### Timetable slot (`timetable_slots`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| timetable_id | uuid | FK `(school_id, timetable_id)` |
| slot_key | uuid | Stable across versions; a clone copies it, a new slot gets a new one |
| group_id | uuid | FK; the group must be in a term overlapping the timetable's range |
| weekday | smallint | Must be a teaching day of the group's programme (`outside_teaching_days`) |
| start_time, end_time | time | `start_time < end_time` |
| teacher_id | uuid? | FK `(school_id, teacher_id)` to `staff (school_id, id)`; if set, must hold an assignment to the group overlapping the timetable's range (`teacher_not_assigned`); must be active on `effective_from` |
| room_id | uuid? | FK `(school_id, room_id)` |
| revision | integer | Starts at 1, incremented on each update; updates must send it (`stale_revision`) |
| removed_at | timestamptz? | Removal from a draft; published slots are never changed |
| created_by, updated_by | uuid | |
| created_at, updated_at | timestamptz | |

- **Constraints** (research R3), each `WHERE removed_at IS NULL` and the resource not null, over
  `(timetable_id, weekday, <resource>, timerange(start_time, end_time))`:
  - `slots_group_excl` for `group_id`;
  - `slots_room_excl` for `room_id`;
  - `slots_teacher_excl` for `teacher_id`.
- `UNIQUE (school_id, timetable_id, slot_key) WHERE removed_at IS NULL`.
- **Immutability**: a trigger rejects any insert, update or removal when the timetable is not a draft.
- **Flags, not constraints**: a teacher outside availability (`teacher_outside_availability`), a slot with
  no teacher or room (`no_teacher`, `no_room`), a teacher whose stint ends inside the timetable's range
  (`teacher_ends_during`), a group whose term ends inside it (`group_term_ends`), a slot on a day that has
  since become a weekend (`outside_teaching_days`) and student overlaps between groups (`student_overlap`)
  are returned as warnings (research R3, R12).

### Session (`sessions`)

A dated class meeting. Features 004 (registers, cover) and 007 (pay evidence) reference it.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | `UNIQUE (school_id, id)` is the target of 004's composite foreign keys |
| group_id | uuid | FK `(school_id, group_id)`; immutable (R1) |
| session_date | date | |
| start_time, end_time | time | School-local |
| teacher_id | uuid? | The **planned** teacher from the timetable. Cover (004) never overwrites it. Readers that need who actually teaches use `app.session_teacher_of_record` (below) |
| room_id | uuid? | |
| source | session_source | `timetable` or `one_off` |
| slot_key | uuid? | Set for `timetable` sessions |
| timetable_slot_id | uuid? | The *current* slot version it follows; used to read "the usual room" |
| status | session_status | |
| overridden | override_field[] | Fields pinned by a published one-off change; reconcile leaves them alone |
| cancel_reason | cancel_reason? | Set with `status = 'cancelled'` |
| cancel_exception_id | uuid? | The calendar exception behind a holiday or closure |
| cancel_note | text? | The reason given for an office cancellation, or for a teacher's cancellation of her own extra session (*amended 2026-12-20, 039 FR-026*); optional for extra sessions |
| locked_at | timestamptz? | Set by `app.lock_session(id, false)`, called by feature 004 when a register row is first created (R7) |
| taught_at | timestamptz? | Set by `app.lock_session(id, true)`, called by 004 when the register is submitted; status becomes `taught` |
| created_at, updated_at | timestamptz | |

- **Constraints**:
  - `UNIQUE (school_id, slot_key, session_date) WHERE slot_key IS NOT NULL`: the idempotency key
    for reconcile.
  - Three exclusion constraints, `DEFERRABLE INITIALLY DEFERRED`, over `(school_id, session_date,
    <resource>, timerange)` for `group_id`, `room_id` and `teacher_id`, `WHERE status IN ('scheduled','changed','taught')`.
  - `CHECK (status <> 'cancelled' OR cancel_reason IS NOT NULL)`.
- **Trigger** (research R7): when `locked_at IS NOT NULL` or `status = 'taught'`, updates to `group_id`,
  `session_date`, `start_time`, `end_time`, `room_id` and `teacher_id` are refused, and the status
  cannot leave `taught`.
- **Needs a teacher** (FR-020), computed, not stored, from `app.session_teacher_of_record`: no teacher of
  record gives `unassigned`; a teacher of record whose stint ended on or before `session_date` gives
  `teacher_ended`. Feature 004 adds `absent_uncovered` by extending `db::timetable::needs_teacher`.
- **Expected attendance** counts sessions with status `scheduled`, `changed` or `taught`; `cancelled`
  and `withdrawn` are excluded (FR-015).
- **State**:

  ```text
  scheduled ──(published one-off change)──▶ changed
  scheduled | changed ──(office cancel, holiday, closure)──▶ cancelled ──(restore / holiday withdrawn)──▶ scheduled
  scheduled | changed ──(timetable change drops it)──▶ withdrawn
  scheduled | changed ──(004: register submitted)──▶ taught   (final)
  ```

- **Cancel and reinstate** are `db::sessions::cancel(session_id, reason: CancelReason, note)` and
  `db::sessions::reinstate(session_id, expected_reason)`, the only code paths that set or clear
  `status = 'cancelled'`. 003's office cancel and restore, holiday handling and 004's cover decision
  (`teacher_absence`) all call them. `cancel` refuses a session that is not editable (R7) or that has
  register marks (`session_has_marks`); the marks check goes through the port
  `RegisterMarksPort::has_marks(session_id) -> bool` (declared in `crates/domain/src/ports.rs`), which 003
  implements as "always false" in `crates/db/src/sessions.rs` (the single injection point) and 004 replaces with
  `db::registers::has_marks`. `reinstate` only clears a cancel of
  the reason it is given (an office or absence cancel; a holiday cancel is lifted by withdrawing the
  exception).

### Session change (`session_changes`)

A drafted one-off change. The session row itself only changes when the change is published.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | change_kind | |
| session_id | uuid? | FK `(school_id, session_id)`; null for `add` |
| after | jsonb | The new values: `{room_id}`, `{start_time, end_time}`, `{teacher_id}`, `{}` for cancel and restore, or `{group_id, session_date, start_time, end_time, teacher_id?, room_id?}` for `add`. *Amended 2026-12-20 (039 FR-025, 039 research R3)*: a `time` change of an extra session may also carry `session_date`, and an `add` may carry `extra: {type_id, note, channel}`, which marks it as an extra session and keeps 039's fields in a draft |
| reason | text? | Required, 3–500 characters. *Amended 2026-12-20 (039 FR-004, FR-026)*: optional (at most 500 characters) when the change adds, edits or cancels an extra session |
| status | change_status | |
| publication_id | uuid? | Set on publish |
| created_by | uuid | Membership |
| created_at | timestamptz | |
| applied_before | jsonb? | The overridden fields' values just before publication, kept for history |

- **State**: `draft ──publish──▶ published`; `draft ──discard──▶ discarded`. Published rows are never edited;
  undoing a published change is a new change (`restore`, or another room or time change).
- **Validation at draft time and again at publish**: the session is editable (R7); `room`, `time` and
  `teacher` changes need a session dated today or later that has not started; a `teacher` change needs
  a staff member active on that date; the resulting booking must not clash (R3, enforced at publish by
  the deferred constraints).

### Timetable publication (`timetable_publications`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | publication_kind | |
| timetable_id | uuid? | Set for `timetable` |
| published_by | uuid | Membership |
| published_at | timestamptz | |
| affected_from, affected_to | date | Half-open: the date range whose schedules changed |
| affected_group_ids | uuid[] | For feature 005's audience |
| affected_staff_ids | uuid[] | |
| summary | jsonb | `{teachers, groups, students, guardians, sessions: {created, updated, withdrawn, cancelled}}` counts shown in the preview |
| materialised_until | date? | Progress of the chunked generation (research R4): every date before this has been reconciled |
| materialised_at | timestamptz? | Set when the last window finished |

- **Read by**: feature 005 (notices to the affected audience). The row holds ids and counts, not person
  lists.

## Functions and triggers

| Name | Purpose |
|---|---|
| `app.desired_sessions(from date, to date)` | The set of sessions that should exist for the dates in `[from, to)`, from the governing timetable, terms and published calendar exceptions (research R4). `STABLE`, security invoker |
| `app.lock_session(session_id uuid, taught boolean)` | The **only** locking mechanism, called by 004: `taught = false` sets `locked_at` (when a register row is first created), `taught = true` also sets `taught_at` and `status = 'taught'` (when the register is submitted). Irreversible; there is no nightly "taught" job |
| `app.session_teacher_of_record` (view, security invoker) | `(school_id, session_id, staff_id, source)`, one row per session; in 003 `staff_id = sessions.teacher_id` and `source = 'regular'`. The teacher timetable (`teacher_sessions`), "needs a teacher" and the session views read it. 004's migration replaces the view (`CREATE OR REPLACE`, same columns) to prefer the active cover substitute with `source = 'cover'` |
| `app.next_teaching_day(after date)` | The first date after `after` that is a school teaching day: not in `schools.weekend_days` and not covered by a published calendar exception for all programmes. 004 uses it for the correction window |
| `app.student_ids_in_reach(membership_id uuid, p_on date)` | Replaces 002's stub (same signature): students on the roster, on `on`, of groups the membership's staff stint is assigned to on `on` (see Teaching assignment). 004 extends it |
| `app.sessions_guard()` trigger on `sessions` | Refuses changes to a locked or taught session (research R7) |
| `app.timetable_slots_guard()` trigger | Refuses slot changes on a non-draft timetable |
| `app.end_staff(staff_id, ends_on, reason)` | Ends the stint and its open assignments together (`ends_on` exclusive) |
| Rust, in `crates/db/src/timetable/`: `reconcile_window`, `clone_timetable`, `preview`, `publish`, `teacher_sessions`, `free_teachers`, `needs_teacher`, `publication_audience`; in `crates/db/src/sessions.rs`: `cancel`, `reinstate`; in `crates/db/src/groups.rs`: `transfer`, `end_enrolments_for_student`, `enrolments_for_student`; in `crates/db/src/relationships/teacher.rs`: `teacher_reaches_group`, `teacher_reaches_student` (the teacher side of `RelationshipProvider`) | Hand-written SQL behind the API and the pages |

## Relationships

```text
School 1─* AcademicYear 1─* Term 1─* Group *─1 Programme
School 1─* Room *─? Campus (001)
School 1─* CalendarException *─? Programme
Person (001) 1─* Staff
Person (001) 1─* ContactNumber (002, staff phone numbers)
Staff 1─* StaffAvailability
Group 1─* TeachingAssignment *─1 Staff
Group 1─* GroupEnrolment *─1 Student (002)
Timetable 1─* TimetableSlot *─1 Group, *─? Staff, *─? Room
Group 1─* Session *─? Staff, *─? Room, *─? TimetableSlot (by slot_key)
Session 1─* SessionChange
Timetable 1─? TimetablePublication ?─* SessionChange, ?─* CalendarException
Session 1─* Register, 1─* CoverAssignment          (feature 004)
Staff 1─* PayAgreement                               (feature 007)
```

## Other features' use of these tables

For FR-023, the Add employee form carries a submission key. Derive `Staff.id` from this key,
`Staff.school_id` and `Staff.created_by` to scope replay recognition. The new staff record and
feature 001's pending membership and invitation share the existing person and school. There
are no changes to stored fields or invitation state transitions.

| Feature | Uses | How |
|---|---|---|
| 002 | `group_enrolments` | Student's group history (`EnrolmentPort::list_for_student`); its transfer and withdrawal call 003's `db::groups::transfer` and `db::groups::end_enrolments_for_student`; 002 never writes the table |
| 004 | `sessions`, `teaching_assignments`, `staff`, `app.lock_session`, `app.session_teacher_of_record`, `app.next_teaching_day`, `db::sessions::{cancel, reinstate}`, `RegisterMarksPort`, `free_teachers` | Registers and cover reference a session by composite foreign key; roster as of the session date from `group_enrolments`; substitutes are `staff` rows (typically `occasional` or `external`); 004 never asks 003 to generate sessions |
| 005 | `timetable_publications` | Audience for "timetable changed" notices |
| 007 | `staff`, `sessions` | Pay agreements reference `staff`; covered-session evidence references `sessions` |
| 008 | `terms`, `groups`, `timetables` clone | Term roll-over composes group creation and timetable cloning |
