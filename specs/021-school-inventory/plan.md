# Implementation Plan: School inventory

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-11

## Summary

One tenant table, one office list with an add sheet, one item page. Rooms come from feature 003 and
the history is read from the existing audit trail, so no history table is added.

## Technical Context

Rust (Askama pages on Cloudflare Workers), Postgres with row-level security. No new dependency, no
JavaScript.

- Migration `0066_inventory.sql`: `inventory_items` ([data-model.md](data-model.md)).
- `crates/domain/src/inventory.rs`: what a person typed (number, quantity, type, note).
- `crates/domain/src/policy.rs`: `Action::ManageInventory`, director and administrator.
- `crates/db/src/inventory.rs`: list, get, types, rooms, add, update, retire, restore, history.
- `crates/app/src/web/office/inventory.rs` and `templates/office/inventory*.html`.
- Navigation entry under Administration; audit actions in the audit page's filter.
- Demo data in `tools/seed/src/demo/inventory.rs`; fixtures for both schools in `tools/seed`.

Routes under `/s/{slug}/{role}/office/inventory`: `GET` list (`number`, `room`, `type`, `state`,
`cursor`), `POST` add, `GET {id}`, `POST {id}`, `POST {id}/retire`, `POST {id}/restore`.

JSON API (2026-12-12, FR-010 to FR-012, [contracts/openapi.yaml](contracts/openapi.yaml)) in
`crates/app/src/api/inventory.rs`, under `/api/v1/m/{membershipId}/inventory`: `GET` list, `POST` add,
`GET options`, `GET {id}`, `PUT {id}`, `POST {id}/retire`, `POST {id}/restore`. It calls the same
`db::inventory` functions and `domain::inventory` rules as the web handlers; no migration.

Adding up to 50 items is one insert and one audit insert, well inside 50 subrequests.

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | All copy in the Fluent catalog; Arabic-Indic digits accepted and shown by school preference. Arabic review pending. |
| II One tenant | Row-level security on the new table; composite foreign key to rooms; isolation test. |
| III Access | One action, office only, checked per request; negative tests for teacher, guardian, student, finance officer and other school. |
| IV History | No delete grant; every write audits in its transaction; retire and restore need a reason. |
| VI Per school | Types are the school's own words; second school in the tests. |
| VII Phone-first | Office screen, desktop-first, usable on a phone. |
| Parity | **Android and iPhone screens** were deferred on 2026-12-11; the JSON API is built (2026-12-12) so the apps can add them (017 FR-003, parity row P60), which [022](../022-phone-app-readiness/spec.md) FR-008 does. The office registers equipment at the desk; no phone-only journey depends on it. |

## Amendment 2026-12-29: bulk actions (FR-013)

Set-based statements, one audit row per item in the same transaction, so a selection of 1,000
costs a fixed number of round trips. "Every result" selects through the list's own filter.
