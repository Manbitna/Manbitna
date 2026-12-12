# Implementation Plan: Family Tuition, Payments and Receipts (web and API milestone)

**Branch**: `006-family-tuition-web` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-family-tuition/spec.md`, scope of the founder's
decision of 2026-12-10 (spec, Clarifications).

## Summary

The school can now charge families, record what they pay, correct mistakes without rewriting
history, and see at a glance which students have not paid. Every user story is built on the web and
in the JSON API. Receipt documents (FR-008, FR-009, FR-011) and the Android and iPhone screens are
later milestones.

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
| Receipts deferred (Principle V "receipts uniquely numbered") | Founder decision 2026-12-10 | No receipt is issued in this milestone, so no number can be reused or skipped. Payments are kept insert-only, so receipts can number them later in the order they were recorded |
