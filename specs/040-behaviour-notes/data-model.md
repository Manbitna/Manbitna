# Data model: Student behaviour notes (040)

One migration, `migrations/NNNN_behaviour_notes.sql` (next free number at merge; 0084 today). Every table
has `school_id`, `app.enable_tenant_rls`, composite foreign keys on `(school_id, id)`, and grants
SELECT and INSERT only to `manbitna_app` (no UPDATE, no DELETE). New SQL functions are revoked from
`PUBLIC`; the ones the app calls get `EXECUTE` for `manbitna_app` and go in `APP_CALLABLE_FUNCTIONS`
(`tests/access/src/lib.rs`). All six tables go in `TENANT_TABLES` and `PRIVATE_TABLES`.

## Enums

- `behaviour_kind`: `praise`, `concern`, `incident` (FR-005).
- `behaviour_audience`: `direction`, `guardians`, `both` (FR-010).
- `behaviour_event_kind`: `direction_acknowledged`, `forwarded`, `called`, `follow_up_set`,
  `follow_up_done` (FR-045), `follow_up_cleared`, `withdrawn` (FR-020 to FR-023, FR-029).

## `behaviour_notes`

| Column | Type | Rules |
|---|---|---|
| `id` | uuid | server UUIDv7 |
| `client_note_id` | uuid | from the device; unique per `(school_id, author_membership_id)`; a repeat returns the stored row (FR-003) |
| `student_id` | uuid | one pupil per row (FR-009) |
| `author_membership_id` | uuid | teacher or director at send |
| `author_role` | member_role | `teacher` or `director` |
| `group_id` | uuid, null | the group the note was written from |
| `session_ref` | uuid, null | the register (lesson) it was written from, for the row counter (FR-002) |
| `audience` | behaviour_audience | chosen every time, no default (FR-010) |
| `batch_id` | uuid, null | notes written together; internal only, never returned to guardians (FR-033) |
| `sent_at` | timestamptz | default now |

## `behaviour_note_versions`

| Column | Type | Rules |
|---|---|---|
| `note_id` | uuid | FK |
| `version` | smallint | 1 at send, +1 per correction; unique per note |
| `kind` | behaviour_kind | |
| `motives` | text[] | at least one preset key of this kind; no maximum; keys checked in Rust (FR-006) |
| `body` | text, null | trimmed, 1 to 280 characters; required when `motives` contains `<kind>.other` (FR-006, FR-008) |
| `reason` | text, null | required from version 2, 1 to 280 characters (FR-027) |
| `actor_membership_id` | uuid | |
| `at` | timestamptz | default now |

Correction allowed for the author only while no acknowledgement exists (005 receipt, or a
`direction_acknowledged` event for a direction-only note) and no `forwarded` or `withdrawn` event exists
(FR-027). The pupil and audience never change.

## `behaviour_note_events`

| Column | Type | Rules |
|---|---|---|
| `note_id` | uuid | FK |
| `kind` | behaviour_event_kind | |
| `actor_membership_id` | uuid | |
| `at` | timestamptz | default now |
| `reason` | text, null | required for `withdrawn` (1 to 280) |
| `direction_word` | text, null | optional for `forwarded` (1 to 280), shown signed, never merged into the author's text (FR-021) |
| `ack_requested` | boolean, null | for `forwarded` |
| `follow_up_on` | date, null | for `follow_up_set` |
| `contact_attempt_id` | uuid, null | for `called`, the 004 contact row (FR-022) |

`withdrawn` is final; later events are refused. Exports are recorded only in `audit_events` (below). Forward recipients are the 005 item's
recipient snapshot (005 FR-030), not copied here.

## `behaviour_note_items`

`note_id`, `item_id` (the 005 child-specific item), `at`. One row per note, inserted when guardians are
first included (by the delivery job after a send, or by a forward); unique on `note_id` and on `item_id`.
Insert-only, so the link never needs an UPDATE.

## `behaviour_note_reads`

`note_id`, `membership_id`, `at`. Insert on open by a director or the author. Director unread = no read row
for that director. Author unread on «ملاحظاتي» = an event, 005 receipt or message newer than her latest
read. The first director read is shown to the author as «اطّلعت المديرة» only when acknowledged
(`direction_acknowledged`), not on read.

## `behaviour_note_staff_messages`

`id`, `note_id`, `sender_membership_id`, `body` (1 to 1000, trimmed), `at`. Participants: the author and
current directors (FR-017, FR-020).

## Derived state (views or SQL functions)

- **Current version**: max `version`.
- **Status for the family**: from the 005 item (opened, acknowledged, correction pending) plus
  `withdrawn`.
- **Card «حادثة للإدارة»** (FR-044): latest kind `incident`, audience includes direction, no
  `direction_acknowledged`, not withdrawn.
- **Card «متابعة مستحقة»**: latest `follow_up_set` with `follow_up_on <= school_today()` and no later
  `follow_up_done`, `follow_up_cleared` or `withdrawn`.
- **Term counts** (FR-025): count of non-withdrawn notes by latest kind within the school's term dates.

## Row-level security

- Tenant isolation on all six tables.
- `behaviour_notes` (and the child tables through it): readable by a current Director of the school, or by
  the author while `app.teaches_or_covers(student_id)` (current teaching or cover assignment) holds.
- Guardians never read these tables directly. `app.behaviour_note_for_item(item_id)` (SECURITY DEFINER,
  `EXECUTE` to `manbitna_app`) returns the family copy only when 005's access check for that item passes;
  it returns kind, worded-motive keys (not `*.other`), body, author name, date, versions and the withdrawn
  line, never `batch_id`, other pupils or recipients.

## Audit (001)

`audit_events` rows for every state-changing event: `behaviour_note.sent`, `.corrected`, `.withdrawn`,
`.forwarded`, `.direction_acknowledged`, `.called`, `.follow_up_set`, `.follow_up_done`, `.follow_up_cleared`, with actor, time,
note id and pupil id; `behaviour_note.exported` with
actor, time and the list of note ids (FR-031a). No text, motives or reason (FR-030). Reads and opens are not audit events: staff reads are
`behaviour_note_reads`, guardian opens and acknowledgements are 005 receipts, and replies are thread
messages; all of them show in the note's history.
