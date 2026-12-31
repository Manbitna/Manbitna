# Implementation Plan: Connect to Your School

**Branch**: `connect-to-school` | **Date**: 2026-12-31 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/065-connect-to-school/spec.md` and founder-approved Round 2 mockup at `design/mockups/065-connect-to-school/`.

## Summary

Add a full-screen, passwordless school connection flow on `manbitna.com` (`/connect`, `/connect/code`, `/connect/schools`, `/connect/handoff`) plus a single-use cross-host entry endpoint (`POST /connect/enter`) on `{slug}.manbitna.com`. Update the `064` public website header, mobile drawer, and footer member banner to expose «الدخول إلى مدرستي» with the shipped school icon while removing the repeated header «جرّب منبتنا» button. No session cookie is ever written on `manbitna.com`.

## Technical Context

**Language/Version**: Rust (stable workspace), SQL (PostgreSQL on Neon), Askama templates, Fluent (`locales/{ar,fr,en}.ftl`), plain CSS/JS (no JS build step).

**Primary Dependencies**: Existing workspace crates (`axum`, `askama`, `tokio-postgres`, `sha2`, `uuid`, `i18n`, `arabic`, `domain`, `db`, `design`). Zero new crates or third-party dependencies.

**Storage**: One new owner-only PostgreSQL table `public.connect_handoffs` (migration `0149_connect_to_school.sql`) plus three `SECURITY DEFINER` functions in schema `app`.

**Testing**: `i18n` catalog tests, `tools/tokens` check & parity, `stylelint`, `app` unit/integration tests (`invalid_log`, `vitrine`, `connect`, `demo_absent`), `cargo check -p app --features demo`, and `access-tests` (`connect::`, `request_context::`, `demo_functions::`, `tenant_isolation::`).

**Target Platform**: Cloudflare Workers (`wasm32-unknown-unknown`) + native `devserver`. Web-only feature (mobile apps already sign in by email only).

**Project Type**: Multi-crate Rust web application + server-rendered HTML/CSS.

**Performance Goals**: Common requests stay well under Workers Free limits (10 ms CPU, 50 subrequests). Zero extra JS shipped on `/connect` beyond existing `forms.js`; zero extra JS on `vitrine.html`.

**Constraints**: Zero cookies on `manbitna.com`; handoff tickets transmitted only in POST body (never URLs); zero inline styles or event handlers under CSP; Arabic-first RTL; subtle Waha borders (`#DDD3C2` / `#3E3730`); logical CSS properties in `vitrine.css`.

**Scale/Scope**: 1 migration, 1 db module edit, 1 new web handler module, 6 small Askama templates, 3 edited app files (`school_host.rs`, `http.rs`, `invalid_log.rs`), `vitrine` header/footer update, Fluent strings in 3 locales, and targeted tests.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Arabic First, RTL by Default | PASS | Designed and reviewed in Arabic RTL first; FR/EN translations in Fluent; bidi isolation (`<bdi dir="ltr">`) around emails and school hosts; no hard-coded strings. |
| II. One School, One Tenant | PASS | Tickets are bound to one `school_id` and verified against `p_school_slug` on redemption; cross-school ticket swap fails closed with zero session created; covered by automated negative tests. |
| III. Access Follows Verified Relationships | PASS | Active non-support memberships checked at both verification/exchange and redemption; ended memberships and closed schools are refused. |
| IV. History Is Preserved | PASS | Does not alter school records or audit history; uses `auth_sessions` through existing `app.start_session`. |
| V. Money Is a Ledger | N/A | No money or tuition touched. |
| VI. Configured per School | PASS | School chooser and handoff display each school's curated palette via `[data-pal="..."]`; outside a school, Manbitna mark stays uncoloured (ink). |
| VII. Phone-First / Mobile Push / Parity | PASS | Full-screen `48 px`/`72 px` touch targets, works without JS. Mobile push assessment: no new notification events. Parity note: Android and iPhone already ask only for email + code, so no mobile screens are needed. |
| VIII. Pilot-First Simplicity | PASS | Reuses `001` OTP, `014` subdomain routing, `053` cross-host POST ticket pattern, `064` vitrine styles, and `forms.js`. Zero new dependencies. |
| Data Protection & Observability | PASS | Zero new personal-data fields. `ticket` and `grant` redacted in `invalid_log`. Tickets never appear in URLs or Grafana exports. |
| Demo Build Exclusion | PASS | `connect::routes()` excluded under `#[cfg(feature = "demo")]`. |
| SQL Security & Allowlist | PASS | `public.connect_handoffs` has RLS enabled and zero grants to `manbitna_app`. New SQL functions revoked from `PUBLIC`, granted only to `manbitna_app`, and listed in `APP_CALLABLE_FUNCTIONS`. |

Re-check post-design: all gates pass with zero violations.

## Project Structure

### Documentation (this feature)

```text
specs/065-connect-to-school/
├── spec.md
├── checklists/requirements.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/web-routes.md
├── quickstart.md
└── tasks.md
```

### Source Code (repository root)

```text
migrations/
└── 0149_connect_to_school.sql        # connect_handoffs table + 3 SECURITY DEFINER functions
crates/db/src/
└── auth.rs                           # ConnectMembership, ConnectVerification, wrappers
crates/app/src/
├── http.rs                           # is_same_site exemption for POST /connect/enter
├── invalid_log.rs                    # redact "ticket" and "grant" fields
├── school_host.rs                    # allowlist /connect/enter on school subdomains
└── web/
    ├── mod.rs                        # merge connect::routes()
    ├── connect.rs                    # /connect* & /connect/enter handlers (non-demo only)
    └── vitrine.rs                    # header/footer connect copy + connect_href
crates/app/templates/
├── connect/
│   ├── email.html
│   ├── code.html
│   ├── schools.html
│   ├── handoff.html
│   ├── empty.html
│   └── expired.html
└── pages/vitrine.html                # header/drawer/footer entry points with inline #i-school
static/css/
├── components/pages.css              # connect reading column / topbar / handoff / badge layout
├── components.css                    # regenerated via cargo run -p tokens
└── vitrine.css                       # header/mobile/footer connect link styles (logical + tokens)
locales/
├── ar.ftl
├── fr.ftl
└── en.ftl
tests/access/
├── src/lib.rs                        # GLOBAL_TABLES + APP_CALLABLE_FUNCTIONS
└── tests/
    ├── main.rs                       # mod connect;
    ├── connect.rs                    # DB security, attempt lock, replay, expiry, cross-school
    ├── demo_template.rs              # skip connect_handoffs
    └── demo_copy.rs                  # skip connect_handoffs
crates/app/tests/
├── vitrine.rs                        # assert header/drawer/footer connect links & no repeat CTA
└── connect.rs                        # HTTP routes, CSP, no-store, zero cookies, host boundaries
```

## Complexity Tracking

No constitution violations or unjustified dependencies.
