# Research: Family Tuition (006), web and API milestone

Decisions taken while planning on 2026-12-10. Scope: every user story on the web and the JSON API.
Receipt documents (FR-008, FR-009, FR-011) and the native screens were deferred (spec, session
2026-12-10). The receipts decisions are R14 to R21, at the end of this file.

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

# Receipts milestone (FR-008, FR-009, FR-011)

Decisions taken on 2026-12-15 against the layout approved in [spec.md](spec.md#arabic-receipt-layout-fr-008-fr-009-fr-011).
They close the deferral of 2026-12-10 for the receipt documents. The native receipt screens stay
with [022](../022-phone-app-readiness/tasks.md) (R20).

## R14. One immutable receipt per payment, numbered inside the payment's transaction

- **Decision**: `app.tuition_record_payment` also inserts one `receipts` row for every payment of
  kind `payment`, in the same transaction. Reversals and refunds get no receipt: reversals change
  how the original is shown (R17), not what it says, and cash refund vouchers («وصل استرجاع») are
  deferred until requested. Allocating existing unapplied credit to a later charge produces no new
  receipt (cash was already receipted once); the payer's statement is the proof of that settlement.
  The number is the school's next integer,
  `coalesce(max(number), 0) + 1` under a transaction-level advisory lock on the school
  (`pg_advisory_xact_lock(hashtextextended('receipt:' || school_id, 0))`), with `UNIQUE (school_id,
  number)` as the backstop. There is no counter table, so there is nothing to `UPDATE`.
- **Rationale**: A rolled-back payment rolls back its number, so numbers have no gaps (SC-004,
  Principle V) without a "reason for the gap" record. Insert-only fits Principle IV. About 1,500
  payments a year makes a school-wide lock a non-issue.
- **Alternatives**: a Postgres `SEQUENCE` per school (skips numbers on rollback, so it breaks
  SC-004, and cannot be created per school without DDL at run time); a counter row (needs
  `UPDATE`); issuing the receipt on first print (a payment would have no number until someone
  prints it, and two printers could race).
- **Existing payments**: the migration backfills one receipt per existing `payment` row, numbered
  in `(created_at, id)` order, with `backfilled = true` and the school identity as it is on the
  migration day. A backfilled receipt shows no "original" print, because the paper that was handed
  over earlier carried no number. Its documents are always marked as copies.

## R15. The receipt freezes who and where; amounts and dates stay in the ledger rows

- **Decision**: `receipts.identity` (jsonb) freezes what can change later: school name, address,
  logo object key, contact details, legal identifiers, digit system, month-name style, currency,
  its minor units and the document language. `receipt_lines` freezes, per allocation, the pupil's
  name and the group of the billed period. The payer's name is frozen on the receipt. Amounts,
  `received_on`, method, reference, charge descriptions and periods are read from the immutable
  `payments`, `payment_allocations` and `charges` rows. Unapplied credit at issue is stored on
  the receipt (`credit_amount`), because later allocation changes the live credit.
- **Rationale**: Scenario 7 of US2: after a transfer between groups or a move, the copy shows the
  original group and address. Money rows are insert-only already, so copying them into a snapshot
  adds drift risk and no safety. The two sources agree because neither can change.
- **Group of the billed period**: the group the pupil was enrolled in on the charge's
  `period_month` (`group_enrolments`, `starts_on <= month_end` and `ends_on` null or after the
  first of the month; several matches, take the earliest start). For a charge without a period
  (`opening_balance`, `other`) use the payment date. No match: the line has no group, and the
  document omits the field (spec: "Omit an unknown group rather than guessing").
- **Logo retention**: `identity` freezes `logo_object_key`, not the image bytes. School logo
  uploads must therefore use immutable R2 keys and never overwrite or delete a key referenced by
  `receipts.identity`, so historical copies keep the logo of the day they were issued.
- **Alternatives**: a full jsonb snapshot of amounts and dates (a second copy that can disagree,
  and the demo copy function would have to shift dates inside json); recomputing everything live
  (breaks scenario 7 and the "school has moved" case).

## R16. Rendering: server-side HTML with a dedicated receipt component, printed by the browser

- **Decision**: The receipt is an HTML page built on `tuition::receipt::ReceiptView`,
  `components/receipt.html`, page-only `static/css/receipt.css` (loaded only on receipt pages so
  other product pages pay zero CSS cost), and `@page a5l` in `static/css/print.css`:
  - header per the approved layout: school name at the start, circular framed logo centred with
    the address directly below, receipt number at the end, diamond-centred divider rule, no title line;
  - a named page `a5l` (`@page a5l { size: A5 landscape; margin: 10mm }`);
  - a continuation rule: the table head and receipt number repeat on continuation pages, and the
    total and signature appear on the last page only.
  Every value is formatted by `tuition::receipt::view` as plain strings (digits, LRM after digit
  groups, whole amounts without trailing `.00`).
- **Rationale**: The design system already has the document component, light-only print tokens,
  greyscale rules and an Arabic review checklist for it. Server rendering is the only option that
  fits 10 ms of CPU: shaping Arabic in a Rust PDF library inside a Worker is not.
- **Alternatives**: a server-side PDF was rejected here for CPU and bundle size, then added by
  [R22](#r22-server-generated-pdf-built-off-the-request-path-cached-in-a-private-bucket); a
  headless-browser PDF (not available on Workers).

## R17. Copies, originals and reversal marks

- **Decision**: A `receipt_prints` row (insert-only) records each print. The finance desk prints
  with `POST …/receipts/{id}/print`. The function `app.tuition_print_receipt(p_receipt)` inserts
  a row and returns `original` when the receipt had no earlier row and was not backfilled, and
  `copy` otherwise (a unique partial index on `(receipt_id) WHERE kind = 'original'` settles a
  race: the loser becomes a copy). The on-screen view (`GET`) never records a print and always
  shows the copy mark. A guardian's view and download are always copies. The page shows the
  «نسخة» mark for copies and, whatever the kind, a «ملغى» mark naming the reversal date and the
  replacement receipt number when the payment has a reversal (state read from `payments`, so it is
  never stored on the receipt). A receipt of a reversed payment stays printable by finance.
- **Rationale**: FR-009 asks for the original number and a copy mark on a reprint. Marks derived
  from the ledger cannot drift. A GET that writes would let prefetching or a reload burn the
  "original".
- **Trade-off (paper jam / cancelled dialog)**: because `POST …/print` records the single
  `original` row before `window.print()` runs, cancelling the browser print dialog or a paper jam
  consumes the original and leaves subsequent prints marked «نسخة». Accepted for the pilot; if
  desk clerks hit this in practice, add a short same-actor retry window or rely on the school's
  wet stamp as the original mark.
- **Alternatives**: counting prints in a column (needs `UPDATE`); marking every print after the
  first by time window (guessing).

## R18. Amount in words

- **Decision**: `crates/domain/src/amount_words.rs` turns an amount in minor units into Arabic
  words, for the school's currency. It handles the full 0 to 999,999,999 range with Arabic number
  agreement (singular for 11 and above, dual with dropped «ن» in idafa before the counted noun
  such as «ألفا دينار» and «مليونا دينار», plural for 3 to 10, masculine units) and the
  currency's major and minor names from a small table: DZD, MAD, TND, EGP, AED, EUR, USD (SAR is left out until its minor unit is reviewed). On Arabic receipts the phrase closes with «فقط لا غير» (`receipt-words-phrase` in `locales/ar.ftl`), and whole amounts omit trailing `.00`. A
  currency not in the table, or a receipt in French or English, omits the «المبلغ بالحروف» line
  and shows only the figures. The line never shows an approximation.
- **Rationale**: The approved layout shows the words under the total. Words matter on paper because
  figures are easy to alter. Wrong grammar on a receipt is worse than no words, so the table is
  small and tested against a list of reviewed phrases (8,500, 9,000, 10,001, 1,250.50, 2 and 200).
- **Alternatives**: a crate (none handles the Maghreb currency names and RTL agreement); words in
  every language now (no French or English receipt request exists, and the school's default
  language is Arabic).
- **Open for the Arabic review**: the exact phrase for DZD minor units (سنتيم) when
  `currency_minor_units = 2`. The checklist `checklists/arabic-review.md` gains a receipt section.

## R19. Legal identifiers and access

- **Decision (identifiers)**: `tuition_settings.legal_identifiers` (jsonb array, at most five
  `{label, value}` entries, label 1 to 40 and value 1 to 60 characters) holds what the school wants
  printed (tax number, registration number). It is edited on the existing tuition tab of the school
  settings, by the same roles as the approval limit, and the receipt shows each entry. An empty
  list shows nothing. No legal field is invented, and no field is required.
- **Decision (access)**: A new policy action `ViewReceipt` for finance (same rule as `ViewTuition`).
  Row-level security on `receipts`, `receipt_lines` and `receipt_prints` follows `payments`: finance
  with `tuition`, or the payer guardian of the payment, and nobody else. `ViewChildCharges` and
  `can_see_charges` open no receipt, because a receipt shows the payer, the method and the other
  children of a split payment (spec: "Permission to view a child's charges alone does not grant
  access to the payer's receipt"). Every view, download, print and API read runs through
  `SECURITY INVOKER` reads, so the check is repeated each time and a revoked grant ends
  access on the next request. Access follows the `payments` rule, which names the payer guardian
  by person, so an ended payer link does not close it. Each print and each guardian download adds an audit row.
- **Alternatives**: a signed link for sharing (would outlive a revoked link; the "shareable"
  requirement is met by the saved file, R20).

## R20. Shareable as a document, and the native clients

- **Decision (amended 2026-12-15, see R22)**: Besides the print dialog, a server-generated PDF is
  planned, behind a spike gate. Until the gate passes, "shareable" means the browser's print
  dialog, whose "Save as PDF" output
  keeps Arabic shaping because the browser lays it out. The JSON API returns the receipt as data
  (`Receipt` in the contract), including every string the layout needs apart from labels, so the
  Android and iPhone apps can draw it with their own PDF renderers (`PdfDocument`,
  `UIGraphicsPDFRenderer`). Those screens are built in 022's native milestone, and the parity
  exception is recorded in Complexity Tracking.
- **Rationale**: Doing both web and native documents here would roughly double the work for the
  piece of FR-011 the founder can check on a printer this month.
- **Risk**: FR-011 says "shareable as a document". The founder asked on 2026-12-15 for a server PDF
  too: R22.

## R21. Demo and copies

- **Decision**: The demo template's payments get receipts by the same function, so the template
  holds numbered receipts for all of them. `app.demo_make_copy` needs no date handling for
  receipts (R15 keeps dates in the shifted ledger rows). `app.demo_copy_template` copies every table that has
  a `school_id` column, so the three new tables need no demo migration; the template holds one
  `receipt_prints` row so the coverage test sees every table. The demo build has no sender: sharing is the browser's
  print dialog, so no demo mailbox port is needed (AGENTS.md).

## R22. Server-generated PDF, built off the request path, cached in a private bucket

Added 2026-12-15 at the founder's request. The HTML print page (R16) stays the way to print at the
desk. The PDF is for sharing (a file the desk sends, a guardian saves) and for the native apps,
which can fetch it instead of drawing the receipt themselves (R20).

- **Decision (renderer)**: A Rust PDF writer that does its own Arabic shaping and bidi, compiled
  into the Worker (candidate: `krilla` with `rustybuzz`, which the repository already resolves for
  the brand tool). It draws from the same `tuition::receipt::ReceiptView` as the HTML, so the content has one
  source. The font is the IBM Plex Sans Arabic of `design/fonts/`, subsetted to the glyphs the
  receipt can show and embedded. Layout is A5 landscape with the approved header, continuation
  pages and signature box. Digits, month names and currency come from the school, as in the HTML.
- **Decision (when)**: Never inside a page request. `app.tuition_record_payment` queues one message
  on a new `RECEIPTS_QUEUE`; its consumer builds the PDF and writes it to a new **private** R2
  bucket (`RECEIPTS_BUCKET`, not the public logo bucket). Variants are keyed by
  `receipts/{school_id}/{receipt_id}/{variant}-v{layout}.pdf`, with `variant` = `copy` or
  `copy-reversed` (a shared file is always a copy; the reversal mark depends on state read at
  generation). A reversal queues the `copy-reversed` variant. Bumping the layout version
  regenerates on demand.
- **Decision (serving)**: `GET …/receipts/{id}/pdf` runs the same `SECURITY INVOKER` read as the
  page (R19), then streams the object from R2 with `Content-Type: application/pdf`,
  `Content-Disposition: attachment` (file name `receipt-{number}.pdf`) and `no-store`. If the
  object is not there yet it answers `202` with `Retry-After: 2` and queues the build, so a
  missing file heals itself (a lost queue message, a new layout version). The R2 key is never
  handed out; there are no signed links.
- **Spike gate (blocks the rest)**: free-tier CPU is 10 ms per invocation, queue consumers
  included, and a compressed Worker bundle is limited. Before building anything, a spike renders
  the approved sample receipt (single month) and a ten-pupil receipt in workerd and measures CPU
  time and bundle growth. **Pass**: each PDF in 10 ms of CPU, bundle still within the plan's limit,
  Arabic shaping identical to the approved `receipt.png` by eye and by text extraction. **Fail**:
  stop and bring the founder the options: (a) Workers Paid, which has a much higher CPU limit and is
  a billing change that is the founder's to make, (b) generate the PDF in the native apps only,
  (c) drop the server PDF and keep Save as PDF. Nothing else in R22 is built before the gate.
- **Rationale**: Receipts are immutable, so a PDF is built once per variant and then only read.
  That keeps the CPU cost off every request and makes a missing file harmless. Making the HTML
  and the PDF share `DocumentData` limits drift to layout, which a golden test covers.
- **Alternatives**: building the PDF in the request on first download (breaks the 10 ms budget the
  first time and under load); a headless browser (not on Workers); a PDF service (new vendor,
  receipt data leaves the platform: Principle II and data protection); storing the PDF as the
  receipt of record (the rows stay the source of truth, so a layout fix never needs a migration).
- **Risks**: the two renderers can drift. Mitigation: one `DocumentData`, a golden test of the
  extracted text of both for the sample cases, and the printed-copy review (SC-005) applied to the
  PDF too. Reversal and layout changes leave old objects in the bucket: harmless, because each key
  names its variant and version.
- **Demo**: the demo environment has its own bucket and queue binding; PDFs are built on demand
  from the demo copy's receipts. No demo mailbox: nothing is sent out of the product.

### R22 superseded (2026-12-23)

The founder chose Cloudflare Browser Run (headless Chrome) for every printable page, and to pay for
it when the free allowance is not enough. See `specs/045-printable-documents/`. A throwaway spike of
the Rust writer the same day drew one receipt in 1.6 ms and ten in 7.4 ms in Node on a Mac; it was
not measured on Cloudflare and was not kept.
