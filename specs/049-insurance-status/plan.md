# Implementation Plan: Insurance status

**Branch**: `049-insurance-status` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

One insurance status per person, kept as insert-only marks. The students, teachers, employees and
People lists (046 data views) gain a column, a filter and two bulk actions; their printing then
carries the status with no new print code, except the students' fixed office columns. On People the
column takes the place of form of address.

## Technical Context

**Language/Version**: Rust (Workers, Askama + htmx), Kotlin/Compose, Swift/SwiftUI
**Primary Dependencies**: none new
**Storage**: PostgreSQL, one new table (migration `0103_insurance.sql`)
**Testing**: `cargo test` (domain, access suite), app unit and contract tests, `tokens parity`
**Target Platform**: web, Android, iPhone, MCP
**Constraints**: 10 ms CPU and 50 subrequests: marking is one statement whatever the selection size
**Scale/Scope**: hundreds of persons per school; selections of at most 1,000

## Constitution Check

| Principle | How it is met |
|---|---|
| I Arabic first | All strings in the Fluent catalogue, Arabic written first |
| II One tenant | `school_id` with tenant RLS; isolation test |
| III Access | New `Action::ManageInsurance` (director, administrator) gates column, filter, print and marking; negative tests for teacher, finance, guardian, student, operator, other school |
| IV History | Insert-only marks; `insurance.set` audit per person changed |
| V Money | Not touched |
| VI Per school | No configuration or constants |
| VII Phone-first | Android and iPhone in the same feature; no notifications |
| VIII Simplicity | No new dependency, page or SQL function |

Passes before and after design. No complexity to justify.

## Project Structure

Documents: [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/README.md), [quickstart.md](quickstart.md).

```text
migrations/0103_insurance.sql
crates/domain/src/policy.rs          ManageInsurance
crates/db/src/insurance.rs           latest marks, set, audit
crates/db/src/persons.rs             filter, column data on People
crates/app/src/web/students/directory.rs, office/staff.rs, admin/people.rs, listing.rs
crates/app/src/api/                  filter, field, mark operation
locales/*.ftl
tools/seed/src/demo/                 demo marks
tests/access/tests/insurance.rs      (+ mod line in main.rs)
android/, ios/                       four lists, record pages
```

The MCP server tools for the three list calls and the new mark call are located at task time.

## Related specs to amend during implementation

- 013 FR-031: People shows insurance instead of form of address.
- 046 FR-024 (students print columns) and FR-025 (bulk actions), and its `contracts/lists.md`.
