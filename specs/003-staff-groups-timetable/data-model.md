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
- **Ranges**: `ends_on` is inclusive. A range with no `ends_on` is open. Overlap checks use
  `daterange(starts_on, ends_on, '[]')`.
- **Effective dates** are never in the past (research R6). Ending "from E" stores `ends_on = E − 1`.
- **Extensions and types** (migration `NNNN_calendar_extensions.sql`): `btree_gist`, and
  `CREATE TYPE timerange AS RANGE (subtype = time)`.
- **Name collision to resolve in 001**: 001's data-model names its sign-in table `sessions` (global).
  This feature's `sessions` (class meetings) is the canonical name shared with 002 and 004. 001's
  table must be renamed `auth_sessions` (or moved into schema `app`) before either is migrated;
  nothing in 003 refers to sign-in sessions.
- **Migrations** (numbers assigned at implementation): `NNNN_calendar_extensions`,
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
| `cancel_reason` | `holiday`, `closure`, `office` |
| `override_field` | `room`, `time`, `teacher` |
| `change_kind` | `room`, `time`, `teacher`, `cancel`, `restore`, `add` |
| `change_status` | `draft`, `published`, `discarded` |
| `publication_kind` | `timetable`, `changes` |

`withdrawn` (sessions) is internal: a session removed from the schedule by a timetable change. It is
hidden from every list and count and kept only so that history and foreign keys stay intact.

## Entities

### Academic year (`academic_years`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| label | text | School's words, for example "2026/2027"; unique per school |
| starts_on, ends_on | date | `starts_on < ends_on` |
| created_by | uuid | Membership |

### Term (`terms`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| academic_year_id | uuid | FK `(school_id, academic_year_id)` |
| label | text | Unique within the year |
| starts_on, ends_on | date | Inside the year's range (checked on save) |

- **Constraint**: `EXCLUDE USING gist (school_id WITH =, daterange(starts_on, ends_on, '[]') WITH &&)`.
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
| starts_on, ends_on | date | `starts_on ≤ ends_on`, not before today when drafted |
| programme_id | uuid? | `NULL` = all programmes; else FK `(school_id, programme_id)` |
| status | publishing_status | |
| publication_id | uuid? | Set on publish |
| reason | text? | Required on withdraw |
| created_by | uuid | Membership |
| created_at, updated_at | timestamptz | |

- **State**: `draft ──publish──▶ published ──withdraw (reason)──▶ withdrawn`; `draft ──discard──▶ withdrawn`.
- **Effect**: sessions of the covered dates and programme become `cancelled` with reason `holiday` or
  `closure` (research R4); withdrawing the exception lets reconcile restore them.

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
| ends_on | date? | Required when `kind` is `occasional` or `external` (FR-006: limited active dates) |
| ended_reason | text? | Required when `ends_on` is set |
| created_by | uuid | Membership |
| created_at | timestamptz | |

- **Constraint**: `EXCLUDE USING gist (school_id WITH =, person_id WITH =, daterange(starts_on, ends_on, '[]') WITH &&)`.
- **No compensation field.** Pay lives in feature 007, which references `staff (school_id, id)` (FR-007).
- **System roles are not stored here.** Whether the person can sign in as a teacher comes from 001
  `memberships`. The directory shows both.
- **Active on date D**: `starts_on ≤ D AND (ends_on IS NULL OR ends_on ≥ D)`.
- **Ending** (`ends_on` set with a reason) also ends the person's open teaching assignments on the same
  date, in the same transaction. Sessions after the end date keep the teacher id and are reported as
  `teacher_ended` in "needs a teacher" lists (they are not rewritten).

### Staff contact (`staff_contacts`)

| Field | Type | Rules |
|---|---|---|
| staff_id, school_id | uuid | PK `(school_id, staff_id)`, FK to `staff` |
| phone | text? | Free text as entered, shown as a left-to-right isolate |
| contact_email | citext? | A work address other than the sign-in email, if any |
| updated_by, updated_at | | |

- Read only after the policy check: the contact permission (`guardian_contacts`, 001) or the staff
  member's own record (research R8). It is never joined by list queries or exports without that
  check. Justification for the personal-data fields: FR-004 asks for contact details; nothing else
  is collected.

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
| term_id | uuid | FK `(school_id, term_id)`; FR-008 |
| label | text | School-chosen, for example "العربية للمبتدئين"; unique per `(school_id, term_id, programme_id)` among non-archived |
| capacity | integer? | Advisory; `> 0` (FR-008, Assumptions) |
| archived_at | timestamptz? | Refused while the group has sessions on or after today (`group_in_use`) |
| created_by, created_at | | |

- **Immutable after creation**: `programme_id` and `term_id` (history stays attributable).
- Groups do not carry over to the next term automatically (spec edge case); roll-over is feature 008.

### Teaching assignment (`teaching_assignments`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| group_id | uuid | FK `(school_id, group_id)` |
| staff_id | uuid | FK `(school_id, staff_id)`; the stint must be active on `starts_on` |
| starts_on | date | ≥ today when created (R6) |
| ends_on | date? | Inclusive |
| ended_reason | text? | Required with `ends_on` |
| created_by | uuid | |

- **Constraint**: `EXCLUDE … (school_id, group_id, staff_id, daterange)` so assignments of one teacher to
  one group never overlap.
- **Reach**: this table is what gives a teacher access to a group, its roster and its students
  (constitution III, research R8). Feature 004 adds reach through `cover_assignments`.

### Group enrolment (`group_enrolments`)

A student's effective-dated membership of a group (FR-009, FR-010).

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| group_id | uuid | FK `(school_id, group_id)` |
| student_id | uuid | FK `(school_id, student_id)` to 002 `students` |
| starts_on | date | ≥ today when created |
| ends_on | date? | Inclusive; set by an end or transfer |
| ended_reason | text? | Required with `ends_on` |
| transferred_from_id | uuid? | Self-reference `(school_id, transferred_from_id)`: the membership this one replaced (002 FR-016) |
| capacity_override_reason | text? | Required when the add exceeded the group's capacity and the office chose to proceed |
| created_by | uuid | |
| created_at | timestamptz | |

- **Constraint**: `EXCLUDE … (school_id, group_id, student_id, daterange)`: no overlapping memberships of
  one student in one group. A student in several groups at once is several rows (FR-010).
- **Roster on date D**: rows with `starts_on ≤ D AND (ends_on IS NULL OR ends_on ≥ D)`.
- **Moving a student** ends the old row at `E − 1` and creates the new row from `E` in one transaction,
  with `transferred_from_id`. Past sessions still belong to the old group, so their registers and any
  charges stay attributable (SC-004).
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
| effective_to | date? | Required for `special`. For `regular`: `NULL` while current; set to `next effective_from − 1` when superseded |
| based_on_id | uuid? | The version this draft was cloned from |
| replaces_id | uuid? | For a published `regular` version: the version whose end it closed (so withdrawal can reopen it) |
| created_by | uuid | |
| created_at | timestamptz | |
| published_by, published_at | uuid?, timestamptz? | |
| publication_id | uuid? | |
| closed_reason | text? | Required on `withdrawn` |

- **Constraints**:
  - `EXCLUDE USING gist (school_id WITH =, kind WITH =, daterange(effective_from, effective_to, '[]') WITH &&) WHERE (status = 'published')`:
    published versions of one kind never overlap.
  - `UNIQUE (school_id) WHERE kind = 'regular' AND status = 'draft'`: one draft regular version at a time.
  - `CHECK (kind <> 'special' OR effective_to IS NOT NULL)`.
- **State**:

  ```text
  draft ──publish──▶ published ──(newer regular published)──▶ superseded
    │                    └──(not yet started: withdraw + reason)──▶ withdrawn
    └──discard──▶ discarded
  ```

  A published `special` version needs no state change when its dates pass: after `effective_to` the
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
| teacher_id | uuid? | FK `(school_id, staff_id)`; if set, must hold an assignment to the group overlapping the timetable's range (`teacher_not_assigned`); must be active on `effective_from` |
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
- **Flags, not constraints**: a teacher outside availability, a slot with no teacher or room, and
  student overlaps between groups are returned as warnings (research R3).

### Session (`sessions`)

A dated class meeting. Features 004 (registers, cover) and 007 (pay evidence) reference it.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | `UNIQUE (school_id, id)` is the target of 004's composite foreign keys |
| group_id | uuid | FK `(school_id, group_id)`; immutable (R1) |
| session_date | date | |
| start_time, end_time | time | School-local |
| teacher_id | uuid? | The teacher of record from the timetable. Cover (004) does not overwrite it |
| room_id | uuid? | |
| source | session_source | `timetable` or `one_off` |
| slot_key | uuid? | Set for `timetable` sessions |
| timetable_slot_id | uuid? | The *current* slot version it follows; used to read "the usual room" |
| status | session_status | |
| overridden | override_field[] | Fields pinned by a published one-off change; reconcile leaves them alone |
| cancel_reason | cancel_reason? | Set with `status = 'cancelled'` |
| cancel_exception_id | uuid? | The calendar exception behind a holiday or closure |
| cancel_note | text? | The reason given for an office cancellation |
| locked_at | timestamptz? | Set by feature 004 when a register is opened (R7) |
| taught_at | timestamptz? | Set by 004 when the register is submitted; status becomes `taught` |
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
- **Needs a teacher** (FR-020), computed, not stored: `teacher_id IS NULL` gives `unassigned`; a teacher
  whose stint ended before `session_date` gives `teacher_ended`. Feature 004 adds `absent_uncovered`.
- **Expected attendance** counts sessions with status `scheduled`, `changed` or `taught`; `cancelled`
  and `withdrawn` are excluded (FR-015).
- **State**:

  ```text
  scheduled ──(published one-off change)──▶ changed
  scheduled | changed ──(office cancel, holiday, closure)──▶ cancelled ──(restore / holiday withdrawn)──▶ scheduled
  scheduled | changed ──(timetable change drops it)──▶ withdrawn
  scheduled | changed ──(004: register submitted)──▶ taught   (final)
  ```

### Session change (`session_changes`)

A drafted one-off change. The session row itself only changes when the change is published.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | change_kind | |
| session_id | uuid? | FK `(school_id, session_id)`; null for `add` |
| after | jsonb | The new values: `{room_id}`, `{start_time, end_time}`, `{teacher_id}`, `{}` for cancel and restore, or `{group_id, session_date, start_time, end_time, teacher_id?, room_id?}` for `add` |
| reason | text | Required, 3–500 characters |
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
| affected_from, affected_to | date | The date range whose schedules changed |
| affected_group_ids | uuid[] | For feature 005's audience |
| affected_staff_ids | uuid[] | |
| summary | jsonb | `{teachers, groups, students, guardians, sessions: {created, updated, withdrawn, cancelled}}` counts shown in the preview |
| materialised_through | date? | Progress of the chunked generation (research R4) |
| materialised_at | timestamptz? | Set when the last window finished |

- **Read by**: feature 005 (notices to the affected audience). The row holds ids and counts, not person
  lists.

## Functions and triggers

| Name | Purpose |
|---|---|
| `app.desired_sessions(from date, to date)` | The set of sessions that should exist, from the governing timetable, terms and published calendar exceptions (research R4). `STABLE`, security invoker |
| `app.lock_session(session_id uuid, taught boolean)` | Called by 004: set `locked_at`, and with `taught = true` also `taught_at` and `status = 'taught'`. Irreversible |
| `app.sessions_guard()` trigger on `sessions` | Refuses changes to a locked or taught session (research R7) |
| `app.timetable_slots_guard()` trigger | Refuses slot changes on a non-draft timetable |
| `app.end_staff(staff_id, ends_on, reason)` | Ends the stint and its open assignments together |
| Rust, in `crates/db/src/timetable/`: `reconcile_window`, `clone_timetable`, `preview`, `publish`, `teacher_sessions`, `free_teachers`, `teacher_reaches_group`, `teacher_reaches_student`, `publication_audience` | Hand-written SQL behind the API and the pages |

## Relationships

```text
School 1─* AcademicYear 1─* Term 1─* Group *─1 Programme
School 1─* Room *─? Campus (001)
School 1─* CalendarException *─? Programme
Person (001) 1─* Staff 1─? StaffContact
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

| Feature | Uses | How |
|---|---|---|
| 002 | `group_enrolments` | Student's group history; its transfer and withdrawal call 003's enrolment operations (`transfer`, `end_enrolments_for_student`) |
| 004 | `sessions`, `teaching_assignments`, `staff`, `app.lock_session`, `free_teachers` | Registers and cover reference a session by composite foreign key; roster as of the session date from `group_enrolments`; substitutes are `staff` rows with `kind` `occasional` or `external` |
| 005 | `timetable_publications` | Audience for "timetable changed" notices |
| 007 | `staff`, `sessions` | Pay agreements reference `staff`; covered-session evidence references `sessions` |
| 008 | `terms`, `groups`, `timetables` clone | Term roll-over composes group creation and timetable cloning |
