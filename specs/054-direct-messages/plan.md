# Implementation plan: 054 direct messages and findable conversations

**Branch**: `054-direct-messages` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)
[Research](research.md) · [Data model](data-model.md) · [Contracts](contracts/http.md) · [Quickstart](quickstart.md)

## Summary

A direct message is a third kind of 031 conversation between two memberships. That reuses posts, live refresh, search,
mute, reports and alerts. The rest is screens: one list, one create dialog, a «مراسلة» action where people appear, and
the sectioned group picker, on web, Android and iPhone.

## Technical context

Rust (Askama + htmx, Workers), Postgres on Neon, Kotlin/Compose, Swift/SwiftUI. Tests: `cargo test` per crate, access
suite, Android and iPhone unit tests. Constraints: 10 ms CPU and 50 subrequests; Arabic first. Scale: one school,
hundreds of members. No new dependency, no infrastructure change.

## Constitution check

| Principle | Result |
|---|---|
| I. Arabic first, RTL | Pass: all strings in `locales/`, exported to both apps |
| II. One school, one tenant | Pass: composite keys and tenant RLS on the new table; picker and search scoped by request context |
| III. Verified relationships | Pass: re-checked at every read and send; negative tests (third person, unrelated child, sibling under another payer, expired substitute, ended assignment, ended link, other school) |
| IV. History preserved | Pass: posts and reviews are append-only |
| V. Money ledger | Not touched |
| VI. Configured per school | Pass: direct messages do not depend on chat opt-ins (FR-012); nothing school-specific |
| VII. Phone-first | Pass: both apps in the same change |
| VIII. Pilot-first | Pass: one new table, no new service |

Re-checked after design: unchanged.

## Touchpoints

| Layer | Files |
|---|---|
| Migration | one new file in `migrations/` |
| Domain | `crates/domain/src/conversations.rs` (`may_message`) |
| Database | `crates/db/src/conversations/{access.rs,live_eligible.sql,rooms.rs,posts.rs,search.rs,moderation.rs}`, new `direct.rs`; `crates/db/src/inbox/{feature_scope.sql,threads.rs}`; `audit.rs` |
| App | `crates/app/src/{api,web}/conversations.rs`, `templates/conversations/`, `inbox/compose.html`, person and group pages, `spotlight.rs`, `places.rs`, `nav.rs`, `mcp/catalog.rs`, `static/css/conversations.css` |
| Contracts | 031 `openapi.yaml`, 017 `parity.md`, amendments noted in 005, 031 and 033 specs |
| Android | `conversations/`, `home/MessagesSegments.kt`, `inbox/InboxScreen.kt`, person screens |
| iPhone | `Pages/Conversations/`, navigation, person screens |
| Demo and tests | `tools/seed/src/demo/conversations.rs`, `tests/access`, `crates/app/tests/{conversations,demo_mailbox,mcp}.rs` |

## Delivery order

Steps 2 to 4 can ship one by one.

1. Direct conversations: migration, rules, access tests, API and web open/send, alerts, demo seed (US1).
2. One list, kind switch, filters, search on web and both apps (US2).
3. «مراسلة» entry points and «الملف» (US3).
4. «رسالة جديدة», group picker, official discussion (US4).
5. Reports and reviewed access, agent tools.

Steps 1 and 5 reach production together: the on-screen privacy statement promises reviewed access and reporting.

## Risks

- A missed `notice_discussion` history-floor condition hides history (R2). Covered by a test with several posts.
- The list must not resolve members per row (R6).
- `private_messages` already reaches every role in notification settings (`Category::reaches`); nothing to add.
