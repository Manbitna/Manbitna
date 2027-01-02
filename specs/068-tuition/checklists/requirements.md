# Specification Quality Checklist · Monthly tuition

**Purpose** — Review the [tuition specification](../spec.md) before planning.

**Created** — 2027-01-01

## Content quality

- [x] Describes observable behaviour without prescribing implementation.
- [x] Explains the school staff and family needs behind each workflow.
- [x] Uses concrete examples that a director or finance officer can check.
- [x] Includes prioritised stories, edge cases, requirements, entities, outcomes and assumptions.

## Requirement completeness

- [x] Resolves the tuition email default and records the founder decision.
- [x] States testable rules for amount, scope, eligibility, timing and approval.
- [x] Defines measurable success criteria.
- [x] Measures user outcomes independently of implementation choices.
- [x] Gives each story an independent exercise and acceptance scenarios.
- [x] Covers concurrent actions, revocation, stale balances and partial delivery.
- [x] Bounds the scope of money movement, communication and period closure.
- [x] Identifies dependencies, sample values and proposed policies.

## Feature readiness

- [x] Maps the requirements to acceptance checks below.
- [x] Covers both office roles and the payer statement journey.
- [x] Provides ways to verify financial, usability and privacy outcomes.
- [x] Leaves technical design and rollout tasks for planning.

## Review evidence

| Requirements | Acceptance coverage |
| --- | --- |
| FR-001–009 | Stories 2, 3 and 5, cross-cutting cases 1–2 and 6, SC-001 and SC-005 |
| FR-010–017 | Stories 1, 2 and 5, SC-001 and SC-003 |
| FR-018–023 | Stories 4–6, cross-cutting case 3, SC-003 |
| FR-024–033 | Story 3, cross-cutting cases 2, 4 and 5, SC-002, SC-005 and SC-006 |
| FR-034–038 | Story 6, SC-004 and SC-006 |
| FR-039–040 | Cross-cutting cases 1, 2 and 6, SC-005–007 |

The review reconciled 006's automatic allocation example with the one-child payment flow and 050's email default with the tuition exception. It also checked the receipt split, printed fee example and net reconciliation arithmetic. The marks cover requirements quality only. School walkthroughs, Arabic review, physical printing and production behaviour still need validation.
