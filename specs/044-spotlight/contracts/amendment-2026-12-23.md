# `GET /api/v1/m/{membershipId}/spotlight`, amendment 2026-12-23

Additive. A request without the new parameters answers as before.

| Parameter | Meaning |
|---|---|
| `roles=all` | Combine every active role of the account in this membership's school (FR-023). |
| `as={membershipId}` | Answer a `task` or `record` step under that role only. Not the same account and school: `404`. |

| Row field | Meaning |
|---|---|
| `membershipId` | Present when the row belongs to a role other than the path's. Switch to it before opening. |
| `roleLabel` | Translated label for that row, with the child's name for a family row. |
| `subject` | `kind:uuid` of the record a task row acts on, so the best hit can carry its actions (FR-011). |

Move these into `openapi.yaml` with the server task.
