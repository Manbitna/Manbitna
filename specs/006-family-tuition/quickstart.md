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

## Receipts milestone (2026-12-15)

Same prerequisites. Extra fixtures: the second fixture school (3 minor units, Arabic-Indic digits,
its own logo and address), a payer with two children in different groups, and a payer guardian whose
link ended.

| Check | Command | Proves |
|---|---|---|
| Amount in words and formatting | `cargo test -p domain amount_words` | reviewed phrases for 8,500, 9,000, 10,001, 1,250.50, 2 and 200; omission for an unknown currency |
| Numbering and immutability | `cargo test -p access-tests --test access -- tuition_receipts::` | no gaps across rollbacks and concurrent payments, one receipt per payment, no update or delete, backfill order, original then copy |
| Access and isolation | `cargo test -p access-tests tuition_receipts` | school B, `can_see_charges` only, other parent, sibling's payer, ended link, teacher who is a guardian, administrator without grant; `APP_CALLABLE_FUNCTIONS` |
| Pages and API | `cargo test -p app --test tuition_receipts` | the document content, marks, guardian page, `getReceipt` |
| Print | `npx playwright test tests/e2e/tuition/receipts.spec.ts` | one A5 landscape page, continuation, RTL, monochrome, second school |
| PDF spike (gate) | `cargo run -p receipt-pdf-spike` (see `spikes/receipt-pdf/`) | CPU per PDF and bundle growth for the single-month and ten-pupil receipts in workerd |
| PDF build and golden text | `cargo test -p app receipt_pdf` | same text as the HTML for the sample cases, subset font covers every glyph, one A5 landscape page |

### Scenarios

10. **Single month (US2.5)**. Record 8,500 DA on 3 December 2026 against the November charge of a
    pupil in البراعم 2. Print from the payer account: «حقوق التمدرس لشهر نوفمبر 2026», pupil and
    group, 8,500 DA in figures and words, payment date in December, one landscape A5 page. The
    first print has no copy mark. Print again: the same number, marked «نسخة».
11. **Split payment (US2.2, US2.6)**. Record 9,000 DA with 5,000 DA and 3,500 DA on two siblings'
    charges: one receipt, each line with its pupil, group and period, 500 DA shown as unapplied
    credit, total 9,000 DA. Allocate the credit later: the receipt does not change.
12. **History (US2.7)**. Move the pupil to another group and change the school address. Open a copy:
    the original group and address. A new payment's receipt shows the new ones.
13. **Reversal (US4.2)**. Reverse the payment with a replacement: its receipt shows «ملغى» with the
    replacement's number, the replacement has the next number, and the payer sees both on the
    statement.
14. **Access**. The payer opens the receipt from the statement (a copy). The other parent, and a
    guardian with `can_see_charges` only, get 404, and so does school B's finance officer. End the
    payer link and reload: 404.
15. **Numbering**. Two finance officers record payments at the same time and one fails validation:
    numbers are consecutive. School B's first receipt is number 1.
16. **Print review (SC-005)**. On a real printer, print the single-month and split receipts in
    monochrome for each of the two schools, and have Arabic-speaking staff check layout, digits and
    dates (`checklists/arabic-review.md`).
17. **Long list**. A payment allocated across ten pupils continues onto a second page with the
    header and number repeated and the total on the last.
18. **PDF (R22, after the gate passes)**. Record a payment, wait a moment, then download the PDF from
    the receipt page: A5 landscape, the approved layout, «نسخة» mark, text selectable in Arabic. Ask for
    it before it is built: `202`, then `200`. Reverse the payment: the PDF shows «ملغى» and the
    replacement's number. As the other parent, or after the payer link ends: 404, and the bucket key
    is never in a response.
