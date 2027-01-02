# Implementation Plan: Monthly tuition from billing to reconciliation

**Feature** 068 · **Branch** `worktree/tuition-flow-mockups` · **Date** 2027-01-02 · **Revision** 1, proposed for review

[Specification](spec.md) · [Mockup walkthrough](../../design/mockups/068-tuition/NOTES.md) · [Research](research.md) · [Data model](data-model.md) · [Client contract](contracts/surfaces.md) · [OpenAPI](contracts/openapi.yaml) · [Reminder contract](contracts/reminders.md) · [Validation](quickstart.md)

## Summary

Extend the existing 006 tuition ledger and school office. Staff choose a pupil, enter an exact amount or use the slider, optionally include siblings and review one payment. The same charge balances determine who still owes tuition, who receives a reminder and what a family slip shows. Reconciliation follows actual movement dates. A separate close record preserves the school's issued figures.

Build the ledger safeguards before changing the desk. Enable outbound reminders last, after comparing recipient lists in two fictional schools. Open-period work can proceed independently of 007. Closed reports and post-close corrections require the shared close capability before full release.

## Technical Context

| Area | Choice and constraint |
| --- | --- |
| Runtime | Workspace Rust 2024 in native tests and WebAssembly Workers. PostgreSQL on Neon through Hyperdrive. Typed Rust rules and hand-written SQL inside the existing authenticated request transaction. |
| Web | Askama, htmx, shared tabs, progress control and printable data views. A small JS enhancement for sliders and draft totals. Preserve exact entry and server review without JavaScript. No prototype runtime in production. |
| Mobile and assistant | Kotlin/Compose, Swift/SwiftUI and director MCP use the same commands and refusal codes. Extend 006 OpenAPI before client work. No school task is web-only. |
| Delivery | Existing Cron, events queue, scoped jobs, inbox, push and notification email adapters. Demo mailbox only in demo. Browser Run via 045 for PDFs. No new vendor or infrastructure service. |
| Pilot scale | One school per request. Test the eight-pupil reminder sample, two schools, 1,000 selected records, 12 months and concurrent desks. Bound interactive results to pages of 50. Use set-based reads, stable cursors and measured chunks for larger jobs. |
| Performance | Target ≤5 ms CPU and ≤5 DB round trips for common paths. Hard limits 10 ms Worker CPU and 50 subrequests per invocation. Keep pages ≤30 KB compressed JS including htmx, usable within 2 seconds on slow mobile. Preserve native 2-second startup and downloads under 15 MB. |
| Testing | Rust unit, app and database access modules, Playwright, Android unit and screenshot tests, iPhone model and contract tests, token parity, Arabic school review and physical print checks. |

## Constitution Check

[Constitution 2.2.0](../../.specify/memory/constitution.md). Initial review permits the existing stack and scope. The final column records the design recheck after Phase 1. These are design checks. Release evidence comes from the validation guide.

| Gate | Before research | After design |
| --- | --- | --- |
| I · Arabic and RTL | Use the shared language and school style catalogue | Pass. Fluent keys, mixed amounts, keyboard direction, native parity, two school styles and Arabic document review. |
| II–III · Tenant and role | A school context and specific grant are mandatory | Pass. Composite references, restrictive policies, scoped jobs and fresh checks on reads, payment, export, deep links, assistant and dispatch. Negative cases include revoked access, unrelated siblings and expired cover. |
| IV–V · History and money | Keep integer minor units, original receipts and separate salary permissions | Pass. Atomic reviewed changes, signed movements, source caps, immutable corrections and a locked 007 boundary. No payroll or online transfer work. |
| VI · School configuration | Respect school settings | Pass. Per-school currency, timezone, terms, approval threshold, calendar, dates, digits, fees, print style and schedule. No hard-coded demo values. |
| VII · Phones and push | Assess each new communication | Pass. Monthly tuition is the only new family event. In-app, optional push and independently switchable verified email, both default on for this category. No extra internal notifications. |
| VIII · Simplicity | Reuse existing product surfaces | Pass. No new framework, provider, service or public document store. Each milestone has a demonstration below. |
| Privacy, operations and cost | Use fictional data and approved infrastructure | Pass for design. Preserve retention, scoped audit, typed logs, masked replay and the established 422 diagnostic policy. No new personal contact fields. Production gates remain below. |

## Project Structure

### Documentation

`research.md` records the Phase 0 choices. `data-model.md` defines state, locking and migration. `contracts/` holds the mobile API delta, client behaviour and scheduled delivery rules. `quickstart.md` gives acceptance checks. `state.md` records handoff status. Task breakdown follows approval.

### Repository changes during implementation

| Area | Existing locations and responsibilities |
| --- | --- |
| Domain and database | `crates/domain/src/money.rs`, message and access rules, `crates/db/src/tuition/{reads,writes,receipts}.rs`, `migrations/`. Add scoped queries and commands alongside these files. |
| Staff and family | `crates/app/src/web/finance/`, `web/family/statement.rs`, `crates/app/templates/`, `static/` and `locales/`. Use shared list and PDF helpers. |
| API and assistant | `crates/app/src/api/tuition.rs`, `crates/app/src/mcp/{catalog,body_types,dispatch}.rs`, 006 and inbox OpenAPI contracts. Keep legacy routes and serialisation tests. |
| Mobile | Android `home/FinanceScreens.kt`, `home/PaymentAllocation.kt` and `api/TuitionApi.kt`. iPhone `ios/Manbitna/Pages/Tuition/` and generated Tuition006 input. Update both clients' navigation, inbox preferences and statement links. |
| Background | `crates/worker/src/schedule.rs`, `crates/app/src/jobs.rs`, `crates/db/src/{notifications.rs,inbox/}`, app inbox and delivery renderers. Only change `infra/` through OpenTofu if an existing binding actually needs adjustment. |
| Proof | `tools/seed/src/demo/`, `tests/access/tests/`, `crates/app/tests/`, `tests/e2e/tuition/` and both native test targets. Register access modules in `tests/access/tests/main.rs`. |

## Delivery order and acceptance

Each slice includes the relevant web, phone, assistant, localisation, demo and access tests. First freeze the request and response examples for the slice. Keep old read paths available during comparison. The milestone numbers describe dependency order, not separate releases.

| Slice | Requirements | Work and exit demonstration |
| --- | --- | --- |
| 1. Trusted balances and billing | FR-001–004, 007–011, 023 | Add the write protocol and period interface. Reconcile existing balances. Preview two overlapping classes, resolve exceptions, post once, split a fee and reject cross-school access. Expose one month of scoped rows and a pupil drill-down. |
| 2. Collection | FR-005–006, 012–017 | Replace oldest-first family allocation on every surface. Review and commit once. Demonstrate 1,725 DA, a final 1,275 DA slider stop, three siblings, an advance, timeout replay and the complete printed receipt set. |
| 3. Adjustments and credit | FR-018–023 | Add per-line changes, grouped approval, director decisions, credit sources, release, voucher, linked reversal and replacement. Demonstrate equality at the limit, 900 + 900 above it, stale review and competing refunds. |
| 4. Reminder register and paper | FR-024–026, 029–032, 038 | Build the eligibility projection, settings preview and one register. Compare projected recipients without sending. Print five priced slips on two sheets, confirm a subset and regenerate an outdated slip. |
| 5. Electronic follow-up | FR-024–029, 033 | Wire guardian inbox, independent preferences, school-day sweeps and delivery outcomes. Simulate a shared payer, two payers, a revoked link and email failure. Retry without repeating successful channels. Keep external sends disabled until release checks pass. |
| 6. Reconciliation and closure | FR-034–038 | Live transaction history may begin after slice 3. Integrate the 007 close boundary before exposing locked periods. Demonstrate 55,000 DA net, a frozen 90,000 DA month and a later approved correction. Verify statement, register, ledger and report PDFs. |
| All slices | FR-039–040 | Web, Android, iPhone and director assistant agree on scopes and effects. Compare each slice to the same fictional inputs. Exercise document downloads and revoked grants on each surface. |

## Timing and policy for review

Use the mockup's combined approval threshold and individual director decisions. Propose a 15-minute review window for a draft. If it expires, preserve typed inputs locally while the desk is open and obtain a fresh review. For reminders, propose 09:00 school time on the selected days, with schedule edits effective the following day and an immediate pause. These are review assumptions, not recorded founder decisions.

## Integration and rollout

1. **Expand first.** Add scoped tables and additive contracts. Backfill slot claims, legacy credit reserves and explicit opt-outs in resumable school batches. Compare charge IDs, payment totals, outstanding amounts, receipt identities and available credit to a pre-migration baseline. Preserve ambiguous history and resolve exceptions before enabling affected writes. Never fabricate closed months.
2. **Protect all writers.** Move legacy handlers through the same authorisation, locking and idempotency guards before any new desk writes. Test a retry against old and new clients. Exclude clients unable to confirm a new effect from that effect. Keep the 006 adapter functional for compatible operations.
3. **Rehearse.** Use demo and two isolated schools. Compare rows, channel eligibility and totals in read-only mode. Exercise crash recovery at review, commit, close publication, delivery claim and print confirmation. Record per-route budgets, queue lag, duplicate suppression, stale reviews, skipped channels, PDF errors and reconciliation discrepancies as counts without financial payloads.
4. **Release gates.** Confirm 007 integration, school export recipients and retention, Arabic review, real-device and paper checks, and existing hosting and transfer decisions before real data. Measure email demand against 050 capacity and reserve authentication traffic. No paid service change is authorised by this plan. Enable the desk for the pilot first. Activate the approved schedule only for future local dates. No historical catch-up.
5. **Stop safely.** On scope leaks, mismatched totals, duplicate effects or unaffordable load, pause reminder production and final dispatch, disable the affected UI and commands and keep authorised reads available. Use a compatible prior surface only where it honours the new ledger guards. Preserve migrations, receipts, pending decisions and deduplication evidence. Repair by audited correction, compare again and resume at the next eligible occurrence. No automatic replay of ambiguous external delivery.

## Complexity Tracking

No constitutional exception requested. A durable command record handles uncertain payment outcomes. Source-linked credit prevents double spending. A period snapshot preserves issued figures. Payer-level occurrences prevent sibling duplicates. Each belongs to an existing subsystem and addresses a failure the current 006 or 050 design cannot represent alone.
