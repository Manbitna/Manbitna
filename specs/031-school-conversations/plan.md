# Implementation plan · 031 school conversations

**Status: Implementation plan · 2026-12-16** · [Requirements](spec.md) · [Data model](data-model.md) · [OpenAPI](contracts/openapi.yaml) · [Live contract](contracts/live.md) · [Walkthrough](quickstart.md)

## Summary

Deliver full-stack school conversations across PostgreSQL, Rust (`domain`, `db`, `app`, `worker`, `devserver`), OpenTofu/wrangler, Web (Askama + htmx + small WebSocket island), Android (Jetpack Compose + generated OpenAPI client), iPhone (SwiftUI + generated OpenAPI client), Fluent i18n, demo fixtures/mailbox, and automated access/unit/E2E verification.

PostgreSQL and the Rust Worker own all messages, permissions, ordering, moderation, and history. One hibernating Durable Object per environment and school (`SchoolLive`, binding `CHAT_LIVE`) routes generic `{"v":1,"type":"refresh"}` wake signals to eligible membership tags. Clients recheck access over HTTP using opaque cursors and operate seamlessly without WebSockets during outages or when `CONVERSATIONS_LIVE_ENABLED` is off.

```mermaid
sequenceDiagram
    participant A as Sender
    participant W as Rust Worker
    participant P as Neon PostgreSQL
    participant D as SchoolLive DO
    participant B as Active reader
    B->>W: Authenticated WS upgrade (manbitna.live.v1)
    W->>D: Attach validated session & membership tags
    D-->>B: {"v":1,"type":"ready"}
    B->>W: GET /conversations/{id}/changes
    A->>W: POST /conversations/{id}/posts (clientId UUID)
    W->>P: Recheck access, lock conversation, append post + change + outbox
    P-->>W: Committed post + change_pos
    W-->>A: 201 Created
    W->>P: Resolve eligible adult memberships
    W->>D: Internal /internal/wake for bounded membership tags
    D-->>B: {"v":1,"type":"refresh"}
    B->>W: GET /conversations/{id}/changes?cursor=...
    W->>P: Recheck live eligibility + history floor
    W-->>B: Authorised delta, resetRequired, or 404 on access loss
```

## Technical context

- **Language / Runtime**: Rust (edition 2024, `wasm32-unknown-unknown` Worker + native `devserver`), PostgreSQL 15+ (Neon via Hyperdrive, `tokio-postgres`, RLS), Askama + htmx + plain JS island (`static/js/conversations.js`), Kotlin + Jetpack Compose (`android/`), Swift 6 + SwiftUI (`ios/`), OpenTofu (`infra/`).
- **Write path**: Reuse 001 request context (`app.current_school_id()` et al.) and 005 notice publication. Authenticate and authorise every operation (including retries). Lock the `conversations` row `FOR UPDATE`, verify current eligibility, school opt-in flag (`group_chat_enabled` / `notice_discussions_enabled`), active moderator presence, and conversation state (`active`), then commit post, `post_pos`, `change_pos`, write receipt, and delivery outbox atomically.
- **Distribution**: After commit, perform a bounded immediate wake (≤ 50 membership tags) via `LiveNotifier`; record live & push outbox rows for recovery via `EVENTS_QUEUE` and the existing `outbox_sweep` scheduled job. Resolve eligible recipients at dispatch time in single-school batches, skip muted memberships for push alerts (never suppressing formal 005 notices), and never enqueue bodies, names, or private excerpts. In demo builds, route push alerts into the demo mailbox (`crates/app/src/demo/inbox_delivery.rs`).
- **Connection scope**: One `SchoolLive` object per environment and school. Only the authenticated Worker derives the object name and opaque HMAC tags (`m:<hex>`, `s:<hex>`), stripping any client routing headers. Accept sockets via `state.accept_websocket_with_tags` with minimal attachment `{ exp_ms, m_tag, s_tag }`. Close sockets on sign-out, role switch, membership end, or lease expiry. Reject any client application frame with close code `1008`.
- **Clients & UX**:
  - **Web**: Unified Arabic RTL conversations workspace (`/s/{slug}/{role}/conversations` and `/s/{slug}/{role}/conversations/{id}`), notice detail discussion/private switcher (`/s/{slug}/{role}/inbox/notices/{id}`), notice compose reply-policy control, school opt-in settings (`/s/{slug}/{role}/inbox/settings`), and non-operational inter-school partnership storyboard modal. Plain JS island (`static/js/conversations.js`) stays well inside the 30 KB compressed JS budget: maintains in-memory drafts keyed by `(school, role, conversation, visibility, target)`, shows pending/failed sends with client-UUID retry, manages `manbitna.live.v1` WebSocket with jittered exponential backoff (cap 60s), and clears DOM/memory on role switch or 401/404.
  - **Android & iPhone**: Generate typed models/clients from `specs/031-school-conversations/contracts/openapi.yaml` (`android/api/build.gradle.kts`, `ios/ManbitnaAPI/`). Add `SchoolPage.Conversations` and `SchoolPage.ConversationDetail` identically on both platforms (verified by `cargo run -p tokens -- parity`) and update `specs/017-ios-app/contracts/parity.md`.
- **Rollout controls**: Per-school opt-in toggles (`group_chat_enabled`, `notice_discussions_enabled`, default `false` for non-demo schools, `true` in demo seed) plus environment-level `CONVERSATIONS_LIVE_ENABLED` switch for WebSocket delivery.

## Constitution check

| Principle | Gate check |
|---|---|
| I. Arabic first, RTL | PASS — Arabic RTL primary layout, bidi isolation for times/counts, school digits/timezone, 100% Fluent strings in `locales/{ar,en,fr}.ftl`, exported to Android XML and iOS `.xcstrings`. |
| II. One school, one tenant | PASS — Tenant-qualified composite keys and `app.enable_tenant_rls` on all 13 new tables; per-school DO names; zero cross-school queries or partnership endpoints; tested with two fixture schools. |
| III. Verified relationships | PASS — Live eligibility checked on every read, write, search, vote, report, and dispatch; students excluded from shared spaces; guardian attribution hides personal names from other guardians; negative matrix covers unrelated guardian, sibling under another payer, expired substitute, teacher-as-parent, role switch, withdrawn grant, rejoin history floor. |
| IV. History preserved | PASS — Posts are append-only; corrections create linked `correction` posts; hiding preserves original text in DB while suppressing public/quote/pin/search visibility; all moderation, setting, and membership transitions write to `conversation_moderation_events` and `audit_events`. |
| V. Money ledger | PASS — No tuition or teacher-pay tables touched; financial notices remain private-only. |
| VI. Configured per school | PASS — Per-school opt-in flags, timezone, digits, palettes, and both Waha & Daftar styles; verified across two differently configured fixture schools. |
| VII. Phone-first | PASS — Mobile-first single-column flow with back navigation, one-handed composer, optimistic retry on slow/intermittent connections, and native Android + iPhone parity. |
| VIII. Pilot-first simplicity | PASS — Reuses 001 context, 005 notices/threads/push, existing `EVENTS_QUEUE` & cron sweep, single `SchoolLive` DO class; no third-party chat vendor or frontend framework. |
| Technology constraints | PASS — Fits ≤ 10 ms CPU / 50 subrequests (target ≤ 5 DB round trips), ≤ 30 KB compressed web JS, OpenAPI 3.0.3 before mobile clients, OpenTofu + CI-rendered wrangler config, demo seed & demo mailbox included. |

## Project structure (concrete touchpoints)

| Layer | Files |
|---|---|
| Migration | `migrations/0081_school_conversations.sql` |
| Domain | `crates/domain/src/conversations.rs`, `crates/domain/src/policy.rs`, `crates/domain/src/lib.rs` |
| Database | `crates/db/src/conversations/{mod.rs,access.rs,settings.rs,rooms.rs,posts.rs,moderation.rs,search.rs,outbox.rs}`, `crates/db/src/inbox/{drafts,notices,publish.sql,read_notice.sql}`, `crates/db/src/audit.rs`, `crates/db/src/audit_trail.rs`, `crates/db/src/lib.rs` |
| App (API + Web + Live port) | `crates/app/src/conversations/{mod.rs,live.rs,delivery.rs}`, `crates/app/src/api/conversations.rs`, `crates/app/src/api/inbox.rs`, `crates/app/src/web/conversations.rs`, `crates/app/src/web/inbox.rs`, `crates/app/src/nav.rs`, `crates/app/src/page.rs`, `crates/app/templates/conversations/*.html`, `crates/app/templates/inbox/*.html`, `static/js/conversations.js`, `static/css/components/conversations.css` |
| Worker & Devserver | `crates/worker/src/live.rs`, `crates/worker/src/lib.rs`, `crates/worker/src/events.rs`, `crates/worker/src/schedule.rs`, `crates/devserver/src/main.rs` |
| Infra & Deploy | `infra/modules/cloudflare/{variables.tf,main.tf,outputs.tf}`, `infra/envs/{staging,production,demo}/main.tf`, `tools/deploy/render-wrangler.sh`, `tools/deploy/test-render-wrangler.py`, `wrangler.dev.jsonc` |
| Translations | `locales/{ar,en,fr}.ftl`, regenerated Android `strings.xml` and iOS `Localizable.xcstrings` via `tools/i18n-export` |
| Contracts & Parity | `specs/031-school-conversations/contracts/openapi.yaml`, `specs/005-school-inbox/contracts/openapi.yaml`, `specs/017-ios-app/contracts/parity.md` |
| Android | `android/api/build.gradle.kts`, `android/api/src/main/kotlin/com/manbitna/api/conversations/ConversationsApi.kt`, `android/app/src/main/java/com/manbitna/app/conversations/{ConversationsScreen.kt,ConversationDetailScreen.kt,ConversationsViewModel.kt,LiveSocketClient.kt}`, `android/app/src/main/java/com/manbitna/app/home/{SchoolNavigation.kt,SchoolWorkScreens.kt}`, `android/app/src/test/java/com/manbitna/app/conversations/ConversationsViewModelTest.kt` |
| iPhone | `ios/ManbitnaAPI/{Package.swift,sync-contracts.sh,Sources/Conversations031/*}`, `ios/Manbitna/Navigation/{SchoolNavigation.swift,NavSections.swift}`, `ios/Manbitna/Home/{SchoolPageRouter.swift,RoleShell.swift}`, `ios/Manbitna/App/{APIClient.swift,AppModel.swift}`, `ios/Manbitna/Pages/Conversations/{ConversationsModels.swift,ConversationsViews.swift,LiveSocketClient.swift}`, `ios/Manbitna.xcodeproj/project.pbxproj`, `ios/ManbitnaTests/Pages/ConversationsTests.swift` |
| Demo & Tests | `tools/seed/src/demo/{mod.rs,conversations.rs}`, `tests/access/tests/{main.rs,conversations.rs,demo_copy.rs,demo_isolation.rs,demo_template.rs,no_context.rs,tenant_isolation.rs}`, `crates/app/tests/{conversations.rs,demo_mailbox.rs,navigation_us1.rs}`, `tests/e2e/conversations.spec.ts` |

## Complexity tracking

| Addition | Reason | Exit path |
|---|---|---|
| One hibernating Durable Object class (`SchoolLive`) | Reach active clients across Worker instances without continuous polling | Disable `CONVERSATIONS_LIVE_ENABLED` or swap the `LiveNotifier` adapter; PostgreSQL retains all state and HTTP sync continues unaffected. |
| Transactional `conversation_delivery_outbox` | Close the gap between DB commit and queue/DO wake dispatch | Reuses existing `EVENTS_QUEUE` consumer and `outbox_sweep` cron schedule; zero new queues or crons. |

No new hosted chat service, no third-party WebSocket provider, and no frontend framework. Staging free-tier measurements and human school Arabic/device reviews are tracked in `checklists/validation.md`.

031 records live wakes separately. 037 captures post references in the shared inbox dispatcher transactionally and uses its mailbox adapter in demo builds.
