# Specification quality checklist — Office redesign and student card attendance

**Created** 2026-12-15 · [Feature 027](../spec.md) · [Screen contract](../screens.md)

## Content quality

- [x] Requirements describe observable behaviour without prescribing implementation.
- [x] The audience, office tasks and intended benefits are explicit.
- [x] Staff can review Arabic actions against the frozen mockup.
- [x] All required Spec Kit sections are present.

## Requirement completeness

- [x] No unresolved clarification markers.
- [x] Each requirement has an observable outcome.
- [x] SC-001–005 define measurable targets.
- [x] Targets are independent of implementation choices.
- [x] Each prioritised journey includes independent acceptance scenarios.
- [x] Boundary cases include ambiguous matches, changes during selection, repeat scans, connectivity loss and revoked access.
- [x] Scope separates the web office from cross-platform attendance.
- [x] Earlier features and proposed defaults are identified.

## Feature readiness

- [x] FR-001–027 map to the screen contract, matching table and acceptance scenarios.
- [x] Scenarios cover office staff, reception, teachers and cover.
- [x] Trial criteria include first-time staff, timing, correctness, accessibility and privacy.
- [x] Reference-only controls and proposed production rules are explicitly separated.

## Review notes

The original 020 selected-register and native-camera limits differ from the requested behaviour. FR-014–020 specify both entry points, the additional staff grant and real web cameras. The fictional 18:05 example uses two active lessons. Configured school windows apply in production.

This records specification review only. Camera, staff usability, cross-device, accessibility and access tests remain delivery work.

- Amended 2026-12-20 (founder decision, Plannotator Inbox): office-home items from 038, 039 and 040 use one shared «يحتاج انتباهك» card list, defined in 027 FR-028 to FR-033 and shown on the phone by 033 FR-020. The list (FR-028 to FR-033, SC-006) was rechecked against every item; all still pass. plan.md and tasks.md predate it and need a `/speckit-converge` pass.
