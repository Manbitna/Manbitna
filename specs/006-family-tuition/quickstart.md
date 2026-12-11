# Quickstart: validate tuition (006, web and API milestone)

## Prerequisites

- Local stack as in the root README: `docker compose up` (Postgres plus the dev server), or
  `cargo run -p devserver` against a migrated database.
- Seed the fixture and demo schools: `cargo run -p seed -- fixtures` and
  `cargo run -p seed -- demo-template`.
- Sign in as the fixture finance officer with the `tuition` grant, the director, the administrator
  without `tuition`, a teacher who is also a guardian, and two guardians of siblings with different
  payers (`tests/access` fixture memberships).

## Automated checks

| Check | Command | Proves |
|---|---|---|
| Money parsing and the policy matrix | `cargo test -p domain` | integers only, RecordTuition, AdjustCharges, ApproveAboveLimit, ManageTuitionSettings |
| Ledger invariants and functions | `cargo test -p access-tests --test access -- tuition_ledger::` | allocation limits, credit, reversal once, refund ≤ credit, limit rule, preview hash |
| Access and isolation | `cargo test -p access-tests tuition` | school B, teacher, non-payer guardian, sibling under another payer, ended link, administrator without grant; `APP_CALLABLE_FUNCTIONS` up to date |
| Demo template | `cargo test -p access-tests demo_template` | every new table filled; overdue list not empty on the visit day |
| Web pages | `npx playwright test tests/e2e/tuition/` | the scenarios below, RTL, phone and desktop widths |
| Budget | `cargo test -p access-tests --test access -- tuition_budget::` | follow-up list, payer account and reconciliation stay within 5 queries after `begin_request` |

## Scenarios (by hand or in e2e)

1. **Charges (US1)**. As the finance officer, add a 12,000 DA tuition charge for a child, then a
   2,000 DA discount. The charge shows 10,000 DA due, with the discount's approver and reason. Set
   the limit to 1,000 DA as the director: the finance officer's 2,000 DA discount is now refused
   with `above_approval_limit`, and the director's is accepted.
2. **Generation (US1)**. Create a fee schedule for a programme and preview next month. Each enrolled
   child appears with payer, amount and due date. A child without a payer is marked "no payer" and
   is not posted. Post the preview. Previewing again shows "already charged". Change a child's payer
   from next month (002), preview the month after: the new payer appears, and earlier charges keep
   the former payer.
3. **Payment (US2)**. On the payer's account, record 4,000 DA cash against the 10,000 DA charge.
   6,000 DA is outstanding. Record one payment split across two siblings' charges. Record 3,000 DA
   that is not yet allocated: it shows as credit, then allocate it.
4. **Correction (US3)**. Reverse the 4,000 DA payment without a reason: refused. With a reason, and
   a replacement of 3,500 DA: 6,500 DA outstanding, and both payments are visible and linked on the
   finance account. Refund 500 DA of credit with a reason.
5. **Follow-up (US5)**. Open `/finance/tuition`: the default filter is overdue, sorted by overdue
   amount, with the three figures above it. Toggle "by student". Filter by group, month and payer
   name typed without diacritics. Open reconciliation for today: cash and transfers totalled
   separately, the reversal counted negative.
6. **Homes**. The director's balances block and the finance officer's due and recent-payments
   blocks show the same figures as the follow-up list.
7. **Statement (US4)**. As payer A, open the statement: only A's charges and payments, with the
   reversed payment marked and its replacement linked. As the non-paying other parent without the
   flag, no amounts on the child page, and أمين is not on their statement. Grant `can_see_charges` (002): that
   child's charges appear, never the payer's payments or credit. As payer B (sibling), nothing of
   A's.
8. **Negative access**. A teacher, including the teacher who is also a guardian (in the teacher
   membership), and the administrator without `tuition` get 403 on `/finance/tuition` and on the
   API. School B's finance officer gets 404 on school A's payer and charge ids.
9. **Second school**. In the fixture school with `currency_minor_units = 3` and Arabic-Indic digits,
   enter `1250.5`. It is stored as 1,250,500 minor units and shown with the school's digits and
   currency.
