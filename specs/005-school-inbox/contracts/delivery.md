# Queue and outbound contracts: 005 School Inbox

## Existing Events queue

Use the 004 `EVENTS_QUEUE`, existing dead-letter queue and cron dispatcher. The deployment
configuration consumes this queue explicitly by name, before decoding. Accept the original
004 payload, even during a rolling deploy. Enable its consumer and the 005 producer together
with the working legacy projector. Until that release the 004 producer and its durable
outbox remain in service. Validate all envelopes and require one school.

| Work | JSON envelope | Unit of work |
|---|---|---|
| 004 projection | `{"school_id":"uuid","outbox_ids":["uuid"]}` | Up to 25 input IDs. Resolve one event at a time in the entered school. If the measured invocation budget would be exceeded, persist/enqueue the remaining IDs before acknowledgement, or leave them recoverable by the outbox sweep. |
| 005 fan-out | `{"kind":"fanout","school_id":"uuid","intent_id":"uuid"}` | Claim one intent and advance one bounded keyset page. Commit the dispatches and next cursor together. |
| 005 dispatch | `{"kind":"dispatch","school_id":"uuid","dispatch_ids":["uuid"]}` | Claim up to 10 dispatches in one school. Recheck live eligibility per attempt. |

Resolve all IDs only within the envelope's entered school.
Use at most one queue message per consumer invocation at rollout. Start with fan-out pages of
25 recipients and a maximum of 10 provider requests per invocation. A fan-out page stores
additional target paging state if needed so one recipient with many devices cannot exceed the
unit-of-work bounds. Reduce caps if cold-path or retry measurements require it. A queue
message does not contain names, addresses, tokens, message text, consent flags, or other
personal data. Independent jobs recover abandoned leases and unqueued work. Queue completion
means durable work was committed or safely left recoverable. A quick publisher response does
not report that external delivery has completed.

## Feature 004 projection

| Event | Audience recomputed in the event's school at delivery |
|---|---|
| `absence.reported` | 004's `db::absences::report_audience` resolver: coordinator (administrators if no coordinator) and directors. |
| `absence.confirmed` | The subject teacher with a current school role. |
| `absence.withdrawn` | The subject teacher and affected substitutes with current qualifying reach. |
| `cover.decided` | Affected substitute under 004's decision and assignment rule. A removed substitute receives only the removal outcome if their school membership still permits it. Family notices require a separately authorized publication. |
| `register.reminder` | The current teacher of record. |
| `attendance.visible` | Current verified guardian links for the student and flagged `receives_attendance`. Source must still be a released effective mark or its correction. No attendance reasons or other children exposed. |

Create one record per source event and one delivery per eligible role/person. Persist recipient
paths and the alert intent before setting 004 `processed_at`. Missing/inaccessible source or no
eligible recipients can complete without a delivery. For pending events already present on
first deploy, record the cutover timestamp and recover eligible recent exhausted events under
their own school. Preserve older events without dispatching a pre-cutover backlog of stale
alerts. After cutover, a delayed event can still project to the inbox while it remains
relevant and authorized, but its outbound alert deadline is capped at 23 hours from the
event's creation. On read, a released change can be rendered as the current released mark with a
correction indicator, or as unavailable when the source or relationship no longer qualifies.

## Transport ports and retry rules

| Port | Product | Demo |
|---|---|---|
| Push | FCM HTTP v1, APNs (see below) or encrypted Web Push for an active explicitly opted-in device. Generic localized prompt, school name, opaque link and stable notification identity only. | Demo push adapter appends one `inbox_push` mailbox row per logical dispatch with a fictional recipient label and no registration credentials. |
| Notice email | Uses active role's opt-in and verified account address when no active push target exists. Reuses `ResendMailer` and atomically shares capacity with invitations while preserving sign-in codes' reserve. Generic subject and body with school and opaque link. | School-aware demo email adapter appends one `inbox_email` mailbox row with fictional address. No Resend API, email queue binding, provider credentials or real sender constructors. |

### APNs

Added by feature 017 (iOS app). The same dispatch, lease, backoff and 23-hour rules apply.

| Item | Value |
|---|---|
| Endpoint | `POST https://{INBOX_APNS_HOST}/3/device/{token}`; host `api.sandbox.push.apple.com` (staging) or `api.push.apple.com` (production) |
| Auth | `authorization: bearer <ES256 JWT {iss: TEAM_ID, iat}>`, header `kid: KEY_ID`; cached at most 50 minutes |
| Headers | `apns-topic: INBOX_APNS_TOPIC`, `apns-push-type: alert`, `apns-priority: 10`, `apns-expiration: now + ttl_seconds`, `apns-collapse-id: dispatch_id` |
| Body | `{"aps":{"alert":{"title":<school name>,"body":<generic prompt>},"sound":"default"},"path":<opaque link path>}` |
| Success | `200` |
| Expired destination | `410`, or `400` with reason `BadDeviceToken` or `DeviceTokenNotForTopic`: the registration is revoked |
| Provider token | `403` with `ExpiredProviderToken` or `InvalidProviderToken`: drop the cached JWT, sign a new one and retry once in the same attempt |
| Retry | `429`, `5xx` and network errors use the existing retry with lease and backoff, dropped after `ttl_seconds` |
| Other `4xx` | Permanent failure recorded on the dispatch, not retried |

The body never contains a name, pupil, amount or message text. When `INBOX_APNS_TEAM_ID`,
`INBOX_APNS_KEY_ID`, `INBOX_APNS_PRIVATE_KEY`, `INBOX_APNS_TOPIC` or `INBOX_APNS_HOST` is
missing, APNs dispatches fail as "not configured", like FCM. A demo server registers and sends
only `demo` destinations.

Select channels when expanding eligibility and recheck preferences, memberships, live paths,
archive state and reminder acknowledgement again before sending. If push becomes unavailable
before a claimed send, recompute the recipient's fallback eligibility once through the same
unique email dispatch key. An already authorized send in flight may finish while a preference
or relationship changes; its opaque destination always rechecks access. Notification payloads
contain no school member details. Suppress further sends for stale receipts and permanently
invalid destinations. Strip provider response details from logs and avoid logging destination
credentials. For timeouts, 429 and 5xx retry with bounded backoff and provider retry hints.
Stop retries within a 23-hour alert window, measured from intent creation. Provider acceptance
is tracked separately from user actions. Real push deduplicates presentation where possible
with stable notification IDs/tags; the provider call may have succeeded before an accept
receipt was persisted. Mail provider and demo mailbox use the stable dispatch ID as key.
Demo writes return the existing success on a repeat key in the same scope.

Provider calls occur only after a short-lived claim and authorization check. Commit before the
external call, then finalize only the matching lease in a new transaction. Demo writes enter
the target school through `app.begin_job`, verify demo-copy status in the mailbox function,
and apply the school-scoped unique dispatch key. Durable retry and sweep status use counts only.
