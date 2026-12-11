# Data Model: Family Tuition (006), web and API milestone

One migration, `migrations/0064_tuition.sql`. Every table has `school_id`, a composite foreign key to
`(school_id, id)` of what it references, `app.enable_tenant_rls`, and the restrictive policies of
[research R8](research.md#r8-access). Money is `bigint` in the school currency's minor unit.
No money row gets an `UPDATE` or `DELETE` grant.

## Tables

### tuition_settings (one row per school)

| Column | Type | Rule |
|---|---|---|
| school_id | uuid PK | the school |
| approval_limit | bigint NOT NULL DEFAULT 0 | ≥ 0. Adjustments with an absolute amount above it need the director (FR-004) |
| updated_at, updated_by | | set on update |

Created by a trigger on `schools`, as `attendance_settings` is (0028). A trigger-free backfill covers
existing schools. `UPDATE (approval_limit, updated_at, updated_by)` is granted, with a restrictive
policy that admits the director only.

### fee_schedules

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| name | text | 1 to 80 characters |
| amount | bigint | > 0 |
| due_day | smallint | 1 to 28 |
| programme_id / group_id | uuid | exactly one is set |
| archived_at, archived_by | | archiving hides it from generation; never deleted |
| created_by, created_at | | |

### charges

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| student_id | uuid | → students |
| payer_guardian_id | uuid | → guardians (FR-001) |
| kind | `charge_kind` | `tuition`, `opening_balance` or `other` |
| description | text | 1 to 120 characters |
| period_month | date | first day of a month. NULL only for `opening_balance` and `other` |
| amount | bigint | > 0, the original amount (adjustments are separate rows) |
| fee_schedule_id | uuid NULL | → fee_schedules, when generated |
| source_reference | text NULL | required for `opening_balance` (FR-005) |
| created_by, created_at | | |

A unique index on `(school_id, student_id, fee_schedule_id, period_month)` where `fee_schedule_id IS
NOT NULL` prevents posting the same month twice (R7). It covers cancelled charges too: an index
cannot see adjustments. A cancelled charge keeps its row, so
re-generating a cancelled month needs a new charge with `kind = 'other'`. That case is rare and
recorded.

### charge_instalments

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| charge_id | uuid | → charges |
| seq | smallint | 1.., unique per charge |
| amount | bigint | > 0 |
| due_on | date | |

The instalments of a charge add up to `charges.amount` (checked by `app.tuition_post_charges`). A
charge always has at least one instalment.

### charge_adjustments

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| charge_id | uuid | → charges |
| kind | `charge_adjustment_kind` | `discount`, `waiver`, `cancellation`, `correction` |
| amount | bigint | non-zero, signed as it changes the charge: negative for discount, waiver and cancellation; either sign for correction. The API and the forms take a positive reduction for the first three, and `db::tuition` negates it |
| reason | text | at least 3 characters |
| approved_by | uuid | → memberships, the current membership |
| approver_role | role | `director`, `finance_officer` or `administrator` (FR-004, founder decision 2026-12-10) |
| created_at | | |

Rules in `app.tuition_adjust_charge`: only the director and the finance officer adjust (FR-004);
`abs(amount) > approval_limit` needs the director. The
adjusted amount stays at or above what is already allocated.

### payments

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| payer_guardian_id | uuid | → guardians |
| kind | `payment_kind` | `payment`, `reversal`, `refund` |
| received_on | date | the day the money moved (reconciliation date) |
| method | `payment_method` | `cash` or `transfer` |
| reference | text NULL | bank or desk reference (FR-006), at most 80 characters |
| amount | bigint | > 0 |
| reverses_id | uuid NULL UNIQUE | required for a reversal. → payments of kind `payment` or `refund` |
| replaces_id | uuid NULL | a payment entered as the correction of a reversed one: the referenced payment is reversed, of kind `payment`, and has the same payer |
| reason | text NULL | required for `reversal` and `refund` |
| created_by, created_at | | |

A refund cannot exceed the payer's unapplied credit. Payments are never allocated directly by a
refund.

### payment_allocations

| Column | Type | Rule |
|---|---|---|
| id | uuid PK | |
| payment_id | uuid | → payments of kind `payment` |
| charge_id | uuid | → charges with the payment's payer |
| amount | bigint | non-zero. Positive when money is applied; negative only on a compensating row |
| reverses_allocation_id | uuid NULL UNIQUE | set on a compensating row, which repeats the original's charge and payment with the opposite amount |
| created_by, created_at | | |

Allocations can be made when the payment is recorded or later, from credit (FR-007). The
allocations of a payment never add up to more than its amount. Reversing a payment adds a
compensating row for each of its allocations that is not already compensated, in the same
transaction. So the amount paid on a charge is a plain sum over `payment_allocations`, which any
reader of the charge can compute without reading `payments`. This matters for a guardian with
`can_see_charges`, who may read the charge's allocations but not the payer's payments.

## Today, in row-level security

`app.tuition_today()` (`STABLE`, `SECURITY INVOKER`) returns the school-local date: `now()` at the
school's `timezone`, for `app.current_school_id()`. The guardian branch of the policies tests links
with 0010's predicate on that date: `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`. Never
`current_date`, which is the database's UTC day.

## Derived (set-returning SQL functions, `SECURITY INVOKER`, `STABLE`)

The school's local day comes from the caller (`crate::students::today`), so the reads take it as
an argument instead of being views.

### app.tuition_charge_balances(p_on date)

One row per charge: `adjusted_amount` = amount + Σ adjustments, `paid_amount` = Σ allocations (compensating rows included),
`outstanding` = adjusted − paid, `overdue_amount` (uncovered part of the instalments due before
`p_on`, filled in due-date order), `next_due_on`, `status` ∈ `due`, `overdue`, `paid`,
`waived` ([R5](research.md#r5-instalments-and-due-status)).

### app.tuition_payer_accounts(p_on date)

One row per payer guardian: `charged` (Σ adjusted), `paid`, `outstanding`, `overdue`, and
`credit` = Σ payments − Σ reversed payments − Σ refunds + Σ reversed refunds − Σ allocations.

## State of a payment

```text
payment ──(reversal with reason)──▶ reversed     (compensating allocation rows added)
   └──(reversal + replacement)──▶ reversed, and a new payment with replaces_id
credit ──(refund with reason)──▶ paid back; can itself be reversed
```

## Audit

`crates/db/src/tuition` writes the audit row after each function call, in the same transaction
(`db::audit`, which holds the request id the SQL functions cannot see):

- `tuition.charges.posted`, with the count and the schedule;
- `tuition.charge.adjusted`;
- `tuition.payment.recorded`;
- `tuition.payment.allocated`;
- `tuition.payment.reversed`, with the reason;
- `tuition.refund.recorded`;
- `tuition.settings.updated`, with the old and new limit.

## New SQL functions (all revoked from PUBLIC, granted to `manbitna_app`, listed in `APP_CALLABLE_FUNCTIONS`)

| Function | Does |
|---|---|
| `app.tuition_require_finance()`, `app.tuition_lock_payer(uuid)` | the role and grant check, and the payer's advisory lock, shared by the write functions (granted because they are `SECURITY INVOKER` and called inside them) |
| `app.tuition_today()` | the school-local date, used by the policies (granted because the policies run as the app role) |
| `app.tuition_charge_balances(p_on date)` | balances and status of every charge the caller may read |
| `app.tuition_payer_accounts(p_on date)` | totals and credit per payer the caller may read |
| `app.tuition_preview_charges(p_schedule uuid, p_month date)` | the preview rows and their hash (read only) |
| `app.tuition_post_charges(p_schedule uuid, p_month date, p_hash text)` | posts the preview if unchanged, with one instalment per charge |
| `app.tuition_add_charge(p_charge jsonb)` | a single charge or opening balance, with optional instalments |
| `app.tuition_adjust_charge(p_charge uuid, p_kind text, p_amount bigint, p_reason text)` | an adjustment under the limit rule |
| `app.tuition_record_payment(p_payment jsonb)` | a payment with its allocations, and optionally `replaces` a payment it reverses in the same call |
| `app.tuition_allocate(p_payment uuid, p_allocations jsonb)` | allocates credit |
| `app.tuition_reverse_payment(p_payment uuid, p_reason text)` | a reversal |
| `app.tuition_refund(p_payer uuid, p_amount bigint, p_method text, p_reason text, p_on date)` | a refund from credit |

## Demo copies

`app.demo_make_copy` (D001) shifts every `date` column by whole weeks. That would move
`charges.period_month` off the first of the month and could fold two months into one. A demo
migration, `D006_tuition_months.sql`, replaces `app.demo_make_copy` with one more case:
`period_month` moves by whole months, `period_month + make_interval(months => round(v_days / 30.4375)::int)`.
Instalment due dates keep the week shift.

## Demo template content

At least: two fee schedules, three months of charges for every enrolled student, two discounts (one
above the limit, approved by the director), one waiver, one opening balance, at least twenty payments
(most families are paid up, so that overdue is the exception) across cash and transfer, one reversal with a replacement, one unapplied credit and one refund. At
least three families are overdue on the visit day.
