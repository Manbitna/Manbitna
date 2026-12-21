# Implementation Plan: School suggestion box

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-16 | **Design**: [prototype](../../design/mockups/030-suggestion-box/index.html)

## Summary

Three tenant tables, one rule per action in Rust, one web page per side, a JSON API, and the same screens on
Android and iPhone. Every state change is an append-only event row, and a version on the suggestion
rejects stale actions. Built in two milestones: M1 database, domain, web, API and demo; M2 Android and
iPhone. All three clients ship (founder decision in this session, 2026-12-16).

## Technical Context

Rust (Askama pages on Cloudflare Workers), Postgres with row-level security, Kotlin/Compose,
Swift/SwiftUI. No new dependency. htmx only, no new JavaScript. Decisions: [research.md](research.md).

- Migration `migrations/0080_suggestions.sql` ([data-model.md](data-model.md)).
- `crates/domain/src/suggestions.rs`: text rules and state transitions.
- `crates/domain/src/policy.rs`: `UseSuggestionBox` (teacher, administrator, finance officer,
  guardian) and `ReviewSuggestions` (director). Eligibility by relationship is read from the database.
- `crates/db/src/suggestions.rs`: eligibility, send, author list, open, director queue, review,
  decide, participation.
- `crates/app/src/web/suggestions.rs`, `templates/suggestions/*.html`, `nav.rs` entry after the inbox.
- `crates/app/src/api/suggestions.rs`, [contracts/openapi.yaml](contracts/openapi.yaml).
- Copy in the Fluent catalog only.
- Demo data `tools/seed/src/demo/suggestions.rs`; second-school fixture in `tools/seed`.
- Android `app/.../suggestions/` and iPhone `ios/Manbitna/Pages/Suggestions/`, generated clients,
  parity rows in `tools/tokens/src/parity.rs`.

Web routes under `/s/{slug}/{role}/suggestions`: `GET` (author box or director queue,
`?state=open|answered`), `POST` send, `GET {id}` (full detail, marks an author's answer seen),
`POST {id}/review`, `POST {id}/decide`, `POST participation` (director).

A send is one insert and one read back; a director list is one query. Both well inside the limits.

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | All copy in Fluent, `dir="auto"` on typed text, school digits and dates. Arabic review pending (SC-004). |
| II One tenant | Row-level security on all three tables, composite foreign keys, two-school isolation test. |
| III Access | Re-checked on every request: current teaching or cover, active staff role, current verified guardian link, director. RLS narrows authors to their own rows. Negative tests from the spec's edge cases. |
| IV History | Text is never updated, events are append-only, participation changes are audited with a reason. No DELETE grant. |
| V Money | Not touched. |
| VI Per school | Participation is per-school configuration; second school in tests. |
| VII Phone-first | One field, works without JavaScript, 320 px. |
| VIII Simplicity | No new dependency, service or layer. |
| Parity | Web, Android and iPhone (FR-001). |

Post-design re-check: no violations.

## Privacy decisions

- Suggestion text and explanations are never written to `audit_events` (administrators read that
  page). The event table is the history.
- No search, export, inbox preview, home count or MCP tool reads these tables. Feature 037 resolves generic push relevance in the current school
  (FR-007). The MCP server (026) deliberately gets none: it would export named private text.
- No new personal-data field.

## Project Structure

```text
migrations/0080_suggestions.sql
crates/{domain,db}/src/suggestions.rs
crates/app/src/{web,api}/suggestions.rs
crates/app/templates/suggestions/
crates/app/tests/{suggestions,suggestions_api}.rs
tests/access/tests/suggestions.rs
tools/seed/src/demo/suggestions.rs
android/app/src/main/java/com/manbitna/app/suggestions/
ios/Manbitna/Pages/Suggestions/
```

## Complexity Tracking

None.
