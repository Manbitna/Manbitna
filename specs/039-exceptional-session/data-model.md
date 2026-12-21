# Data model: 039 Exceptional extra session

Follows the [001 conventions](../001-school-workspace-access/data-model.md#conventions) and
[003's data model](../003-staff-groups-timetable/data-model.md): tenant tables with `school_id`, `ENABLE`
and `FORCE ROW LEVEL SECURITY` on `school_id = app.current_school_id()`, `UNIQUE (school_id, id)`,
composite foreign keys, no hard deletes, an audit event in the same transaction. Research decisions are
in [research.md](research.md).

## Changes to existing 003 objects

| Object | Change | Why |
|---|---|---|
| `cancel_reason` enum | Add value `teacher` (own migration) | A teacher cancels an extra session she added (R5, FR-026) |
| `session_changes.reason` | Optional when the change belongs to an extra session; otherwise still 3–500 characters (check rewritten as `reason IS NOT NULL OR extra`) | FR-004, FR-026 |
| `session_changes.after` for `time` | May carry `session_date` when the session is an extra session | Date edits (R3, FR-025) |
| `session_changes.after` for `add` | May carry `extra: {type_id, note, channel}`; present means the add is an extra session, so an office draft keeps 039's fields until publish | Drafts (FR-002) |
| `sessions.cancel_note` | Also holds a teacher's optional cancel reason | FR-026 |

All five are recorded in 003's 2026-12-20 amendment.

## New enums

| Enum | Values |
|---|---|
| `extra_session_channel` | `web`, `android`, `iphone`, `mcp`, `system` |
| `extra_session_event_kind` | `added`, `edited`, `cancelled`, `seen`, `notice_sent`, `update_sent`, `cancel_notice_sent`, `flagged` |
| `extra_session_notice_kind` | `first`, `update`, `cancel` |
| `extra_session_type_default` | `makeup`, `revision`, `recitation_catchup`, `activity_assessment`, `other` |

## Extra session (`extra_sessions`)

One row per 003 session that is an extra session.

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | |
| session_id | uuid | PK with `school_id`; FK `(school_id, session_id)` to `sessions`, whose `source` is `one_off` |
| type_id | uuid | FK `(school_id, type_id)` to `extra_session_types`; an active type at add or edit time |
| note | text? | At most 300 characters; shown to pupils and families (FR-004, FR-029) |
| add_change_id | uuid | FK `(school_id, add_change_id)` to the published `session_changes` `add` row. Its `reason` is the source of truth for the add reason (at most 500 characters, direction only, never families, FR-004); there is no reason column here |
| added_by | uuid | Membership |
| added_by_role | text | `teacher` or `office`, at add time; drives the attention card (FR-021, FR-045) |
| channel | extra_session_channel | |
| review_reset_at | timestamptz | Set at add; moved forward by a teacher's edit or cancel (FR-021) |
| created_at, updated_at | timestamptz | `type_id`, `note` and `review_reset_at` are the only fields that change after insert; each change writes an event with before and after |

- **Backfill**: the migration inserts one row for every existing `one_off` session (today only an `add` change creates them, so each is an extra session): type `other`, `added_by` and `add_change_id` from the publishing change, `added_by_role = office`, `channel = web`, `review_reset_at = created_at`. The demo seed creates no one-off sessions today.

- **Status** is the session's (`scheduled`, `changed`, `cancelled`, `taught`), read from `sessions`.
- **Editable** while `now() < session start` in the school timezone, the session is not locked
  (003 R7) and its register has no mark (FR-025, FR-027).
- **Needs a decision** (FR-024), computed: `added_by_role = 'teacher'` and the session's teacher has no
  teaching assignment to the group on the date, or their staff stint ended before it.

## Session type (`extra_session_types`)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| default_key | extra_session_type_default? | Set on the five defaults; `UNIQUE (school_id, default_key)` |
| label | text? | Null on an unrenamed default (label from Fluent in the reader's language); 1–40 characters otherwise |
| active | boolean | |
| position | smallint | Display order |
| created_at, updated_at | timestamptz | |

- `CHECK (default_key IS NOT NULL OR label IS NOT NULL)`.
- Constraint trigger: each school keeps between 1 and 12 active types (FR-005a).
- Seeded for every new school and backfilled for existing schools by the migration.
- Rename, add, hide and show are audited (001 audit event with before and after).

## History (`extra_session_events`)

Insert-only: `manbitna_app` holds `SELECT` and `INSERT` only.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| session_id | uuid | FK `(school_id, session_id)` to `extra_sessions` |
| kind | extra_session_event_kind | |
| actor | uuid? | Membership; null for `system` (queue, holiday cancel) |
| channel | extra_session_channel | |
| reason | text? | A copy for the history; the source is the change row (`session_changes.reason`) or `sessions.cancel_note` |
| before, after | jsonb? | Changed fields only, for `edited` |
| change_id | uuid? | The published `session_changes` row, when there is one |
| at | timestamptz | |

## Seen mark (`extra_session_seen`)

Insert-only.

| Field | Type | Rules |
|---|---|---|
| school_id, session_id, membership_id | uuid | FK to `extra_sessions` and to the membership |
| seen_at | timestamptz | |

- A member has seen a session when a row exists with `seen_at >= extra_sessions.review_reset_at`.
- Only director and administrator memberships may insert. The role is checked in Rust like every other role rule; RLS stays school-only.

## Family notice link (`extra_session_notices`)

| Field | Type | Rules |
|---|---|---|
| school_id, session_id | uuid | |
| kind | extra_session_notice_kind | |
| event_id | uuid | The `extra_session.notify` outbox row that caused it (implementation, 2026-12-20: the outbox row, not the change, since holiday, closure and cover cancels have no 039 change) |
| notice_id | uuid | FK to 005's notice |
| created_at | timestamptz | |

- `UNIQUE (school_id, session_id, kind, event_id)` makes the queue consumer idempotent (FR-040a).
- `extra_sessions`, `extra_session_seen` and `extra_session_notices` also carry an `id uuid DEFAULT app.uuid_v7()`
  (`UNIQUE (school_id, id)`), like every tenant table, so the demo copy aligns their rows.
- "Guardians who received the first notice" are read from 005's recipient snapshot of the `first` row.

## Functions

| Name | Purpose | Grant |
|---|---|---|
| `app.extra_session_check(p_group uuid, p_date date, p_start time, p_end time, p_teacher uuid, p_room uuid, p_ignore_session uuid)` | One row per finding: `kind` (teacher_busy, group_busy, room_taken, holiday, outside_window, outside_activity, pupil_overlap, outside_availability, rest_day, programme_day_off), `severity` (block, warn), and ids; plus free rooms. `STABLE`, security invoker, so RLS applies | Revoked from `PUBLIC`; `EXECUTE` to `manbitna_app`; added to `APP_CALLABLE_FUNCTIONS` |
| `app.extra_session_types_guard()` constraint trigger | 1 to 12 active types per school | Trigger only; revoked from `PUBLIC` |

Everything else is hand-written SQL in `crates/db/src/extra_sessions/`.

## State

```text
(add, published) ──▶ scheduled ──(edit: time, date, room, teacher)──▶ changed
scheduled | changed ──(teacher or office cancel, holiday, closure, cover decision)──▶ cancelled
scheduled | changed ──(004: register submitted)──▶ taught   (final)
```

Each arrow writes an `extra_session_events` row. `added`, a date, time or room edit, and `cancelled` also
enqueue `extra_session.notify` (R8).

## Relationships

```text
Session (003) 1─1 ExtraSession *─1 SessionType
ExtraSession 1─* ExtraSessionEvent
ExtraSession 1─* SeenMark *─1 Membership (director, administrator)
ExtraSession 1─* ExtraSessionNotice *─1 Notice (005)
```
