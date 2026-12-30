# Implementation Plan: School activities

**Feature**: 047-school-events | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)
**Screens**: [design/mockups/047-school-events/](../../design/mockups/047-school-events/index.html)

## Summary

The direction creates an activity, invites pupils, asks supervisors, follows answers and prints the
list. A thin layer on what exists: a guardian invitation is a 005 child-specific item (as in 038), the
group chats are 031 rooms with two new live segments, lists and PDFs are 046 and 045. New: six tables,
one domain module, web pages, JSON API, screens on both phones, MCP tools, demo story, access tests,
and an «في نشاط» mark on registers.

## Technical Context

**Language/Version**: Rust (workspace toolchain) to WASM for Workers; Kotlin with Compose; Swift with SwiftUI
**Primary Dependencies**: existing only (axum, Askama, htmx, Fluent, FCM/APNs adapter). No new dependency
**Storage**: PostgreSQL on Neon; two migrations (enum value alone, then tables), numbers fixed at merge
**Testing**: `cargo test` (domain, db, app), one module in the access test binary, demo mailbox, log
privacy and MCP tests, Paparazzi, XCTest, `tokens -- parity`
**Target Platform**: Cloudflare Workers free tier, Android, iPhone, web
**Project Type**: server-rendered web, JSON API, two native apps
**Performance Goals**: publish and invite in under 3 minutes of user time; answer in two taps
**Constraints**: ≤ 10 ms CPU and ≤ 50 subrequests per request; 30 KB script budget (no new script);
product CSS budget is nearly full (26.8 of 27.0 KB at 038), so reuse existing components
**Scale/Scope**: ~300 pupils; an activity up to ~200; a few a month

## Constitution Check

| Principle | How |
|---|---|
| I Arabic first | strings in `locales/{ar,fr,en}.ftl`; «الأنشطة» / «نشاط» |
| II One school | tenant RLS on every table; school A/B tests |
| III Access | director and administrator manage; guardians through the 005 item of a linked child; supervisor access is an explicit, expiring grant; negative tests (unrelated child, removed and expired supervisor, teacher not supervising, other school) |
| IV History | answers, replies, events insert-only; reschedule opens a new round |
| V Money | not touched |
| VI Per school | school timezone for deadline and day; group chat follows the school's opt-in |
| VII Phone first | all journeys on both apps; Home card whatever the push does |
| VIII Simplicity | no new service, dependency, SQL function or notification category |

Engineering rules: new tables in `TENANT_TABLES`; no new SQL function; OpenAPI before code; demo seed
and demo mailbox in the same change; Android and iPhone together.

Result: pass, before and after design.

## Design artifacts

[research.md](research.md) R1–R11, [data-model.md](data-model.md),
[contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md),
[contracts/push-and-cards.md](contracts/push-and-cards.md), [quickstart.md](quickstart.md).

## Milestones

Each is demonstrable and lands web, Android and iPhone together, with its MCP tools (FR-029) and its
demo data and demo mailbox messages (FR-030).

| M | Delivers | Spec |
|---|---|---|
| 1 | Create, publish, list, activity page with details, record answers, print | US1, US3 |
| 2 | Invite from the activity page, answers, reminders, pushes | US2 |
| 3 | Supervisors: ask from the activity page, reply, read access, home card | US4 |
| 4 | Suggested next steps (the same invite and ask actions) and the two group chats (031 amendment) | US5 |
| 5 | Change and cancel, register mark, direction feed | US6, FR-025, FR-027 |

## Project Structure

```text
crates/domain/src/activities.rs            rules (new)
crates/db/src/activities/                  queries (new)
crates/app/src/web/activities/             office, supervisor, guardian pages (new)
crates/app/src/api/activities.rs           JSON (new)
crates/app/templates/activities/           (new)
android/app/src/main/java/com/manbitna/app/activities/
ios/Manbitna/Pages/Activities/
tools/seed/src/demo/activities.rs
tests/access/tests/activities.rs
migrations/00NN_activity_outbox.sql, 00NN_activities.sql
```

Existing files touched: `nav.rs` and both apps' school navigation (planning section); `homes.rs` and
both homes (supervisor card); presence-style enrichment of child items (`web/home.rs`, `web/family.rs`);
`db/registers.rs` with the three register screens; `domain/conversations.rs`, `db/conversations/`
(two segments); `db/notification_center*`; `app/mcp/catalog.rs`; `tools/tokens/src/parity.rs`;
`tests/access/src/lib.rs`, `tests/main.rs`; seed `VERSION` 25 → next.

## Amendment 2026-12-29: answered invitations and answers from the list (FR-032, FR-033)

The family page folds the form of an answered invitation in a `<details>`. The direction's list posts one
answer per row to the existing answer route, whose address carries the view and the search. No migration.

## Gates not settled locally

- G1 Arabic copy review by a school user.
- G2 The founding school confirms an in-app answer is enough approval for an outing.
- G3 Devices: push and deep links on a real Android phone and iPhone.
- G4 Staging CPU and subrequests for inviting 200 pupils (research R7).
- G5 Retention for guardian notes (may hold health information) under Law 18-07, before real data.

## Complexity Tracking

None.
