# Implementation Plan: Reliable school workflows

## Summary

One integrated change, independently verifiable slices. Reuse 001’s authorization, 004’s
receipt-backed register and offline store, 005’s receipts/threads, and the 009–013 UI. The
original audit IDs are the FR numbers in [spec.md](spec.md). This is an additive clarification
of those features, not a replacement for their access or correction rules.

## Technical Context

Rust/Askama/htmx and small JavaScript islands; Kotlin/Compose, Room and WorkManager. No new
dependency or external service is planned. Existing role URLs and school-subdomain redirects
remain valid. The selected data and interface decisions are in [contracts/behavior.md](contracts/behavior.md);
the validation sequence is in [quickstart.md](quickstart.md).

## Constitution Check

- Arabic-first Fluent with French/English parity; use the existing export for Android. Waha,
  school palette, RTL focus order, 44 px web targets and local dates/digits are preserved.
- No new grant, standing access, financial transaction or personal data collected. All reads
  and syncs use the authoritative school/membership, including revocation, expired cover,
  unrelated-family, sibling-payer and other-school negatives. Share no cached roster across accounts.
- Corrections, archives and contact outcomes preserve history and attribution. New database
  functions, if necessary, must follow the existing PUBLIC revocation and allowlist test.
- Budgets remain 10 ms Worker CPU/50 subrequests, 30 KB compressed page JS, and existing
  token/CSS budgets. Add no per-row queries. Use fictional data and no real senders in demo.

## Project Structure and delivery

1. Web register and corrections (`static/js/register.js`, teacher/office attendance handlers).
2. Android offline state and lifecycle (`attendance/sync`, context/session store).
3. Android role destinations and back stack (`MainActivity`, `RoleShell`, feature navigation).
4. Android presentation (family/schedule/register/admin/inbox screens, language and numbers).
5. Office daily navigation, guarded actions, contact attempts and inbox receipts (`crates/app`,
   `crates/db`, relevant templates).
6. Web shell, responsive timetables, forms and tables (`static/css/components`, layouts, `ui.js`).
7. Account, settings, family status, operator list, terminology and demo (`web/`, catalogs, `demo/`).

The register receipt contract and cache scoping precede client integration. The numbered
requirements do not depend on every other UI change. Generate CSS/translations once after merging
the feature slices. Verify behavior, inspect the complete diff and publish one PR against `main`.

## Complexity Tracking

Retain existing persistence, validation and navigation helpers. Prefer a normal page navigation
over an unnecessary partial response. Separate hardware and staff checks from software checks;
record checks not run rather than treating a passing render as a physical phone result.
