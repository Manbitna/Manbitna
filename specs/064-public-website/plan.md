# Implementation Plan: Public website (`manbitna.com`)

**Branch**: `064-public-website` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/064-public-website/spec.md` and founder-approved Waha 2 mockup in `design/mockups/064-waha-v2/`.

## Summary

Serve the founder-approved Waha 2 public website on `manbitna.com` at `GET /` (Arabic RTL), `GET /fr`
(French LTR) and `GET /en` (English LTR) without touching school-subdomain workspaces (`014`), the
interactive demo build (`010`), or authenticated screens. Every user-facing string moves into
`locales/{ar,fr,en}.ftl` (`vitrine-*` keys) and renders server-side through an Askama template
(`crates/app/templates/pages/vitrine.html`) paired with `/css/vitrine.css`, a tiny CSP-clean progressive
script (`/js/vitrine.js`, `~2 KB` gzipped), and static `@2x` fictional-school captures under
`static/vitrine/`. Mockup review controls (`Original` / `Waha 2` / `Compare` / `Phone` / `Prompt`) are
excluded, while all Waha 2 round 1 to 3 refinements (hero showcase, no checkmark strip, single-row Today
and Fees table filters with blank `من`/`إلى` date chips and Print, single-row conversation filter tabs,
single-phone role + iPhone/Android switcher, paper onboarding section, 8 palettes, anonymous funding note
and 3-item collapsed FAQ) are preserved verbatim. OpenTofu adds a Cloudflare Email Routing rule for
`contact@manbitna.com` alongside `privacy@manbitna.com`.

## Technical Context

**Language/Version**: Rust (workspace edition, `axum` + `askama`), plain ES2022 JavaScript (`static/js/vitrine.js`), CSS3 (`@container`), OpenTofu (Cloudflare provider `5.x`)

**Primary Dependencies**: Existing workspace crates (`app`, `i18n`, `arabic`, `design`); zero new crates or npm packages

**Storage**: Stateless (`0` database tables, `0` database queries per request; optional client `localStorage["mb_vitrine_theme"]` storing `"light"` or `"dark"`)

**Testing**: `cargo test -p i18n`, `cargo test -p app --test vitrine --test http`, `cargo test -p app --features demo --test demo_absent`, compressed JS budget verification via `tools/deploy/build-static.sh`, live browser verification across `320`, `390`, `768`, `1024` and `1440 px`

**Target Platform**: Cloudflare Workers (`workers-rs` + Workers Static Assets) and local `devserver`

**Project Type**: Server-rendered Rust web application + OpenTofu infrastructure

**Performance Goals**: `< 1 ms` Worker CPU and `0` subrequests/DB round trips on `/`, `/fr`, `/en`; `<= 3 KB` gzipped JS (constitutional budget `<= 30 KB`); Static Assets edge-served images/fonts/CSS

**Constraints**: Strict CSP (`default-src 'self'; script-src 'self' 'nonce-...'; style-src 'self' 'nonce-...'` with zero inline `style=` or `on*=` attributes and zero third-party font/script origins); `0px` horizontal overflow from `320px` to `1440px`; zero `.demo-strip` in product captures

**Scale/Scope**: 3 public HTML routes (`/`, `/fr`, `/en`) + 2 trailing-slash redirects, ~140 Fluent keys per locale, 1 Askama template, 1 stylesheet, 1 JS controller, 60 static image assets under `static/vitrine/`, 1 OpenTofu email routing rule

## Constitution Check

*GATE: Passed before Phase 0 research and re-checked after Phase 1 design.*

| Principle / Constraint | How Feature 064 Complies | Status |
|---|---|---|
| I. Arabic First, RTL by Default, No Hard-Coded Strings | `/` is Arabic RTL designed first in Waha typography (`Noto Kufi Arabic` + `IBM Plex Sans Arabic`); `/fr` and `/en` are LTR translations; 100% of user-facing strings live in `locales/{ar,fr,en}.ftl` and are checked by `i18n-export` and `cargo test -p i18n`; URLs/emails/numbers use `<bdi>` isolation. | PASS |
| II. One School, One Tenant | Public routes execute `0` database queries and touch `0` school records. `https://{slug}.manbitna.com` keeps its existing isolated workspace routing (`014`). | PASS |
| III. Access Follows Verified Relationships | Public pages expose only fictional showcase captures; `/fr` and `/en` return `404` on school hosts; existing auth and role checks are untouched. | PASS |
| IV & V. History Preserved; Money Ledger | No writes or financial logic modified; public copy accurately reflects immutable registers/receipts and separate tuition vs teacher-pay ledgers. | PASS |
| VI. Configured per School / Master Brand | Outside any school, `manbitna.com` uses the uncoloured ink Manbitna mark (`#121417` light / `#F2EDE4` dark) on warm Waha sand (`#F6F2EA`), and previews all 8 curated catalog palettes (`design::PALETTES`). | PASS |
| VII. Phone-First & Push Assessment | Verified down to `320px` and `390px` with `>= 44px` touch targets, phone-first hero adaptation, and `~2 KB` gzipped JS. Push notifications assessed in spec: none warranted. | PASS |
| VIII. Pilot-First Simplicity | Zero new dependencies, zero backend state, zero contact-form spam/storage surface (`mailto:contact@manbitna.com`). | PASS |
| Data Protection & Privacy | Collects zero personal data, sets zero tracking cookies, loads zero third-party fonts/scripts, and links directly to `/privacy` in the active language. | PASS |
| Technology & Performance Budgets | `< 1 ms` Worker CPU, `0` DB queries, `~2 KB` compressed JS (`<= 30 KB` budget), static assets served directly by Workers Static Assets (`./static`). | PASS |
| Android & iPhone Parity (017 FR-003) | Public web landing page for `manbitna.com` search/browser discovery (not a school role function); mobile apps open directly to school/demo sign-in. Recorded here per constitution parity clause. | PASS |
| Infrastructure as Code | `contact@manbitna.com` Cloudflare Email Routing rule declared in `infra/modules/cloudflare/email_routing.tf` and wired through `infra/envs/production/` and `.github/workflows/infra.yml`. | PASS |

## Project Structure

### Documentation (this feature)

```text
specs/064-public-website/
├── plan.md              # Implementation plan
├── research.md          # Phase 0 architectural & CSP decisions
├── data-model.md        # Phase 1 stateless view-model entities & field constraints
├── quickstart.md        # Phase 1 runnable test & verification scenarios
├── contracts/
│   └── web-routes.md    # Phase 1 HTTP routes, SEO head, CSP & IaC contract
└── tasks.md             # Phase 2 task breakdown (/speckit-tasks)
```

### Source Code (repository root)

```text
crates/app/
├── src/web/
│   ├── auth.rs                  # Remove `/` route from auth::routes() (moved to vitrine::routes())
│   ├── mod.rs                   # Register `pub mod vitrine;` and merge `vitrine::routes()`
│   └── vitrine.rs               # Public website routes (`/`, `/fr`, `/en`), SchoolHost root delegation, view model
├── templates/pages/
│   └── vitrine.html             # Standalone Waha 2 Askama template (CSP-clean, zero review controls)
└── tests/
    ├── http.rs                  # Update apex `GET /` expectation from `/sign-in` redirect to `200 OK` showcase
    └── vitrine.rs               # Integration tests for `/`, `/fr`, `/en`, SEO head, CSP, Fluent coverage, school host 404/303

locales/
├── ar.ftl                       # `vitrine-*` Arabic source strings
├── fr.ftl                       # `vitrine-*` French translations
└── en.ftl                       # `vitrine-*` English translations

static/
├── css/
│   ├── vitrine-art.css          # Standalone Waha 2, hardware-frame and palette swatch colour tokens
│   └── vitrine.css              # Logical-property Waha 2 styles + `.preview-layout` filter overlays (zero inline styles)
├── js/
│   └── vitrine.js               # Progressive tab/keyboard/platform/palette/theme/menu/zoom controller
└── vitrine/
    ├── sheet.png                # 061 weekly attendance sheet page 2
    ├── scan.png                 # 060 camera sheet-reading preview
    └── screens/*.webp           # 58 @2x light/dark fictional-school captures (zero `.demo-strip`)

infra/
├── README.md                    # Document `contact@manbitna.com` forwarding alongside `privacy@manbitna.com`
├── envs/production/
│   ├── main.tf                  # Pass `contact_forward_to` to `module.cloudflare`
│   └── variables.tf             # Declare optional `contact_forward_to`
└── modules/cloudflare/
    ├── email_routing.tf         # Add `cloudflare_email_routing_rule.contact` (and optional address)
    └── variables.tf             # Declare `contact_forward_to`

.github/workflows/
└── infra.yml                    # Forward optional `TF_VAR_contact_forward_to: ${{ secrets.CONTACT_FORWARD_TO }}`
```

**Structure Decision**: Matches the exact layout used by feature 035 (`crates/app/src/web/privacy.rs` + `crates/app/templates/pages/` + `crates/app/tests/` + `locales/*.ftl` + `infra/modules/cloudflare/email_routing.tf`) plus static showcase assets under `static/` served by Cloudflare Workers Static Assets and `devserver`.

## Complexity Tracking

No constitution violations; table intentionally empty.
