# Tasks: Family Tuition (006), web and API milestone

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/web-routes.md](contracts/web-routes.md),
[contracts/openapi.yaml](contracts/openapi.yaml), [quickstart.md](quickstart.md)

**Scope**: every user story on the web and the JSON API. Receipts (FR-008, FR-009, FR-011) and
the Android and iPhone screens are deferred (spec, session 2026-12-10); amended 2026-12-12: they
are built in [022](../022-phone-app-readiness/tasks.md) T007 to T009.

**Tests**: Included. Constitution II and III require isolation and negative access tests. Principle V
requires ledger invariant tests. SC-001 and SC-003 are properties these tests check.

**Format**: `- [ ] T### [P?] [US?] Description with file path`. `[P]` means a different file with
no dependency on an unfinished task. Field rules are cited as `data-model.md Entity.field`.

## Phase 1: Setup

- [x] T001 Branch `006-family-tuition-web` from `main` at 44bcba36 (done in planning). Confirm
  that the highest migration is `0063_staff_teaching.sql` and the highest demo migration is
  `D005`, so the new ones were `0064` and `D006`; renumbered to `0065` and `D007` when 020 took those first.
- [x] T002 [P] Add the 006 keys to `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, with
  Arabic as the source text:
  - page titles: follow-up, payer account, charge, new charge, schedules, generate, reconciliation,
    statement, tuition settings;
  - the four statuses (`due`, `overdue`, `paid`, `waived`) and "partly paid";
  - the charge kinds, adjustment kinds, payment kinds and methods;
  - the filter labels and the three summary figures;
  - the preview states (`new`, `already_charged`, `no_payer`);
  - every problem code listed in `contracts/openapi.yaml`;
  - the guardian nav item `nav-tuition`;
  - the home sections `section-recent-payments` and `empty-recent-payments`.

## Phase 2: Foundational (blocks every story)

- [x] T003 Create `migrations/0065_tuition.sql` with:
  - the enums of data-model.md `charges.kind` (`charge_kind`), `charge_adjustments.kind`
    (`charge_adjustment_kind`), `payments.kind` (`payment_kind`) and `payments.method`
    (`payment_method`);
  - the tables, with every column rule in data-model.md:
    - `tuition_settings.approval_limit`, plus its trigger on `schools`, the backfill of existing
      schools, and the restrictive update policy for the director and the finance officer (as `attendance_settings` in 0028);
    - `fee_schedules.name`, `.amount`, `.due_day`, and `.programme_id`/`.group_id` (exactly one);
    - `charges.description`, `.period_month`, `.amount`, `.source_reference` and the unique
      generation index;
    - `charge_instalments.seq`, `.amount`;
    - `charge_adjustments.amount`, `.reason`, `.approver_role`;
    - `payments.amount`, `.reverses_id`, `.reason`;
    - `payment_allocations.amount`, `.reverses_allocation_id`;
  - composite foreign keys `(school_id, …)`, as in 0010;
  - indexes on `(school_id, payer_guardian_id)`, `(school_id, student_id)`, `(charge_id)` and
    `(payment_id)`;
  - `app.enable_tenant_rls` on each table, and the restrictive select and insert policies of
    research R8. The guardian branch uses `app.tuition_today()` with 0010's link predicate
    (data-model.md "Today, in row-level security");
  - `GRANT SELECT, INSERT` only (no `UPDATE` or `DELETE`), except `fee_schedules
    (archived_at, archived_by)` and `tuition_settings`.
- [x] T004 In `migrations/0065_tuition.sql`, write the thirteen functions of data-model.md "New SQL
  functions":
  - `app.tuition_today`, `app.tuition_charge_balances` and `app.tuition_payer_accounts`
    (`SECURITY INVOKER`, `STABLE`, status rules of research R5);
  - `app.tuition_preview_charges` and `app.tuition_post_charges` (R6, R7, hash check);
  - `app.tuition_add_charge`, `app.tuition_adjust_charge` (role and limit rules on
    `charge_adjustments.amount`), `app.tuition_record_payment`, `app.tuition_allocate`,
    `app.tuition_reverse_payment` (compensating `payment_allocations` rows) and
    `app.tuition_refund`.

  Each write takes the payer's `pg_advisory_xact_lock` (R2), raises the problem codes of
  `contracts/openapi.yaml` as `SQLSTATE` with a `code` detail, reads the school only from
  `app.current_school_id()`, and inserts its `audit_events` row (data-model.md "Audit"). Each
  function gets `REVOKE … FROM PUBLIC` and `GRANT EXECUTE … TO manbitna_app`.
- [x] T005 [P] Create `migrations/demo/D007_tuition_months.sql`. It replaces `app.demo_make_copy`
  with one added case: `charges.period_month` moves by whole months (data-model.md "Demo copies").
  Everything else stays identical to the current definition in D001 (copy it verbatim, then add
  the case).
- [x] T006 [P] Create `crates/domain/src/money.rs`:
  - `parse(input, minor_units) -> Result<i64, MoneyError>`, integer arithmetic only, accepting
    Western and Arabic-Indic digits and `.` or `٫`;
  - `split_even(amount, n)` for instalments.

  Unit tests: 0, 2 and 3 minor units, too many decimals, negative numbers, overflow, Arabic digits.
  Export it from `crates/domain/src/lib.rs`.
- [x] T007 [P] Add `Action::RecordTuition`, `AdjustCharges`, `ApproveAboveLimit` and
  `ManageTuitionSettings` (all on `Resource::School`) with the rules of research R8 in
  `crates/domain/src/policy.rs`. Extend the action matrix test: every role × `{no grant, tuition}`.
  Also check that the teacher, the student and the guardian are always denied, and that the
  administrator may record and adjust within the limit (founder decision 2026-12-10).
- [x] T008 Create `crates/db/src/tuition/{mod.rs,reads.rs,writes.rs}`: typed rows (`ChargeRow`,
  `Charge`, `Payment`, `Account`, `PreviewRow`, `Summary`, `MethodTotal`), a thin call per function,
  and a mapping from the functions' `code` detail to a `TuitionError` enum. `writes.rs` negates the
  positive reduction for discount, waiver and cancellation (`charge_adjustments.amount` in
  data-model.md). Register the module in `crates/db/src/lib.rs`.
- [x] T009 [P] Add `format_amount(minor, minor_units, digits, currency, tr)` to
  `crates/app/src/render.rs`. It renders `<bdi>`, uses the school's digits and grouping, and adds
  the localised currency symbol. Unit tests: DZD with 2 minor units, a 3-minor-unit currency, and
  Arabic-Indic digits.
- [x] T010 Update `tests/access/src/lib.rs`:
  - add the seven tables to `TENANT_TABLES`;
  - add the thirteen functions to `APP_CALLABLE_FUNCTIONS`;
  - add a fixture helper that gives school A and school B a fee schedule, charges and a payment.
- [x] T011 Create `tests/access/tests/tuition.rs`. In school A, school B's finance officer:
  - reads no row of the seven tables;
  - gets `not_found` from every write function called with school A's ids;
  - finds every function revoked from `PUBLIC`;
  - sees that tuition functions write only the 006 tables and `audit_events` (FR-017: no pay row
    is touched).

  Then, for each relationship case of research R8 (teacher who is also a guardian, sibling under
  another payer, non-payer with and without `can_see_charges`, a link ended yesterday at the
  school's local time, the administrator without `tuition`, the student), check that the rows
  visible through row-level security are exactly the expected ones.
- [x] T012 Create `tests/access/tests/tuition_ledger.rs`, ledger invariant tests against the fixture
  school:
  - allocation above the payment (`allocation_exceeds_payment`), above the outstanding amount and
    across payers;
  - reversing twice, reversing a reversal, a reversal without a reason;
  - a refund above the credit;
  - an adjustment below what was paid;
  - instalments that do not add up;
  - two concurrent payments for one payer (two connections) leave no over-allocation;
  - after a reversal, the paid amount from `app.tuition_charge_balances` is the same whether read
    as finance or as a `can_see_charges` guardian.
- [x] T013 Move the tuition route out of `crates/app/src/web/areas.rs` (keep `pay` there) into a new
  `crates/app/src/web/finance/mod.rs`. It holds the finance sub-navigation (follow-up, schedules,
  reconciliation) and a shared `guard(action)` that answers 403 like `areas::show`. Mount it in
  `crates/app/src/web/mod.rs`. Create `crates/app/src/tuition.rs`, shared by web and API:
  - filter parsing;
  - form structs with field errors;
  - `TuitionError` to `ProblemCode` and form error mapping.

**Checkpoint**: migrations apply, `cargo test -p domain`, `cargo test -p access-tests --test tuition_ledger` and `cargo test -p access-tests
--test tuition` pass, and nothing is visible yet.

## Phase 3: US1, set up what each family owes (P1)

**Goal**: finance creates charges, opening balances, instalments and approved adjustments, and
generates a month from a fee schedule after a preview.

**Independent test**: quickstart scenarios 1 and 2.

- [x] T014 [P] [US1] Write `crates/app/tests/tuition_us1.rs`, through the web routes:
  - a 12,000 DA charge with a 2,000 DA discount gives 10,000 DA due, with its approver and reason
    (scenario 1);
  - with the limit at 1,000 DA, the finance officer is refused `above_approval_limit` and the
    director is accepted;
  - the preview lists each child with payer, amount and due date, and marks the child without a
    payer (scenario 2);
  - posting twice charges once;
  - a payer change from next month gives that month's charge to the new payer, and earlier
    charges keep theirs (scenario 3);
  - a changed preview answers `preview_changed`;
  - a withdrawn child's remaining months are cancelled with a reason; past payments stay (spec edge
    case "withdraws mid-term");
  - the administrator without `tuition` gets 403.
- [x] T015 [US1] Create `crates/app/src/web/finance/charges.rs` and
  `crates/app/templates/finance/charge_new.html`:
  - `GET/POST charges/new`: student search (002), the student's payer links, kind, description,
    month, amount, due date, optional instalments that must add up (`charge_instalments.amount`
    in data-model.md), and the source reference for an opening balance
    (`charges.source_reference`);
  - `GET charges/{id}` with `crates/app/templates/finance/charge.html`: instalments, adjustments
    with approver and reason, allocations;
  - `POST charges/{id}/adjustments`: the form shows the limit and states that the director must
    record amounts above it (FR-004).
- [x] T016 [P] [US1] Create `crates/app/src/web/finance/schedules.rs` and
  `crates/app/templates/finance/schedules.html`: list, add (programme or group picker) and archive
  fee schedules (data-model.md `fee_schedules.name`, `fee_schedules.amount`,
  `fee_schedules.due_day`, `fee_schedules.programme_id`/`fee_schedules.group_id`).
- [x] T017 [US1] Create `crates/app/src/web/finance/generate.rs` and
  `crates/app/templates/finance/generate.html`:
  - `GET generate` shows the preview table with each row's state and the hidden hash;
  - `POST generate` posts. On `preview_changed` it re-renders the new preview with a notice.
- [x] T018 [P] [US1] Add a tuition tab to `crates/app/src/web/admin/settings.rs` with its
  template: `GET/POST /s/{slug}/{role}/admin/settings/tuition` for the approval limit, guarded by
  `ManageTuitionSettings`, entered with `money::parse` and audited.

## Phase 4: US2, record a payment at the desk (P1)

**Goal**: finance records a cash or transfer payment for a payer, allocates it across siblings'
charges, and holds the rest as credit. No receipt in this milestone.

**Independent test**: quickstart scenario 3.

- [x] T019 [P] [US2] Write `crates/app/tests/tuition_us2.rs`:
  - 4,000 DA against the 10,000 DA charge leaves 6,000 DA outstanding;
  - one payment split across two siblings' charges;
  - an unallocated 3,000 DA shows as credit, then is allocated;
  - an overpayment becomes credit, never a negative charge;
  - a payer's account never lists another payer's charges.
- [x] T020 [US2] Create `crates/app/src/web/finance/payers.rs` and
  `crates/app/templates/finance/payer.html`. `GET payers/{guardianId}` shows the payer's children,
  charges with status, payments (reversed ones marked and linked to their replacement), credit and
  totals, with two reads: `app.tuition_payer_accounts` and the payer's charges and payments.
- [x] T021 [US2] In `crates/app/src/web/finance/payers.rs`, add `GET/POST
  payers/{guardianId}/payments/new` with `crates/app/templates/finance/payment_new.html`:
  - date (default today), method, reference, amount (`payments.amount` in data-model.md);
  - one allocation line per open charge, pre-filled oldest due first;
  - the remainder shown as credit; a "spread the amount" button reloads the form (GET) with the
    amount spread oldest due first, so no htmx or JS island is needed;
  - on success, a redirect to the account.

  Also add `POST payers/{guardianId}/allocations` to allocate credit.

## Phase 5: US3, correct a payment without rewriting history (P1)

**Goal**: reversals with reason, a replacement payment, refunds from credit. Both references stay
visible to finance.

**Independent test**: quickstart scenario 4.

- [x] T022 [P] [US3] Write `crates/app/tests/tuition_us3.rs`:
  - correcting 4,000 DA to 3,500 DA gives 6,500 DA outstanding, with both payments visible and
    linked (scenario 1);
  - a reversal without a reason is refused (scenario 2);
  - a bounced transfer is reversed;
  - a refund of 500 DA of credit with a reason;
  - each of these leaves an `audit_events` row with actor, time and reason.
- [x] T023 [US3] In `crates/app/src/web/finance/payers.rs`, add:
  - `GET/POST payments/{id}/reverse` with `crates/app/templates/finance/reverse.html`: a required
    reason (`payments.reason` in data-model.md), and an option to go on to the payment form
    pre-filled from the original, sending `replaces_id` (`payments.replaces_id`);
  - `GET/POST payers/{guardianId}/refunds/new` with `crates/app/templates/finance/refund_new.html`.

## Phase 6: US5, follow up dues and reconcile cash (P2, the founder's request)

**Goal**: the admin sees which students have not paid, filters by status, month, group, programme
and payer, reconciles cash and transfers, and sees the figures on the homes.

**Independent test**: quickstart scenarios 5 and 6.

- [x] T024 [P] [US5] Write `crates/app/tests/tuition_us5.rs`:
  - over two days, five cash and two transfer payments plus one reversal give per-method daily
    totals, with the payments behind each and the reversal counted negative (scenario 1);
  - the overdue filter returns exactly the overdue charges with their payer (scenario 2);
  - "by student" groups them;
  - an Arabic name search without diacritics finds the payer;
  - the home figures equal the list figures.
- [x] T025 [US5] Add `follow_up(filter, today)` and `summary(today)` to
  `crates/db/src/tuition/reads.rs`. `follow_up` is one query over `app.tuition_charge_balances`
  joined to the student, the group on the due date and the payer, with window totals, sorted by
  overdue amount, keyset-paginated by 50, and the name filter using 002's normalised trigram
  search. Add `reconciliation(from, to)`: one query grouped by method with `json_agg` (research R10).
- [x] T026 [US5] Create `crates/app/src/web/finance/follow_up.rs` and
  `crates/app/templates/finance/follow_up.html`. This is the page at `GET finance/tuition`:
  - three figures, then the filter bar (default `overdue`), then the table: student, group, payer
    (links to the account), month, due, paid, overdue amount and status;
  - the "by student" toggle;
  - pagination;
  - add actions in the header band: record payment (pick a payer), new charge, generate.
  - It uses the 011/013 data table components.
- [x] T027 [P] [US5] Create `crates/app/src/web/finance/reconciliation.rs` and
  `crates/app/templates/finance/reconciliation.html`. `GET reconciliation?from&to` shows cash and
  transfers totalled separately, each followed by its payments.
- [x] T028 [US5] Show the tuition block (outstanding, overdue, collected this month, overdue link,
  last five payments) on the director and finance officer web home (`web/home.rs`,
  `templates/homes/director.html`), per contracts/web-routes.md "Homes". The home section ids in
  `homes.rs` and the API are unchanged.

## Phase 7: US4, a payer sees their own statement (P2)

**Goal**: a payer sees their charges, payments and balance. A non-payer sees amounts only with
`can_see_charges`, and only for that child.

**Independent test**: quickstart scenario 7.

- [x] T029 [P] [US4] Write `crates/app/tests/tuition_us4.rs`:
  - payer A's statement never shows payer B's charges or payments, including the sibling's
    (scenario 1);
  - a reversed payment is marked, with a reference to its replacement (scenario 2);
  - a non-payer without the flag sees no amounts and no nav item;
  - with the flag, they see the child's charges but not the payer's payments or credit;
  - a link that ended yesterday shows nothing.
- [x] T030 [US4] Fill the statement section of `crates/app/templates/family/child.html`, gated by
  `Child.statement` in `crates/app/src/family.rs`: the child's charges with status, adjustments and
  paid amount, from `app.tuition_charge_balances` under the guardian's row-level security.
- [x] T031 [US4] Create `crates/app/src/web/family/statement.rs` and
  `crates/app/templates/family/statement.html`. `GET /s/{slug}/guardian/statement` shows the
  payer's account from `app.tuition_payer_accounts` and the payer's rows, and answers 404 when
  the guardian is the payer of nothing. Add the statement action to the guardian home
  (contracts/web-routes.md "Guardian": a home action, not a navigation item).

## Phase 8: JSON API (all stories)

- [x] T032 Create `crates/app/src/api/tuition.rs` with every `/m/{membershipId}/tuition/*` operation
  of `contracts/openapi.yaml`, reusing `crate::tuition` and the `db::tuition` calls, and with
  problem codes as listed there. Mount it in `crates/app/src/api/mod.rs`.
- [x] T033 [P] Add `GET /m/{membershipId}/statement` and `GET
  /m/{membershipId}/children/{studentId}/charges` to `crates/app/src/api/tuition.rs`.
- [x] T034 Write `crates/app/tests/tuition_api.rs`: a contract test per operation (status codes,
  shapes against `contracts/openapi.yaml`, integer amounts), and the negative cases of T011
  through the API (403 or 404).

## Phase 9: Demo and polish

- [x] T035 Create `tools/seed/src/demo/tuition.rs` with the content of data-model.md "Demo
  template content", fictional and dated relative to the template's anchor week, and call it from
  `tools/seed/src/demo/mod.rs`. Extend `tests/access/tests/demo_template.rs`:
  - every new table is filled;
  - in a copy made today, the follow-up list as the finance persona has at least three overdue
    families;
  - `period_month` is still the first of a month.

  Add a "try" entry for the finance persona in `crates/app/src/demo/try_list.rs`.
- [x] T036 [P] Create `tests/access/tests/tuition_budget.rs`. With 150 students × 12 months, the
  follow-up list, the payer account and reconciliation each use at most five queries after
  `begin_request` (the pattern of `students_budget.rs`).
- [x] T037 [P] Create `tests/e2e/tuition/desk.spec.ts` and `tests/e2e/tuition/statement.spec.ts`:
  - the desk journey and the statement in a browser at phone and desktop widths, RTL (the other
    scenarios are covered over HTTP in `crates/app/tests/tuition_*.rs`);
  - scenario 9 (three decimals) over HTTP in `tuition_us1.rs`: no fixture school has it;
  - a timed desk payment, from opening the payer to the account showing the new balance, under 2
    minutes of scripted steps (SC-002, without the receipt).

  Add the new pages to the no-hard-coded-strings and RTL checks.
- [x] T040 Audited 2026-12-12 for the Android and iPhone screens (UX audit): the finance follow-up list is
  `GET /tuition/charges` (+ `GET /tuition/summary` for its figures), the desk payment is `GET
  /tuition/payers/{payerId}` then `POST /tuition/payments`, the guardian statement is `GET /statement`
  and `GET /children/{studentId}/charges`; all exist in `contracts/openapi.yaml` with contract tests in
  `crates/app/tests/tuition_api.rs`, so no endpoint is added. The home's fee figures and recent
  payments are in 012's `home/summary` (012 FR-052). Receipts stay deferred (FR-008, FR-009, FR-011).
- [ ] T038 Run the Arabic review of the finance and statement pages with
  `specs/006-family-tuition/checklists/arabic-review.md` (new; it lists the pages, labels and
  amounts to check). The printed receipt check (SC-005) moves to the receipts milestone.
- [ ] T039 Update `specs/README.md` with a 006 status paragraph:
  - built: what was built on the web and API;
  - deferred: receipts, the native screens and 007's closed periods;
  - pending: staging CPU measurement, the Arabic review and SC-001 reconciliation with the school.

  Then run `cargo test`, `cargo clippy` and the e2e suite.

## Dependencies

- Phase 2 blocks every story. T003 blocks T004, T008 and T010. T008 blocks every web and API task.
- US1 (Phase 3) comes before US2, because payments need charges. US3 needs US2.
- US5 only reads. It can start after Phase 2 against seeded rows, and it is demonstrable after US2.
- US4 needs US1 and US2 data, and US3 for its reversed-payment case.
- The API (Phase 8) follows the web task of each story, which shares `crate::tuition`.
- The demo data (T035) needs every write function. Its test fails until it is done (AGENTS.md).

## Parallel examples

- After T003 and T004: T005, T006, T007 and T009 together (different files).
- US1: T014 and T016 alongside T015. T018 is independent of T015 to T017.
- US5: T024 and T027 alongside T025 and T026.
- Polish: T036 and T037 together.

## Implementation strategy

1. **MVP**: Phases 1 and 2, then US1, US2 and US5, so the school can charge, record payments and
   see who has not paid. Show it to the founder at this point.
2. Then US3 (corrections), US4 (statement), the API, the demo data and polish.
3. One pull request for the milestone (AGENTS.md: through a PR to `main`), with commits per phase,
   e.g. `feat(006): payer account and desk payments (FR-006, FR-007)`.

---

# Receipts milestone (2026-12-15): FR-008, FR-009, FR-011

**Input**: [spec.md](spec.md) "Arabic receipt layout", [plan.md](plan.md) "Receipts milestone",
[research.md](research.md) R14 to R21, [data-model.md](data-model.md) "Receipts milestone",
[contracts/web-routes.md](contracts/web-routes.md), [contracts/openapi.yaml](contracts/openapi.yaml)
(`getReceipt`, `Receipt`), [quickstart.md](quickstart.md) scenarios 10 to 17.

**Scope**: receipt issue, numbering, document, print, copy and reversal marks, guardian access, API.
Not here: server-side PDF, refund receipts, the Android and iPhone screens (022).

**Tests**: Included (Principle III access tests, Principle V numbering and immutability).

## Phase R1: Foundation (blocks every story)

- [x] T041 Confirm the highest migration and demo migration on `main` and use the next numbers for
  `0072_tuition_receipts.sql` and `D008_tuition_receipts.sql` (names below assume 0072 and D008).
- [x] T042 [P] Add the receipts keys to `locales/{ar,fr,en}.ftl` (Arabic is the source): the
  layout labels of the spec («رقم الوصل», «اسم التلميذ ولقبه», «الفوج», «استلمنا من»,
  «حقوق التمدرس لشهر», «المبلغ المدفوع», «المبلغ بالحروف», «تاريخ الدفع», «طريقة الدفع»,
  «الإمضاء والختم»), the marks «نسخة» and «ملغى», unapplied credit, the print action, the legal
  identifier form and the problem `receipt_not_found`.
- [x] T043 Create `migrations/0072_tuition_receipts.sql` (data-model.md "Receipts milestone"):
  - enum `receipt_print_kind`; tables `receipts`, `receipt_lines`, `receipt_prints` with composite
    foreign keys, `UNIQUE (school_id, number)`, `UNIQUE (payment_id)`, the partial unique index on
    originals, `app.enable_tenant_rls`, and restrictive select and insert policies as `payments`
    (finance with `tuition`, or the payer guardian of the payment). `GRANT SELECT, INSERT` only;
  - `tuition_settings.legal_identifiers` and its column `UPDATE` grant;
  - functions `app.tuition_issue_receipt`, `app.tuition_print_receipt`, `app.tuition_receipt`,
    `app.tuition_receipts_for_payer`, `app.tuition_save_legal_identifiers`, and the change to
    `app.tuition_record_payment` (issues the receipt, takes the school advisory lock, group of the
    billed period by R15). Each revoked from `PUBLIC`, granted to `manbitna_app`, with the audit
    rows of data-model.md "Audit";
  - the backfill of existing payments in `(created_at, id)` order with `backfilled = true`.
- [x] T044 [P] Create `crates/domain/src/amount_words.rs` (R18): Arabic words for minor-unit
  amounts, the DZD, MAD, TND, EGP, SAR, AED, EUR and USD names, `None` for an unknown currency.
  Unit tests: 8,500, 9,000, 10,001, 1,250.50, 2 and 200 DA, zero, the 999,999,999 bound, 3-minor-unit
  currency. Export from `crates/domain/src/lib.rs`.
- [x] T045 [P] Add `Action::ViewReceipt` (finance rule of `ViewTuition`) to
  `crates/domain/src/policy.rs` and extend the matrix test: a guardian never gets it from
  `ViewChildCharges`, the teacher and student are denied.
- [x] T046 Create `crates/db/src/tuition/receipts.rs` (typed `Receipt`, `ReceiptLine`, `print`,
  `for_payer`, `save_legal_identifiers`), change `writes.rs` so `record_payment` returns the
  receipt id and number, and map the new problem codes.
- [x] T047 Update `tests/access/src/lib.rs` (`TENANT_TABLES` +3, `APP_CALLABLE_FUNCTIONS` +5 and the
  changed one) and create `tests/access/tests/tuition_receipts.rs` (add `mod tuition_receipts;` to
  `tests/access/tests/main.rs`):
  - school B reads and prints nothing of school A, and numbers its own receipts from 1;
  - the access matrix of R19: payer reads, `can_see_charges` only, other parent, sibling's payer,
    teacher who is a guardian, administrator without `tuition`;
  - no `UPDATE` or `DELETE` on the three tables;
  - numbers have no gaps across a rolled-back payment and concurrent payments;
  - first desk print is `original`, later ones and backfilled receipts are `copy`;
  - lines plus credit equal the amount; later allocations and reversal leave the receipt rows alone;
  - the group is the one of the billed period, and unknown when none.

## Phase R2: The document (US2 scenarios 3, 5 to 7)

- [x] T048 Extend `ui::DocumentData` in `crates/app/src/ui.rs` and
  `crates/app/templates/components/document.html` with the `receipt` kind: header per the approved
  layout (name at the start, centred logo with the address below, number at the end, no title),
  payer line, highlighted charge line, amount in words, signature box, legal identifiers and contact
  only when configured, a repeated header and number on continuation pages. Other document kinds
  render as before (check with the design-system document page).
- [x] T049 Add the `a5-landscape` page and the receipt rules to `static/css/print.css` (research
  R16): one page for a standard payment, `thead` and number repeat, total and signature on the last
  page, nothing carried by colour, 9 pt minimum.
- [x] T050 Create `crates/app/src/tuition/receipt.rs`: builds `DocumentData` from
  `app.tuition_receipt` with the school's digits, month names, currency and LRM after digit groups;
  uses the charged month, never the payment date; omits unknown group and unconfigured details;
  shows credit apart; adds copy and reversal marks (with the replacement's number).
- [x] T051 Create `crates/app/src/web/finance/receipts.rs` and `templates/finance/receipt.html`:
  `GET …/receipts/{id}` (copy, no write) and `POST …/receipts/{id}/print` (records the print,
  answers the page with auto-print). Add receipt numbers and the print action to the payer account
  and the post-payment confirmation. `Cache-Control: no-store`.
- [x] T052 [P] `crates/app/tests/tuition_receipts.rs`: scenarios 10 to 13 over HTTP (single month,
  split payment with credit, history after group and address change, reversal with replacement),
  and the budget (one read for the page).

## Phase R3: Guardian and settings (US4)

- [x] T053 Guardian receipt page `GET /s/{slug}/guardian/statement/receipts/{id}` and receipt links
  on the statement, in `crates/app/src/web/family/statement.rs`; 404 for everyone but the payer
  (scenario 14); audit `tuition.receipt.downloaded`.
- [x] T054 Legal identifiers on the tuition tab of the school settings
  (`crates/app/src/web/admin/settings.rs`): up to five label and value pairs, validated on the
  server, audited as `tuition.settings.updated`.

## Phase R4: API

- [x] T055 `getReceipt` and `receiptId` and `receiptNumber` on `Payment` in
  `crates/app/src/api/tuition.rs` as in `contracts/openapi.yaml`; contract tests in
  `crates/app/tests/tuition_api.rs` (finance and payer 200, other guardian 404, amounts are integers).

## Phase R5: Demo and polish

- [x] T056 Extend `tools/seed/src/demo/tuition.rs` (a split payment with
  credit, a reversed receipt with a replacement, an identity with legal identifiers). The demo
  template test and `crates/app/tests/demo_mailbox.rs` must pass: no sender is added.
- [x] T057 [P] `tests/e2e/tuition/receipts.spec.ts`: single-month, split and ten-pupil cases at A5
  landscape in Chromium (page count, continuation, RTL, light-token print), the guardian page on
  a phone width, and the second fixture school (`nour`, Arabic-Indic digits, EUR). Added
  `components/receipt.html` to `tests/e2e/tuition/no-hardcoded-strings.spec.ts`.
- [ ] T058 Run the receipt part of `checklists/arabic-review.md` on a real printer (SC-005, scenario
  16) and record the result in the checklist.
- [x] T059 Update `specs/README.md` (006 status: receipts built; native receipt screens and server
  PDF not built), and the task list of [022](../022-phone-app-readiness/tasks.md) with a pointer to
  `getReceipt`. Then run `cargo test`, `cargo clippy` and the e2e suite.

## Dependencies (receipts)

- T060 (the gate) blocks T061 to T066 and nothing else. T043 blocks T046, T047, T050 and T055. T044 blocks T050. T045 blocks T051 and T053.
- T048 and T049 block T051 and T057. T050 blocks T051, T053 and T055.
- Phase R2 is demonstrable on its own after R1: this is the part to show the founder.
- T056 needs `record_payment` from T043, and its test fails until done (AGENTS.md).

## Parallel examples (receipts)

- T042, T044 and T045 together; T048 and T049 together; T052, T054 and T057 once their pages exist.

## Implementation strategy (receipts)

1. R1 and R2 first (numbered, printable receipt on the desk), shown to the founder.
2. Then the guardian page and settings (R3), the API (R4), demo and polish (R5).
3. One pull request on top of the spec PR (AGENTS.md), commits per phase,
   e.g. `feat(006): issue numbered receipts with each payment (FR-008, FR-009)`.

## Phase R6: Server PDF (R22), only after the gate

- [ ] T060 **Spike gate**. In `spikes/receipt-pdf/` (throwaway, not shipped), render the approved
  single-month receipt and a ten-pupil receipt to PDF with the candidate renderer and a subset of
  IBM Plex Sans Arabic, in workerd. Record CPU time per PDF, compressed bundle size change and a
  visual and text-extraction comparison with `receipt.png`, in `research.md` R22. Pass: each PDF
  within 10 ms of CPU, bundle within limit, shaping correct. On a fail, stop and bring the options
  to the founder; skip T061 to T066.
- [ ] T061 [P] OpenTofu in `infra/` for staging, demo and production: `RECEIPTS_QUEUE` with its
  dead-letter queue and a private `RECEIPTS_BUCKET` (no public access, no custom domain), the
  Worker bindings, as the other queues (`infra/README.md`). Document it there.
- [ ] T062 Create `crates/app/src/tuition/receipt_pdf.rs`: `DocumentData` to PDF (A5 landscape,
  approved header, continuation with repeated header and number, signature box, subset font, copy
  and reversal marks). Add the dependency chosen by the spike. Tests: the same text as the HTML for
  the sample cases, one page for the single-month case, glyph coverage of the subset.
- [ ] T063 Create `crates/app/src/jobs/receipt_pdf.rs`: the queue consumer (build, write to R2 under
  the variant key, idempotent, retry and dead-letter as the other jobs), and queue the build from
  the payment and reversal handlers after commit.
- [ ] T064 Add `GET …/receipts/{id}/pdf` (finance) and `GET /s/{slug}/guardian/statement/receipts/{id}/pdf`:
  the R19 read first, then stream from R2 as an attachment, or `202` with `Retry-After` and queue
  the build. Audit `tuition.receipt.downloaded`. Add the download button to both receipt pages.
- [ ] T065 Add `getReceiptPdf` to `crates/app/src/api/tuition.rs` as in `contracts/openapi.yaml`;
  contract tests (200 with `application/pdf`, 202 then 200, other guardian 404, bucket key never
  returned).
- [ ] T066 Extend `tests/e2e/tuition/receipts.spec.ts` and `tests/access/tests/tuition_receipts.rs`
  for scenario 18, add the PDF to the printed review of T058, and update the demo bindings so the
  demo build builds PDFs from its copies (no sender added, `crates/app/tests/demo_mailbox.rs`
  still passes).

## Phase A: Usability audit (2026-12-29, issue 166)

- [X] T067 One payment per request: migration 0124, web `request`, API `requestId` (FR-018)
- [X] T068 Lines filled as the amount is typed, confirmation of a remainder, total and pay-all on the form (FR-007)
- [X] T069 Signed ledger rows, «المقبوض» apart from «المدفوع», live recent payments (FR-010)
- [X] T070 Receipts of a whole payment, one fallback mark, printed account with names and totals (FR-008, FR-012)
- [X] T071 Payer search by child, number and phone; by-family follow-up; draft and call (FR-014)
- [X] T072 Generation totals and skipped pupils, cash-up totals, limit message, shorter forms (FR-003, FR-004, FR-015)
- [X] T073 Balance on the student's record, web and API (FR-019)
- [X] T074 Android and iPhone: allocation, request id, confirmations, rows, by-family, contact, balance (017 FR-003)
