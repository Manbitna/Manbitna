# Implementation plan · 031 school conversations

**Draft for review · 2026-12-16** · [Requirements](spec.md) · [Mobile preview](../../design/mockups/031-school-conversations/overview.png) · [Walkthrough](quickstart.md)

## Summary

Keep messages, permissions and ordering in Manbitna. Use **Cloudflare Durable Objects with hibernating WebSockets** to tell connected clients when to refresh. The same HTTP API supports the three clients when sockets are unavailable. This PR covers the design and a fictional prototype only.

```mermaid
sequenceDiagram
    participant A as Sender
    participant W as Rust Worker
    participant P as Neon PostgreSQL
    participant D as School Durable Object
    participant B as Active reader
    B->>W: Authenticated upgrade for current membership
    W->>D: Attach validated session and membership tags
    D-->>B: Ready
    B->>W: Fetch current authorised page
    A->>W: POST text with client UUID
    W->>P: Check grant, append post and outbox atomically
    P-->>W: Committed position
    W-->>A: Accepted
    W->>P: Resolve eligible targets for committed event
    W->>D: Internal refresh for bounded set of tags
    D-->>B: Generic refresh
    B->>W: Fetch changes with opaque cursor
    W->>P: Recheck access and filter history
    W-->>B: Authorised changes or access loss
```

## Technical context

- **Write path.** Reuse the Rust domain, 001 transaction context, Neon via Hyperdrive and 005 notice delivery. Authenticate and authorise each operation, including retries. Lock the relevant posting state, check current membership and moderation, then commit a post, position, deduplication key and delivery work together. A lost socket or failed push never reverses acceptance.
- **Distribution.** After commit, attempt a bounded immediate wake for small audiences. Recover failed work from the transactional outbox through the existing events queue and a scheduled sweep. Resolve current recipients in single-school batches at dispatch, suppress inaccessible posts and deduplicate devices. Apply mute to alerts only. Larger rooms fan out in chunks with backpressure. Record live and push progress separately. Never enqueue bodies, names or private excerpts.
- **Connection scope.** One object per environment and school, one socket per foreground client and active membership. Only the authenticated Worker derives object names and opaque routing tags. Target membership tags, never broadcast across the school. On revocation invalidate affected sessions, trigger an access refresh and close their sockets. A session must authenticate again to reconnect. No public object endpoint. See the [wire contract](contracts/live.md) for stale sockets and retries.
- **Recovery.** Open the socket before fetching the first page. Coalesce hints received during fetch and issue a follow-up read. Refresh on focus, reconnect and explicit request. Periodically reconcile active views with jitter and a budgeted interval to recover from a lost final hint. Suspend background sockets. Use 005 push for discreet background alerts. Preserve formal notices and acknowledgements independently.
- **Clients.** Askama and htmx with a small WebSocket island, Jetpack Compose and SwiftUI with generated HTTP clients. Each uses the same visibility labels, official-answer styling and permanently separate private composer. No shared-to-private conversion. Clear rendered content and pending state on context change or denial. Keep unsent text in memory for the active session only. Show retry on interruption. No persistent readable offline archive.
- **Rollout.** Deliver opt-in notice discussions first, then staff group chat, then moderated guardian rooms. Pilot live delivery behind an independent switch. Disable live delivery by closing sockets and using ordinary HTTP reads. Keep history and outstanding formal alerts intact. Disable shared writing independently for incident response.

## Constitution check

Design fits the single-school boundary. A cross-school preview has no operational routes, records or grants. This request establishes demand for reviewing moderated adult discussions. Require school opt-in and Arabic-speaking review before enabling. Use Fluent, bidi isolation, school digits, timezone and branding, both styles, RTL, assistive technology and phone-first parity. Preserve all original records, audit changes and keep student access limited to 005. No change to financial permissions.

Before real data, record hosting, retention, deletion, breach handling and transfer decisions required by the constitution on main. Keep fictional fixtures and demo-only delivery. Verify isolation across two differently configured schools, unrelated guardians, siblings under another payer, expired substitutes, a teacher acting as a parent, role switches and withdrawn grants. Cover URLs, counters, cursors, search, quotes, delivery, logs and socket wake after eviction.

## Project structure

- [Data model](data-model.md), [HTTP contract outline](contracts/http.md), [socket contract](contracts/live.md), [trade-offs and budget](research.md) and [tasks](tasks.md).
- Planned work in crates/domain and crates/db for policy and transactions, crates/app for web/API, crates/worker for Cloudflare bindings and handlers, android/ and ios/ for native screens, locales/ for Fluent, tools/seed/src/demo/ for fixtures and tests/access for isolation.
- Declare environment-specific settings and deployment outputs under infra/ with OpenTofu. Extend tools/deploy/render-wrangler.sh and its tests to render a CHAT_LIVE binding and an immutable tagged new_sqlite_classes migration for SchoolLive. Keep wrangler.dev.jsonc aligned. Apply through CI only. Validate class export and migrations in a disposable environment. Roll back by disabling routing while retaining the class and migration history.

## Complexity tracking

| Addition | Reason | Exit path |
|---|---|---|
| One hibernating Durable Object class | Reach open clients across Worker instances without continuous polling | Replace the live adapter or disable it. PostgreSQL retains the entire history. |
| Transactional delivery work | Recover the gap between a committed write and queue publication | Reuse existing delivery machinery wherever its guarantees match. |

No new hosted chat service or client framework. Production approval depends on the [capacity spike](research.md), access tests and review. This plan assumes no paid upgrade.
