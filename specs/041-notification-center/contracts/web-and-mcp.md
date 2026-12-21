# Contracts: Web and Director MCP

## Signed-in web

Paths shown below are suffixes resolved by the existing school-role path helper. Preserve canonical school hosts and accepted legacy paths. Account links resolve the active verified membership rather than accepting a role or school from a form.

| Method and suffix | Result |
| --- | --- |
| GET `/notifications?filter=all\|unread\|needs_follow_up&cursor=…` | Server-rendered page with filters, any next-page link and current authorized unread badge. The same route can return the list fragment for htmx. |
| POST `/notifications/{alertId}/open` | Validate request origin/command and current role/source, record read and 303 to the safe current feature route. An unavailable source uses the existing safe 404. |
| POST `/notifications/read-all` | Record the authorized All snapshot for a form command; refresh or redirect to the chosen valid filter. Replaying a command cannot mark later alerts. |
| GET `/notifications/preferences` | Signed-in school-role settings for all eligible memberships. Canonical alias and existing `/inbox/preferences` share the same state and handlers. |
| POST `/notifications/preferences/{email,category}` | Separate consent writes using 005 and 037 methods, including rejection of unknown and mandatory category writes. |
| GET / POST `/inbox/preferences/push/status` | Read configuration and whether this session owns a browser registration, or clear this session's unusable web registration after the browser reports lost permission or subscription. |
| POST `/inbox/preferences/push` and `/inbox/preferences/push/{registrationId}` | Verify trusted origin, CSRF, context, current browser state and ownership of the registration. Reuse 005 validation, registration and revocation. Return only status and a scoped opaque registration reference when needed. |

Use the same origin protections, request size limits, command replay checks, translated errors and no-store handling as existing school forms. On transient write failure, expose retry using the same command key before rerendering a confirmed state. Loosely formatted or mismatched filters/cursors produce the standard validation response. Browser device status is resolved from current browser capabilities and server registration: enabled, ready to enable, blocked, installation required, unsupported, or temporarily unavailable if the environment cannot send. The signed-in school shell checks for a one-time in-app offer on entry, page restore or visibility return. Offer Enable when actionable, installation instructions on a supported iOS/iPadOS tab or recovery guidance when blocked. Each offer has Later and normal dismissal. Mark a resolved offer locally for the active membership and runtime mode. The in-app offer does not ask the browser for permission. Only a deliberate Enable action in the current capability context may start that request or register a new device.

Client-side reconciliation can pass current subscription material to the existing protected registration or status path as needed. Do not echo it in responses or put it in URLs. Status may confirm or reconcile an owned opt-in. It cannot grant consent. Revoking a registration uses its same-origin scoped ID and leaves any other role or school registration in place. The push click uses the existing `/inbox/open/{locator}` flow and checks current source authorization after sign-in. Direct system settings and registration remain device interactions.

## Home and navigation summaries

Extend the existing 012 Home summary response with optional `notificationUnreadBadge` (nonnegative integer) for the direction. Other roles omit it. The mobile Home and School destinations share the current membership's count, refreshed from center responses and the existing foreground/school-change refresh. Web shell and Home reuse the same count computation within the existing page request budget. Hide a zero badge and clear local state on context switch. This presentation field has the same source-scope and suggestion exclusions as `unreadBadge`.

## Director MCP

Reuse 026's membership-bound authentication, current read/write middleware, output problem codes, locale and audit rules. Route tools through the same list and mutation handlers from [OpenAPI](openapi.yaml).

| Proposed tool | Input | Behaviour and hints |
| --- | --- | --- |
| `notification_center_list` | Optional filter and cursor | Authorized page, no source read side effects. Read-only. |
| `notification_center_mark_read` | Center alert ID and command key | Mark one visible alert using the existing request and audit path. State-changing, idempotent and non-destructive. |
| `notification_center_mark_all_read` | Command key | Mark the authorized All snapshot, including later pages. State-changing, idempotent and non-destructive. |

Return the standard filtered page or badge. Suggestion entries expose only generic alert information under 030 and 041. No affected-row count in bulk responses. Record only safe audit references. Device-local browser registration, permission and system settings have no corresponding MCP tool. Native permission and push preferences remain in the existing 005/037 interfaces.
