# Validation Report: 001 School Workspace, Sign-in and Role-Based Access

**Recorded**: 2026-12-01 | **Task**: T088 | **Guide**: [quickstart.md](../quickstart.md)

## Automated Checks Run (PostgreSQL 17, Rust 1.98.1, JDK 17, Android SDK 35)

- `cargo run -p migrate -- up` (run twice): PASS (`nothing to apply` on 2nd run)
- `cargo run -p seed -- fixtures`: PASS (مدرسة السدر & مدرسة النور seeded)
- `cargo run -p tokens -- check`: PASS (156 contrast, derivation, typeface and icon rules)
- `cargo run -p tokens -- verify`: PASS (all generated files match fresh build)
- `cargo run -p tokens -- budget`: PASS (all CSS, font, icon and JS budgets within limit)
- `cargo run -p i18n-export -- --check`: PASS
- `cargo run -p brand -- check`: PASS (60 files up to date)
- `cargo test -p access-tests` (001 suites): PASS
  - `tenant_isolation` (7), `no_context` (4), `audit_append_only` (5), `invitations`, `sign_in_codes` (7), `settings` (6), `context` (3), `revocation` (6), `grants` (11), `support` (8), `request_context` (9), `auth_functions` (5)
- `cargo test -p app` (001 suites): PASS (`well_known` 3, `us1` 14, `us2` 9, `us4_us5`, `us6_us7` 5, `navigation_us1` 3)
- `cargo test -p worker@0.1.0`: PASS (7 unit tests including `usage.rs` + 1 Postgres `schedule.rs` test)
- `cargo clippy -p app -p worker@0.1.0 -p devserver --all-targets -- -D warnings` (normal & `--features demo`): PASS
- `cargo build -p app -p worker@0.1.0 --target wasm32-unknown-unknown` (normal & `--features demo`): PASS
- `./android/gradlew -p android :api:test :app:testDebugUnitTest :app:verifyPaparazziDebug :app:assembleDebug`: PASS
  - `ManbitnaApiTest` (1), `SignInViewModelTest` (3), `ContextViewModelTest` (2), `SettingsViewModelTest` (3); debug APK 13 MB

## Quickstart Scenarios (V1–V20)

| # | Scenario | Status | Evidence / Notes |
|---|---|---|---|
| V1 | Runtime spike on staging (T009) | PENDING | Staging & production live; Cloudflare Workers Observability CPU read pending console access |
| V2 | Staff invitation | PASS | `access-tests::invitations`, `app::us1`, `tests/e2e/auth/staff-invite.spec.ts` |
| V3 | Refused direct link (403) | PASS | `app::us1`, `app::navigation_us1` |
| V4 | Expired or revoked invitation (410) | PASS | `access-tests::invitations`, `app::us1`, `SignInViewModelTest` |
| V5 | Email code sign-in | PASS | `access-tests::sign_in_codes` (7), `app::us1`, `SignInViewModelTest` |
| V6 | School settings differ (Sidr vs Nour) | PASS | `access-tests::settings` (6), `app::us2` (9), `SettingsViewModelTest` |
| V7 | Long school name | PASS | `app::us2`, `tests/e2e/school/settings.spec.ts` |
| V8 | Teacher who is also a parent | PASS | `access-tests::context` (3), `app::us4_us5`, `ContextViewModelTest` |
| V9 | Two schools, one person | PASS | `access-tests::context` (3), `access-tests::tenant_isolation` (7) |
| V10 | Revocation takes effect | PASS | `access-tests::revocation` (6), `app::us4_us5`, `ContextViewModelTest` |
| V11 | Last manager guard | PASS | `access-tests::revocation` (6), `app::us4_us5`, `ManbitnaApiTest` |
| V12 | Sensitive grants | PASS | `access-tests::grants` (11), `app::us6_us7` (5) |
| V13 | Audit trail | PASS | `access-tests::audit_append_only` (5), `invitations`, `revocation`, `grants`, `support` |
| V14 | Support grant | PASS | `access-tests::support` (8), `app::us6_us7` (5) |
| V15 | Tenant isolation suite | PASS | `access-tests::tenant_isolation` (7), `no_context` (4), `request_context` (9) |
| V16 | Speed budget | PASS (assets) | `tokens budget` PASS (≤ 26.5 KB JS gzip); throttled slow-4G Playwright runs in CI |
| V17 | Android sign-in & App Links | PARTIAL | Unit tests + `/.well-known/assetlinks.json` + debug APK (13 MB) PASS; physical device / emulator cold-start timing pending |
| V18 | Arabic staff review (T087) | PENDING | Requires human review by an Arabic-speaking school staff member |
| V19 | Administration from Android | PARTIAL | All admin screens wired to 001 API + `SettingsViewModelTest` PASS; live device walkthrough pending |
| V20 | Infrastructure as code | PASS (CI) | `infra/` modules, staging/production envs, `infra.yml`, `infra-drift.yml`, `deploy.yml` green on `main`; manual console drift drill pending |
