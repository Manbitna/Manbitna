# Data model: Easy timetable changes

Conventions of 0015 apply: tenant RLS, composite keys with `school_id`, UUIDv7, forward-only migrations. New functions are
revoked from `PUBLIC`.

## Changed tables

### `timetable_slots`

| Column | Type | Rule |
|---|---|---|
| `valid_from` | date, null | First day of the row. Null: from the start of the timetable |
| `valid_to` | date, null | First day the row no longer holds. Null: to the end. `valid_to >= valid_from`; equal means it never held |
| `change_id` | uuid, null | The change that added the row. Required with `valid_from` |
| `closed_by_change_id` | uuid, null | The change that closed it. Set with `valid_to` |

- `slots_group_excl`, `slots_room_excl`, `slots_teacher_excl` also compare `daterange(valid_from, valid_to)` with `&&` and
  become `DEFERRABLE INITIALLY IMMEDIATE`.
- The unique index on `slot_key` becomes an exclusion on `slot_key` and the same range.
- `app.timetable_slots_guard`: a draft is edited as today. In a `published` or `superseded` timetable the only writes are an
  insert with `change_id` and `valid_from`, and an update that sets `valid_to` earlier with `closed_by_change_id`. Neither
  date may be before the school's today. Deletes stay refused.
- `app.desired_sessions` and `domain::timetable::desired_sessions` take the rows valid on each day. The test that compares
  the two generates validity ranges.
- Readers to update: `slots::list` (gets a date), `check`, `clone`, `preview`, `publish`, `versions` (count), `reads`
  (usual values), `session_cancel::coming_of_slot`, the web slot lookup, and the demo seed.

### `sessions`

| Column | Type | Rule |
|---|---|---|
| `slot_date` | date, null | Planned date. Set exactly when `slot_key` is. Backfilled from `session_date` |

- `sessions_slot_date` becomes unique on `(school_id, slot_key, slot_date)`. Reconcile matches and withdraws by `slot_date`.
- `override_field` gets `date`. The lock and taught guards already protect `session_date`.

### `session_changes`

- `change_id` uuid, null. The reason may be empty when it is set.
- A `time` change may carry `session_date`.

### `inbox_alert_intents`, `inbox_feature_sources`

- `feature_kind` accepts `timetable_change`; `source_table` accepts `timetable_changes`.
- `feature_scope.sql` gets the audience of a change (R8).

### `attendance_outbox`

- `not_before` timestamptz, null. The sweep and the consumers skip a row until then.

## New tables

### `timetable_changes`

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `client_id` | uuid | Unique for each school; a repeat returns the first result |
| `action` | enum | `move`, `teacher`, `room`, `swap`, `cancel`, `add`, `undo`. A new length is a `move` |
| `scope` | enum | `once`, `weekly` |
| `effective_from` | date | The lesson's date, or R3's date for `weekly` |
| `timetable_id` | uuid, null | For `weekly` |
| `publication_id` | uuid, null | For `once`, the 003 publication |
| `undoes_id` | uuid, null | For `undo`. Unique: a change is undone once |
| `replaced` | jsonb | Single changes replaced by a weekly one: session id and values before |
| `assignment_id` | uuid, null | The teaching assignment the change created (FR-019) |
| `cancellation_id` | uuid, null | The 038 `session_cancellations` record of a `cancel` once |
| `extra_session_id` | uuid, null | The 039 `extra_sessions` record of an `add` once |
| `notify_families` | boolean | The tick box. An undo takes it from the change it undoes |
| `notices_at` | timestamptz | When the notices may leave |
| `created_by`, `created_role`, `channel`, `created_at` | | Who, as what, from web, Android, iPhone or assistant |

`SELECT` and `INSERT` only. Read by the office of the school. Guardians and teachers get it through their own reads, which
name the columns they may have. An audit event is written with each row.

A `cancel` once and an `add` once are carried out by 038 and 039. The row points to them for the recent list and undo,
without a foreign key: one would close a cycle that the demo copy cannot order.

**Undoing a weekly change**: a closed row is never reopened. The row the change added gets `valid_to` equal to its `valid_from`,
and a new row with the values before takes its place from the same date, up to the next planned change if there is one.

### `family_change_dismissals`

| Column | Type | Rule |
|---|---|---|
| `membership_id`, `student_id` | uuid | The guardian's own membership and a linked child |
| `source` | enum | `timetable_change`, `session_cancellation`, `extra_session` |
| `source_id` | uuid | |
| `dismissed_at` | timestamptz | The card returns if the source changed later |

Primary key on all but `dismissed_at`. A guardian reads and writes only their own rows.

## Derived

- **Lesson hours**: distinct `(start_time, end_time)` of the slots valid in the shown week. Union for the stripes.
- **State of a lesson for undo**: refused with `place_taken`, `lesson_started`, `register_marked` or `already_undone`. For a
  weekly change, `lesson_started` means that the first lesson at the new time has started. It is also the answer when the old
  time of that lesson has passed, because the lesson cannot go back into the past.
- **Card**: visible when families were told, the lesson has not ended, and now is within two days of the notice or on or after
  the day before the lesson.

## States

```text
change   confirmed ──(notices_at)──> told
             │                         │
             └──undo──> undone, silent └──undo──> undone, second notice
```

## Erasure and demo

- Both tables join the school erase and the demo copy lists. No free text, no personal data beyond ids.
- Demo data: a moved lesson, a room change, a teacher change, a swap, a cancellation, a weekly change, an undone change, one
  card due today for a demo guardian, eight lessons at one hour, and a Ramadan draft with three changes.
