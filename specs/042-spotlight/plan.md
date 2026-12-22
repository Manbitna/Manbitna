# Implementation Plan: Spotlight search and actions

**Branch**: `spotlight-search-actions` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

## Summary

One school-scoped field that finds permitted records and pages and starts tasks in their existing
workflows. The server matches and ranks in `crates/domain`; web, Android, iPhone and the director
MCP present the same answer. The founder approved the design with all four recommendations
(2026-12-22) and asked for delivery in stages.

| Stage | Scope | Requirements |
|---|---|---|
| 1 | Entry points and interaction, people, pages and records, task entries with their target, synonyms and either-order matching, spelling suggestion, ranking by text, intent, context and urgency, access rules | FR-001–008, 010 (without Use), 011 (without pins), 018–022 |
| 2 | Typed dates, amounts and audiences, editable parts, review inside the owning workflow | FR-009, 013–017 |
| 3 | Pins, usage ranking and its controls | FR-012, Use signal of FR-010 |

This plan details stage 1. Stages 2 and 3 get their own plan update and tasks before they start.

## Technical Context

- **Language**: Rust on Cloudflare Workers, Askama + htmx, Kotlin/Compose, Swift/SwiftUI.
- **Storage**: none new in stage 1 (reads only, no migration). Stage 3 adds preference tables.
- **Testing**: `cargo test` (domain, app, access suite), Gradle and XCTest.
- **Constraints**: 10 ms CPU, at most 50 subrequests (target 5 database round trips), 30 KB of
  compressed JavaScript in total, apps under 15 MB, no new dependency.
- **Performance** (SC-003): the field opens without a request; records refresh 300 ms after the last
  key from two characters; tasks and pages answer from the first character.

## Constitution Check

| Principle | How |
|---|---|
| I Arabic first | Titles and synonyms are Fluent messages; matching uses `arabic::normalise`. |
| II One school | Candidates come only from queries in the request context. |
| III Access | Every candidate comes from an existing permission-checked query; an action is offered only when `domain::can` allows it for that target. Destinations re-check on open. |
| IV History | Nothing is written. |
| VI Per school | Digits, language and labels from the school and the person. |
| VII Phone first | All three clients in the same stage. Notifications: none (FR-022). |
| VIII Simplicity | No new dependency, table or layer. |

No violations.

## Design

```text
crates/domain/src/spotlight.rs   task registry, tokens, scoring, spelling, ranking (pure)
crates/app/src/spotlight.rs      gathers permitted candidates, calls domain, builds targets
crates/app/src/web/search.rs     /s/{slug}/{role}/search: page fallback and palette partial
crates/app/src/api/home.rs       GET /api/v1/m/{membershipId}/spotlight
static/js/spotlight.js           dialog, ⌘/Ctrl K, arrows, Tab, Escape
android .../home/SearchScreen.kt, ios .../Pages/Search   present the server answer
```

- One endpoint answers all states: empty query (shortcuts), query, "choose a target for task X",
  and "tasks for record Y". See [contracts/openapi.yaml](contracts/openapi.yaml).
- `GET /search` stays unchanged: released app builds call it.
- Targets reuse the 012 `Target` (`screen`, `id`, `query`, `webPath`), with new `screen` values.
- The web dialog loads its content from the server; without JavaScript the rail form still opens the
  search page (025 FR-006).
- Context (FR-010): the client sends the open pupil as `student=`; the server derives the teacher's
  current lesson itself.

## Task destinations in stage 1

A task is listed only when its page exists for that role.

| Target | Tasks |
|---|---|
| Pupil | profile, today's register or attendance history, behaviour note, presence request, guardians (call or message), memorisation progress, timetable, payer account for payment and receipts |
| Guardian | record, call, children |
| Staff | record with timetable, report absence |
| Group | roster, today's register, extra session, presence request, progress |
| Today's lesson | register, cover and changes |
| Payment or receipt | view and reprint |
| Announcement or conversation | open |
| School | enrol, invite, create group, publish notice, timetable, today's absences, messages, notifications, settings, finance, inventory, suggestions |

**Not covered**: a room schedule and availability page does not exist, so rooms are not listed until
one does. Opening a payment correction stays on the payer account.

## Structure decision

No new crate. Domain module, one app module, existing client folders.

## Complexity Tracking

None.
