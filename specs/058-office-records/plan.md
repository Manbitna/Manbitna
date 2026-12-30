# Implementation Plan: Desktop office records

**Branch** `worktree/redesign-desktop-office-records` · **Date** 2026-12-29 · [Spec](spec.md)

## Summary

Port the six approved views to the existing office web routes. Reuse shared controls and server-side form validation. Extend the existing guardian reorder transaction with an expected order and an audit reason. Keep the approved desktop layout scoped to these pages and the audit follow-ups out of the implementation.

## Technical Context

| Area | Approach |
| --- | --- |
| Runtime | Rust, Askama and htmx on Cloudflare Workers. Existing web components, assets and Fluent locales. |
| Storage | Neon Postgres with tenant-scoped transactions and existing effective-dated records. No schema migration anticipated. |
| Dependencies | Existing libraries. Use the current data view and dropdown, form and date controls. |
| Scope | Six director and administrator desktop views, subject to existing grants. Preserve phone web, native clients and external API contracts. |
| Budget | 10 ms Worker CPU and 50 subrequests per request. Fetch the first contact with an authorised projection. Avoid queries per row or per child when adding displayed fields. |
| Tests | Focused app tests, database-backed access tests and Playwright at the nine specified widths. |

## Constitution Check

| Principle | Design and verification |
| --- | --- |
| I · Arabic first | Fluent strings, school dates and digits, bidi isolation and RTL tab order. Arabic-speaking reviewer checks validation copy. |
| II–III · Tenant and grants | Use `auth.begin` and existing action and contact checks. Keep data out of markup, form drafts and print when access is absent. Test another school, an unrelated child, a sibling with another payer, expired cover and a revoked contact grant. |
| IV · History | Reuse effective-dated link changes. Audit reorder reasons and old/new positions in the same transaction. Preserve future boundaries and verify same-day history and rollback on failure. |
| V · Ledger | A relationship edit never rewrites posted charges or payments. Existing payer rules still apply. |
| VI · School configuration | Use school formatting, palette and local day. Keep fixtures fictional and check a second school. |
| VII · Phone workflows | Preserve existing phone and native views. Check shared components at phone width. |
| VIII · Pilot simplicity | Reuse routes, request context, transactions and data view. No new SQL functions, senders, public API or app dependencies planned. |

Rechecked after Phase 1. The design clears these gates. The implementation must demonstrate them through [validation](quickstart.md).

## Project Structure

### Planning artifacts

[Research](research.md) records the reuse decisions. [Data model](data-model.md) defines link history and draft state. [Web contract](contracts/office-records-web.md) defines the UI and form behavior. [Quickstart](quickstart.md) covers validation.

### Source touchpoints

- `crates/app/src/web/students/{record,guardians,links}.rs` and `crates/app/templates/students/` for the two records, family tab, directory and inline forms.
- `crates/app/src/links.rs` and `crates/db/src/links.rs` for the guarded reorder and existing permission edits.
- `crates/app/src/web/office/groups.rs` and `crates/app/templates/office/group.html` for the roster.
- `crates/app/src/web/progress.rs` and `crates/app/templates/progress/report.html` for the desktop summary. Leave the distinct print builder in `web/progress/office.rs` intact.
- `static/css/components/`, `static/js/` and `locales/` for scoped styles and interactions. Regenerate bundled component CSS and exported translations when source changes.
- `crates/app/tests/`, `tests/access/tests/` and `tests/e2e/` for regression checks.

## Implementation slices

1. **Profiles and edit states** (FR-001–007). Port the record headers, facts, contact ordering display, account and phone sections. Use the existing record mutations and test layout, focus, errors and Cancel.
2. **Guardian permissions and order** (FR-008–009, FR-014). Use existing link rules for permission edits from either profile. Extend reorder under the existing student lock. Cover concurrent saves, effective dates, reasons and role revocation before exposing Save.
3. **Directory and roster** (FR-010–012, FR-014). Extend the existing listings. Reuse state, column choices, sorting, print and invitation contracts. Test missing and unconfirmed numbers, multi-guardian invitation routing and restricted roles.
4. **Progress and integration** (FR-001, FR-013). Render the selected period once in the desktop office summary. Keep detail tabs, printed reports and the existing phone summary. Verify all six views at the approved widths.

## Planning state

Phase 1 complete. The founder approved the desktop designs in Plannotator and approved this plan in chat. The [task list](tasks.md) covers the four stories. Spec Kit analysis found no blocking gaps. No implementation assignments have been made.
