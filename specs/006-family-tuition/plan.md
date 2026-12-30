# Implementation Plan: Family Tuition, Payments and Receipts (web and API milestone)

**Branch**: `006-family-tuition-web` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-family-tuition/spec.md`, scope of the founder's
decision of 2026-12-10 (spec, Clarifications).

## Summary

The school can now charge families, record what they pay, correct mistakes without rewriting
history, and see at a glance which students have not paid. Every user story is built on the web and
in the JSON API. Receipt documents (FR-008, FR-009, FR-011) and the Android and iPhone screens are
later milestones. The receipts milestone (2026-12-15) is planned in the last section of this file.

The money lives in five insert-only tables: charges with their instalments, charge adjustments,
payments (with reversals and refunds as payment rows), and allocations. A fee schedule table drives
the monthly generation. Balances and statuses are never stored: they come from two dated SQL reads.
The writes that touch several rows run in SQL functions that lock the payer and check the ledger
rules. Access is the existing `tuition` grant and the guardian link flags, enforced in the policy
crate and again by row-level security. The follow-up page at `/finance/tuition` (the area 001
already reserves) lists charges by status, overdue first, with the school's totals above it.
Details are in [research.md](research.md).

## Technical Context

**Language/Version**: Rust (stable, edition 2024) on Cloudflare Workers.

**Primary Dependencies**: Askama + htmx, axum, tokio-postgres, Fluent. No new dependency.

**Storage**: Postgres on Neon. One migration, `0065_tuition.sql`: seven tables, four enums, a
settings trigger, and thirteen app-callable functions, plus the demo migration `D007` ([data-model.md](data-model.md)).

**Testing**: `cargo test` (domain money and policy matrix; db ledger invariants against the fixture
schools; `tests/access` isolation, the relationship matrix, `APP_CALLABLE_FUNCTIONS` and the demo
template), Playwright (`tests/e2e/tuition/`), and a request budget test.

**Target Platform**: Web (office desk on desktop, guardian pages on the phone) and the JSON API.

**Project Type**: Web service with server-rendered pages and a JSON API.

**Performance Goals**: Each page and endpoint uses at most five queries after `begin_request`. The
follow-up list is one query (rows plus window totals), the payer account two, and reconciliation
one. Every write is one function call plus its audit row in the same transaction. All of it fits
10 ms of CPU and 50 subrequests, and a budget test checks the follow-up list for a school of 150
students and 12 months of charges.

**Constraints**: One school per request (row-level security); integers only for money; insert-only
money rows; access re-checked on every read; Arabic first and RTL; no hard-coded strings.

**Scale/Scope**: Pilot school, about 100 students and 70 payers, 12 monthly charges a year each, and
about 1,500 payments a year. Five user stories, 17 web routes, 21 API operations.

## Constitution Check

*Gate before Phase 0, re-checked after Phase 1: passes, with one recorded exception (parity, below).*

- **I. Arabic first**: every label, status word, problem title and form error goes into
  `locales/{ar,fr,en}.ftl`. Amounts are isolated with `<bdi>` and shown in the school's digits. An
  Arabic review of the finance pages is a task. The receipt review of SC-005 moves with the
  receipts.
- **II. One tenant**: every table uses `app.enable_tenant_rls`, and the functions read the school
  only from `app.current_school_id()`. `tests/access` checks that school B's finance officer reads,
  allocates, reverses and generates nothing of school A.
- **III. Verified relationships**: finance reads need `tuition` (ViewTuition, existing). Writes need
  the new `RecordTuition`, adjustments `AdjustCharges` (director, finance officer and administrator, FR-004),
  adjustments above the limit `ApproveAboveLimit`, and the limit `ManageTuitionSettings`. Guardians read through the payer link or `can_see_charges`, re-checked
  at read time in the policy and in row-level security. Negative tests: teacher who is a parent,
  sibling under another payer, non-payer without the flag, link ended, administrator without the
  grant, other school ([R8](research.md#r8-access)).
- **IV. History**: no `UPDATE` or `DELETE` on money rows. Corrections are reversals, adjustments
  and refunds with actor, time and reason. Every write adds an `audit_events` row in the same
  transaction.
- **V. Money**: `bigint` minor units, explicit allocations, unapplied credit, no link to pay
  (FR-017: no pay table exists or is touched). Receipt numbering is deferred with the receipts.
  The closed period arrives with 007 (spec clarification).
- **VI. Per-school configuration**: the currency, its minor units, digits, the approval limit,
  schedules and due days are all per school. The second fixture school (3 minor units, other
  digits) is in the db and e2e tests.
- **VII. Phone first**: guardian pages work on the phone. The finance desk is desktop-first and
  still usable on a phone (tables scroll, forms stack).
- **VIII. Simplicity**: no journal layer, no approval queue, no stored balances. Reuses the area
  route, the homes sections, the settings page, the 002 search and the 002 payer links.
- **Data protection**: no new personal-data field. The payer is an existing guardian, and amounts
  are not personal data under 002's rules. Contact numbers stay behind `contact_visibility`.
- **Repo rules (AGENTS.md)**: demo data in `tools/seed/src/demo/tuition.rs` in the same change.
  New functions are revoked from `PUBLIC`, granted to `manbitna_app` and added to
  `APP_CALLABLE_FUNCTIONS`. There is no Android screen, so no iPhone screen is owed (parity below).

## Project Structure

### Documentation (this feature)

```text
specs/006-family-tuition/
├── spec.md                  # amended 2026-12-10 (scope)
├── plan.md                  # this file
├── research.md              # R1 to R13
├── data-model.md            # tables, dated reads, functions, demo content
├── quickstart.md            # validation walkthrough
├── contracts/
│   ├── web-routes.md
│   └── openapi.yaml
├── checklists/requirements.md
└── tasks.md                 # /speckit-tasks
```

### Source Code (repository root)

```text
migrations/0065_tuition.sql                        # tables, enums, RLS, settings trigger, functions
migrations/demo/D007_tuition_months.sql            # demo copies move period_month by whole months
crates/domain/src/money.rs                         # NEW: parse and split minor units (tests)
crates/domain/src/policy.rs                        # RecordTuition, AdjustCharges, ApproveAboveLimit, ManageTuitionSettings; matrix
crates/db/src/tuition/{mod,reads,writes}.rs        # NEW: typed calls to the functions and dated reads
crates/app/src/tuition.rs                          # NEW: shared by web and API (filters, forms, problems)
crates/app/src/web/finance/{mod,follow_up,payers,charges,schedules,generate,reconciliation}.rs  # NEW
crates/app/src/web/areas.rs                        # tuition route moves to web/finance
crates/app/src/web/family/{child,statement}.rs     # statement section; NEW statement page
crates/app/src/web/admin/settings.rs               # tuition tab (approval limit)
crates/app/src/homes.rs                            # BALANCES, DUE_INSTALMENTS, RECENT_PAYMENTS data
crates/app/src/nav.rs                              # guardian "الرسوم" item; finance sub-navigation
crates/app/src/render.rs                           # format_amount
crates/app/src/api/tuition.rs                      # NEW: the openapi.yaml operations
crates/app/src/api/family.rs                       # statement and child charges
crates/app/templates/finance/*.html                # NEW
crates/app/templates/family/{child,statement}.html
crates/app/templates/homes/*.html                  # blocks
locales/{ar,fr,en}.ftl
tools/seed/src/demo/tuition.rs                     # NEW
tests/access/src/lib.rs                            # TENANT_TABLES, APP_CALLABLE_FUNCTIONS
tests/access/tests/{tuition,tuition_budget}.rs     # NEW: isolation, relationship matrix, query budget
crates/app/tests/tuition_us{1..5}.rs               # NEW: scenarios through the web and API
tests/e2e/tuition/*.spec.ts                        # NEW
```

**Structure Decision**: The existing crate layout. Domain rules for money and access go in
`domain`, SQL in `db`, pages and API in `app`. A `web/finance` module holds the desk pages, and
007 will add teacher pay next to it.

## Delivery slices

1. **Ledger base**: migration, money parsing, policy actions, db layer, access and isolation tests.
   Nothing visible yet.
2. **US1 Charges**: single charge, opening balance, instalments, adjustments with the limit, fee
   schedules, generation preview and post, the limit setting.
3. **US2 Payments**: payer account, record and allocate, credit.
4. **US3 Corrections**: reversal with replacement, refund.
5. **US5 Follow-up**: the follow-up list and its by-student view, reconciliation, home blocks. This
   is the page the founder asked for. It can be shown after slice 3, because it only reads.
6. **US4 Statement**: child page section, statement page, guardian navigation item.
7. **API** for slices 2 to 6, matching `contracts/openapi.yaml`, with contract tests.
8. **Demo and polish**: demo data, Arabic review, e2e on phone and desktop widths, budget test,
   `specs/README.md` status.

## Risks

- **Derived balances at scale**: fine for the pilot. If a school reaches thousands of students, add
  a per-charge projection maintained by the functions. That is a recorded upgrade path, not built
  now.
- **Payer ambiguity**: two payer links on one child on the same day. Resolved by priority and shown
  in the preview (R6). Founder confirmation is a task.
- **Limit default 0**: until the director sets it, every adjustment needs the director. That is the
  safe default, and it is shown on the adjustment form.
- **Demo copy dates**: D001 shifts dates by whole weeks, so `D007` redefines `app.demo_make_copy`
  to move `period_month` by months. A later change to D001's function must keep that case.

## Complexity Tracking

| Exception | Why needed | Simpler alternative rejected because |
|---|---|---|
| Finance desk and guardian statement are web-only in this milestone (constitution "Parity"); closed 2026-12-12 by [022](../022-phone-app-readiness/spec.md) FR-007 | Founder decision 2026-12-10: get the follow-up view to the school first. The office desk is desktop-first (Principle VII). The JSON API ships now, so the native screens only need clients | Building Android and iPhone now about triples the change. The guardian statement on the phone is the first item of the native milestone |
| ~~Receipts deferred (Principle V "receipts uniquely numbered")~~ closed by the receipts milestone below | Founder decision 2026-12-10 | No receipt was issued in the first milestone. The receipts milestone numbers existing payments in the order they were recorded (research R14) |

---

# Receipts milestone (FR-008, FR-009, FR-011)

**Date**: 2026-12-15 | **Spec**: [spec.md](spec.md) (layout approved 2026-12-15, US2 scenarios 3, 5 to 7,
US4 scenario 2, SC-004, SC-005) | **Decisions**: [research R14 to R21](research.md#r14-one-immutable-receipt-per-payment-numbered-inside-the-payments-transaction)

## Summary

Every payment gets a numbered, immutable receipt in the transaction that records it. The receipt
freezes the school identity, the payer, and each pupil's name and group of the billed period.
Amounts and dates stay in the insert-only ledger rows. The finance desk prints it on one A5
landscape page from an HTML document built on the existing design-system component. The first desk
print is the original and every later print, on-screen view or guardian download is a copy. A
reversed payment's receipt carries a reversal mark and the replacement's number. Only finance and
the payer can read a receipt. The JSON API returns the receipt as data, for the native apps to
draw later. A server-built PDF (research R22) is cached in a private bucket for sharing and for the apps; it is gated by a CPU spike and is built off the request path.

## Technical Context

**Language/Version, dependencies**: as above. One new crate for the PDF (candidate `krilla`, shaping by `rustybuzz`, already in the lockfile through the brand tool), added only if the spike gate of R22 passes. Arabic words for amounts are written in `domain` (research R18).

**Storage**: Migration `0072_tuition_receipts.sql` (next free number at implementation): three
tables (`receipts`, `receipt_lines`, `receipt_prints`), one enum, one column on `tuition_settings`,
the backfill of existing payments, one changed and seven new app-callable functions (the demo copy needs no migration) ([data-model.md](data-model.md#receipts-milestone-fr-008-fr-009-fr-011)).

**Testing**: `cargo test` (domain: amount in words against reviewed phrases, digit and month
formatting; db: numbering is gap-free under concurrent payments and rollbacks, immutability, the
original-then-copy rule, backfill order; `tests/access`: isolation, the receipt access matrix, new
functions in `APP_CALLABLE_FUNCTIONS`, demo template), Playwright (print layout at A5 landscape
for the single-month, split-payment and long-list cases, in monochrome, plus a second school with
other branding and digits), and the request budget test.

**Performance Goals**: The receipt page is one call to `app.tuition_receipt` plus one for the
shell. The desk print is one write function and one read. Recording a payment stays one function
call (the receipt is issued inside it) plus one queue message. The PDF is built in a queue consumer
and read from R2 on download, never built in a page request. Each invocation fits 10 ms of CPU and
50 subrequests, which the spike gate proves before the PDF is built.

**Constraints**: A PDF build within 10 ms of CPU or no server PDF (gate); the PDF bucket is private and
never linked; gap-free numbers per school; receipt rows insert-only; the shown group and address
are those at issue; access re-checked on every view, download, print and API read; one A5
landscape page for a standard payment; legible in monochrome.

**Scale/Scope**: About 1,500 receipts a year. Three web routes, one API operation.

## Constitution Check

*Gate before Phase 0, re-checked after Phase 1: passes. The parity exception is renewed.*

- **I. Arabic first**: all labels, marks («نسخة», «ملغى»), problem titles and the amount in words
  are in the catalogs, Arabic as source. Digits, month names and currency follow the school.
  `checklists/arabic-review.md` gains a receipt section: the layout of the approved sample, words
  for the tested amounts, and an actual printed copy (SC-005) in the single-month and
  multi-child cases.
- **II. One tenant**: the three tables use `app.enable_tenant_rls`; the number lock key includes the
  school; school B reads and prints nothing of school A and numbers its own receipts from 1.
- **III. Verified relationships**: `ViewReceipt` for finance; the payer guardian reads their own
  payments' receipts only. Negative tests: guardian with `can_see_charges` only, the other parent,
  a payer of a sibling, a teacher who is also a guardian, an administrator
  without `tuition`, the other school ([R19](research.md#r19-legal-identifiers-and-access)).
- **IV. History**: no `UPDATE` or `DELETE` on receipt rows; a correction never edits a receipt, it
  adds a reversal and a replacement with its own receipt. Prints and downloads are audited.
- **V. Money**: receipts are uniquely numbered per school and immutable, a reprint keeps the number
  and is marked a copy. Unapplied credit is shown apart and never given a pupil or month. Totals
  tie to the one amount received.
- **VI. Per-school configuration**: currency, minor units, digits, month names, branding, contact
  details and legal identifiers all come from the school, as at issue. The second fixture school is
  in the db and e2e tests.
- **VII. Phone first**: the guardian receipt page is readable on a phone and prints from it; the
  desk print is desktop-first.
- **VIII. Simplicity**: no counter table, no per-receipt template editor, no signed links. Reuses the
  document component, print stylesheet, payment functions and the queue pattern. The PDF adds a
  renderer, a queue and a private bucket at the founder's request, recorded in Complexity Tracking.
- **Data protection**: the receipt repeats data finance already reads (payer, pupil, group). No new
  personal field. Legal identifiers are the school's, not a person's.
- **Repo rules (AGENTS.md)**: demo data in `tools/seed/src/demo/tuition.rs`; new functions revoked
  from `PUBLIC`, granted to `manbitna_app` and added to `APP_CALLABLE_FUNCTIONS`; the PDF queue and
  private bucket are OpenTofu in `infra/` (staging, demo, production), nothing by hand; no way to
  send out of the product is added (a download only), so no demo port; the Android and iPhone receipt screens are owed
  together (017 FR-003) and recorded below.

## Project Structure (changes)

```text
migrations/0072_tuition_receipts.sql                # tables, enum, RLS, backfill, functions, settings column
crates/domain/src/amount_words.rs                   # NEW: Arabic words for amounts, currency table (tests)
crates/domain/src/policy.rs                         # ViewReceipt; matrix
crates/db/src/tuition/receipts.rs                   # NEW: receipt read, print, identifiers
crates/db/src/tuition/writes.rs                     # record_payment returns the receipt
crates/app/src/tuition/receipt.rs                   # NEW: receipt to ReceiptView, shared by web and API
crates/app/src/web/finance/receipts.rs              # NEW: view and print
crates/app/src/web/finance/payers.rs                # receipt number and print action on payments
crates/app/src/web/family/statement.rs              # receipt links, guardian receipt page
crates/app/src/web/finance/settings.rs              # legal identifiers on the tuition tab
crates/app/src/api/tuition.rs                       # getReceipt, receiptId on Payment
crates/app/templates/components/receipt.html        # NEW: receipt header, highlight, signature, continuation
crates/app/templates/finance/receipt.html           # NEW
crates/app/src/tuition/receipt_pdf.rs               # NEW: ReceiptView to PDF, subset font (after the spike)
crates/app/src/jobs/receipt_pdf.rs                  # NEW: queue consumer, R2 write, variants
infra/ (staging, demo, production)                  # RECEIPTS_QUEUE with dead-letter, private RECEIPTS_BUCKET, bindings
spikes/receipt-pdf/                                 # throwaway CPU and bundle measurement (R22 gate)
static/css/receipt.css                              # NEW: page-only receipt layout (keeps product CSS under 25 KB)
static/css/print.css                                # @page a5l (A5 landscape, 10 mm)
locales/{ar,fr,en}.ftl
tools/seed/src/demo/tuition.rs
tests/access/src/lib.rs, tests/access/tests/tuition_receipts.rs
crates/app/tests/tuition_receipts.rs, tests/e2e/tuition/receipts.spec.ts
```

**Structure Decision**: as the first milestone. The document stays one component for every
printable (statements and month-end outputs reuse it later); the receipt-specific parts live behind
the `receipt` kind.

## Delivery slices

1. **Numbering and storage**: migration, backfill, issue-in-record-payment, db layer, policy,
   isolation and gap-free tests. Payments already show their number in the payer account.
2. **Document**: `amount_words`, `ui::DocumentData` and component changes, print CSS, the finance
   receipt page and print action, copy and reversal marks. The first thing the school can see.
3. **Guardian and settings**: guardian receipt page and statement links, legal identifiers on the
   settings tab.
4. **API**: `getReceipt`, `receiptId` on payments, contract tests.
5. **Server PDF**: the spike gate first, then (only on a pass) infra, renderer, consumer, download
   routes and `getReceiptPdf`. Slices 1 to 4 do not depend on it.
6. **Demo and polish**: demo data, Arabic review and printed copy (SC-005), e2e, budget, README
   status.

## Risks

- **Amount in words** is the most likely place for a wrong Arabic phrase. Mitigation: a small
  currency table, a reviewed test list, and omission instead of approximation (R18).
- **Browser print differences**: A5 landscape and page-break rules vary by browser and printer
  driver. Mitigation: Playwright checks the page count of the three sample cases in Chromium, and
  the SC-005 check is on a real printer.
- **Backfill**: receipts for payments recorded before the milestone use today's school details and
  are always copies. Acceptable for the pilot, recorded in R14.
- **Server PDF may not fit the free tier**: 10 ms of CPU per invocation, queue consumers included.
  The spike decides before any other PDF work. On a fail, the options (Workers Paid, native-only,
  or Save as PDF only) are the founder's, and slices 1 to 4 already meet FR-011 through printing.
- **Two renderers can drift**: one `DocumentData`, a golden text test and the printed review of
  both (R22).
- **School-wide lock**: payments serialise during the few milliseconds of numbering. Fine at the
  pilot's volume.

## Complexity Tracking (receipts)

| Exception | Why needed | Simpler alternative rejected because |
|---|---|---|
| Android and iPhone receipt screens come later (constitution "Parity"), tracked in [022](../022-phone-app-readiness/tasks.md) | The JSON API ships the receipt now and the web document is the desk's need | Building both native screens now would add two clients for a page the desk prints. 022 FR-007 keeps the native milestone |
| PDF renderer, `RECEIPTS_QUEUE` and a private bucket for the server PDF (Principle VIII) | Founder request 2026-12-15: a file to share and for the apps to fetch | Building in the request breaks the CPU budget; a vendor service would send school data out of the platform. Gated by a spike, so a failing result removes the cost |
| Receipts are issued with the payment, not on request | One receipt per payment keeps numbering gap-free and removes a "not yet issued" state | Issue on first print would leave payments without numbers and race between printers |

# Usability audit plan (2026-12-29, issue 166)

No new table or dependency. `app.tuition_record_payment` takes the payment's id from the request (FR-018), under
the payer lock, so a repeat, even a concurrent one, finds the first payment. The desk form reuses the
GET fill through htmx. The by-family view groups `FOLLOW_VIEW`; phone numbers come only through
`app.reveal_contact_number`; reminder text is worded on the server and only pre-fills 031's field.
