# 047 School activities: data model

All tables: `school_id`, tenant RLS (`app.enable_tenant_rls`), composite school foreign keys.

## activities
| Column | Notes |
|---|---|
| id, name (1–120), place (1–120) | |
| day date, starts, ends | `ends > starts`; one day |
| description (≤ 2000), bring (≤ 280) | optional |
| consent_required bool, reply_by date | `reply_by` present iff consent; `reply_by <= day` |
| state | `draft`, `published`, `cancelled`, `discarded`; "past" is derived from `day` |
| round smallint | starts at 1 |
| cancel_reason (≤ 280) | present iff cancelled |
| created_by, created_at, published_at | |

Grants: SELECT, INSERT, UPDATE (no DELETE anywhere). Every change also appends an event.

## activity_students
`activity_id, student_id` (primary key), `added_by, added_at, removed_at, removed_by`,
`notice_id` (the invitation item of the current round, null until invited).
Groups are expanded to pupils when chosen (FR-004).

## activity_supervisors
`id, activity_id, person_id, kind` (`teacher`, `staff`, `guardian`), `added_by, added_at, removed_at,
removed_by`, `asked_at`. Unique live row per activity and person.

## activity_answers (insert only)
`id, activity_id, student_id, round, answer` (`agree`, `decline`), `note` (≤ 280), `guardian_id`
(who answered; null for an adult pupil), `recorded_by` (membership), `channel` (`app`, `web`,
`phone`, `desk`), `at`.

## activity_supervisor_replies (insert only)
`id, supervisor_id, round, accepted bool, recorded_by, at`.

## activity_events (insert only)
`id, activity_id, kind` (`created`, `updated`, `published`, `invited`, `reminded`, `rescheduled`,
`cancelled`, `student_added`, `student_removed`, `supervisor_added`, `supervisor_removed`,
`printed`, `discarded`), `actor_id, at, data jsonb` (ids and codes; old values for `updated`).

## Changes to existing tables
- `conversation_segments`: two new `segment_kind` values and a nullable `activity_id`; check updated.
- `notification_center_entries.event_kind`: add `activity_reply` (its own later migration).
- `outbox_kind`: add `activity.notify` (own migration, before the tables).

## Derived (crates/domain/src/activities.rs)
- **Current answer**: latest answer of the current round for the pupil. Two guardians: the later wins.
- **Participant**: not removed, and (no consent required, or current answer is `agree`).
- **Can answer (guardian)**: published, today in the school timezone ≤ `reply_by`, activity not started.
- **Can record (office)**: director or administrator, published, until the activity ends.
- **Supervisor read**: row live, current-round reply accepted, today ≤ `day`. Gives name, group, answer.
- **Note reader**: director, administrator, accepted teacher or staff supervisor, the guardians of
  that pupil.

## State
`draft` → `published` → `cancelled`, or `draft` → `discarded` (hidden from every list, history kept).
Nothing leaves `cancelled` or `discarded`.

## Invitation items

`activity_students.notice_id` points at the open child item of the current round. The item is closed
(005 `close_child_item`) on cancel, on a new round and on removal of the pupil. Past activities are
filtered from Home by the activity read, with no job.
