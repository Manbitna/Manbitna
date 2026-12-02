# Validation record: 010 Demo School (T052)

Recorded against PostgreSQL 17 with fresh `migrate up --demo`, `seed demo-template`, and fictional
data only.

## Automated checks run

- **Product build (no `demo` feature, V5 / FR-001)**:
  - `cargo test -p app --test demo_absent` — PASS (3/3 passed)
  - `cargo build -p worker@0.1.0 --target wasm32-unknown-unknown` — PASS
  - CI deploy guard script (`.github/workflows/deploy.yml` non-demo jobs contain no `--features demo`, `--demo`, or `demo-template`) — PASS
- **Demo build (`--features demo`)**:
  - `cargo build -p worker@0.1.0 --features demo --target wasm32-unknown-unknown` — PASS
  - `migrate up --demo` (twice: 36 applied, then `nothing to apply`) — PASS
  - `seed demo-template` (twice: version 4, then `nothing changed`) — PASS
  - `cargo test -p app --features demo --lib --test demo --test demo_mailbox` — PASS (130 lib + 15 demo + 6 demo_mailbox = 151/151 passed)
- **PostgreSQL 17 access & invariant suites (`MANBITNA_REQUIRE_DB=1 MANBITNA_TEST_DEMO=1`)**:
  - `school_maintenance` (6/6), `demo_functions` (4/4), `demo_copy` (7/7), `demo_erase` (3/3), `demo_limits` (4/4), `demo_isolation` (3/3), `demo_dates` (2/2), `demo_template` (3/3) — PASS (32/32 passed)
  - Local SQL timings on PostgreSQL 17: `app.demo_new_copy` = 97.8 ms (budget < 2,000 ms); `app.demo_erase_copy` = 63.9 ms (budget < 1,000 ms).
- **Playwright `demo` E2E suite (`MANBITNA_E2E_DEMO=1 npx playwright test --project demo`)**:
  - `entrance.spec.ts`, `copies.spec.ts`, `mailbox.spec.ts`, `try.spec.ts`, `inbox-mailbox.spec.ts`, `inbox-stories.spec.ts` — PASS (23/23 passed in 6.5 s across desktop and phone viewports)
- **Android (T022, `JAVA_HOME=temurin-17`, `ANDROID_HOME=~/Library/Android/sdk`)**:
  - `./gradlew :api:test` (includes `DemoApiContractTest`) — PASS
  - `./gradlew :app:testDebugUnitTest --tests "com.manbitna.app.auth.*" --tests "com.manbitna.app.context.*" --tests "com.manbitna.app.demo.*"` (`DemoViewModelTest` + regression) — PASS
  - `./gradlew :app:assembleDemo` — PASS (demo APK assembled cleanly)
- **Web demo infrastructure (T049, OpenTofu `1.13.11`)**:
  - `tofu fmt -check -recursive -diff infra` — PASS
  - `tofu validate` on `infra/envs/staging`, `infra/envs/demo`, `infra/envs/production` — PASS
  - `tools/deploy/render-wrangler.sh` verified for `demo` (binds `EVENTS_QUEUE`, omits `EMAIL_QUEUE`, rejects `email_queue != null`) and `staging` (binds both) — PASS

## Quickstart validation scenarios V1–V17

| # | Scenario | Status | Evidence |
|---|---|---|---|
| V1 | Entrance (description, warning, 7 personas, ar/fr/en switch) | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/entrance.spec.ts` |
| V2 | First pick opens director's home of a new copy with demo bar | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/entrance.spec.ts`, live local check |
| V3 | Role change keeps copy, revokes previous session, teacher sees only her groups | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/entrance.spec.ts` |
| V4 | Guardian gets 403 on director page (no extra rights) | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/entrance.spec.ts` |
| V5 | Product build without `demo` answers 404 on every demo route; `/` -> `/sign-in` | PASS | `crates/app/tests/demo_absent.rs`, CI deploy guard |
| V6 | Two visitors isolated; template unchanged | PASS | `tests/access/tests/demo_copy.rs`, `demo_isolation.rs`, `tests/e2e/demo/copies.spec.ts` |
| V7 | Returning visitor continues in same copy | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/copies.spec.ts` |
| V8 | Start over erases old copy and creates fresh copy as same persona | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/copies.spec.ts` |
| V9 | Expiry erases idle copies after 7 days leaving 0 rows | PASS | `tests/access/tests/demo_erase.rs` |
| V10 | Demo mailbox captures invitations & inbox deliveries; nothing sent; invite acceptance closed | PASS | `crates/app/tests/demo_mailbox.rs`, `tests/e2e/demo/mailbox.spec.ts`, `inbox-mailbox.spec.ts` |
| V11 | Any visit date (Sunday, Thursday, Friday, August, +2y) lands in a teaching week | PASS | `tests/access/tests/demo_dates.rs` |
| V12 | Budget on web demo environment (Neon Free + Cloudflare Worker CPU/subrequests) | PENDING (T051) | Local SQL baseline: `demo_new_copy` 97.8 ms, `demo_erase_copy` 63.9 ms; live Neon/Worker check pending deploy of `infra/envs/demo` |
| V13 | Rate limit (10/hr/IP) and capacity eviction / busy banner | PASS | `tests/access/tests/demo_limits.rs`, `crates/app/tests/demo.rs` |
| V14 | Local demo (`docker compose up --build` / native devserver) | PARTIAL LOCAL / CI COVERED | Native `MANBITNA_DEMO=1` + PG17 Docker verified live at `http://localhost:8787` (V1–V10 smoke pass); local Docker VM had 2.1 GB free RAM without swap (Rust release build of `crates/app` needs >= 4 GB RAM in Docker VM; CI `demo-compose` job runs the full Compose smoke test on 7 GB runners) |
| V15 | Template coverage (`demo_template` test) | PASS | `tests/access/tests/demo_template.rs` (3/3 passed) |
| V16 | Import offers sample rosters only and refuses arbitrary uploads | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/try.spec.ts` |
| V17 | Things to try: every persona suggestion answers 200 | PASS | `crates/app/tests/demo.rs`, `tests/e2e/demo/try.spec.ts` |

## Remaining human / external gates

- **T051 (V12 on web demo)**: run once `infra/envs/demo/` is applied and `deploy (demo)` publishes `https://demo.manbitna.com`.
- **T053 (SC-009)**: founder's director and two staff members review the demo school for realism.
