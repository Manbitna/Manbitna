# Live updates · v1

**FR-007, FR-009–011** · Proposed transport contract. Lossy, duplicate-tolerant wake-ups. All durable operations use [HTTP](http.md).

## Connect

Use WSS on the school host at `/api/v1/m/{membershipId}/conversations/live` with subprotocol `manbitna.live.v1`. Web requires the existing session cookie and exact same-school Origin. Native uses the existing bearer header. Reject credentials in URLs. Validate host, session, role, membership, feature and school before upgrade. Reject invalid sessions with 401, inaccessible scopes with 404, excess connects with 429 and unavailable transport with 503. Enforce per-session and school connection limits.

Only the trusted Worker can forward to the binding. Strip client routing headers. Derive a school-specific object and opaque membership and session tags server-side. Accept via the hibernation API. Store minimal attachment data for expiry and routing across eviction. No messages, contact information, raw tokens, roster or cached grants. Recover socket tags after wake. A missing or malformed attachment fails closed.

## Frames and lifecycle

| Direction | JSON text | Effect |
|---|---|---|
| Server to client | `{"v":1,"type":"ready"}` | Read current authorised state, even after reconnect. |
| Server to client | `{"v":1,"type":"refresh"}` | Coalesce and synchronise inbox and active view. Carries no room ID, sender, count or message. |

No client application frames. Reject unexpected data with close code 1008. Use protocol ping/pong as needed. Limit attachment age to the earlier of session expiry and a short renewable lease. Check expiry before each wake and discard expired sockets. Reconnect for renewal. No durable per-socket timer. Close on sign-out, role switch, access invalidation or explicit shutdown. Clients clear protected views on denial. Retry transient failures with jittered exponential backoff capped at 60 seconds. Respect Retry-After. Authentication failure waits for renewed credentials.

Internal dispatch accepts only bounded lists of eligible membership tags for that object. Resolve current recipients from the committed event in the trusted school context immediately before dispatch. Filter disabled sessions and check expiry. Invalidate session tags on revocation. A generic signal already in flight can arrive after a change. It conveys no content or resource identifier and never authorises the follow-up read. Reconcile state even when no signal arrives. Never send a school-wide wake for a private event.

## Verification

Test two schools with overlapping local labels, mixed-role accounts, forged host and Origin, bad session, disabled feature, malformed attachment, lease expiry after hibernation, duplicate wakes and a dropped final wake. Inspect actual frames and logs for leaks. Verify a silent connection can hibernate and a new instance can route a subsequent event without cached state.
