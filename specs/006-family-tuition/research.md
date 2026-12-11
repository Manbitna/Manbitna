# Research: Family Tuition (006), web and API milestone

Decisions taken while planning on 2026-12-10. Scope: every user story on the web and the JSON API.
Receipt documents (FR-008, FR-009, FR-011) and the native screens are deferred (spec, session
2026-12-10).

## R1. A ledger of append-only rows, balances derived

- **Decision**: Charges, charge adjustments, payments and allocations are insert-only tables. No
  stored balance and no stored status. A charge's paid, adjusted and outstanding amounts and its
  status come from one set-returning function, `app.tuition_charge_balances(p_on date)` (`SECURITY
  INVOKER`, so row-level security applies; the school's day is an argument). Reversing a payment writes compensating allocation rows, so the paid amount is a plain sum of
  allocations, readable by anyone who can read the charge (data-model, payment_allocations).
- **Rationale**: Principle IV (never rewrite) and V (ledger). A stored balance would need an update
  on every payment and could drift. For the pilot (about 100 students and 12 months, so about 1,200
  charges a year) a grouped query on indexed foreign keys stays within the 10 ms CPU budget, because
  the work runs in Postgres and the Worker only renders the rows.
- **Alternatives**: a double-entry journal (`docs/Technical-Brainstorm.md`). It is more general than
  006 needs: every movement here is already typed (charge, adjustment, payment, allocation, reversal,
  refund), and the accounts would be per payer and per charge anyway. It can be added later as a
  projection if 007 needs a shared journal. A stored `outstanding` column was rejected because it
  needs `UPDATE` grants on money rows.

## R2. Writes go through SQL functions that keep the invariants

- **Decision**: Five `SECURITY INVOKER` functions do the multi-row writes:
  `app.tuition_post_charges(jsonb)`, `app.tuition_adjust_charge(...)`, `app.tuition_record_payment(...)`,
  `app.tuition_allocate(...)` and `app.tuition_reverse_payment(...)`, plus
  `app.tuition_refund(...)`. Each one takes `pg_advisory_xact_lock` on the payer
  (`hashtextextended('tuition:' || payer_id, 0)`), then checks its rules in the same transaction:
  - allocations never exceed a payment's amount minus what it already allocates;
  - an allocation never exceeds the charge's outstanding amount (no negative charge, edge case 1);
  - an allocation's charge has the payment's payer;
  - a refund never exceeds the payer's unapplied credit;
  - a reversal has a reason, reverses a payment only once, and cannot reverse a reversal.

  Each function is revoked from `PUBLIC`, granted to `manbitna_app`, and listed in
  `APP_CALLABLE_FUNCTIONS` in the same change (AGENTS.md).
- **Rationale**: The invariants span several rows. Checking them in one function under the payer's
  lock is correct when two desks record a payment for the same payer at once. Two separate inserts
  from Rust would race.
- **Alternatives**: deferred constraint triggers (harder to read and to report errors from), or
  `SERIALIZABLE` transactions (retries add round trips to the Workers budget).

## R3. Corrections and refunds

- **Decision**: `payments.kind` is `payment`, `reversal` or `refund`.
  - A reversal row points at the original (`reverses_id`, unique), repeats its amount and needs a
    reason. The function adds a compensating (negative) allocation row for each of the original's
    allocations, so the charges it paid are open again and every reader sums the same rows.
  - A correction (US3) is a reversal followed by a new payment in one request. Finance sees both,
    linked by `replaces_id` on the new payment.
  - A refund pays money back out of unapplied credit, with a reason.
  - A bounced transfer is a reversal.

  Every write also adds an `audit_events` row in the same transaction (`tuition.payment.reversed`,
  and so on).
- **Rationale**: FR-010, Principle IV, and edge cases "bounced transfer" and "overpayment".
- **Closed periods**: none exist until 007 (spec, session 2026-12-10). The functions take no
  approval argument now. 007 adds the closed-period trigger.

## R4. Discounts, waivers and the approval limit

- **Decision**: `charge_adjustments.kind` is `discount`, `waiver`, `cancellation` or `correction`.
  - `discount`, `waiver` and `cancellation` reduce the charge.
  - `correction` takes a signed amount, never zero.
  - A reduction can never take the charge below what is already allocated. "Waive the remaining
    balance" (edge case 2) is a waiver of exactly the outstanding amount.
  - A withdrawal (edge case 3) is a `cancellation` per future charge, with the approved decision as
    the reason.

  The limit lives in a new one-row-per-school table, `tuition_settings.approval_limit` (minor
  units, default 0, which means every adjustment needs the director). `app.tuition_adjust_charge`
  accepts an absolute amount above the limit only when the current role is `director`. The approver
  stored is the current membership.
  `tuition_settings` follows the `attendance_settings` pattern (0028): a trigger creates the row with
  the school, and a restrictive update policy allows the director only, because FR-004 says the
  director sets it.
- **Rationale**: FR-004 and the 2026-11-30 clarification. The approver is the person who records the
  adjustment. A finance officer above the limit asks the director, who records it.
- **Alternatives**: a request and approval workflow with a pending state. It is not in the spec and
  adds a queue screen. Deferred until the school asks for it (Principle VIII).

## R5. Instalments and due status

- **Decision**: A charge has one or more instalments (`charge_instalments`: amount, due date). A
  charge posted without a split gets one instalment for the whole amount. The instalments of a
  charge must add up to its original amount (checked in `app.tuition_post_charges`). Allocations
  target the charge and fill its instalments in due-date order, when read, and never stored.
  The status of a charge on a given day:
  - `waived`: adjustments brought it to zero and nothing was paid;
  - `paid`: the outstanding amount is zero;
  - `overdue`: some instalment is due before that day and not covered;
  - `due`: anything else, including partly paid charges that are not late (the read also returns
    `paid_amount`, so the list can show "partly paid").
- **Rationale**: FR-002 (split a charge) and FR-014 (filter by status). Splitting from an existing
  charge is a cancellation of the charge plus a new split charge. The original stays readable.
- **Overdue amount**: the uncovered part of the instalments due before today. This is the amount
  shown on the follow-up list.

## R6. Who pays: the payer link on the period start

- **Decision**: A charge stores `payer_guardian_id`. A generated charge's payer is the guardian whose
  `guardian_links` row for that student has `is_payer` and covers the first day of the charge's
  period (feature 002, effective-dated). If no payer covers that day, the student appears in the
  preview as "no payer" and is not posted. If two links are payers, the one with the lower
  `priority` is used, and the preview names it.
  - Billing is not paying (founder decision 2026-12-10): a payment may be allocated to a charge
    billed to its payer, or to a charge of a student for whom the payment's payer holds an
    `is_payer` link current on `app.tuition_today()`. Such a co-payer also reads those charges.
    The billed payer's account still carries the charge; the co-payer's payment shows on it as paid.
- **Rationale**: US1 scenario 3. Earlier charges keep their stored payer.

## R7. Fee schedules and generation

- **Decision**: `fee_schedules` has a name, an amount, a due day of the month (1 to 28) and exactly
  one target: a programme or a group.
  - Generation takes a schedule and a month. The preview, a `GET` with no writes, lists each student
    enrolled in the target on the first of the month: student, payer, amount, due date, and either
    "already charged" (a live charge from this schedule and month exists) or "no payer".
  - Posting sends the previewed rows back. `app.tuition_post_charges` recomputes the preview and
    refuses if it changed (it compares a hash of the previewed rows), so finance always posts what
    they saw.
  - A unique index on `(school_id, student_id, fee_schedule_id, period_month)` makes generating
    twice harmless. It also covers cancelled charges (an index cannot see adjustments), so a
    cancelled month is charged again by hand, as `other`.
- **Rationale**: FR-003 and the "preview before posting" scenario. About 100 students in one
  statement fits the budget: one query for the preview and one function call to post.

## R8. Access

- **Policy crate**:
  - `ViewTuition` (exists): every finance read. Finance-capable roles with the `tuition` grant.
  - New `RecordTuition`: charges, payments, allocations, reversals, refunds and fee schedules.
    Same rule as `ViewTuition`. The administrator is included because 001 already grants it
    `tuition`; the school chooses by granting or not.
  - New `AdjustCharges`: discounts, waivers, cancellations and corrections. Director, finance
    officer or administrator, with `tuition` (founder decision 2026-12-10). The finance officer and
    the administrator stay within the approval limit.
  - New `ApproveAboveLimit`: director with `tuition`. Used to show or hide the large-adjustment form.
    The database checks it again.
  - New `ManageTuitionSettings`: director or finance officer, with `tuition` (founder decision 2026-12-10).
  - `ViewChildCharges` (exists): the guardian arm, deferred to the link check.
- **Row-level security**: every tuition table gets `app.enable_tenant_rls` plus a restrictive select
  policy that admits:
  - a finance-capable role holding `tuition` in `app.current_permissions()`; or
  - for `charges`, `charge_instalments`, `charge_adjustments` and `payment_allocations`, a guardian
    whose person is the payer guardian of the charge, or who has an `is_payer` or `can_see_charges`
    link to the charge's student on `app.tuition_today()` (the school-local day, with 0010's link predicate); or
  - for `payments`, the payer guardian only.

  Teachers and students match no branch, so they read nothing (FR-016). Insert policies admit the
  write roles only.
- **Negative tests** (Principle III): teacher who is also a guardian (the teacher membership reads
  nothing, the guardian membership only their own); sibling under another payer; non-payer guardian
  without the flag; guardian link ended yesterday; administrator without `tuition`; finance officer
  of school B.
- **Data minimisation**: finance lists show the student name, group, payer name and amounts. Payer
  phone numbers still need `contact_visibility` (002).

## R9. Guardian statement

- **Decision**: The child page (`family/child.html`) fills its existing statement section, gated by
  `ViewChildCharges`: the child's charges with status, the adjustments, and what was paid against
  each. A new page, `/s/{slug}/guardian/statement`, shows the payer's full account across their
  children: charges, payments (reversed payments marked, with the replacement linked), unapplied
  credit and balance. The page only exists for a guardian who is the payer on at least one charge.
- **Rationale**: FR-012 and FR-013, and the 2026-12-10 clarification on `can_see_charges`. No receipt
  links until receipts are built.

## R10. Follow-up and reconciliation reads

- **Decision**:
  - **Follow-up list** (`/finance/tuition`): one query over `app.tuition_charge_balances`, joined to student,
    group on the due date and payer. Filters: status (default `overdue`), month, group, programme and
    payer (Arabic-normalised name search, reusing `arabic::normalise` and the `pg_trgm` index of
    002). Sorted by overdue amount descending, paginated by 50. Above the list, three figures from
    the same query (window aggregates): total outstanding, overdue, and collected this month. A
    "by student" toggle groups the same rows per student, which is the "who didn't pay" view the
    founder asked for.
  - **Reconciliation**: one query over `payments` for the date range, grouped by method, with the
    payments behind each total in the same result (`json_agg`). Reversals in the range count
    negative, on the reversal's own date.
  - **Director home** `BALANCES` block and finance-officer home: the three figures from one
    aggregate query. The finance-officer `RECEIPTS` section becomes `RECENT_PAYMENTS` until receipts
    exist (the old key stays reserved for the receipts milestone).
- **Rationale**: FR-014, FR-015 and the founder's request. Each page has at most five queries after
  `begin_request`.

## R11. Money in Rust and on screen

- **Decision**: Amounts are `i64` minor units end to end (`bigint` in SQL, an integer in JSON).
  Entry forms parse a decimal string using the school's `currency_minor_units` with integer
  arithmetic only (`domain::money::parse`, with a unit test). Display uses the school's digit system
  and a bidi-isolated `<bdi>` amount followed by the localised currency symbol (`format_amount`, new,
  next to the existing number formatting in `crates/app/src/render.rs`). The second fixture school
  uses `currency_minor_units = 3` (already in `tests/us2.rs`), which tests the parser and the display.
- **Rationale**: Principles I, V and VI.

## R12. Demo data

- **Decision**: `tools/seed/src/demo/tuition.rs` writes:
  - a fee schedule per programme;
  - three months of charges for every demo student;
  - a mix of fully paid, partly paid and overdue families;
  - a discount (under the limit) and a director-approved waiver (above it);
  - an opening balance;
  - a reversal followed by a corrected payment;
  - one unapplied credit;
  - one refund.

  The demo copy plan (`app.demo_copy_plan`, D001) copies tenant tables generically, but
  `app.demo_make_copy` shifts every date by whole weeks. That would break `charges.period_month`
  (first of a month), so `D007_tuition_months.sql` adds a case that moves it by whole months
  (data-model, Demo copies). A test (`demo_template.rs`) confirms every new table is
  filled, and the tuition demo checks that the overdue list is not empty on the visit day.
- **Rationale**: AGENTS.md demo rule. The admin view needs something to show.

## R13. Web-only finance desk (parity exception)

- **Decision**: The finance screens are web-only in this milestone, and the JSON API is built and
  described in OpenAPI now. The Android and iPhone finance screens (and the guardian statement in
  the apps) are a later milestone, recorded in Complexity Tracking.
- **Rationale**: Founder decision 2026-12-10. The constitution allows a web-only function when its
  plan records why. The office desk is desktop-first (Principle VII). The guardian statement on the
  phone matters more and is the first item of the native milestone.
