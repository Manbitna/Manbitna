# Contract: server log entries

Every entry is one JSON object on one line. Keys are fixed. Values are numbers, UUIDs, enum names or route
templates. A key not in this list MUST NOT be added without changing this file and the privacy test.

## Common keys

| Key | Type | Meaning |
|---|---|---|
| `ev` | `request`, `job`, `send`, `push_skip`, `push_open`, `db_wait`, `error`, `step`, `invalid`, `biz` | entry kind |
| `lvl` | `error`, `warn`, `info`, `debug` | level; `debug` is off by default |
| `env` | `production`, `staging`, `demo`, `dev` | deployment |
| `rev` | text | deployed revision (short commit) |
| `req` | UUID | server request ID, also in `X-Request-ID` |
| `creq` | UUID | the client's `X-Client-Request-ID`, when well formed |
| `school` | UUID | from the request context only; absent when none |
| `n` | integer | how many identical entries this one stands for (collapse) |

## `ev=request`

| Key | Type | Meaning |
|---|---|---|
| `surface` | `web`, `api` | `Surface` of the path |
| `method` | text | HTTP method |
| `route` | text | matched route template, or `unmatched` when no route matched; never the raw path. Set on every response, including a timeout or database-unavailable one the Worker built itself (FR-024) |
| `status` | integer | response status |
| `ms` | integer | wall time in milliseconds |
| `db_q` | integer | statements sent to the database |
| `db_ms` | integer | wall time spent waiting on the database |
| `sub` | integer | subrequests (outbound HTTP, queue sends, Durable Object calls) |
| `outcome` | `ok`, `refused`, `invalid`, `failed`, `timed_out` | outcome class |
| `code` | text | `ProblemCode` name when the response was a problem |
| `check` | text | `domain::policy::Action` variant name of the first policy deny of the request, on a 403 or 404 that no handler explained itself (best effort: only the gating checks report it) |
| `deny` | text | `DenyReason` name when `domain::policy::can` refused |
| `fault` | text | `server_error`, `peer_closed`, `socket_read`, `socket_write`, `connection_lost` or `connect`: how a database failure showed itself, on a 5xx only (FR-025) |
| `sqlstate` | text | the five-character SQLSTATE (`0-9A-Z`) of the database's error, with `fault=server_error` only; never its message (FR-025) |

## `ev=job`

`job` (kind, for example `timetable.materialise`, `email.invitation`, `cron.outbox_sweep`), `attempt`, `ms`,
`outcome` (`done`, `retry`, `gave_up`, `failed`), `class` on failure. A failed scheduled job or attendance
projection also carries `what` (the step that failed, when it has several) and, when Postgres answered with an error,
`fault=server_error` and `sqlstate` (FR-025). `class=database` with no `sqlstate` means the connection was lost.

## `ev=send`

`channel` (`email`, `web_push`, `fcm`, `apns`, `demo`), `school` when the send has one, `outcome` (`sent`, `retry`, `refused`, `failed`), `class` (`provider_refused`, `destination_expired`, `timeout`, `transport`, `quota`, `internal`). Push sends also carry `dispatch_id` (UUID), `category`, `event` (when present), `role`, `provider_ms` and `lag_ms`. Expired push tokens (`destination_expired`) log at `warn`, not `error`.

## `ev=push_skip`

Logged when a push dispatch is skipped before or after calling the provider: `school`, `dispatch_id`, `category`, `event` (when present), `role` and `reason` (`ineligible`, `release_off`, `unsupported_destination`, `destination_expired`).

## `ev=push_open`

Logged when a push tap carrying `?d={dispatch_id}` resolves on `/api/v1/inbox/links/{locator}` or `/inbox/open/{locator}`: `req`, `school`, `dispatch_id`, `channel` (`fcm`, `apns`, `web_push`, `demo`, `unknown`), `category`, `event` (when present), `role`, `resolve_outcome` (`ok`, `not_found`, `forbidden`), `first_open` (boolean) and `time_to_open_ms` (when `sent_at` is known).

## `ev=error`

`class` (`binding_missing`, `database`, `timeout`, `transport`, `provider_refused`, `quota`, `unreadable`, `internal`), `req` when inside a request, and `what`, a fixed name of the thing concerned (`database`, `timetable_queue`, `events_queue`, `services`, `demo_guard`, a job step). Never the error's text.

## `ev=db_wait`

As in `infra/README.md` today (operation, fingerprint, elapsed), plus `req`, `school`, and `fault` and `sqlstate` as in `ev=request` (FR-025).

`pgsrc` (on `ev=request` and `ev=db_wait` for a server error): where in Postgres' own source the error was raised, `file:line:routine` (for example `md.c:1234:mdread`). It names code, never data, and is dropped unless every part is `[A-Za-z0-9_.]` (FR-025).

## `ev=step` (debug only, FR-029 to FR-032)

Always `lvl=debug`, with `req` and `step`:

- `step=access`: `check` (the policy action name), `decision` (`allow` or `deny`), `deny` (the reason, deny only) and `n` (how many times the request asked the same question, when more than once).
- `step=write`: `op` (`insert`, `update` or `delete`), `table` (a lowercase schema identifier), `stmts` (statements run) and `rows` (rows the database reported).

No identifiers, values, names or SQL. A request records at most 32 distinct `access` lines and 16 distinct `write` lines.

## `ev=biz` (feature 062)

Always `lvl=info`, emitted only on 2xx or 3xx requests (at most 32 per request), with `req`, `school` when known, and:

| Key | Type | Meaning |
|---|---|---|
| `event` | enum | closed-enum `BizEvent` name (`register_submitted`, `notice_published`, `payment_recorded`, ...) |
| `role` | text | verified actor role from the request context, when known |
| `surface` | `web`, `api`, `mcp`, `system` | where the action entered |
| `mode` | enum | optional closed-enum `BizMode` (`online`, `offline`, `qr`, `paper`, `urgent`, ...) |
| `count` | integer | number of items represented (`>= 1`) |

## `ev=invalid` (422 only, FR-040)

The one entry that holds what people typed (constitution, Observability). Always `lvl=warn`, with `req`,
`school` when known, and:

| Key | Type | Meaning |
|---|---|---|
| `person`, `membership`, `role` | UUID, UUID, enum name | the signed-in actor, when known |
| `method`, `route` | text | as in `ev=request` |
| `path` | text | the raw path; a token segment is `[redacted]` |
| `query` | object | query parameters |
| `headers` | object | request headers, without `cookie`, `authorization` and `proxy-authorization` |
| `body` | object or text | form fields, JSON, or `{bytes}` for anything else; files as name, type, size |
| `answer` | object or list | the problem document, or the `{id, message}` of each error the page showed |

A value whose name is a one-time code, token, secret, password or push key is `[redacted]`. Each string is
cut at 2,000 characters and each of `query`, `headers`, `body` and `answer` at 32 KiB.

## Never present

The rest of this section holds for every other entry. Names, email addresses, phone numbers, one-time codes, tokens, session values, message or suggestion text,
SQL text, bind values, request or response bodies, raw paths and query strings.
