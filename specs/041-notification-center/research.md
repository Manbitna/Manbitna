# Research: Notification Center and Web Push

## R1 · Project recipient events before delivery

**Decision** — Write an insert-only center projection from source transitions, using the existing audience resolvers. Keep read state in a separate per-membership receipt. Persist projection rows in the source transaction, or in the existing recoverable attendance outbox projector for attendance and cover. Do not populate from historical alerts.

**Rationale** — Staff alert carriers already exist for presence, behaviour and extra sessions (0092, `db::staff_alerts`). They capture recipients independently of delivery, but have generated IDs and no general immutable occurrence key. The cover outbox already carries source changes. The 0084 suggestion trigger captures immutable submission IDs before push grouping. The projection can use these boundaries without making delivery, category consent, batching, or registration a prerequisite. Store pointers and event codes only. Use immutable source occurrence IDs and one unique school/recipient/kind/occurrence key.

**Alternatives considered** — Union delivery attempts (loses opted-out users and duplicates users with multiple devices); merge all live source lists on every request (loses occurrence identity and creates work on every page); replace 005/037 outboxes (duplicates working infrastructure and changes unrelated clients).

## R2 · Source contracts determine access and pending work

**Decision** — Reuse source authorization and workflow predicates in set-based, current-membership batch reads. Inventory tests must cover each transition and actor. Presence uses `presence_request_events` and current owner/backup, notes use 040 director scope, extra sessions use immutable create/change/cancel occurrences. Suggestions use individual submission IDs and current review state, keeping 037's delivery coalescing for push. Cover needs explicit checks for amendments and affected teachers.

**Rationale** — `crates/db/src/absences.rs` currently represents an amendment through withdrawal and confirmation. `crates/db/src/inbox/attendance.rs` resolves old/new substitutes for cover changes. Verify and fill the already-specified 004/037 audience gaps without changing existing notices. `crates/db/src/inbox/staff_dispatch.rs` checks membership and delivery policy, but recipient-stamped rows alone do not prove current source access. A withdrawn or reassigned event needs event-specific relevance rules. Valid cancellation alerts must still open authorized cancellation history.

**Alternatives considered** — Treat the saved recipient as a permanent grant; duplicate source workflow state in a center-owned task table; mark all based on the rows loaded in the UI. Each diverges from a requirement of 041.

## R3 · Typed destinations and consistent reads

**Decision** — Use parameterized predicates for the selected membership and event types in a shared database query. Apply them before paging, counting, opening or marking. Return translated, bounded summaries plus typed references that clients resolve via existing routes. Web consumes server-resolved redirects. Reuse 005's opaque push resolver and validate its target with the same source policies when opening.

**Rationale** — Avoid per-row database or network calls and preserve one source of truth independent of client. Sort by event time and deterministic ID, with a scope- and filter-checked keyset cursor. Bulk marking uses the authorized All set in a single transaction snapshot and unique receipt inserts. This handles concurrent marking and excludes newly visible events after the snapshot. Include suggestions in the center but omit them from shared badges and projected text or counts.

**Alternatives considered** — Timestamp watermark for marking all (would mark hidden or late-projected entries); client-computed authorization or pending state; raw destination URLs from sources or clients.

## R4 · Browser activation and lifecycle

**Decision** — Extend the existing 005 web preferences, `inbox-push.js`, root service worker and Web Push adapter. Add an Account entry for every eligible web role and a center Settings entry for the direction. Preserve the existing preferences route as an alias. Gate the enable UI on a configured environment and capabilities. After the founder's amendment, offer setup on the first eligible signed-in shell activation, including page restore or visibility return in an existing session. Keep offer state separate from permission and registration, scoped per membership and browser versus standalone mode. A status check may refresh an active, previously opted-in registration with permission; only a user action starts a new subscription or asks permission.

**Rationale** — Browsers can receive push when the site is closed. Home Screen web apps on iOS/iPadOS require a direct user gesture for the permission request. The current JS recognizes legacy `/s/` registrations; migrate them only through an authorized, explicit path or reuse them without creating a duplicate root subscription. Compare the configured service worker registration and current browser subscription with the current membership/session's Web Push record. Existing server records expire after 30 days and existing delivery predicates recheck live sessions. Reconcile browser state on preferences entry and return to it. Do not unsubscribe a shared browser subscription when removing one role's server registration. [Push API](https://developer.mozilla.org/en-US/docs/Web/API/Push_API) · [WebKit Home Screen push](https://webkit.org/blog/13878/)

**Alternatives considered** — New provider or client SDK; automatically invoke the browser permission dialog on page load; server-only device status; user-agent-only support detection. Reuse the adapter and enable via feature detection, with iOS guidance from platform and standalone context.

## R5 · Release and measurements

**Decision** — Use the existing environment-scoped Web Push deployment inputs and queue ownership documented in [infra](../../infra/README.md). Check that all three Web Push settings are present consistently for the sender and rendered enable control. Verify 005/037 provider outcomes and retries with the existing adapter. Use isolated demo mailbox and fictional staging school for validation. No new service, managed resource or external delivery dependency is planned.

**Rationale** — The public-key extension and optional sender are currently configured separately. An enable button does not establish a working deployment. Preserve Workers Free ceilings of 10 ms CPU and 50 subrequests, and measure queue and database usage with bidirectional membership and school-role examples. [Cloudflare Workers limits](https://developers.cloudflare.com/workers/platform/limits/)

**Alternatives considered** — Enable everywhere as soon as the UI ships or use real school data to test delivery. The release gate requires successful physical-device, scope, copy and performance checks.
