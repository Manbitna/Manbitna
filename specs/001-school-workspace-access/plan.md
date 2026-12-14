# Implementation Plan: School Workspace, Sign-in and Role-Based Access

**Branch**: `001-school-workspace-access` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-school-workspace-access/spec.md`

## Summary

Deliver the foundation every other feature builds on:
- a school workspace per tenant, with identity and calendar settings;
- invitation-based accounts, with sign-in by email one-time code;
- seven roles with their own Arabic RTL home screens, plus explicit switching between
  contexts;
- explicit grants for sensitive permissions, revocation that takes effect on the next request,
  an audit trail, and time-limited platform support grants;
- the same functions on the web and in the native Android app, school administration included
  (FR-025, constitution v1.3.0 parity rule).

Technical approach (constitution v1.3.0):
- **Runtime**: one Rust codebase compiled to WebAssembly on Cloudflare Workers, serving
  server-rendered Askama + htmx pages to browsers and a JSON API (OpenAPI) to a native Android
  app.
- **Data**: Neon PostgreSQL reached through Hyperdrive. Every request runs in a transaction
  that begins with an entry function writing the school context into an owner-only table keyed
  by the transaction (so SQL running as the app role cannot forge it), and row-level security
  enforces tenant isolation in the database (research R2).
- **Portability**: business rules and SQL live in plain Rust crates. The same axum router
  runs natively for tests and as a fallback host.
- **Worker traces (FR-026)**: enable the shared Cloudflare module's `observability.traces.enabled`
  default and the deploy renderer's fallback for staging, production and demo. Existing logs remain
  enabled. Apply infrastructure outputs before deploying each Worker through CI; a code-only deploy
  still reads the saved outputs. Use automatic instrumentation with Cloudflare's default 100% sampling
  and seven-day retention, no SDK or exporter. The free account's shared observability ingestion
  allowance is 0.5 GB/day; ingestion stops at the cap rather than requiring a paid upgrade.
- **Automatic releases (FR-027)**: remove the `infra.yml` push path filter so the existing
  plan, staging/demo apply and reusable deploy jobs run for every push to `main`. Reuse the existing
  readiness gate and per-environment concurrency; production apply/deploy remain manual.

## Technical Context

**Language/Version**:
- Rust stable (1.97+), compiled to `wasm32-unknown-unknown` for Workers and native for
  tests/devserver.
- Kotlin 2.x for Android.
- SQL for PostgreSQL 17.

**Primary Dependencies**:
- Rust:
  - `worker` 0.9 (features `http`, `axum`, `tokio-postgres`, `queue`), `axum` 0.8,
    `tokio-postgres` 0.7 (`js` on Workers), `deadpool-postgres` (devserver pool; handlers get
    an `Extension<Db>` on both hosts, research R1);
  - `askama`, `fluent-bundle`, `uuid` (v7);
  - `sha2`/`hmac`, `serde`.
- Web: htmx 2 (vendored static file).
- Android: Jetpack Compose, Ktor client + kotlinx.serialization (client generated from
  OpenAPI), DataStore + Android Keystore.
- Infrastructure (constitution v1.5.0): OpenTofu ≥ 1.10 with providers `cloudflare/cloudflare`
  `~> 5.27.0` (kept for the registrar resource), `kislerdm/neon` 0.18.0 (exact pin) and
  `integrations/github` (research R15).

**Storage**:
- PostgreSQL 17 on Neon Free (EU region), via Cloudflare Hyperdrive, with query caching
  disabled.
- Cloudflare R2 for school logos.
- Static files on Workers Static Assets.

**Testing**:
- `cargo test`: domain and i18n units, plus SQL/RLS integration tests against a local
  PostgreSQL through the native devserver.
- Access-matrix and tenant-isolation suites.
- Playwright: web end-to-end tests and RTL screenshots.
- Android: JUnit and Compose UI tests.
- Infrastructure: `tofu fmt -check`, `tofu validate` and `tofu plan` in CI for both environments,
  plus a weekly drift check.

**Target Platform**:
- Cloudflare Workers (free plan).
- Browsers: current Chrome/Android, Safari iOS 16.4+, desktop Chrome/Edge/Firefox.
- Android 8.0+ (API 26).

**Project Type**: Web service + server-rendered web app + native Android app.

**Performance Goals**:
- At most 5 ms of Worker CPU per common request (hard limit 10 ms).
- At most 5 database round trips per request.
- Web pages ship at most 30 KB of compressed JS.
- First usable page within 2 s on a low-end Android phone over a slow mobile connection.
- Android: cold start to home within 2 s; download under 15 MB.

**Constraints**:
- Workers Free: 100k requests/day, 10 ms CPU, 50 subrequests, 3 MB compressed bundle.
- Hyperdrive Free: 100k queries/day.
- Email free tier: 100/day.
- Neon Free: 100 CU-hours/month and 1 GB.
- Strict tenant isolation, Arabic-first RTL, and fictional data only until the ANPDP question
  is settled.

**Scale/Scope**:
- Pilot: 1 real school + 1 fixture school, ~50–500 accounts, 7 roles.
- 001 delivers ~15 web pages, ~30 API endpoints, ~12 tables, and ~15 Android screens.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / section | How this plan complies | Status |
|---|---|---|
| I. Arabic first, RTL | Arabic Fluent catalog is the source. `dir="rtl"` layouts with CSS logical properties. `<bdi>` for emails/IDs. Compose layouts default to RTL. Digit, date and Hijri settings honoured. Arabic copy review is part of done. | ✅ |
| II. One school, one tenant | `school_id` on every tenant table. RLS with `FORCE ROW LEVEL SECURITY`. The app role has no `BYPASSRLS`. The school context is written per transaction by the entry functions into a table the app role cannot write, so it cannot be forged with `set_config` (migration 0008; research R2). Composite foreign keys. Isolation tests with two fixture schools. | ✅ |
| III. Access follows relationships | A policy crate evaluates memberships, grants and assignments on every request. Sensitive permissions are separate grants. Access matrix with negative cases. Explicit context switching. | ✅ |
| IV. History preserved | Memberships and grants end with a date and reason instead of being deleted. An append-only audit table is written in the same transaction. | ✅ |
| V. Money ledger | No money in 001. Salary and tuition permissions are defined here as separate grants. | ✅ n/a |
| VI. Configured per school | Timezone, currency, weekends, digits, dates, attendance mode, languages and branding are school settings. The second fixture school differs on every one. | ✅ |
| VII. Phone-first | Native Android for every role, administration included. Web pages within the 30 KB JS budget. Office pages work on phones. | ✅ |
| VIII. Pilot-first simplicity | No SSO, no SMS, no iOS app. All rules and validation live on the server once; Android admin screens are thin forms over the API. See Complexity Tracking. | ✅ |
| Data protection | Minimal identity data (name, email, role). Contact numbers are not in 001. Fictional data only. Tokens and codes are stored hashed. Secrets live in Worker secrets, set from OpenTofu outputs or CI secrets, never in the repository. | ✅ |
| Technology constraints | Exact stack of v1.5.1. Android parity: every web function has an API endpoint and an Android screen; the operator console is the only web-only part. CPU, subrequest and query budgets checked in the spike and in CI. Free tiers only. | ✅ (spike pending, see research R1) |
| Infrastructure as code (v1.5.1) | Every resource (the `manbitna.com` registrar settings and imported zone, Cloudflare DNS, R2, Queues, Hyperdrive, Worker domains (rendered into the deploy config); one Neon project per environment, databases, roles; GitHub settings and secrets) is declared in `infra/` and applied from CI with encrypted state. `wrangler.jsonc` is rendered from OpenTofu outputs. Exceptions are listed with runbooks (research R15). | ✅ |
| Spec-driven workflow | Plan → tasks → analyze → implement. Tests required for isolation, access, audit and RTL. | ✅ |

**Gate result**: PASS. No unjustified violations.

**Post-design re-check (after Phase 1)**: PASS. The data model keeps every tenant table under
RLS. Global identity tables (accounts, sessions, sign-in codes) are reachable only through
security-definer functions that return the caller's own rows. The contracts expose no
cross-school listing. The operator console reads only school metadata unless a support grant is
active.

## Project Structure

### Documentation (this feature)

```text
specs/001-school-workspace-access/
├── plan.md              # This file
├── research.md          # Phase 0: decisions and the runtime spike
├── data-model.md        # Phase 1: tables, RLS, state transitions
├── quickstart.md        # Phase 1: validation guide
├── contracts/
│   ├── openapi.yaml     # JSON API used by the Android app
│   └── web-routes.md    # Server-rendered pages, htmx fragments, cookies and headers
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (repository root)

```text
Cargo.toml                    # Rust workspace
crates/
├── domain/                   # Pure rules: roles, permissions, policy `can()`, invitation/session/
│                             #   one-time-code rules, settings validation, errors. No I/O.
├── arabic/                   # Search normalisation, digit systems, month names, Hijri display,
│                             #   bidi helpers. No I/O.
├── i18n/                     # Fluent bundles (embeds locales/*.ftl), message lookup, formatting.
├── db/                       # tokio-postgres repositories, request context (`app.begin_request`),
│                             #   audit writer, sign-out and code purge, usage functions, persons
│                             #   (writes `name_search`). Depends on tokio-postgres, `domain` and `arabic`.
├── app/                      # axum Router: web pages (Askama templates in crates/app/templates/),
│   └── templates/            #   JSON API `/api/v1`, auth extractors, CSRF/Origin checks. Generic over
│                             #   ports: Mailer, Clock, FileStore, Queue.
├── worker/                   # cdylib entry for Workers: fetch/queue/scheduled handlers; adapters for
│                             #   Hyperdrive, R2, Queues, email HTTP API, secrets.
└── devserver/                # Native binary: same Router on tokio with a local Postgres pool.
migrations/                   # Numbered plain-SQL files: schema, RLS policies, functions, grants.
locales/                      # ar.ftl (source of truth), fr.ftl, en.ftl
static/                       # htmx.min.js (vendored); tokens.css, base.css, components.css, js islands,
                              #   fonts, icons sprite and manifest.webmanifest from 009; sw.js arrives
                              #   with 004/005 (offline register, web push)
tools/
├── migrate/                  # Rust forward-only runner (replaces refinery, research R13) applying
│                             #   migrations over a direct (non-Hyperdrive) connection
├── seed/                     # Fictional fixture schools (مدرسة السدر + a second school)
└── i18n-export/              # Fluent → Android strings.xml / plurals
tests/
├── access/                   # Rust: access matrix + tenant isolation against Postgres with RLS
└── e2e/                      # Playwright: sign-in, role homes, context switch, RTL screenshots
android/
└── app/src/main/java/com/manbitna/app/
    ├── auth/                 # Email code sign-in, invitation App Links, token storage
    ├── context/              # Membership list and context switcher
    ├── home/                 # Role homes for all six school roles
    ├── admin/                # Settings, logo (photo picker), campuses, people, invitations,
    │                         #   roles, grants, audit trail, support grants
    ├── api/                  # Generated OpenAPI client
    └── ui/                   # Theme (school palette + typeface from the 009 catalog), RTL, components
infra/                        # OpenTofu (research R15): the only place infrastructure is defined
├── bootstrap/                # One-time: R2 state bucket and CI token (local, encrypted state)
├── modules/
│   ├── cloudflare/           # Imported zone and registrar settings, DNS (incl. email records), R2
│   │                         #   buckets, queues, Hyperdrive; Worker hostname as an output
│   ├── neon/                 # One project per environment, database, owner and app roles
│   └── github/               # Repository settings, Actions variables and secrets
├── envs/
│   ├── staging/              # Backend key + variables; applied automatically from main
│   └── production/           # Backend key + variables; applied by a manual CI run
└── README.md                 # Exceptions no provider can manage, each with a runbook
tools/deploy/                 # Renders wrangler.jsonc from `tofu output -json`; deploy and migrate steps
wrangler.dev.jsonc            # Local development only (no account IDs); production config is rendered
```

**Structure Decision**:
- **Rust workspace.** Pure crates (`domain`, `arabic`, `i18n`) and SQL (`db`) stay free of
  any Workers dependency, as the constitution requires.
- **One router, two hosts.** `app` holds the axum router used by both `worker` (production)
  and `devserver` (tests, local development, and the fallback host).
- **Android** is a separate Gradle project under `android/`.
- **Static files** are served by Workers Static Assets, so they never invoke the Worker.
- **Infrastructure** lives only in `infra/`. CI applies it, then a separate deploy step builds the
  Worker, renders `wrangler.jsonc` from the OpenTofu outputs, deploys code and static files, and
  runs migrations. No production `wrangler` configuration is written by hand.

## Complexity Tracking

| Choice | Why needed | Simpler alternative rejected because |
|---|---|---|
| 7 Rust crates instead of 1 | The constitution requires domain/SQL code to be free of Workers dependencies. The devserver gives fast native tests and a fallback host. Pure crates compile and test in seconds. | A single crate would mix the WASM-only `worker` API with business rules, so native tests and the Cloud Run fallback would be impossible. |
| Two client UIs (web pages + native Android), each with every function including administration | Founder decisions (constitution v1.2.0 native Android; v1.3.0 parity). Mitigation: rules, validation and Arabic messages live once on the server; both clients render server answers; one Fluent catalog; contract tests run every admin action through both the web routes and the API. | One shared UI codebase and web-only administration were both rejected by the founder. |
| OpenTofu with three providers and two environments | Constitution v1.5.0 requires every resource as code; staging is needed for the `/design` reference and pre-production checks. | Hand-created resources drift and can't be rebuilt; wrangler alone can't manage DNS, Neon or GitHub. |
| `devserver` native binary | Runs access and isolation tests against real RLS without building WASM. It is the portability fallback. | Testing only through `wrangler dev` is slow and can't easily run hundreds of matrix cases. |
## HTTP response deadline and database diagnostics (FR-026a)

- Apply a five-second timer at the Worker HTTP boundary, including the demo preflight. Use the
  shared HTTP error renderer and request ID on expiry. Keep successful responses and ordinary
  validation refusals on their existing paths. Close the request's database connection on expiry
  or cancellation. A commit in progress has an uncertain outcome and is never replayed.
- Observe the existing PostgreSQL socket. Track startup, transaction commands, prepared statement
  fingerprints and protocol completion per connection. Log only the operation identifier, elapsed
  time and request ID on transport failure or deadline. No wire data enters the log. The platform
  timer works even when the network is stalled before PostgreSQL can enforce a timeout.
- Verify the deadline race, localised web/API responses, fragmented and pipelined protocol frames,
  and that statement parameters and result contents are ignored. Validate wasm and demo builds.

## 2026-12-14 amendment: administration navigation and editable support

- Administration navigation: add a top-level web destination for Support access under
  Administration, gated by the same action as the page itself. Move its link from the People tabs
  to the Settings and Administration tab group, using the existing route and translation. Android
  and iPhone already provide a separate Support destination in their office navigation.
- Extend the existing grant flow with explicit edit consent and store the approved scope. Grandfather
  grants with legacy read-only consent. The same persisted scope serves the web and existing mobile
  grant screens. Keep per-grant audit and the existing permission checks for approving and revoking.
- Use the existing school routes and validation for the operator workspace. Provide a grant-bound
  actor that has its own accountable school workflow identifier for tables that require a
  membership or person foreign key. Never reuse the approving director's identity. Use the existing
  request context as the database trust boundary. The grant, selected school, live session and
  active operator must be checked on each web or API request that can reach the grant-bound actor.
- Grant each applicable domain permission explicitly, including the distinct sensitive permissions.
  Keep payment and pay ledgers, change history, approval rules and tenant boundaries. Keep the
  school in control of access: approval and renewal require an independent school actor, the
  support actor cannot turn itself into a permanent member, and the school's last-manager guard
  ignores delegated actors. The operator workspace is web-only.
- Negative cases include opposite-school and wrong-operator requests, direct write endpoints after
  revoke or expiry, legacy read-only grants, removed operators, and attempts to renew or extend
  the operator's access. Verify write audit across school administration, roster, attendance,
  tuition and teacher pay where implemented. Add any required SQL functions to the app-callable
  allowlist, and cover new school data in the fictional demo.
