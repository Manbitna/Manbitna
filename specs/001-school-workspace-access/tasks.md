---

description: "Tasks for 001-school-workspace-access"
---

# Tasks: School Workspace, Sign-in and Role-Based Access

**Input**: Design documents from `/specs/001-school-workspace-access/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md)
- Feature 009 Phase 1–2 (workspace, `crates/app`, `crates/devserver`, Android project, tokens)
- The founder's Cloudflare, Neon and GitHub accounts and bootstrap secrets (`infra/README.md`)

**Tests**: Required. The constitution mandates tenant-isolation, access-matrix, audit and RTL
tests for every feature touching school data. Each story lists its tests first; they must fail
before the implementation makes them pass.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US7 from [spec.md](spec.md).

## Path Conventions

Repository root as in [plan.md](plan.md) → Project Structure: `crates/`, `migrations/`,
`locales/`, `static/`, `tools/`, `tests/`, `android/`, `infra/`, `.github/workflows/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Infrastructure first** (constitution v1.5.0, research R15): T001–T008 define every resource as
code and create staging; T009 is the runtime spike on it.

- [x] T001 Write `infra/README.md`: the things no provider can manage, each with a runbook (research R15). These are: creating the Cloudflare, Neon, GitHub, Resend and Google Play accounts; the bootstrap GitHub secrets (`CLOUDFLARE_API_TOKEN`, `NEON_API_KEY`, the fine-grained GitHub token, `TOFU_STATE_PASSPHRASE`, the R2 state credentials); Resend domain verification and API key; the Google Play Console listing
- [x] T002 Create `infra/bootstrap/` (OpenTofu; local state encrypted with the `pbkdf2` key provider and committed): the R2 bucket `manbitna-tofu-state` and a scoped CI API token. Test whether R2 accepts the S3 conditional writes `use_lockfile` needs, and record the outcome in `specs/001-school-workspace-access/research.md` R15
- [x] T003 [P] Create the Neon module `infra/modules/neon/` (provider `kislerdm/neon`, pinned exactly; research R15). It holds: one project per environment in the EU region; database `manbitna`; login roles `manbitna_owner` and `manbitna_app`; sensitive outputs for the owner connection URL and the app role credentials. Grants and RLS stay in migrations
- [x] T004 [P] Create the Cloudflare module `infra/modules/cloudflare/` (provider `cloudflare/cloudflare` held at `~> 5.27.0`, the last version with `cloudflare_registrar_domain`; research R15). It holds, for production only: the existing `manbitna.com` zone (imported) and its registrar settings via `cloudflare_registrar_domain` (auto-renew, transfer lock and privacy on). For both environments: zone DNS records, including the email provider's SPF, DKIM and DMARC; R2 buckets for logos and exports; queue `EMAIL_QUEUE`; the Hyperdrive config built from the Neon app role, with query caching disabled (research R2). It exposes deploy outputs (the Worker hostname, Hyperdrive id, bucket and queue names, route, the single cron schedule `*/10 * * * *` (research R16), rate-limit namespace id, compatibility date) and an `OTP_PEPPER` from `random_password`
- [x] T005 [P] Create the GitHub module `infra/modules/github/` (provider `integrations/github`): repository settings, Actions variables (account id, environment names), and the Actions secrets the deploy step needs, passed through from variables
- [x] T006 Create `infra/envs/staging/` and `infra/envs/production/`, each with: an S3 backend on `manbitna-tofu-state` (one key per environment, R2 endpoint settings, `use_lockfile` per T002's outcome); an `encryption` block (`aes_gcm`, `enforced = true` for state and plans) whose `pbkdf2` key provider comes from the `TF_ENCRYPTION` environment variable built from `TOFU_STATE_PASSPHRASE`; the R2 endpoint from `AWS_ENDPOINT_URL_S3`; provider version pins; the module instances; a committed `.terraform.lock.hcl`. Add `infra/.opentofu-version`
- [x] T007 Create the infrastructure workflows. `.github/workflows/infra.yml` runs on pushes touching `infra/`: `tofu fmt -check`, `validate` and `plan` for both environments; it applies staging automatically, production only through `workflow_dispatch`, with one `concurrency` group per environment. `.github/workflows/infra-drift.yml` runs `tofu plan -detailed-exitcode` weekly on both environments and fails on drift
- [x] T008 Create the deploy step. `tools/deploy/render-wrangler.sh` renders `wrangler.jsonc` from `tofu output -json` (never committed). `.github/workflows/deploy.yml` runs after a successful infra apply: `worker-build`, render the config, `wrangler deploy` for code and static assets, `wrangler secret bulk` from the sensitive outputs, `tools/migrate up` with the owner connection. Add `wrangler.dev.jsonc` for local development, with no account ids. The rendered config holds:
  - the Worker name and compatibility date;
  - the Hyperdrive binding `DB` (query caching disabled, research R2);
  - the R2 binding `LOGOS`;
  - the queue `EMAIL_QUEUE`;
  - one cron trigger, `*/10 * * * *` (research R16);
  - the static assets directory `static/`;
  - the rate-limit binding `CODE_LIMITER`;
  - the route on the Worker hostname with `custom_domain: true` (wrangler creates the custom domain; research R15).
- [ ] T009 Runtime spike (research R1, quickstart V1) on the staging environment created by T002–T008. In `spikes/worker-hyperdrive/`, deploy through the T008 pipeline a Worker that runs a transaction through Hyperdrive with `app.begin_request` (the transaction-keyed request context of research R2, not a `SET LOCAL` setting) and one RLS-protected query, with a second transaction that runs on a different pooled connection and must see nothing without its own context, and measure CPU per request in Workers observability. Record the result, or the switch to the Cloud Run fallback, in `specs/001-school-workspace-access/research.md` R1
- [x] T093 Enable Worker traces in staging, production and demo (FR-026): set the shared `infra/modules/cloudflare/variables.tf` observability default and `tools/deploy/render-wrangler.sh` fallback to enabled, preserve logs, document the infrastructure-apply-before-deploy order in `infra/README.md`, and verify rendered configs for all three environments with current and legacy outputs. Depends on T004 and T008. Live activation requires CI infra apply and deploy in each environment.
- [x] T094 Bound Worker HTTP requests (FR-026a) in `crates/worker/src/lib.rs`, reuse the app's
  localised problem response and request ID, and track PostgreSQL operations on the HTTP request's
  socket. Verify both response formats, protocol tracking and timeout behaviour with fictional data.
- [x] T094 Automatically deploy staging and demo on every push to main (FR-027): remove the push path filter from `.github/workflows/infra.yml`, reuse its existing apply-before-deploy jobs and readiness/concurrency gates, preserve manual production release, update `infra/README.md`, and lint the workflows. Depends on T007 and T008.
- [x] T010 Add `crates/domain`, `crates/arabic`, `crates/i18n`, `crates/db`, `crates/worker`, `tools/migrate`, `tools/seed`, `tools/i18n-export` and `tests/access` to the workspace in `Cargo.toml` (created by 009 T001)
- [x] T011 [P] Create `.dev.vars.example` (`OTP_PEPPER`, `EMAIL_API_KEY=dev`, `APP_ORIGIN`) and add `.dev.vars` to `.gitignore`
- [x] T012 [P] Create `locales/ar.ftl` (source), `locales/fr.ftl`, `locales/en.ftl` with the 001 strings (sign-in, invitations, role homes and empty states, errors, problem titles)
- [x] T013 [P] Implement `tools/migrate`: a custom forward-only runner (`tools/migrate/src/lib.rs`, used by the CLI, `seed` and the access harness) over a direct Neon/Postgres connection as `manbitna_owner`, read from `DATABASE_URL_OWNER`, in `tools/migrate/src/main.rs`. It replaces `refinery`, which needs `V1__name.sql` file names while the migrations are numbered `0001_name.sql` (research R13). Each file runs in its own transaction with its `schema_migrations` row; a checksum mismatch, a missing applied file or an out-of-order new file stops the run; a second run changes nothing
- [x] T014 [P] Implement `tools/seed` in `tools/seed/src/main.rs` (research R14). It creates the fictional fixture schools:
  - **مدرسة السدر**: palette `sidr`, Readex Pro, Africa/Algiers, DZD, Fri–Sat weekend, Western digits, Maghreb months.
  - **مدرسة النور**: palette `nour`, Rubik, Europe/Paris, EUR, Sat–Sun weekend, Arabic-Indic digits, Mashreq months.
  - **People**: a director per school; Amina (teacher and guardian at Sidr); Yusuf (staff in both schools); an operator.
- [x] T015 [P] Implement `tools/i18n-export` (Fluent → `android/app/src/main/res/values-ar/strings.xml` with `<plurals>`, gender as suffixed keys, and a lint for unsupported constructs) in `tools/i18n-export/src/main.rs` (research R10)
- [x] T016 Extend the CI workflow `.github/workflows/ci.yml` (created by 009 T008) with a Postgres 17 service, `migrate up` (run twice: the second does nothing), `seed fixtures`, `cargo test --workspace`, the access suite (`MANBITNA_REQUIRE_DB=1`) and the wasm build of the `db`, `domain` and `app` crates. Playwright runs in the CI job that 009 T008 created, which also picks up 001's `tests/e2e` suites as they are added; the Android unit tests wait for the Android project (the CI job runs them once `android/build.gradle.kts` exists)

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: No user-story work starts before this phase is complete.

### Database

- [x] T017 Create the roles, schema and helpers in `migrations/0001_roles_and_helpers.sql`: roles `manbitna_owner` and `manbitna_app` (no `BYPASSRLS`, and removed from `neon_superuser` on Neon; research R15), the `btree_gist`, `citext` and `pg_trgm` extensions (range constraints in 002–004; email addresses; Arabic name search), schema `app`, `app.current_school_id()`, and every enumeration of data-model.md Enumerations
- [x] T018 Create `schools` and `campuses` in `migrations/0002_schools_campuses.sql`:
  - `schools` fields per data-model.md `School.slug`, `School.name_ar`, `School.status`, `School.timezone`, `School.currency`, `School.weekend_days`, `School.digit_system`, `School.month_names`, `School.calendar_display`, `School.default_language`, `School.enabled_languages`, `School.attendance_mode`, `School.palette_id`, `School.typeface`, `School.logo_object_key`, `School.phone_region`;
  - `campuses` per data-model.md `Campus.name`;
  - RLS with `FORCE`, and composite unique keys `(school_id, id)`.
- [x] T019 Create `persons`, `accounts` and `memberships` in `migrations/0003_people_memberships.sql`:
  - fields per data-model.md `Person.name_ar`, `Person.name_latin`, `Person.name_search` (a stored column written in Rust by `db::persons`, because the Arabic normalisation lives in `crates/arabic`; with a `pg_trgm` GIN index), `Person.email`, `Account.email`, `Account.preferred_language`, `Membership.role`, `Membership.status`, `Membership.starts_on`, `Membership.ends_on`, `Membership.ended_reason`;
  - the uniqueness of non-ended memberships;
  - the deferred last-manager constraint trigger (FR-019).
- [x] T020 Create `invitations` and `permission_grants` in `migrations/0004_invitations_grants.sql`, with fields per data-model.md `Invitation.token_hash`, `Invitation.status`, `Invitation.expires_at`, `Invitation.queued_until`, `Permission grant.permission`, `Permission grant.reason`, `Permission grant.granted_by`, `Permission grant.ends_at`, `Permission grant.revoked_at`
- [x] T021 Create the global tables `auth_sessions`, `sign_in_codes` and `platform_operators` in `migrations/0005_global_auth.sql`, with fields per data-model.md `Session.token_hash`, `Session.last_seen_at`, `Session.expires_at`, `Session.idle_timeout`, `Session.revoked_at`, `Session.revoked_reason`, `One-time sign-in code.code_hmac`, `One-time sign-in code.expires_at`, `One-time sign-in code.attempts`, `One-time sign-in code.consumed_at`. No grants to `manbitna_app`
- [x] T022 Create `support_grants`, `audit_events` and `usage_daily` in `migrations/0006_support_audit_usage.sql`:
  - fields per data-model.md `Support grant.operator_account_id`, `Support grant.purpose`, `Support grant.ends_at` (≤ 7 days after start), `Audit event.action`, `Audit event.reason`, `Audit event.changes`, `Daily usage.metric`;
  - a trigger rejecting `UPDATE`/`DELETE` on `audit_events`.
- [x] T023 Create the security-definer entry functions of data-model.md "Database functions" in `migrations/0007_entry_functions.sql`: `app.request_sign_in_code`, `app.verify_sign_in_code`, `app.accept_invitation`, `app.begin_request`, `app.my_memberships`, `app.begin_operator_request`, `app.revoke_sessions`, `app.begin_job`, `app.active_school_ids`

### Crates

- [x] T024 [P] Implement `crates/domain/src/roles.rs` and `crates/domain/src/policy.rs`: the `Role` and `Permission` enums, the role-defaults table of data-model.md "Role defaults", and `can(actor, action, resource)`, with unit tests
- [x] T025 [P] Implement `crates/arabic/src/lib.rs`: search normalisation (research R9/constitution I), digit formatting `arab`/`latn`, Maghreb/Mashreq/Egyptian month names, Hijri display via the Umm al-Qura table, with unit tests
- [x] T026 [P] Implement `crates/i18n/src/lib.rs`: Fluent bundles embedding `locales/*.ftl`, Arabic plural and gender selectors, an Askama filter `t`, with unit tests for the six Arabic plural forms
- [x] T027 Implement `crates/db/src/context.rs` (transaction plus `app.begin_request` with `query_typed`, returning the actor; `begin_job` for system work), `crates/db/src/audit.rs` (`audit()` and `audit_many()` writing in the same transaction) and `crates/db/src/persons.rs` (`insert_person` and `update_person_names`, computing data-model.md `Person.name_search`; used by 002)
- [x] T028 Implement `crates/app/src/auth.rs` and `crates/app/src/http.rs`: cookie (`__Host-mb_session`) and bearer extractors; the Origin/`Sec-Fetch-Site` check on unsafe methods; CSP and security headers; problem-details errors with Fluent titles; context resolution for `/s/{slug}/{role}` and `/api/v1/m/{membershipId}`. Handlers take an `Extension<Db>` (defined here) that hands out a `&mut tokio_postgres::Client` for a transaction (`db::context::begin_request` needs one); `Extension<Arc<Client>>` cannot open a transaction (research R1)
- [x] T029 Implement the mail layer in `crates/app/src/mail.rs`: the `Mailer` port, a dev mailer (prints to the console), a Resend adapter, and the queue-backed invitation sender respecting the daily quota (data-model.md `Invitation.queued_until`, research R5). Email templates in `crates/app/templates/email/`, Arabic RTL from Fluent: the invitation carries the school's identity (name, logo or coloured icon, contacts) with the small Manbitna endorsement (FR-004); the sign-in code email is Manbitna's own, in ink
- [x] T030 Implement `crates/worker/src/lib.rs`: the fetch handler (Hyperdrive connection per request, wrapped as the `Extension<Db>` of T028 → `app` router), the queue consumer for `EMAIL_QUEUE`, the scheduled handler with the job dispatch table in `crates/worker/src/schedule.rs` (research R16: every-tick jobs, and daily jobs at 02:00 UTC for quota release, `usage_daily`, and sign-in code cleanup, which calls `app.purge_sign_in_codes()` through `db::auth::purge_sign_in_codes`) and the R2 adapter
- [x] T031 Wire `crates/devserver/src/main.rs` to a local Postgres pool (deadpool-postgres) providing the same extension as the Worker. The extension is `Extension<Db>` (T028 defines `Db`; the devserver's `Db` wraps the pool and checks out one connection per request, the Worker's owns its per-request client). Until T028 lands the devserver layers the `deadpool_postgres::Pool` itself, which `Db` will wrap

### Access test harness

- [x] T032 Build the test harness in `tests/access/src/lib.rs`: migrate and seed a fresh database, plus helpers acting as any fixture membership through `app.begin_request`
- [x] T033 [P] Tenant isolation suite `tests/access/tests/tenant_isolation.rs`: every tenant table returns nothing of the other school and `schools` returns only the caller's row; `manbitna_app` has no `BYPASSRLS` and cannot `SET ROLE` to any role that has it (constitution II, V15)
- [x] T034 [P] Unset-context suite `tests/access/tests/no_context.rs`: with no `app.school_id`, every tenant table returns zero rows
- [x] T035 [P] Audit immutability test `tests/access/tests/audit_append_only.rs`: `UPDATE` and `DELETE` on `audit_events` fail

**Checkpoint**: migrations apply cleanly, the isolation suites are green, and the devserver and
the Worker serve the same router.

---

## Phase 3: User Story 1 - Staff sign in by invitation and land on their role's home (Priority: P1) 🎯 MVP

**Goal**: Invitations, email-code sign-in, role homes with empty states, and refusal outside the
role, on web and Android, with staff administration available in both (FR-025).

**Independent Test**: quickstart V2, V3, V4, V5, V17.

### Tests for User Story 1 ⚠️

- [x] T036 [P] [US1] Access tests `tests/access/tests/invitations.rs`: invitations are single-use, expire after 7 days and can be revoked (data-model.md `Invitation.status`, `Invitation.expires_at`, `Invitation.token_hash`); create, revoke, resend and accept each write one `invitation.*` audit event with actor and time
- [x] T037 [P] [US1] Access tests `tests/access/tests/sign_in_codes.rs` (data-model.md `One-time sign-in code.attempts`, `One-time sign-in code.expires_at`):
  - the response is identical for known and unknown emails;
  - the code is locked after 5 failed attempts;
  - the code expires after 10 minutes;
  - at most 3 codes per email per 15 minutes;
  - sessions (data-model.md `Session.expires_at`, `Session.idle_timeout`, `Session.last_seen_at`): a session unused for 30 days is refused; a session that used a membership holding `tuition` or `salary_visibility` is refused after 12 hours idle (FR-009).
- [x] T038 [P] [US1] Playwright `tests/e2e/auth/staff-invite.spec.ts`: an invitation lands on the teacher home in Arabic RTL with the school/role header, a refused direct link returns 403, and a revoked link returns 410 (V2–V4)
- [x] T039 [P] [US1] Android unit tests `android/app/src/test/java/com/manbitna/app/auth/SignInViewModelTest.kt` (code flow, errors, token stored)

### Implementation for User Story 1

- [x] T040 [US1] Domain rules for invitations, codes and sessions in `crates/domain/src/auth.rs` (7-day invitation expiry; 10-minute codes, 5 attempts, rate limits, single use; session lifetime of 30 days extended by use, 12-hour idle timeout once a membership with `tuition` or `salary_visibility` is used, `last_seen_at` refreshed at most every 5 minutes), applied by `app.begin_request`
- [x] T041 [US1] Web sign-in pages `/sign-in` and `/sign-in/code` in `crates/app/src/web/auth.rs` with `crates/app/templates/auth/sign_in.html` and `code.html`, using 009 components #4, #6, #1 and #40
- [x] T042 [US1] Web invitation landing `GET`/`POST /i/{token}` in `crates/app/src/web/invitations.rs` and `crates/app/templates/auth/invitation.html`; the 410 page for unavailable invitations
- [x] T043 [US1] API auth endpoints `/auth/code/request`, `/auth/code/verify`, `/auth/invitations/accept`, `/auth/sign-out`, `/auth/sign-out-all` per `contracts/openapi.yaml` in `crates/app/src/api/auth.rs`. `/auth/sign-out` (and the web `POST /account/sign-out`) calls `app.sign_out` through `db::auth::sign_out`, which ends only the presented session; `/auth/sign-out-all` uses `app.revoke_sessions`
- [x] T044 [US1] People and invitation administration, web (`crates/app/src/web/admin/people.rs`, `templates/admin/people.html`) and API (`crates/app/src/api/admin/people.rs`: `GET`/`POST /admin/people`, `POST /admin/invitations`, `/revoke`, `/resend`). Person search uses data-model.md `Person.name_search`; a guardian person's email is omitted unless the viewer holds `contact_visibility`; emails are queued past the quota. An invitation may carry a membership window, `starts_on` and an optional `ends_on` (exclusive), stored on the pending membership (`InvitationCreate` in `contracts/openapi.yaml`); feature 004 needs it for external substitutes. `crates/db/src/persons.rs` gets an email setter (`set_person_email`) so an invitee's address can be added or corrected before the invitation is sent Built once in `crates/app/src/people.rs` (validation, invitation, dispatch to the queue), called by both web and API; adds `PUT …/people/{personId}/email` (web `POST …/people/{personId}/email`) for `set_person_email`.
- [x] T045 [US1] Role homes for staff with sections and Fluent empty states in `crates/app/templates/homes/director.html`, `administrator.html`, `teacher.html`, `finance_officer.html`, and the API `GET /m/{membershipId}/home` and `/context` in `crates/app/src/api/context.rs` Student and guardian homes answer 404 until T060; `/choose` and `/account` answer the Arabic 404 until T066 and T072.
- [x] T046 [US1] Out-of-role refusal: Arabic 403 page `crates/app/templates/errors/403.html` with no page data rendered (V3)
- [x] T047 [US1] Audit entries for invitation create, revoke, resend and accept via `crates/db/src/audit.rs` calls in `crates/app/src/web/admin/people.rs` and `crates/app/src/api/admin/people.rs` (FR-020), making the T036 audit assertions pass The audit calls live in `crates/db/src/invitations.rs` and `crates/app/src/people.rs` (shared by web and API), so the T036 assertions run without the app crate.
- [x] T048 [US1] Android API client generation from `contracts/openapi.yaml` (Gradle task in `android/api/build.gradle.kts`) and the session store (DataStore + Keystore) in `android/app/src/main/java/com/manbitna/app/auth/SessionStore.kt`
- [x] T049 [US1] Android sign-in (email, code) and invitation App Links in `android/app/src/main/java/com/manbitna/app/auth/`, plus `GET /.well-known/assetlinks.json` in `crates/app/src/web/well_known.rs`
- [x] T050 [US1] Android staff role homes and the people/invitation administration screens in `android/app/src/main/java/com/manbitna/app/home/` and `android/app/src/main/java/com/manbitna/app/admin/people/` (FR-025)
- [x] T092 [US1] Bug fix, FR-012 ("each role its own first screen and navigation"): the web app showed no navigation, and the 009 components #19 and #20 were used by no product page, so the staff directory, groups, timetable, calendar and school settings could only be reached by typing their address. One model in `crates/app/src/nav.rs` turns the active membership (role and grants) into the ordered list of pages it can open, each read through the same `Action` its page checks (a page that does not exist yet has no entry); `layouts/app.html` includes `layouts/_app_nav.html` once, which renders the side navigation (#20, from 600 px, at the start edge, current page `aria-current="page"`) and the bottom tab bar (#19, phones, at most 5 entries, the fifth "المزيد" opening a sheet with the rest, which works without JavaScript through its `:target`) from that one list. Tests citing FR-012: the unit tests of `nav.rs` (a teacher never gets an office entry; an administrator without `contact_visibility` still gets the staff entry; a guardian gets their children only), the router test `crates/app/tests/navigation_us1.rs` (every address in the navigation answers 200 for that person and no page links to a 403) and `tests/e2e/auth/navigation.spec.ts` (desktop and phone: visible, current page marked, a click reaches the page, the bar does not cover the last row, axe). Strings `nav-label`, `nav-more`, `nav-more-title` in ar, fr and en. Contract: web-routes.md "Navigation"

**Checkpoint**: a director invites a teacher on either client; the teacher signs in on a phone and
lands on the right home (MVP).

---

## Phase 4: User Story 2 - The school configures its identity and calendar basics (Priority: P1)

**Goal**: School settings (identity, palette and typeface from the 009 catalog, calendar,
digits, languages, attendance mode) applied everywhere.

**Independent Test**: quickstart V6, V7, and US2 acceptance scenarios 4–5.

### Tests for User Story 2 ⚠️

- [x] T051 [P] [US2] Access tests `tests/access/tests/settings.rs` (FR-003):
  - only catalog values accepted for data-model.md `School.palette_id` and `School.typeface`;
  - a valid IANA zone for `School.timezone`;
  - 0–3 days for `School.weekend_days`;
  - `School.enabled_languages` contains `School.default_language`;
  - every change audited.
- [x] T052 [P] [US2] Playwright `tests/e2e/school/settings.spec.ts`: Sidr versus Nour digits, months, weekend, palette and typeface; a long school name stays legible beside the logo (V6, V7)
- [x] T053 [P] [US2] Android test `android/app/src/test/java/com/manbitna/app/admin/settings/SettingsViewModelTest.kt` (only catalog choices are offered)

### Implementation for User Story 2

- [x] T054 [US2] Settings validation in `crates/domain/src/settings.rs`, using `crates/design` for catalog checks (data-model.md `School.palette_id`, `School.typeface`)
- [x] T055 [US2] Web settings page with the branding picker (009 #15), logo upload to R2 (≤ 512 KB PNG/SVG/WebP; data-model.md `School.logo_object_key`) and campuses, in `crates/app/src/web/admin/settings.rs` and `crates/app/templates/admin/settings.html`
- [x] T056 [US2] Settings API in `crates/app/src/api/admin/settings.rs`: `GET /branding/catalog`, `GET`/`PATCH /admin/settings`, `PUT /admin/settings/logo`, campuses (data-model.md `Campus.name`)
- [x] T057 [US2] Apply the school settings in rendering: the layout sets `data-palette`/`data-typeface`; Askama filters for digits, month names, calendar display and the school timezone (`chrono-tz` filtered to the supported zones), in `crates/app/src/render.rs`
- [x] T058 [US2] Android settings, campuses and logo screens (Photo Picker), with theme switching from the context palette and typeface, in `android/app/src/main/java/com/manbitna/app/admin/settings/`

**Checkpoint**: both fixture schools look and format differently on both clients.

---

## Phase 5: User Story 3 - Guardians and students sign in to their own space (Priority: P2)

**Goal**: Guardian (child chooser) and student homes; refusal for unlinked children.

**Independent Test**: US3 acceptance scenarios. The sibling and payer checks become fully testable
once 002 adds guardian links.

### Tests for User Story 3 ⚠️

- [x] T059 [P] [US3] Playwright `tests/e2e/family/homes.spec.ts`: a guardian lands on the child chooser, a student sees only their own space, and `/s/{slug}/guardian/child/{id}` returns 403 for an unlinked child

### Implementation for User Story 3

- [x] T060 [US3] Guardian and student homes in `crates/app/templates/homes/guardian.html`, `student.html` and `crates/app/src/web/family.rs`. The child page asks `domain::policy` through the `RelationshipProvider` trait in `crates/domain/src/policy.rs` (implemented by 002 to 004; `DenyAll` denies everything until then). Its seven methods are `guardian_can_view_child`, `guardian_can_see_charges`, `guardian_receives_attendance`, `student_owns_record`, `teacher_reaches_group`, `teacher_reaches_student` and `is_cover_coordinator`
- [x] T061 [US3] API `GET /m/{membershipId}/children` and the guardian/student home payloads in `crates/app/src/api/family.rs` (empty list until 002)
- [x] T062 [US3] Office notice for invitees without an email (data-model.md `Person.email` null), in `crates/app/templates/admin/people.html` and the Android people screen (US3 scenario 5)
- [x] T063 [US3] Android guardian (child chooser) and student homes in `android/app/src/main/java/com/manbitna/app/home/family/`

**Checkpoint**: families and students reach their own spaces; unlinked access is refused.

---

## Phase 6: User Story 4 - One person, several roles or schools (Priority: P2)

**Goal**: Explicit context switching across roles and schools, with no leakage between them.

**Independent Test**: quickstart V8, V9.

### Tests for User Story 4 ⚠️

- [x] T064 [P] [US4] Access tests `tests/access/tests/context.rs`: Amina's teacher context sees only her groups and her guardian context only her child; Yusuf's two schools never mix (V8, V9)
- [x] T065 [P] [US4] Playwright `tests/e2e/auth/context-switch.spec.ts`: switching from the header takes at most two taps (SC-004) and changes the header, navigation, counts and search results

### Implementation for User Story 4

- [x] T066 [US4] `/choose` page and the header context switcher (009 #16, #17) in `crates/app/src/web/context.rs` and `crates/app/templates/context/choose.html`
- [x] T067 [US4] API `GET /me` backed by `app.my_memberships` in `crates/app/src/api/context.rs` (and `app.my_account`, migration 0013, for the email, language and appearance, which need no membership)
- [x] T068 [US4] Android context switcher with persistence of the active membership in `android/app/src/main/java/com/manbitna/app/context/`

**Checkpoint**: multi-role and multi-school people switch cleanly on both clients.

---

## Phase 7: User Story 5 - Removing a role or ending an assignment removes access (Priority: P2)

**Goal**: Ending roles and sessions, the last-manager guard and a visible audit trail.

**Independent Test**: quickstart V10, V11, V13.

### Tests for User Story 5 ⚠️

- [x] T069 [P] [US5] Access tests `tests/access/tests/revocation.rs` (data-model.md `Membership.status`, `Membership.ends_on`, `Membership.ended_reason`, `Session.revoked_at`):
  - an ended membership is refused on the next request;
  - other memberships keep working;
  - the last manager cannot be removed;
  - each end writes one `membership.ended` audit event with actor, time and reason (data-model.md `Audit event.action`, `Audit event.reason`).
- [x] T070 [P] [US5] Playwright `tests/e2e/admin/revocation.spec.ts`: the end-role dialog requires a reason (009 #35); the last-manager refusal shows its Arabic message (V10, V11)

### Implementation for User Story 5

- [x] T071 [US5] End membership (web + API `POST /admin/memberships/{id}/end`), mapping the trigger error to problem `last_manager`, with the `membership.ended` audit entry, in `crates/app/src/web/admin/memberships.rs` and `crates/app/src/api/admin/memberships.rs`
- [x] T072 [US5] End all sessions of a person (`POST /admin/memberships/{id}/end-sessions`, `app.revoke_sessions`, audited), plus the account page with sign-out-all and the language preference (`POST /account/preferences`, API `PATCH /me` for `preferred_language`; data-model.md `Account.preferred_language`), in `crates/app/src/web/account.rs`, `crates/app/src/api/context.rs` and `crates/app/templates/account/sessions.html`
- [x] T073 [US5] Audit trail page and API (`GET /admin/audit` with filters; data-model.md `Audit event.action`, `Audit event.reason`, `Audit event.changes`) in `crates/app/src/web/admin/audit.rs` and `crates/app/src/api/admin/audit.rs`
- [x] T074 [US5] Android end-role, end-sessions, account (sign-out-all, language preference) and audit screens in `android/app/src/main/java/com/manbitna/app/admin/memberships/` and `android/app/src/main/java/com/manbitna/app/admin/audit/`

**Checkpoint**: revocation takes effect on the next request, everywhere, with an audit trail.

---

## Phase 8: User Story 6 - Sensitive permissions are granted explicitly (Priority: P3)

**Goal**: Separate grants for tuition, salary visibility, guardian contacts and cover
announcements.

**Independent Test**: quickstart V12.

### Tests for User Story 6 ⚠️

- [x] T075 [P] [US6] Access tests `tests/access/tests/grants.rs` (data-model.md `Permission grant.permission`, `Permission grant.reason`, `Permission grant.revoked_at`):
  - salary visibility is never a default, not even for directors;
  - tuition without salary opens tuition only;
  - grants and revocations require a reason;
  - only a holder of `manage_roles` can grant (data-model.md `Permission grant.granted_by`);
  - each grant and revocation writes one `grant.created` or `grant.revoked` audit event with actor and reason.

### Implementation for User Story 6

- [x] T076 [US6] Grants web and API (`POST /admin/grants`, `POST /admin/grants/{id}/revoke`), each writing its audit entry, in `crates/app/src/web/admin/grants.rs` and `crates/app/src/api/admin/grants.rs`. Grant creation accepts the cover-desk exception that data-model.md `Permission grant.granted_by` states: a `cover_announcements` grant scoped to one group with a required `ends_at`, created by the cover desk (director, administrator or the current cover coordinator) through feature 004's cover decision rather than by a holder of `manage_roles`; it is still audited. Every other grant needs `manage_roles`, and every grant and revocation needs its reason (`reason`, `revoked_reason`)
- [x] T077 [US6] Policy enforcement for the sensitive areas in `crates/domain/src/policy.rs`; the finance and director homes hide sections without the grant (`crates/app/templates/homes/*.html`)
- [x] T078 [US6] Android grants screens in `android/app/src/main/java/com/manbitna/app/admin/grants/`

**Checkpoint**: sensitive areas open only with the matching grant.

---

## Phase 9: User Story 7 - Platform support with a school-approved, time-limited grant (Priority: P3)

**Goal**: An operator console without school data; time-limited, audited support access.

**Independent Test**: quickstart V14.

### Tests for User Story 7 ⚠️

- [x] T079 [P] [US7] Access tests `tests/access/tests/support.rs` (data-model.md `Support grant.ends_at`, `Support grant.purpose`, `Support grant.operator_account_id`):
  - operators are refused without a grant;
  - a grant needs a purpose and an active platform operator, and its creation and revocation are audited;
  - access is allowed during a grant, with a `support.access` audit entry per request;
  - access is refused after expiry;
  - grants longer than 7 days are refused.

### Implementation for User Story 7

- [x] T080 [US7] Operator console `/ops` (operator sign-in; schools list from metadata only) in `crates/app/src/web/ops.rs` and `crates/app/templates/ops/*.html`
- [x] T081 [US7] Support-grant administration (web + API `/admin/support-grants`, creation and revocation audited) in `crates/app/src/web/admin/support.rs` and `crates/app/src/api/admin/support.rs`, plus `app.begin_operator_request` use in `crates/db/src/context.rs`
- [x] T082 [US7] Android support-grant screens in `android/app/src/main/java/com/manbitna/app/admin/support/`

**Checkpoint**: support is possible without standing access to school records.

---

## Phase 10: Polish & Cross-Cutting Concerns

- [x] T083 [P] Per-IP rate limiting of code requests through the `CODE_LIMITER` binding in `crates/worker/src/limits.rs`
- [x] T084 [P] `usage_daily` collection (cron) and the operator alert at 70% of any free limit in `crates/worker/src/usage.rs` and `crates/app/templates/ops/usage.html` (research R14). The cron job writes through `db::usage::record_usage` (`app.record_usage`) inside a `begin_job` transaction, and the console reads through `db::usage::usage_summary` (`app.usage_summary`); both work only in an operator or system transaction, because `usage_daily` has no grant to `manbitna_app`. The console's read needs an operator context: `begin_operator_request` requires a support grant for a school, so a platform-level operator entry (no school) is added here or in T080 before the page can read usage
  - Operator usage page done (`crates/app/src/web/ops.rs`, `crates/app/templates/ops/usage.html`, `crates/app/src/ops.rs`: latest figure per metric against its daily free limit, alert at 70%); platform-level operator entry `app.begin_operator_console` (migration 0014); cron collector `crates/worker/src/usage.rs` (`CloudflareUsage`, wired into `schedule.rs` & `runtime.rs`, active when `CLOUDFLARE_ANALYTICS_TOKEN` & `CLOUDFLARE_ACCOUNT_ID` are provisioned).
- [x] T085 [P] Security-header and CSP test `tests/e2e/security/headers.spec.ts`
- [ ] T086 Performance check: JS ≤ 30 KB per page (009 budget report) and Worker CPU ≤ 5 ms on the common requests measured on staging; results recorded in `specs/001-school-workspace-access/checklists/performance.md` (asset budgets & debug APK verified; staging Workers Observability CPU read pending console access)
- [ ] T087 Arabic-speaking staff review of every role home on web and Android (V18), with findings fixed and recorded in `specs/001-school-workspace-access/checklists/arabic-review.md`
- [ ] T088 Run quickstart V1–V20 and record the results in `specs/001-school-workspace-access/checklists/validation.md` (automated V2–V16, V20 CI, and Android unit/APK checks recorded; V1 observability, V17/V19 device walkthrough and V18 staff review pending)
- [x] T089 Update `README.md` with local run instructions (devserver, `wrangler dev --config wrangler.dev.jsonc`, migrations, seed) and a pointer to the infrastructure flow in `infra/README.md`
- [x] T090 Harden the request context and complete the entry functions in `migrations/0008_request_context_and_auth_functions.sql` (research R2, R14, R16; data-model.md "Request context"):
- [x] T091 Vendor htmx 2 (pinned 2.0.11, 0BSD) as `static/js/htmx.min.js` with its licence, load it from the base layout `crates/app/templates/layouts/base.html` (`defer`, same origin under the CSP), configure it through `<meta name="htmx-config">` so it never evaluates code, runs script tags or injects inline styles (`includeIndicatorStyles`, `allowEval`, `allowScriptTags` off; same-origin requests only), and give the indicator classes their rules in `static/css/base.css`. Counted in the 30 KB page budget
  - the context lives in the owner-only `app.request_context` table keyed by the transaction id, written only by `app.begin_request`, `app.begin_job` and `app.begin_operator_request` (once per transaction); the readers (`app.current_school_id()` and the others, `app.can_manage_school()`) are `SECURITY DEFINER`, `STABLE`, and policies call them as `(SELECT app.current_school_id())`; no setting is read, so `set_config` by `manbitna_app` is inert; `TEMPORARY` is revoked on the database;
  - `EXECUTE` for `PUBLIC` is revoked on every function of schema `app` (0001's default privilege never worked; the private helpers, `app.start_session` included, were callable by `manbitna_app`);
  - new entry functions `app.sign_out`, `app.purge_sign_in_codes`, `app.record_usage` and `app.usage_summary`, with wrappers in `crates/db/src/auth.rs` and `crates/db/src/usage.rs`;
  - tests in `tests/access/tests/request_context.rs` (forged settings, no table or shadow, `can_manage_school` unforgeable, write-once, connection independence, sweep, the `EXECUTE` allowlist `APP_CALLABLE_FUNCTIONS`) and `tests/access/tests/auth_functions.rs` (sign-out, purge, usage)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** depends on 009 Phase 1 for the workspace.
  - **T001–T008 (infrastructure)** start first. They need only the founder's accounts and the
    bootstrap secrets.
  - **T009 (the spike)** needs staging applied (T002–T008).
- **Phase 2** depends on Phase 1. 009 Phase 2 must provide the base layout and components before
  any screen task.
- **US1 (Phase 3)** depends on Phase 2 and on 009 US1 components (button, header, mark) plus
  009's inputs (#4, #6, #40). It is the MVP.
- **US2** depends on Phase 2 and the 009 branding picker (#15).
- **US3** depends on US1. Full sibling and payer checks wait for feature 002.
- **US4** depends on US1 and US3.
- **US5** depends on US1.
- **US6** depends on US1.
- **US7** depends on US1.
- **Polish** depends on all stories.

### Within Each User Story

Tests first (they must fail), then domain rules, then web and API handlers, then Android screens,
then audit wiring.

### Parallel Opportunities

- **Infrastructure modules**: T003–T005.
- **Setup files**: T011–T015.
- **Crates**: T024–T026.
- **Isolation suites**: T033–T035.
- **Within each story**: the test tasks; the Android tasks alongside the web ones once the API
  exists.
- **After US1**: US5, US6 and US7 are independent of each other.

## Parallel Example: User Story 1

```text
Tests:    T036, T037, T038, T039 together
Server:   T040 → T041, T042, T043, T044, T045 (after T040) → T046, T047
Android:  T048 → T049 → T050 (after T043/T044 exist)
```

## Implementation Strategy

### MVP First

1. Infrastructure and the spike (T001–T009), alongside 009 Phases 1–2.
2. 001 Phases 1–2: migrations, crates, isolation suites green.
3. US1: invitations, sign-in and role homes on both clients. Validate V2–V5 and V17. Demo to the
   founder.

### Incremental Delivery

US2 (school identity) → US4 and US3 (contexts and families, completed with 002) → US5
(revocation) → US6 and US7 (grants, support) → Polish.

## Notes

- Every task touching school data keeps the isolation suites green.
- Commit after each task with the feature and requirement, e.g.
  `feat(001): email code sign-in (FR-008)`. Push to `main` (AGENTS.md).

## 2026-12-14 amendment: web Support access and editable grants

- [x] T100 [US7] Move the web Support access link to Administration and cover the authorised navigation (FR-022a).
- [ ] T101 [US7] Extend approval and audit with explicit editable scope across web and existing mobile interfaces. Keep legacy approvals read-only (FR-022b).
- [ ] T102 [US7] Attach a revocable, school-scoped operator identity to the normal editing workflows, with a web workspace entry from Ops (FR-022b, FR-022c).
- [ ] T103 [US7] Preserve independent access management and last-manager protections. Test expiry, revocation, unauthorised routes, tenant isolation, supported school writes and audit. Extend fictional demo coverage for any added school data (FR-022b, FR-022c).

T100 verified with the 12 navigation tests and 5 database-backed administration/support tests.
