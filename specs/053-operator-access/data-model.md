# Data Model: Operator Access

## New: `operator_accesses`

| Field | Type | Rules |
|---|---|---|
| `id` | uuid | UUIDv7 |
| `school_id` | uuid | school not closed |
| `operator_account_id` | uuid | active platform operator |
| `level` | `read` or `act` | fixed for the life of the access |
| `reason` | text | at least the minimum reason length used elsewhere; shown to the school |
| `opened_at` | timestamptz | `now()` |
| `ended_at` | timestamptz, null | null means open; no maximum |
| `ended_by_membership_id` | uuid, null | set when the school ends it |
| `ended_by_account_id` | uuid, null | set when the operator ends it |

One open access per school and operator. Tenant row security; `manbitna_app` can read, and writes
only through functions.

**States**: open, then ended. Never reopened; a new one is a new row with new notices.

## New: `operator_entry_tickets`

Token hash, `access_id`, `membership_id`, `expires_at` (60 seconds), `used_at`. Owner-only.

## New: `operator_access_notices`

`access_id`, recipient membership, `kind` (`opened`, `ended`, `address_changed`,
`permissions_changed`), `attempts`, `processed_at`. One `opened` and one `ended` row per recipient and
access; a row per change for the other two kinds.

## Changed

| Table or type | Change |
|---|---|
| `auth_sessions` | `operator_access_id`, null. When set, `scoped_membership_id` is required (widens the existing check, which allows it only for MCP). |
| `app.request_context` | `operator_access_id`, `operator_account_id`, null |
| `audit_events` | `operator_access_id`, null; filled by trigger |
| `role` enum | `support` |
| `memberships` | an active `support` membership has no account |
| `support_grants` | open rows revoked; no more inserts or updates |

## Rules

- A bound session opens exactly its membership, which belongs to the access's school and is
  `active` or `invited`.
- Impersonation changes nothing about the member's account or sessions.
- `support` memberships never count: people directory, search, audiences, totals, "last director",
  "last manager". Their person is created archived, so directories, pickers and search leave it
  out while its name still resolves on what it wrote; the grant list and the manager checks filter
  the role.
- An operator's account never gets a membership, permission or sign-in address in a school.
