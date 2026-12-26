# Contract: web and API

## Console (manbitna.com)

| Route | Does |
|---|---|
| `GET /ops/schools/{id}` | school facts, health, open and past accesses |
| `POST /ops/schools/{id}/access/code` | sends the fresh sign-in code |
| `POST /ops/schools/{id}/access` | level, reason, code |
| `GET /ops/access/{id}` | person picker, with "enter as support" |
| `POST /ops/access/{id}/enter` | membership; returns the self-posting form with the ticket |
| `POST /ops/access/{id}/end` | ends it |

Removed: `/ops/schools/{id}/people` and its print route.

## School address

| Route | Does |
|---|---|
| `POST /support/enter` | redeems the ticket (accepts the console's origin), sets the session cookie, goes to the role home |
| `POST /support/leave` | signs the bound session out and returns to the picker |
| `GET /s/{slug}/director/admin/support` | open and past accesses, for managers |
| `POST /s/{slug}/director/admin/support/{id}/end` | ends it |

Under a bound session every page shows the support bar (school, level, since when, switch person,
end), and `/account` pages, the school switcher, push registration and assistant connections are
refused.

## JSON API (apps)

| Route | Does |
|---|---|
| `GET /api/v1/operator/accesses` | the operator's open accesses |
| `GET /api/v1/operator/accesses/{id}/members` | picker |
| `POST /api/v1/operator/accesses/{id}/sessions` | membership (none: support) and client; returns a bound bearer token |
| `POST /api/v1/operator/accesses/{id}/end` | ends it |
| `GET /api/v1/.../admin/operator-accesses` | the school's accesses, for managers |
| `POST /api/v1/.../admin/operator-accesses/{id}/end` | ends it |
| `GET /api/v1/.../support-grants` | history only |
| `POST /api/v1/.../support-grants`, revoke | `410` |

The context response gains `support: { access_id, level, opened_at, impersonating }` when bound, and the apps
show the bar from it. Refusals: `401` after an end, `403` for a change under `read`.

## Director assistant (MCP)

Removed tools: `admin_support_grants_list`, `admin_support_grant_create`,
`admin_support_grant_revoke`.
