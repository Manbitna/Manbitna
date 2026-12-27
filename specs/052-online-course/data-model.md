# 052 · School records and lifecycle

PostgreSQL owns the lesson. RealtimeKit owns media transport. All new school tables use forced row-level security, a school ID from 001 request or trusted job context, and composite foreign keys that include that school. No client chooses a school. Use UUIDs for record IDs and UTC instants for timestamps. Render local dates with the school's settings.

## Records

| Record | Fields and invariants |
| --- | --- |
| School voice policy | School key, enabled flag default false, policy revision. Director changes are audited. Disabling closes active rooms. |
| Voice lesson | ID, school-scoped timetable session reference and reviewed session revision (both null only on lessons created before revision 3), nullable empty since, derived group and subject reference, host person and membership, teaching or cover reference, audience mode, roster revision, state, sequence, created time, first live time, deadline, close reason and time. Unique open lesson per school and group and separately per school and host person, including preparation and closing. |
| Invitation | Lesson and pupil key, selection time. Insert the exact confirmed set once. Removal or loss of eligibility adds a permanent exclusion event. Keep the original set for audit. |
| Recipient | Lesson, pupil, membership and role key. Snapshot active student and verified guardian paths at start. Current access intersects this snapshot. Revoked paths cannot return during this lesson. One delivery intent per recipient and channel, with ordinary per-device fan-out. |
| Participation | Lesson, seat (host or invited pupil), generation, acting membership, role, bound sign-in session reference, state, random provider alias, provider participant and peer references, connection times, hand sequence and current grant revision, view state (`visible` or `away`), view sequence (positive, strictly increasing per generation), last visible renewal, nullable away since (null while visible; the warning and expiry times are derived from it). One current generation per seat. One outstanding hand per pupil and one pupil floor holder per lesson. Never store bearer tokens. |
| Provider meeting | Lesson, generation, opaque provider meeting and session references, state and last confirmed transition. |
| Lesson event | Lesson and sequence key, event type, actor or named system cause, affected seat or path, timestamp, reason code, operation ID and request fingerprint. Append only. Uniqueness by actor, scope and operation ID prevents double starts and repeated actions. Compare fingerprints on replay. |
| Effects | Reuse the transactional outbox with lesson, generation, operation, status, next retry and unique effect key. Claim under a short lock. Persist webhook receipt IDs plus a semantic key for meeting, session, peer, event and occurrence time. No raw payloads. |

Require a composite school and session reference for new broadcasts. Preserve historical group-only rows without inventing an occurrence. Enforce at most one open broadcast per school and session alongside the group and host constraints. Index active lessons by session, group and host, current invitations by pupil, recipients by membership and role, queued hands by lesson and sequence, and due effects by due time. Reuse 001's actor and child relationships. A payer ID, shared surname or device grants nothing. Limit teacher reads to the active group and host. Family projections contain only the selected child and public lesson facts.

## Transitions and failure handling

1. **Prepare.** In one transaction lock and recheck the published session, policy, teacher of record, cover window, selected IDs and roster revision. Reject cancellation, rescheduling and stale session revisions. Reject an empty selection or stale review. Snapshot invitations and recipient paths and write the creation intent. The caller cannot supply a duration, preset, provider ID or actual host.
2. **Connect host.** Provision outside the transaction. Recheck the generation and host before returning a credential. Only confirmed host presence moves preparing to live, keeps the absolute session deadline shortened by any earlier cover expiry and writes start intents once. Abandon unsuccessful preparations after 60 seconds. A late join cannot resurrect them.
3. **Join.** Lock the seat. A second app device receives a conflict with the current generation. Count in-flight provisioning and removal as occupied. The pupil and guardians share the same seat. A provider-reported second peer for the current generation invalidates it and queues participant removal. Do not issue the next credential until removal is confirmed. Explicit takeover must name that generation. Revoke and confirm the old participant's removal before admitting the replacement. Reject stale generations. A disconnect clears any floor grant. A retry creates a new muted generation after access checks.
4. **Speak.** Serialize grants under the lesson lock. End the old turn and confirm the old speaker can no longer publish before offering another. Only the selected pupil's own acceptance permits speaker admission. Lowering a hand, ending a turn, removal, disconnect and closure clear pending grants. A removed pupil remains excluded. Local mute is immediate.
5. **Reconnect.** Check the returning host or pupil’s current authority. Give the returning participant a fresh admission with their microphone muted. Keep the original deadline. Reconnect never writes a start intent. Fence each attempt by school, membership, acting account, seat, broadcast and prior generation. A late result for an obsolete attempt triggers cleanup only.
6. **Close.** Session cancellation or rescheduling, end confirmation, deadline, policy disablement or expired authority makes the lesson inaccessible immediately. Stop pending sends. Mark closing until all provider generations are confirmed inactive. Retry cleanup idempotently. Closed is terminal for this broadcast. Audit the cause and preserve the original history.
7. **Restart.** Lock the same session and reject starts outside its scheduled interval. Include the most recent broadcast identity and state in the review revision. A fresh confirmation and operation ID may create a new broadcast once the previous one is closed. Replay an old operation against its original result only. While closing, report a retryable conflict. The open-room constraint excludes historical rows. Recheck current recipients and bind alerts to the new broadcast ID. Never reuse provider meetings, seat generations, hand queues, turns, grants or admissions across broadcasts.

Each transition compares the expected version under lock. Never hold a database transaction across a network request. On ambiguous provider creation, reconcile by opaque correlation before retrying. Quarantine unconfirmed resources and deny new admission. A stale completion can only trigger cleanup.

## Presence and cleanup state

Keep the current admission’s view state, monotonic view sequence, last visible renewal, nullable away-since instant and nullable warning and expiry times. Visible state has no away timestamp. First departure sets away since from server time. Duplicate departures retain it. Returning before expiry clears it. A visible seat that reports nothing for three minutes is treated as a dead client. Preserve pending absence across same-seat recovery. The broadcast separately holds a nullable empty-since instant. Discard transient fields after cleanup. Keep no activity feed, raw device telemetry or audio evidence.

Serialize visibility updates, expiry, explicit leave and takeover. Scope each stale-client or expiry job to school, broadcast, seat, generation and expected view sequence or expiry. Recheck deadlines under lock and reject late renewals. Never let an old device cancel a successor’s deadline. Reconcile missing heartbeat and provider state separately from confirmed absence. Invalidate admission before external cleanup. Retry removal outside transactions. Empty-room jobs compare the original empty-since instant and verify no current confirmed participants. Record seat expiry and broadcast closure as distinct attributed system events under FR-016. Never extend the session or cover deadline.

## Demo start limit

For a demo start, lock the copy's voice policy row before checking previous starts. Resolve authorised idempotent retries and returns to an open lesson first. Count distinct committed simulator creations in the preceding 600 seconds using the server clock. Ignore seeded lessons and events exactly 600 seconds old. At three, reject a new creation before writing a lesson, invitation or delivery intent. Retry becomes possible when the oldest counted creation expires. Keep the check and insert in the same transaction. A rollback costs no slot. No real usage reservation or provider operation runs in demo mode.

## Environment enablement

The owner manages spending. The environment and school must enable live calls before admission.
The demo mode uses its copy-wide throttle and has no provider credentials.

## Privacy and retention

Store seat and actor separately to explain who admitted a child on a shared device. Persist permission decisions and reasons for audit. Delete transient hands, device bindings and provider correlation once revocation, retries and metering settle. Retain the minimum access history under the school-approved retention policy. No real launch until retention periods are agreed. Never persist audio, loudness, credentials or profile information. Keep 004 registers and payroll untouched.
