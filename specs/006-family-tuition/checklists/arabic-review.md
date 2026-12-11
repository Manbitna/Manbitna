# Arabic and RTL review: 006 Family tuition (T038)

## Automated checks

- The finance and statement templates hold no user-facing text, and every message they name exists in
  Arabic, French and English (`tests/e2e/tuition/no-hardcoded-strings.spec.ts`).
- The follow-up, a payer account, reconciliation and the statement are right to left with no sideways
  scrolling at phone and desktop widths (`tests/e2e/tuition/desk.spec.ts`, `statement.spec.ts`).
- A school with three decimals and Arabic digits stores and shows its own amounts
  (`crates/app/tests/tuition_us1.rs`).

## Human review by an Arabic-speaking school user

**Status: pending.**

Pages (finance officer or director):

- [ ] Follow-up list «من لم يدفع»: column names, status words, the three figures, filters, "by student"
- [ ] Charge page and new charge: kind, instalments, opening balance and its source
- [ ] Adjustment: discount, waiver, cancellation, correction; the approval limit and its refusal
- [ ] Fee schedules and monthly generation: preview states, "no payer", "already charged"
- [ ] Payer account, record payment, allocate credit
- [ ] Reversal with replacement, refund
- [ ] Payer picker and reconciliation (cash, transfer)
- [ ] Tuition block on the director and finance homes

Pages (guardian):

- [ ] Statement: balance, overdue, credit, charges with adjustments, reversed and replaced payments
- [ ] Charges section of a child's page

Amounts:

- [ ] Currency placement and digit grouping read naturally
- [ ] Negative amounts (refunds, reversals) are unambiguous right to left
- [ ] Dates and months are the school's month names

The printed receipt check (SC-005) belongs to the receipts milestone.
