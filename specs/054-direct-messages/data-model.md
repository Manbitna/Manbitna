# Data model: 054

One migration (next free number).

## `conversations` (changed)

| Column | Change |
|---|---|
| `kind` | adds `direct` |
| `direct_low`, `direct_high` | new, `uuid`, membership ids, FK `(school_id, id)` to `memberships` |
| `name` | nullable; null exactly when `direct` (the other person's name is read by join) |
| `moderator_membership_id` | nullable; null exactly when `direct` |

Checks: for `direct`, both ids set with `direct_low <> direct_high` and no notice; for other kinds, both null.
Unique on the unordered pair, `least` and `greatest` of the two ids: a demo copy remaps ids, so their order is not kept.

State stays `active`. "Read-only" is computed at send time, never stored.

## `conversation_reviews` (new, append-only)

`id`, `school_id`, `conversation_id`, `actor_membership_id`, `reason` (1 to 500), `up_to_post_pos`, `recorded_at`.
Tenant RLS; `GRANT SELECT, INSERT` only.

## Reused unchanged

`conversation_posts` (only `message`, with optional quote), `conversation_participation` (read position, mute),
`conversation_reports`, `conversation_changes`, `conversation_delivery_outbox`, `conversation_write_receipts`.
`conversation_segments` and `conversation_member_windows` get no rows for `direct`.

## Rules

| | |
|---|---|
| Start | office to any staff or guardian; teacher to any staff, or to a guardian of a pupil they teach or cover today |
| Read | one of the two, membership live; a guardian also needs a current verified link |
| Send | read, and `may_message` holds in one direction |
| Listed | at least one post, or the reader is opening it |
| Never | students; oneself (same person) |
