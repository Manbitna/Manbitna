# 052 · School records and lifecycle

PostgreSQL owns the lesson. RealtimeKit owns media transport. All new school tables use forced row-level security, a school ID from 001 request or trusted job context, and composite foreign keys that include that school. No client chooses a school. Use UUIDs for record IDs and UTC instants for timestamps. Render local dates with the school's settings.

## Records

| Record | Fields and invariants |
| --- | --- |
| School voice policy | School key, enabled flag default false, duration 30 minutes, policy revision. Director changes are audited. Disabling closes active rooms. |
| Voice lesson | ID, group, subject reference, host person and membership, teaching or cover reference, audience mode, roster revision, state, sequence, created time, first live time, deadline, grace deadline, close reason and time. Unique open lesson per school and group and separately per school and host person, including preparation and closing. |
| Invitation | Lesson and pupil key, selection time. Insert the exact confirmed set once. Removal or loss of eligibility adds a permanent exclusion event. Keep the original set for audit. |
| Recipient | Lesson, pupil, membership and role key. Snapshot active student and verified guardian paths at start. Current access intersects this snapshot. Revoked paths cannot return during this lesson. One delivery intent per recipient and channel, with ordinary per-device fan-out. |
| Participation | Lesson, seat (host or invited pupil), generation, acting membership, role, bound sign-in session reference, state, random provider alias, provider participant and peer references, connection times, hand sequence and current grant revision. One current generation per seat. One outstanding hand per pupil and one pupil floor holder per lesson. Never store bearer tokens. |
| Provider meeting | Lesson, generation, opaque provider meeting and session references, state and last confirmed transition. A replacement after supervision loss gets a new meeting. |
| Lesson event | Lesson and sequence key, event type, actor or named system cause, affected seat or path, timestamp, reason code, operation ID and request fingerprint. Append only. Uniqueness by actor, scope and operation ID prevents double starts and repeated actions. Compare fingerprints on replay. |
| Effects | Reuse the transactional outbox with lesson, generation, operation, status, next retry and unique effect key. Claim under a short lock. Persist webhook receipt IDs plus a semantic key for meeting, session, peer, event and occurrence time. No raw payloads. |
| Allowance | Per-school, per-provider-billing-period allocation in integer seconds, held and consumed seconds, reservation per lesson. Static allocations across environments plus explicit non-school headroom must fit the account allowance. Validate allocations in CI without querying any school's usage. |

Index active lessons by group and host, current invitations by pupil, recipients by membership and role, queued hands by lesson and sequence, and due effects by due time. Reuse 001's actor and child relationships. A payer ID, shared surname or device grants nothing. Limit teacher reads to the active group and host. Family projections contain only the selected child and public lesson facts.

## Transitions and failure handling

1. **Prepare.** In one transaction check the policy, assignment, cover window, selected IDs and roster revision. Reject an empty selection or stale review. Lock allowance rows in period order. Reserve before provisioning. Snapshot invitations and recipient paths and write the creation intent. The caller cannot supply a duration, preset, provider ID or actual host.
2. **Connect host.** Provision outside the transaction. Recheck the generation and host before returning a credential. Only confirmed host presence moves preparing to live, fixes the 30-minute deadline and writes start intents once. Abandon unsuccessful preparations after 60 seconds. A late join cannot resurrect them.
3. **Join.** Lock the seat. A second app device receives a conflict with the current generation. Count in-flight provisioning and removal as occupied. The pupil and guardians share the same seat. A provider-reported second peer for the current generation invalidates it and queues participant removal. Do not issue the next credential until removal is confirmed. Explicit takeover must name that generation. Revoke and confirm the old participant's removal before admitting the replacement. Reject stale generations. A disconnect clears any floor grant. A retry creates a new muted generation after access checks.
4. **Speak.** Serialize grants under the lesson lock. End the old turn and confirm the old speaker can no longer publish before offering another. Only the selected pupil's own acceptance permits speaker admission. Lowering a hand, ending a turn, removal, disconnect and closure clear pending grants. A removed pupil remains excluded. Local mute is immediate.
5. **Suspend.** Host disconnect silences the media plane immediately. Invalidate all outstanding grants and admissions. Close the old meeting. Allow the same authorised host 60 seconds to establish a fresh generation within the original deadline. Returning listeners rejoin muted. Preserve the audience, deadline and sent alerts. No second start notification.
6. **Close.** End confirmation, deadline, policy disablement, expired authority or grace timeout makes the lesson inaccessible immediately. Stop pending sends. Mark closing until all provider generations are confirmed inactive. Retry cleanup idempotently and retain the allowance hold on uncertainty. Closed is terminal. Audit the cause and preserve the original history.

Each transition compares the expected version under lock. Never hold a database transaction across a network request. On ambiguous provider creation, reconcile by opaque correlation before retrying. Quarantine unconfirmed resources and deny new admission. A stale completion can only trigger cleanup.

## Demo start limit

For a demo start, lock the copy's voice policy row before checking previous starts. Resolve authorised idempotent retries and returns to an open lesson first. Count distinct committed simulator creations in the preceding 600 seconds using the server clock. Ignore seeded lessons and events exactly 600 seconds old. At three, reject a new creation before writing a lesson, invitation or delivery intent. Retry becomes possible when the oldest counted creation expires. Keep the check and insert in the same transaction. A rollback costs no slot. No real usage reservation or provider operation runs in demo mode.

## Spending boundary

Reserve the full audience plus host for the lesson, plus bounded setup, reconnect and shutdown time. Count the initial 60-second preparation and any provider billing rounding. Split reservations across provider reset boundaries, or refuse a start spanning an unknown reset. Allocate nothing by default. Check held plus consumed plus requested against the local allocation atomically. Charge confirmed usage rounded up, retain the full hold if uncertain and release unused capacity only after authoritative reconciliation. Do not rely on delayed analytics to prevent overages. Unbounded duplication or shutdown time fails the live gate.

## Privacy and retention

Store seat and actor separately to explain who admitted a child on a shared device. Persist permission decisions and reasons for audit. Delete transient hands, device bindings and provider correlation once revocation, retries and metering settle. Retain the minimum access history under the school-approved retention policy. No real launch until retention periods are agreed. Never persist audio, loudness, credentials or profile information. Keep 004 registers and payroll untouched.
