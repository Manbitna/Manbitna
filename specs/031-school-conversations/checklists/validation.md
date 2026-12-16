# 031 School conversations · Validation record (2026-12-16)

## Automated checks passed locally

- [x] **Domain unit tests**: `cargo test -p domain conversations` — 5/5 passed (guardian attribution masking, poll dedup/bounds, signed cursor roundtrip & scope, organiser remit, per-kind post rules).
- [x] **Fluent i18n completeness & mobile export**: `cargo run -q -p i18n-export && cargo test -p i18n` — 13/13 passed; 3,322 strings exported to Android `strings.xml` and iOS `Localizable.xcstrings`.
- [x] **PostgreSQL access, RLS, tenant isolation & negative matrix**: `MANBITNA_REQUIRE_DB=1 cargo test -p access-tests --test access -- conversations:: tenant_isolation:: no_context::` — 21/21 passed (two fixture schools, student exclusion, role switch, guardian masking, opt-in toggles, official answers, useful votes, closure, polls, idempotency & 409 conflict, moderation hide + preserved original + audit, linked corrections, rejoin history floor).
- [x] **Demo school coverage & copy fidelity**: `MANBITNA_REQUIRE_DB=1 MANBITNA_TEST_DEMO=1 cargo test -p access-tests --test access -- demo_template:: demo_isolation:: demo_copy::` — 20/20 passed (all 13 new tables seeded & copied cleanly with zero pending delivery rows).
- [x] **App API, live notifier & demo mailbox**: `cargo test -p app --test conversations`, `cargo test -p app --lib conversations::`, `cargo test -p app --features demo --test demo_mailbox` — passed (including 404 verification that no partnership route exists).
- [x] **Cloudflare Worker Durable Object & Wrangler config**: `cargo check -p worker@0.1.0`, `cargo check -p devserver`, `python3 tools/deploy/test-render-wrangler.py` — passed (`SchoolLive`, `CHAT_LIVE` binding, `v1-school-live` SQLite class migration, `CONVERSATIONS_LIVE_ENABLED` flag).
- [x] **Design budgets, OpenAPI sync & Android/iPhone parity**: `cargo run -q -p tokens -- verify`, `tokens budget`, `tokens parity` (25/25 shell/home rows including V01–V03, 41/41 components), `./ios/ManbitnaAPI/sync-contracts.sh --check` — all passed.
- [x] **Native Android unit tests**: `./gradlew :app:testDebugUnitTest --tests "com.manbitna.app.conversations.*" --tests "com.manbitna.app.home.OfficeNavigationTest"` — passed (`:api:generateOpenApi031` + ViewModel + navigation).
- [x] **Native iPhone Simulator unit tests**: `DD=/tmp/mb-dd-031 ./ios/scripts/xcb.sh test -only-testing:ManbitnaTests/ConversationsTests -only-testing:ManbitnaTests/SchoolNavigationTests` — 11/11 passed (`Conversations031` SwiftPM client + SwiftUI views + ViewModel + 69-page Android parity).

## Pending before production rollout

- [ ] **Staging Durable Object spike (research.md R6)**: measure p95 delivery/catch-up, hibernation GB-s, Worker CPU (< 10 ms), and daily request/DB headroom in staging before toggling `conversations_live_enabled = true`.
- [ ] **Physical device checks**: walk conversations on an Android phone and iPhone over intermittent cellular connectivity.
- [ ] **Arabic-speaking school review (SC-001, SC-002)**: confirm copy, role labels (`وليّ أمر`), moderation workflow, and private vs public reply clarity with pilot school staff.
- [ ] **Playwright E2E against running demo devserver**: `npx playwright test tests/e2e/conversations.spec.ts`.
