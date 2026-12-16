# Proposed logical data model

Each entity belongs to one school. Use tenant-qualified keys and foreign keys, row-level security and 001 request context exclusively. No app-readable session settings. Revoke new SQL functions from PUBLIC. Any necessary application grant must enter APP_CALLABLE_FUNCTIONS and its tests in the same migration change.

| Entity | Invariant |
|---|---|
| Conversation | Either a room with purpose and segment rules or one discussion linked to a 005 notice. Active, paused, closed or archived. Existing notices default to private-only. Private messages stay in 005. |
| Eligibility interval | School, membership, role, source and effective time range. Union continuous overlapping grants. A gap resets the room history floor. Intersection with the 005 send-time audience for notices. |
| Post and change | Stable ID, author membership, server time, ordered position and body. A discussion answer points to a root question. A quote stores a reference, rendered only if still readable. Corrections link to the original. |
| Moderation and audit | Append actor, reason, time and target. Keep reports separate from the public stream. A hide produces a removal event and suppresses quotes, pins, snippets and search results. |
| Participation | Read high-water mark and mute per membership. One active useful vote per question, one choice per poll per eligible membership. Expose aggregate results only. |
| Write receipt | Unique by school, membership and client UUID. Bind to destination, operation and payload digest. Save resulting ID only. |
| Delivery work | Committed event ID, channel, retry state and bounded continuation cursor. Derive eligible targets at dispatch. No message content in queue payloads. |

## Ordering and recovery

Allocate per-conversation change positions under the conversation row lock within the committing transaction. Never advance a reader past an uncommitted lower position. Use a separate stable creation position for message order. Scope opaque cursors to school, role, membership, conversation and access generation. Invalidate on eligibility changes. Load a fresh filtered summary on sync and reconcile the active conversation using pages of up to 50 changes. Deduplicate by stable ID and apply changes in order.

Always check source relationships and grants at read and write time, including expiry without a job. Materialised intervals can narrow history but cannot independently grant access. A revoked reader loses the whole view. On rejoin, deny older messages, votes, parents, pins and quotes outside the new interval. Never treat an earlier delivery or cached socket as authority. When the last eligible moderator leaves, pause new contributions until an authorised replacement accepts. Record every transition.

No new profile fields. Author membership supports attribution and incident review. Read position supports unread counts. Vote membership prevents duplicate votes. Minimise stored identifiers, protect audit originals and follow school retention and exit procedures.
