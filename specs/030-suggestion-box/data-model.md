# Data model: School suggestion box

All tables: `school_id`, tenant row-level security, no DELETE grant.

## `suggestions`

| Column | Type | Rules |
|---|---|---|
| `id` | uuid | UUIDv7 from the caller's form |
| `author_person_id` | uuid | the request's person |
| `author_role` | member_role | the request's role |
| `body` | text | 1 to 1000 characters, trimmed; never updated |
| `sent_at` | timestamptz | default now |
| `state` | text | `received`, `review`, `adopted`, `deferred` |
| `version` | integer | 1 at send, +1 per event |
| `seen_version` | integer | the author's read mark |
| `decided_version` | integer, null | version of the latest decision |
| `activity_at` | timestamptz | sent, or latest event |

Unseen: `decided_version > seen_version`.

## `suggestion_events`

| Column | Type | Rules |
|---|---|---|
| `suggestion_id` | uuid | composite FK |
| `version` | integer | unique per suggestion |
| `state` | text | `review`, `adopted`, `deferred` |
| `explanation` | text, null | required for a decision, 1 to 1000 |
| `correction_reason` | text, null | required when the suggestion already had a decision, 1 to 1000 |
| `actor_membership_id` | uuid | director |
| `at` | timestamptz | default now |

Append-only (SELECT and INSERT).

## `suggestion_participation`

One row per school: `staff_enabled`, `guardians_enabled` (both false by default; no row means false).
History is `audit_events` `suggestion.participation_changed` with actor, time, reason and the two
values.

## Transitions

`received → review → adopted | deferred`; `received → adopted | deferred`;
`adopted | deferred → adopted | deferred` (correction, with a reason). Nothing else.

## Row-level security

Tenant isolation on all three tables. `suggestions` also restricts reads to the director or to rows
whose author is the request's person and role; `suggestion_events` follows it. Everything else (who
may send, decide or set participation) is checked in Rust.
