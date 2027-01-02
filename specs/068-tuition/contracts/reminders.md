# Reminder and distribution contract · FR-024–033

## Occurrence

1. Register a tuition job in `crates/worker/src/schedule.rs::JOBS` and its count and cadence tests. Use the existing ten-minute tick and rotating school sweep in `crates/app/src/jobs.rs`. Bound schools and continuation work per invocation. Reuse the events queue, scoped job context and demo workspace enumeration. No additional public job endpoint.
2. On the first eligible tick at or after 09:00 school time (proposed pilot dispatch time), claim the local date once. Work may catch up later that same day. Store the run's actual cutoff and next school-local midnight as its deadline. Ignore past dates, including after downtime or timezone changes. Keep one key per local day across revisions. Changes to days apply from the next day. Pause blocks unsent work immediately, including retries.
3. Page the candidate set by stable payer ID. Include posted monthly tuition for the current open month with positive adjusted balance at cutoff. Snapshot eligible charge identities at the cutoff using a consistent run candidate set. For large schools use a versioned work list or an as-of ledger cutoff, never a shifting offset. Later postings wait until the next date. Late workers may remove ineligible candidates and may never add a new charge to that run.
4. Use a school-bound job projection restricted to reminder work. The ordinary finance policies do not grant background jobs unrestricted ledger reads. Return only eligibility, IDs and required school metadata. Use the verified payer role and active school membership, deduplicate by guardian/account, and keep each school independent. An account with no verified email still has an inbox. A charge-only guardian gets neither an alert nor payer access.
5. Create one durable guardian inbox item and one intent per occurrence with a statement destination and no pupil-specific payload. Join the guardian item into `inbox::list_notices` and matching count, read, unread and paging logic before pagination. Use a typed item ID to avoid confusing it with existing notices. Do not broaden the office-only 041 notification center or duplicate child items. Sign-in, correct membership and current payer rights are mandatory even on an old deep link. A settled debt may show its current settled statement, never a stale amount.

## Channel rules

Add `tuition_reminders` and `tuition_reminder` to the category and event inventories, constraints and capability lists. Preserve `tuition_payment_recorded` and its existing `tuition` defaults. Resolve each relevant school membership and channel as follows.

| Condition in precedence order | Result |
| --- | --- |
| No longer eligible, paused, wrong school, closed month or expired date | Suppress unsent delivery |
| Explicit reminder preference | Use it |
| Existing explicit tuition channel opt-out at rollout | Carry the opt-out into the new category once |
| No explicit choice | Default on for this category only |
| Email lacks a verified sign-in address or push lacks an active device | Skip that channel and retain the inbox item |

Do not treat an absent email preference or an old implicit off default as an explicit refusal. Read the saved rows in `notification_preferences` and `notification_email_preferences` through the scope used by `crates/db/src/notifications.rs`. Carry forward stored disabled tuition choices. Leave missing choices absent and evaluate the category default consistently in the preference UI and delivery scope. Expose both independent switches through web, JSON, Android, iPhone and the relevant assistant preferences. Never reset preferences when school days change. Once migrated, changing payment notices cannot toggle tuition reminders.

- Extend `crates/domain/src/message.rs`, inbox facts, message formatting, `inbox/feature_scope.sql` and delivery rendering. Follow [050 wording](../../050-email-notifications/contracts/content.md) for the opt-out footer, school and month. No pupil names, debt amounts, reasons or family contact details in message previews. Only the authenticated statement displays money.
- Reuse `inbox_alert_intents`, `inbox_feature_sources`, `Work::InboxFanout`, `InboxDispatch` and outbox recovery. Recheck current policy, surviving in-scope debts, verified link, endpoint and preference at final claim and retry. Override the generic 23-hour deadline. Separate logical delivery from endpoint attempts. Retry only transient failed destinations. A successful dispatch is never sent again by a repeat tick. When provider acceptance is uncertain, use the existing stable provider key where supported, otherwise record an unknown outcome and withhold automatic duplicate submission.
- Report skipped, failed, attempted, unknown and accepted outcomes independently. Retain the protected inbox item even when both optional channels are disabled. Revoke visibility when entitlement ends. Respect authentication email reserves. Demo builds intercept every attempt in the demo mailbox and never wire a real sender. No notification on an internal adjustment, print or report.

## Register and slips

Use the current open month's eligibility projection independently of the electronic schedule. Aggregate per pupil before counting or filtering. One eligible payer account makes a pupil electronic. Otherwise route a billed pupil to paper. Display missing payer assignments as billing exceptions. Recompute the route when a relationship changes. Show distinct pupil totals and separate per-recipient channel details only to authorised finance staff.

The standard printer exports the register. The header generates family slips for the intersection of eligible paper pupils, active filters and explicit selection, defaulting to pending. Require the printed view for a reprint. Bind preview to the actor, school, month, ordered pupil IDs and charge/class versions. On a changed price or newly linked payer, reject the stale batch and offer a refreshed preview. Render four unsplit slips per portrait A4 maximum, grouped by class, with fold instructions outside family data and a cut line. Show net tuition, amount covered and remainder once per pupil.

Only confirmation of the successfully printed subset records print history. Reject IDs outside the rendered batch. Check current scope again, retain original evidence and flag obsolete versions. A stale slip cannot satisfy a new print obligation. Neither a PDF download nor a preview changes pending counts. The same confirmation retried records one outcome.
