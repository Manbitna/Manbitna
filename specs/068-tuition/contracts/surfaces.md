# 068 · Desk, clients and document contract

## Staff and family surfaces

Keep `/s/{slug}/{role}/finance/tuition` as the web entry point. Use the existing school-path builder and no-store responses. Use the same scoped Rust reads and commands behind web handlers, mobile JSON and director tools. Preserve old bookmarks, current school, filters and list position on return. No important action depends on a hover gesture.

| Section | Route relative to entry | Required behaviour |
| --- | --- | --- |
| التحصيل | root | Billing month above paid progress, unpaid pupil count and reminder links. Show the common list and open the picker or payer account from the pupil record. Historical locked months show paired figures and a report action. Next-month preview opens preparation. |
| التذكيرات | `/reminders` | Next date, electronic preview and flyer action in header. Counted views for all, pending paper, printed, scheduled and failed. Full status and route filters include sent and partial outcomes. Register printer stays separate. |
| التسويات | `/adjustments` | Queue, history, limit and new charge adjustment. Show group and line totals and who can decide. Hide director decisions for officers. |
| المطابقة | `/reconciliation` | Transaction dates, method and type filters. Drill into the source payment, full receipt set, reversal or voucher. |
| التقارير | `/reports` | Same date selection as reconciliation. Single month shows method split. A range compares months and labels partial boundaries. Closed snapshot and subsequent corrections have separate totals. |
| الإعداد | `/schedules` | Fee schedules, individual charges, opening balances, reminder days and `/generate`. Preserve role-root `/admin/settings/tuition` for authorised limits. |
| Family | Role-root `/statement` | Authenticated account and receipt set. Child-only access receives a separate restricted projection. A revoked link returns no financial details, including cached previews. |

Use the standard `DataView` and `ListState` ordering with the 029 period control outside the list. Keep filter chips and filter sheet on narrow screens. Persist authorised column and sort choices. The selection scope is all matching records when empty, otherwise the selected subset of matches. Re-authorise every ID, reject mismatched or stale selections and compute printed totals before paging. Do not silently drop inaccessible records into a misleading total.

The student picker and family picker follow [the design](../../../design/mockups/068-tuition/NOTES.md). Use one draft per active payer and membership. Switching payer requires a fresh draft. Preserve focus and typing on search. Display class and payer under the name, balance aligned separately. The whole row opens the same action as its accessible icon. With one remaining option, show the pupil or fee in words. New lines start at zero. Restore focus on cancellation. In RTL the left arrow increases the slider and right decreases it. Exact input is authoritative. A change to one share never changes another. Phone keyboard, large text, error focus and scroll must leave confirmation reachable.

## Operation contract

[OpenAPI](openapi.yaml) supplies the new operations. The [006 base](../../006-family-tuition/contracts/openapi.yaml) remains authoritative for existing operations. Merge the delta before generating either mobile client. Keep bearer membership routing, existing field names and RFC 9457 localised errors. Use a single security scheme when merging.

| Action | Required access and behaviour |
| --- | --- |
| Read charges, register, queue, reports and related staff PDFs | `ViewTuition` with active office role. Phone search requires contact visibility. Receipt sets and PDFs require `ViewReceipt` or the actual entitled payer. |
| Review and commit | `RecordTuition` for money plus `AdjustCharges` for any adjustments. A review is scoped to the current membership, role, school, draft and observed versions. Confirmation posts only the reviewed effect. |
| Decision and settings | Director with tuition authority for decisions and policy edits. Finance officer or director with `ManageTuitionSettings` for the approval limit. Check again at commit. |
| Statement and family link | Current verified payer for their own receipts, credit and transactions. Scope child amounts independently. A guardian's charge flag alone never grants payer data. |
| Flyer batch | Same authorised staff member confirms only rendered, successfully printed IDs. Duplicate confirmations replay. A reprint creates a distinct linked batch. |

- A review returns a short-lived `reviewId` and exact proposed effects. Persist a scoped, expiring draft and input versions for 15 minutes. An adjustment request over the limit returns `pending` with zero money effects. A positive advance has no lines. An exact waiver requires no supplied amount. A fixed discount cannot exceed outstanding. Mixed request lines identify charge and optional instalment. Reject duplicate targets, mismatched totals, invalid dates or a reason missing where required.
- Clients retain one `requestId` per confirmation until a definite result. The server requires `confirmed=true` and `leaveCredit=true` when flagged. Consume review and persist immutable command result atomically. A matching completed request can replay after review expiry using stored command identity. An expired uncommitted review requires a fresh preview. No hard-delete of a command result with the short-lived draft.
- Use 401 for sign-in, 403 for denied action, 404 for inaccessible IDs, 409 for `review_changed`, `review_expired`, `period_closed`, `already_decided`, `credit_in_use`, `selection_changed` or `request_conflict`. Use 422 for field validation, including `credit_confirmation_required`. On timeout, retry only the same submission. Never infer success from a closed sheet.
- Report totals cover all matching rows before paging. Cursors are opaque and bound to the authorised sort and filters with ID tiebreaker. Changing any scope starts a new page. Apply class filters through charge allocation provenance. A payment with mixed classes appears once in a matching movement report, clearly labelled as a whole receipt. Do not treat it as a class-only collection subtotal. The fee ledger uses the actual class-specific amounts.
- For existing 006 operations, add optional version and request IDs for manual charges, generation, settings, credit allocation, reversal and refunds. Preserve raw allocation arrays and singular receipt fields. Accept existing payment request IDs. Validate the same locks, limit, credit consent, period state and relationship rules on legacy entry points. If an old client cannot express required confirmation, reject with an actionable review-required response. Do not guess assent or silently retry a write lacking an identity.
- Add source reference to manual charges, explicit instalment IDs to charge details, payment sets to accounts, revenue basis and scoped counts to the summary, next-month exceptions to generation preview and reversal/voucher links to history. Preserve original names, dates, digit styles and numbers on existing receipt copies. Implement `getReceiptPdf` already described in 006. Reuse 005/037 inbox and preference contracts with the new event and category, read state and statement destination.

## Documents and assistant

Use `web/finance/receipts.rs::document` for receipts, `web/family/statement.rs` for family statements, and shared directory print components for ledgers and reports. All clients consume 045 server PDFs. Scope every reprint and audit requester, role, scope, timestamp and copy status. Payment, document generation and physical print confirmation are distinct outcomes. On render failure offer retry with the committed IDs. For large selections paginate bounded render jobs using existing export limits, recheck access on retrieval and never silently truncate.

Keep existing MCP tools and extend `crates/app/src/mcp/{catalog,body_types,dispatch}.rs` together. Expose bounded equivalents of review, commit, register, policy, adjustment decisions, receipt sets, reports and flyer confirmation. Return counts, cursors and authenticated document descriptors, never public URLs or PDF bytes in text. Separate preview from explicit confirmation and do not claim paper delivery. Contract tests compare the same director's JSON, web and MCP decisions, including after grant revocation.
