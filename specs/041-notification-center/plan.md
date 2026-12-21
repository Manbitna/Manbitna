# Implementation Plan: Notification Center and Web Push

**Branch** — `codex/041-notification-center`
**Date** — 2026-12-21
**Input** — [Feature 041](spec.md), the [approved mockup](../../design/mockups/041-notification-center/index.html), and the [design notes](../../design/mockups/041-notification-center/NOTES.md).

## Summary

Add a membership-scoped notification center for the direction and first visible web push preferences for eligible school roles. Project events during existing source writes or attendance outbox processing, independently of dispatch. Keep alert read state separate from source acknowledgement and workflow state. Reuse 005's browser delivery mechanism and 037's audience, preference, and delivery policy. Ship the same center, Home entry and School shortcut on Android and iPhone.

## Technical Context

| Area | Design |
| --- | --- |
| Languages | Rust 2024 in the existing workspace, Kotlin/Compose, Swift/SwiftUI, SQL, small plain JavaScript for browser permission and subscription |
| Libraries | Current Askama, htmx, Axum, tokio-postgres, Cloudflare Workers adapter, generated OpenAPI clients and Fluent catalog |
| Storage | PostgreSQL on Neon via Hyperdrive, new recipient entry and read receipt tables, existing inbox devices and preference records |
| Primary interfaces | School-host web pages and forms, OpenAPI mobile endpoints, director MCP tools |
| Runtime | Cloudflare Workers and current Events queue/cron. Use native devserver and fictional demo for integration tests |
| Testing | Rust app/domain/db, one access binary, Playwright, existing Swift/Kotlin suites, real staging phones |
| Performance | At most 10 ms Worker CPU and 50 subrequests, common request target 5 ms/5 DB round trips, at most 30 KB compressed JS per page and usable web/native Home within 2 seconds on target phones |
| Scope | Five event families, 30-day regular view and older open work, fixed 25-row keyset pages, optional push for all eligible web roles, no provider or framework addition |

## Constitution Check

| Gate | Pre-research and post-design result |
| --- | --- |
| I · Arabic and RTL | Pass in design. Shared Fluent catalog, bidi, school formatting, scaling, approved web/native placements, RTL focus tests and school-user copy review. |
| II–III · school scope and relationship access | Pass in design. 001 verified school and membership context, RLS, same-school FKs, and current source predicates precede listing, counting, writes, link resolution and dispatch. Test school, role, child, payer, expired cover and ended membership negatives. |
| IV · immutable history | Pass in design. Append source projection and read receipts. Existing workflow actions and audits retain authority. Audit MCP mutations using 026 FR-015. |
| V–VI · money and school configuration | Pass in design. Center creates no finance events or records. Use each school's identity, localized dates and digits, and two configured fixture schools. |
| VII–VIII · phones and pilot | Pass in design. Native feature parity in one change, mobile web entry below approved content, light web setup and independent source journeys. Keep phone follow-up for urgent requests. |
| Demo, privacy and budgets | Pass in design. Fictional seeds, mailbox-only outbound path, no new personal-content fields or new provider, no real data in tooling and explicit staged performance and physical-device gates. |
| Infrastructure and SQL privileges | Pass in design. Use existing queue, settings and CI. New migrations use the next free number at implementation. Revoke PUBLIC from new functions, grant only app-required execution and include those functions in the allowlist. |

Production rollout remains subject to 005/037 release, privacy and real-data policy gates, school Arabic review, staging budget and successful physical-device validation. No infrastructure changes are needed for the plan itself.

## Project Structure

### Documentation

```text
specs/041-notification-center/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
└── contracts/
    ├── openapi.yaml
    └── web-and-mcp.md
```

[Research](research.md) records Phase 0 decisions. [Data model](data-model.md), [OpenAPI](contracts/openapi.yaml), [web and MCP contracts](contracts/web-and-mcp.md), and [quickstart](quickstart.md) are the Phase 1 outputs.

### Source Code

- `crates/domain/src/notifications.rs`, `crates/db/src/` and `migrations/` own event vocabulary, projection, access decisions, state and indexes.
- `crates/app/src/inbox/delivery.rs`, `crates/app/src/web/inbox/preferences.rs`, `crates/app/src/web/account.rs`, `crates/app/src/nav.rs`, templates and `static/js/inbox-push.js` own web entry, forms, permission UX and shared delivery. Keep root `static/sw.js` with its existing push module.
- `crates/app/src/api/`, `crates/app/src/mcp/{catalog,body_types}.rs`, and `crates/worker/src/` are interface adapters. The domain and state path stays shared.
- Android `android/api/build.gradle.kts`, `app/…/home`, `app/…/inbox` and `MainActivity.kt` wire the generated API and reuse the preferences destination. iPhone `ios/ManbitnaAPI/`, `ios/Manbitna/{Home,Pages,App}` use the existing codegen build plugin, route shell, settings and typed links.
- `tools/seed/src/demo/`, `tools/tokens/src/parity.rs`, `tests/access/tests/main.rs`, `crates/app/tests/` and `tests/e2e/` cover fictional demos, parity and validation.

**Structure decision** — Extend existing modules, standard schema generation and delivery adapters. Keep one shared center domain service for server-rendered, JSON and MCP surfaces. Use the existing workflows, queues, settings, credentials and provider ownership.

## Phase 0 · Research

Completed on the 041 branch. The [research decisions](research.md) cover source event identity and ownership, feed authorization and concurrency, browser activation and recovery, existing vendor configuration and compatibility. Actual environment credentials, provider success and staging performance are validation gates.

## Phase 1 · Design and integration

### 1. Connect source occurrences

| Family | Hook and occurrence | Authority and trigger detail |
| --- | --- | --- |
| Urgent presence escalation | `crates/db/src/presence/mod.rs` escalation transaction and immutable presence event | Owner/backup under 038 FR-027–028 and 005 FR-021; reuse current tracking/access and follow-up predicates |
| Cover | `crates/db/src/absences.rs` and attendance outbox via `crates/db/src/inbox/attendance.rs`; immutable occurrence or source version | Resolve coordinator and backup, substitute and affected teacher under 004/037. In the linked amendment path emit an explicit amendment occurrence if absent. Draft edits and ordinary confirmation keep their event identity. Preserve existing notice/delivery semantics and suppress duplicates |
| Behaviour | `crates/db/src/behaviour/send.rs` initial per-note send, same transaction as the staff alert | One entry per sent note to a director. Author replies sharing a staff event code do not become initial sends. For multi-pupil send, independently recheck each note and pending state. Preserve existing grouped push |
| Suggestion | `crates/db/src/suggestions.rs` and 0084 submission transaction; immutable original submission ID | Capture eligible current director memberships at submission. Reuse 030/037 review access and pending state. Cards stay generic and individual. Push still coalesces by its existing window and opens the review list |
| Extra session | `crates/db/src/extra_sessions/alerts.rs` from create, change and cancel transactions | Use event-specific immutable occurrence identity or existing operation/version, never bare session ID. Direction only per 039 FR-034 for these rows, and exclude actor. Use authorized cancellation history |

Initially project only new occurrences. Detect at plan integration whether each producer already has a stable occurrence identifier or needs one derived from its idempotent committed command. Commit center entries alongside source writes or in the existing replay-safe projector. Do not send push as a side effect of the center projection. Fill transport coverage gaps against the full 037 inventory via existing 005 and staff paths, including current source and event-relevance checks in staff dispatch claim and safe link resolution. Keep native transport-specific presentation.

### 2. Build the center and read operations

Use the [data model](data-model.md) and one set-based eligibility query before counting, paging, marking or opening. Combine the recent indexed slice with source-owned open-work predicates for older actionable rows. Never list or tally restricted rows. Event-specific predicates distinguish a valid cancellation or correction from a superseded pending alert. Use query-plan checks at pilot cardinality and a projection/read race test before release.

Use one snapshot for the bulk read operation and an idempotency command receipt so retries cannot mark later events. Resolve the open destination under current access before saving a read. Source pages re-check independently. Render a validated today/time and chronological view through the school locale. The shared badge excludes suggestions across surfaces. Loading errors expose retry and never change source state.

### 3. Add web preferences and browser onboarding

Render a signed-in Account link for every eligible web membership and the center settings link for direction. Reuse 005 form state and 037 category consent. Maintain legacy preferences URLs. Inspect browser permission and active subscription together with the owned server registration on page entry and return. Reuse legacy worker scope where applicable and avoid duplicate browser subscriptions. Distinguish unsupported, install-required, blocked, ready, enabled and environment-unavailable states. Pin same-origin navigation, verified school host, existing request protections and the configured destination allowlist. Avoid putting subscription values in URLs, responses or logs.

Add the onboarding offer to the signed-in school shell for all eligible memberships, including existing sessions. Evaluate after the shell has established the active role and on page restore or page visibility return. Use a single lightweight initializer per document and reuse the preferences capability checks. Keep offer resolution in origin-local browser storage scoped to the current membership and browser versus standalone mode. Persist a dismissal or an explicit response across visits and avoid duplicate offers across already-open tabs where storage is shared. The in-app offer is dismissible and does not interrupt an active form. Focused task layouts, import screens and the timetable editor omit the offer code to protect their workflow and JavaScript budget. An unseen offer remains eligible when the user returns to a normal school page. Open installation or recovery guidance as appropriate. Invoke browser permission only inside the Enable action.

Use explicit opt-in and per-registration stop, with shared-browser and multi-role isolation. Compare the Web Push sender configuration with UI availability, existing session-aware fallback predicate and revoked/rotated registration handling. Preserve native providers, demo mailbox, email consent, child-specific email exclusion and staff-alert push-only behavior.

### 4. Integrate both native clients and director MCP

Add the optional direction badge to the existing 012 Home summary and regenerate its clients. Register the canonical 041 OpenAPI schema in Android's OpenAPI Generator prebuild and the iOS Swift package sync/build plugin and Xcode package products. Use existing HTTP transport and generated models. Put the native Home row after attention cards. Add the School community entry and searchable service, with original Back state preserved. On web, avoid shifting any existing bottom tabs when adding the desktop rail and More entry. Reuse Account/preferences UI with Back returning to its caller. Use existing typed source route adapters, including a safe authorized fallback for any legitimate cancellation destination currently lacking a native link. All UI copy comes from Fluent.

Expose the director MCP listing and read operations through 026's current membership scope and HTTP paths. Register write bodies and action annotations, including audit entries for actual read mutations and replay tests. Do not expose browser-local permission actions.

### 5. Validate and hand off

Add fictional new entries at seed time and demo tests for both isolated visits and suppressed external providers. Add database integration and negative tests in the existing single access binary, contract and MCP tests, browser layout and state tests, and matched native routes. Measure enqueue/sweep, list, status and mark-all using realistic pilot volume. Then run [quickstart](quickstart.md) staging checks. Record Arabic school review and physical Android and iPhone results before rollout. The next Spec Kit step is tasks, followed by analyze against 005, 017, 026, 030, 033 and 037–040.

## Complexity Tracking

No constitution exceptions or new dependencies. The two tables are justified by per-membership historical event identity independent of delivery and by independently idempotent read receipts. Request-time joins alone cannot preserve that identity, and transport attempt state cannot represent read state. Any future provider, scheduler, retention or paid-tier change requires a recorded plan decision.
