# Data model: Observability

No database change, no migration. The entities are log and report shapes.

## Request summary entry (`ev=request`)

One per HTTP request, written by the Worker's `fetch` after the response is known. Keys and meanings:
[contracts/log-fields.md](contracts/log-fields.md).

## Job entry (`ev=job`)

One per queue message handled and per scheduled job run. Keys: `job`, `school` (when the message has one),
`attempt`, `ms`, `outcome`, `class` (on failure).

## Send entry (`ev=send`)

One per outbound email or push. Keys: `channel` (`email`, `web_push`, `fcm`, `apns`), `school`, `outcome`,
`class`. Never the address, token, subject or body.

## Database wait entry (`ev=db_wait`)

Exists today (001 FR-026a). Gains the same `req` and `school` keys; unchanged otherwise.

## App report (Sentry event)

Allowed content: exception class and stack, release `com.manbitna.app@<version>+<build>`, platform, OS
version, device model, app state, our breadcrumbs, tags `school` and `role`, the server `request_id` and the
`client_request_id` of a failed call, route template and status of API calls.
Removed on the phone before sending: exception and log message text, request data, user block, screenshots,
view hierarchy, URLs, form values.

## Scrubber lists

- Breadcrumb categories kept: `screen`, `action`, `api`.
- Tag keys kept: `school`, `role`, `request_id`, `client_request_id`.
- Everything else is dropped by default, so a new field must be added on purpose.

## Retention

Workers Logs: seven days (Cloudflare, free). Sentry Developer plan: its own short retention. Nothing is
copied elsewhere.
