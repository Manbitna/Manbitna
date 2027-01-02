# 068 · Research and decisions

Baseline: commit `3fe810b7`. [Requirements](spec.md) and [round 12](../../design/mockups/068-tuition/NOTES.md) govern the design. These decisions describe proposed changes.

## 1. Which number belongs on which screen?

**Decision.** Share one scoped balance query across the desk, statements, review, reminders and print. Use a separate signed transaction query for reconciliation. Distinguish an open account's live outstanding balance from an as-closed report.

**Evidence.** In `migrations/0065_tuition.sql`, `app.tuition_charge_balances(p_on)` uses the date to evaluate arrears. It still includes subsequent adjustments and allocations. `crates/db/src/tuition/reads.rs` groups cash by transaction date. Its signed amount logic needs the original transaction kind when a refund is reversed, even if the original falls outside the range.

**Alternative rejected.** Passing an old date to the live balance function changes overdue flags without reconstructing the books. Freeze period output at close. Resolve reversal signs before filtering and join document IDs after summing, so sibling receipts cannot inflate totals.

## 2. Can two schedules bill a pupil twice?

**Decision.** Claim each generated monthly tuition slot once per school, pupil and month. Preview all competing schedules and block ambiguous pupils. Allow distinct documented individual fees. Use the same candidate set and school-local effective dates at preview and commit.

**Evidence.** The generation key in 0065 includes a schedule. Its preview hash protects only its own preview. Two different schedules can overlap, especially after class changes.

**Alternative rejected.** A new unconditional unique index over historical charges could fail on existing duplicates or merge real debts. Reserve existing slots once, report duplicates for human correction and preserve every old entry.

## 3. Where does a payment become final?

**Decision.** Add a shared typed review and commit path for web, JSON and director tools. One request transaction locks, authorises, checks reviewed values, writes effects and remembers the result. Issue receipts using `app.tuition_issue_receipt` from 0072. The charge target is always explicit. Deterministic oldest-source selection is appropriate only for funding an already chosen credit application.

**Evidence.** `crates/app/src/web/finance/payers.rs` currently spreads money across charges and loops over credit sources. `crates/app/src/api/tuition.rs` accepts allocation arrays against a specified payment. `migrations/0124_payment_request_id.sql` covers the original payment request, without the new adjustment, voucher or decision operations. `crates/db/src/tuition/receipts.rs` already supports sibling receipt lookup.

**Alternative rejected.** Posting reductions, cash and receipts as separate requests permits a partial save. Replacing the receipt implementation would also risk changing original numbers and copy marks. Preserve the existing payment notification once per new payment.

## 4. Can a refund and a reversal spend the same credit?

**Decision.** Attribute every new use of credit to its source under the same payer lock. Reject a reversal whose funding has been consumed until dependent uses are resolved. Preserve the aggregate payer cap, even when a client supplies a payment ID. Release an allocation by fully offsetting it and recording the retained remainder.

**Evidence.** 0065 stores refunds at payer level and makes `reverses_allocation_id` unique. A partial negative row followed by another reversal cannot model that chain safely. Existing immutable receipt lines describe what was issued.

**Alternative rejected.** Inventing historical refund-to-payment links creates false audit evidence. Keep pre-cutover unresolved uses as an explicit legacy pool and block ambiguous source reversals. See [credit conservation](data-model.md#credit-conservation).

## 5. What can ship before month close?

**Decision.** Build open-period reports against the live ledger. Require a small shared period interface owned by [007](../007-teacher-pay-month-close/spec.md) before turning on closed reports. Define closure and its actor in 007, reuse its lock and immutable snapshot in 068. No salary access or close privilege follows from tuition permission.

**Evidence.** 007 FR-011–013 define approval and reproducibility. This checkout has no 007 plan or implemented finance close. The mockup's December lock is fictional.

**Alternative rejected.** Treating every past month as closed blocks valid work and creates false historical claims. Until the dependency exists, expose only real live history and disable close-specific actions. Hold full release until the integration passes.

## 6. Which channel owns a reminder?

**Decision.** Introduce `tuition_reminders` as a separate optional category with a payer-level inbox item. Preserve the independent existing `tuition` payment event. Extend the existing guardian inbox read, unread and destination paths. Use the existing notification intent, fan-out and delivery workers.

**Evidence.** Migration 0143 already routes payment notifications. `crates/db/src/inbox/feature_scope.sql` normally defaults email off and uses a 23-hour deadline. `crates/db/src/notification_center_scope.sql` serves office roles. `inbox/child_items.rs` projects individual pupils. Neither projection by itself gives one reminder to a guardian with three children.

**Alternative rejected.** Changing the general email fallback silently enables other categories. One alert per child leaks household structure and duplicates messages. Use [the delivery contract](contracts/reminders.md) to agree on effective preferences and school-local expiry across screens and workers.

## 7. How do the designs fit existing clients?

**Decision.** Extend the 006 routes. Keep generated-client input under Tuition006, merge the [068 OpenAPI additions](contracts/openapi.yaml) into that contract during implementation and run the existing sync checks. Preserve bookmarked pages, legacy request shapes and stored columns. Use the existing 045 document renderer and the app's six-section navigation.

**Evidence.** `ios/ManbitnaAPI/sync-contracts.sh` maps 006 to Tuition006. The 006 contract lists the receipt PDF but the tuition router lacks its GET route. The web receipt renderer and print audit already exist. Android and iPhone expose finance independently of the web shell.

**Alternative rejected.** Copying the prototype's JavaScript state, fonts or standalone PDF logic would create competing permission and currency rules. Port its interactions into the shared surfaces. No new provider, client framework or direct email path is needed.
