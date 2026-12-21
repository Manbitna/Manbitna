# Data Model: Notification Center and Web Push

## Notification center entry

New tenant-scoped insert-only projection, e.g. `notification_center_entries`.

| Field | Rule |
| --- | --- |
| `id`, `school_id` | UUID alert ID with a unique same-school reference |
| `recipient_membership_id` | Composite same-school membership FK. Audience resolved when the source event is recorded. Re-check effective role and source access on reads |
| `event_kind` | Closed union from the plan's source matrix. Determines translation key, urgency policy and allowed target type |
| `occurrence_id` | Immutable ID of the source event or committed version, with documented provenance per event kind |
| `target_id` | Same-school typed source pointer. Verify through the relevant source access query. A suggestion card links to its review list and never exposes this ID |
| `occurred_at`, `created_at` | Immutable source event time and projection time. Use event time in the rolling 30-day window |

Unique constraint on `(school_id, recipient_membership_id, event_kind, occurrence_id)`. Insert idempotently in the source transaction or its existing recoverable projector. No earlier records are imported. A repeat command or queue replay leaves an existing entry and receipt intact.

Use a school/membership event-time index with ID tie-break, and target indexes where the source-specific bulk access checks need them. Source state determines visibility and follow-up. Link authorisation is still required when opening. Do not persist rendered text, source names, reasons, student details, contact records, amounts, cached grants, or a duplicate workflow state.

## Read receipt

New tenant-scoped table, e.g. `notification_center_reads`, keyed by school, membership and alert ID and joined by a composite FK that also constrains recipient. Record the first read timestamp and use conflict-safe insert. The owning current membership alone can create or read its receipts, following the same source eligibility as the feed. Keep center reads separate from notice receipt, attendance state, note acknowledgement, suggestion review, and all other source state.

- **Open** — In the same request, resolve current access and target, then persist one receipt before returning the safe locator. If resolution fails, return the existing safe unavailable response and write no receipt.
- **Mark all** — One snapshot of authorized All, including older actionable rows, across loaded and unloaded pages. Insert receipts for its unread rows with conflict handling. Independent concurrent reads produce one receipt. Entries outside that snapshot remain unread.
- **Access lost** — Retain records under applicable retention. Exclude them from delivery, reads, follow-up, badge and open responses according to the source checks. The user cannot infer hidden rows from counts or errors.
- **MCP** — Write an audit entry for actual state change with actor, time, operation and safe reference according to 026 FR-015. Audit targets may not expose suggested content, counts or submission IDs. Idempotent replay does not add a duplicate audit event.

## Browser state and shared preferences

Reuse `inbox_devices`, membership category preferences (0083), email consent (0055), and session/role active checks. A stored web registration binds the verified school origin and authenticated membership/session to a browser subscription. Use the existing origin-independent lookup for native devices and a trusted school-host invariant for web registrations. For migrated legacy URLs, check current canonical or repository-approved legacy host and the browser's current service worker registration. If a distinct origin binding is required for legacy hosts, add web-only origin metadata derived by the server, never from a caller-selected school. Existing rows without verified origin must reconcile through the current signed-in browser before refresh. Do not persist a second copy of endpoint credentials. No endpoint, browser permission state or credentials in feed rows, HTML, read responses, telemetry or logs.

A local onboarding marker records that the member answered or dismissed the web setup offer. It is scoped by school origin, opaque active membership reference and browser versus standalone mode. It is neither consent nor registration authority. Store no personal details and keep native onboarding separate. Storage shared by same-origin tabs can suppress offers already resolved in another tab. A context in which browser data is erased may be offered setup again.

Transition from no usable registration to enabled after explicit browser permission, subscription and authenticated registration. Stop is per owned registration. Reconcile permission/subscription disappearance, expiry and provider-invalid responses through existing revocation and sweep paths. Session expiry, logout and membership loss suppress dispatch via current context even if cleanup has not run. Rotation reuses the already opted-in role after verifying current browser identity, permission and session. A same-browser account change cannot rebind the prior account's active registration without an explicit new opt-in. Preserve unrelated role and origin registrations.

Delivery attempt, provider state and fallback continue under 005/037. The 30-day center display window does not delete any source record. Center retention follows approved school policy, including visit cleanup in demo. The plan does not authorise a new real-data retention rule.

## Tenant and privilege rules

Enable and force tenant RLS in the style of the schema. Depend on `app.current_school_id()` and `app.current_membership_id()` from 001. Request and job producers enter verified tenant scope. Use same-school FKs and recipient-restricted read/write policies. Producer inserts for other recipients use the existing bounded audience-checked pattern without recipient-row RETURNING. Restrict any new SQL functions from PUBLIC. Grant only required app calls, updated in `APP_CALLABLE_FUNCTIONS` in the same migration change. The design needs no new bypass role, generic cross-school query or client-selected tenant context.
