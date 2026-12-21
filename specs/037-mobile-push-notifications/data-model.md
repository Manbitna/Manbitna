# Data Model: Mobile Push

All rows belong to one school and are accessed under verified 001 context. Foreign keys and RLS enforce school consistency.

- **Category**: code, mandatory flag and translated label; defined in code, not editable by school users. Optional category absent from a preference table means enabled.
- **Preference**: school, membership, category, enabled, updated_at. Unique school/membership/category; reject mandatory/unknown category writes. No change to source records.
- **Registration**: reuse 005's device registration; associate school membership, installation, transport, destination secret, last refresh and active/revoked status. A single physical device can have separate contexts. Never return destination or put it in logs. Revocation affects the relevant context only.
- **Outbox event**: school, source type/id/version, category, occurrence time, expiry, processing state. Unique logical source event and version; atomically committed with the source action.
- **Delivery**: school, event or grouping key, recipient membership, installation, state, attempt count, next attempt and provider outcome code. Unique event/group and destination; queued → attempted → accepted, retryable (including unknown outcome), expired, suppressed or permanent failure. A lost provider response may follow acceptance: a bounded retry retains the same logical delivery but can duplicate a device notification. Accepted is not delivered/read. Re-check eligibility immediately before attempt.
- **Aggregation**: school, recipient membership, category, pupil where needed, window start/end and pending source references; 15-minute windows, unique grouping key. On completion open the authorised list. Do not retain source content.

Apply approved retention/exit policy to registration, outbox and delivery state; implementation must record an operational retention decision before real use. Demo records belong to the isolated demo copy and are cleared with it.

## Persistence for the remaining optional categories

Feature intents extend inbox_alert_intents. The inbox_feature_sources table stores the source table,
immutable record ID and version within one school. Conversation and thread events have individual
intents. Suggestion submissions and progress share one intent per school, category and UTC
15-minute window. Dispatch uniqueness includes membership and installation and includes the pupil
for progress. A pending group is eligible at window close and picked up by the next sweep. The
opaque locator points to the recipient-owned dispatch, and current source access determines the
destination on tap.
