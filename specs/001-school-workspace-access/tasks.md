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

**Tests**: Required. The constitution mandates tenant-isolation, access-matrix, audit and RTL
tests for every feature touching school data. Each story lists its tests first; they must fail
before the implementation makes them pass.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US7 from [spec.md](spec.md).

## Path Conventions

Repository root as in [plan.md](plan.md) → Project Structure: `crates/`, `migrations/`,
`locales/`, `static/`, `tools/`, `tests/`, `android/`, `wrangler.toml`.

---

## Phase 1: Setup (Shared Infrastructure)

- [ ] T001 Runtime spike (research R1, quickstart V1). Needs the founder's Cloudflare and Neon accounts. In `spikes/worker-hyperdrive/`, deploy a Worker that runs a transaction through Hyperdrive with `SET LOCAL app.school_id` and one RLS-protected query, and measure CPU per request in Workers observability. Record the result, or the switch to the Cloud Run fallback, in `specs/001-school-workspace-access/research.md` R1
- [ ] T002 Add `crates/domain`, `crates/arabic`, `crates/i18n`, `crates/db`, `crates/worker`, `tools/migrate`, `tools/seed`, `tools/i18n-export` and `tests/access` to the workspace in `Cargo.toml` (created by 009 T001)
- [ ] T003 [P] Create `wrangler.toml`:
  - Worker name and compatibility date;
  - Hyperdrive binding `DB` with query caching disabled (research R2);
  - R2 bucket `LOGOS`;
  - queue `EMAIL_QUEUE`;
  - cron triggers (email quota release, code cleanup, usage);
  - static assets directory `static/`;
  - the rate-limit binding `CODE_LIMITER`.
- [ ] T004 [P] Create `.dev.vars.example` (`OTP_PEPPER`, `EMAIL_API_KEY=dev`, `APP_ORIGIN`) and add `.dev.vars` to `.gitignore`
- [ ] T005 [P] Create `locales/ar.ftl` (source), `locales/fr.ftl`, `locales/en.ftl` with the 001 strings (sign-in, invitations, role homes and empty states, errors, problem titles)
- [ ] T006 [P] Implement `tools/migrate` (refinery over a direct Neon/Postgres connection as `manbitna_owner`; forward-only) in `tools/migrate/src/main.rs` (research R13)
- [ ] T007 [P] Implement `tools/seed` in `tools/seed/src/main.rs` (research R14). It creates the fictional fixture schools:
  - **مدرسة السدر**: palette `sidr`, Readex Pro, Africa/Algiers, DZD, Fri–Sat weekend, Western digits, Maghreb months.
  - **مدرسة النور**: palette `nour`, Rubik, Europe/Paris, EUR, Arabic-Indic digits, Mashreq months.
  - **People**: a director per school; Amina (teacher and guardian at Sidr); Yusuf (staff in both schools); an operator.
- [ ] T008 [P] Implement `tools/i18n-export` (Fluent → `android/app/src/main/res/values-ar/strings.xml` with `<plurals>`, gender as suffixed keys, and a lint for unsupported constructs) in `tools/i18n-export/src/main.rs` (research R10)
- [ ] T009 Extend CI in `.github/workflows/ci.yml`: a Postgres 17 service, `migrate up`, `seed fixtures`, `cargo test --workspace`, the access suite, Playwright `tests/e2e`, Android unit tests

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: No user-story work starts before this phase is complete.

### Database

- [ ] T010 Create the roles, schema and helpers in `migrations/0001_roles_and_helpers.sql`: roles `manbitna_owner` and `manbitna_app` (no `BYPASSRLS`), schema `app`, `app.current_school_id()`, and every enumeration of data-model.md Enumerations
- [ ] T011 Create `schools` and `campuses` in `migrations/0002_schools_campuses.sql`:
  - `schools` fields per data-model.md `School.slug`, `School.name_ar`, `School.status`, `School.timezone`, `School.currency`, `School.weekend_days`, `School.digit_system`, `School.month_names`, `School.calendar_display`, `School.default_language`, `School.enabled_languages`, `School.attendance_mode`, `School.palette_id`, `School.typeface`, `School.logo_object_key`;
  - `campuses` per data-model.md `Campus.name`;
  - RLS with `FORCE`, and composite unique keys `(school_id, id)`.
- [ ] T012 Create `persons`, `accounts` and `memberships` in `migrations/0003_people_memberships.sql`:
  - fields per data-model.md `Person.name_ar`, `Person.name_latin`, `Person.name_search` (generated with a `pg_trgm` GIN index), `Person.email`, `Account.email`, `Account.preferred_language`, `Membership.role`, `Membership.status`, `Membership.starts_on`, `Membership.ends_on`, `Membership.ended_reason`;
  - the uniqueness of non-ended memberships;
  - the deferred last-manager constraint trigger (FR-019).
- [ ] T013 Create `invitations` and `permission_grants` in `migrations/0004_invitations_grants.sql`, with fields per data-model.md `Invitation.token_hash`, `Invitation.status`, `Invitation.expires_at`, `Invitation.queued_until`, `Permission grant.permission`, `Permission grant.reason`, `Permission grant.ends_at`, `Permission grant.revoked_at`
- [ ] T014 Create the global tables `sessions`, `sign_in_codes` and `platform_operators` in `migrations/0005_global_auth.sql`, with fields per data-model.md `Session.token_hash`, `Session.expires_at`, `Session.idle_timeout`, `Session.revoked_at`, `One-time sign-in code.code_hmac`, `One-time sign-in code.expires_at`, `One-time sign-in code.attempts`. No grants to `manbitna_app`
- [ ] T015 Create `support_grants`, `audit_events` and `usage_daily` in `migrations/0006_support_audit_usage.sql`:
  - fields per data-model.md `Support grant.ends_at` (≤ 7 days after start), `Audit event.action`, `Audit event.reason`, `Audit event.changes`, `Daily usage.metric`;
  - a trigger rejecting `UPDATE`/`DELETE` on `audit_events`.
- [ ] T016 Create the security-definer entry functions of data-model.md "Database functions" in `migrations/0007_entry_functions.sql`: `app.request_sign_in_code`, `app.verify_sign_in_code`, `app.accept_invitation`, `app.begin_request`, `app.my_memberships`, `app.begin_operator_request`, `app.revoke_sessions`

### Crates

- [ ] T017 [P] Implement `crates/domain/src/roles.rs` and `crates/domain/src/policy.rs`: the `Role` and `Permission` enums, the role-defaults table of data-model.md "Role defaults", and `can(actor, action, resource)`, with unit tests
- [ ] T018 [P] Implement `crates/arabic/src/lib.rs`: search normalisation (research R9/constitution I), digit formatting `arab`/`latn`, Maghreb/Mashreq/Egyptian month names, Hijri display via the Umm al-Qura table, with unit tests
- [ ] T019 [P] Implement `crates/i18n/src/lib.rs`: Fluent bundles embedding `locales/*.ftl`, Arabic plural and gender selectors, an Askama filter `t`, with unit tests for the six Arabic plural forms
- [ ] T020 Implement `crates/db/src/context.rs` (transaction plus `app.begin_request` with `query_typed`, returning the actor) and `crates/db/src/audit.rs` (an `audit()` helper writing in the same transaction)
- [ ] T021 Implement `crates/app/src/auth.rs` and `crates/app/src/http.rs`: cookie (`__Host-mb_session`) and bearer extractors; the Origin/`Sec-Fetch-Site` check on unsafe methods; CSP and security headers; problem-details errors with Fluent titles; context resolution for `/s/{slug}/{role}` and `/api/v1/m/{membershipId}`
- [ ] T022 Implement the mail layer in `crates/app/src/mail.rs`: the `Mailer` port, a dev mailer (prints to the console), a Resend adapter, and the queue-backed invitation sender respecting the daily quota (data-model.md `Invitation.queued_until`, research R5)
- [ ] T023 Implement `crates/worker/src/lib.rs`: the fetch handler (Hyperdrive connection per request → `Extension<Arc<Client>>` → `app` router), the queue consumer for `EMAIL_QUEUE`, the scheduled handler (quota release, code cleanup, `usage_daily`) and the R2 adapter
- [ ] T024 Wire `crates/devserver/src/main.rs` to a local Postgres pool (deadpool-postgres) providing the same extension as the Worker

### Access test harness

- [ ] T025 Build the test harness in `tests/access/src/lib.rs`: migrate and seed a fresh database, plus helpers acting as any fixture membership through `app.begin_request`
- [ ] T026 [P] Tenant isolation suite `tests/access/tests/tenant_isolation.rs`: every tenant table returns nothing of the other school and `schools` returns only the caller's row (constitution II, V15)
- [ ] T027 [P] Unset-context suite `tests/access/tests/no_context.rs`: with no `app.school_id`, every tenant table returns zero rows
- [ ] T028 [P] Audit immutability test `tests/access/tests/audit_append_only.rs`: `UPDATE` and `DELETE` on `audit_events` fail

**Checkpoint**: migrations apply cleanly, the isolation suites are green, and the devserver and
the Worker serve the same router.

---

## Phase 3: User Story 1 - Staff sign in by invitation and land on their role's home (Priority: P1) 🎯 MVP

**Goal**: Invitations, email-code sign-in, role homes with empty states, and refusal outside the
role, on web and Android, with staff administration available in both (FR-025).

**Independent Test**: quickstart V2, V3, V4, V5, V17.

### Tests for User Story 1 ⚠️

- [ ] T029 [P] [US1] Access tests `tests/access/tests/invitations.rs`: invitations are single-use, expire after 7 days and can be revoked (data-model.md `Invitation.status`, `Invitation.expires_at`, `Invitation.token_hash`)
- [ ] T030 [P] [US1] Access tests `tests/access/tests/sign_in_codes.rs` (data-model.md `One-time sign-in code.attempts`, `One-time sign-in code.expires_at`):
  - the response is identical for known and unknown emails;
  - the code is locked after 5 failed attempts;
  - the code expires after 10 minutes;
  - at most 3 codes per email per 15 minutes.
- [ ] T031 [P] [US1] Playwright `tests/e2e/auth/staff-invite.spec.ts`: an invitation lands on the teacher home in Arabic RTL with the school/role header, a refused direct link returns 403, and a revoked link returns 410 (V2–V4)
- [ ] T032 [P] [US1] Android unit tests `android/app/src/test/java/com/manbitna/app/auth/SignInViewModelTest.kt` (code flow, errors, token stored)

### Implementation for User Story 1

- [ ] T033 [US1] Domain rules for invitations and codes in `crates/domain/src/auth.rs` (7-day expiry, 10-minute codes, 5 attempts, rate limits, single use)
- [ ] T034 [US1] Web sign-in pages `/sign-in` and `/sign-in/code` in `crates/app/src/web/auth.rs` with `crates/app/templates/auth/sign_in.html` and `code.html`, using 009 components #4, #6, #1 and #40
- [ ] T035 [US1] Web invitation landing `GET`/`POST /i/{token}` in `crates/app/src/web/invitations.rs` and `crates/app/templates/auth/invitation.html`; the 410 page for unavailable invitations
- [ ] T036 [US1] API auth endpoints `/auth/code/request`, `/auth/code/verify`, `/auth/invitations/accept`, `/auth/sign-out`, `/auth/sign-out-all` per `contracts/openapi.yaml` in `crates/app/src/api/auth.rs`
- [ ] T037 [US1] People and invitation administration, web (`crates/app/src/web/admin/people.rs`, `templates/admin/people.html`) and API (`crates/app/src/api/admin/people.rs`: `GET`/`POST /admin/people`, `POST /admin/invitations`, `/revoke`, `/resend`). Person search uses data-model.md `Person.name_search`; emails are queued past the quota
- [ ] T038 [US1] Role homes for staff with sections and Fluent empty states in `crates/app/templates/homes/director.html`, `administrator.html`, `teacher.html`, `finance_officer.html`, and the API `GET /m/{membershipId}/home` and `/context` in `crates/app/src/api/context.rs`
- [ ] T039 [US1] Out-of-role refusal: Arabic 403 page `crates/app/templates/errors/403.html` with no page data rendered (V3)
- [ ] T040 [US1] Audit entries for invitation create, revoke, resend and accept via `crates/db/src/audit.rs` calls in `crates/app/src/web/admin/people.rs` and `crates/app/src/api/admin/people.rs` (FR-020)
- [ ] T041 [US1] Android API client generation from `contracts/openapi.yaml` (Gradle task in `android/api/build.gradle.kts`) and the session store (DataStore + Keystore) in `android/app/src/main/java/com/manbitna/app/auth/SessionStore.kt`
- [ ] T042 [US1] Android sign-in (email, code) and invitation App Links in `android/app/src/main/java/com/manbitna/app/auth/`, plus `GET /.well-known/assetlinks.json` in `crates/app/src/web/well_known.rs`
- [ ] T043 [US1] Android staff role homes and the people/invitation administration screens in `android/app/src/main/java/com/manbitna/app/home/` and `android/app/src/main/java/com/manbitna/app/admin/people/` (FR-025)

**Checkpoint**: a director invites a teacher on either client; the teacher signs in on a phone and
lands on the right home (MVP).

---

## Phase 4: User Story 2 - The school configures its identity and calendar basics (Priority: P1)

**Goal**: School settings (identity, palette and typeface from the 009 catalog, calendar,
digits, languages, attendance mode) applied everywhere.

**Independent Test**: quickstart V6, V7, and US2 acceptance scenarios 4–5.

### Tests for User Story 2 ⚠️

- [ ] T044 [P] [US2] Access tests `tests/access/tests/settings.rs` (FR-003):
  - only catalog values accepted for data-model.md `School.palette_id` and `School.typeface`;
  - a valid IANA zone for `School.timezone`;
  - 0–3 days for `School.weekend_days`;
  - `School.enabled_languages` contains `School.default_language`;
  - every change audited.
- [ ] T045 [P] [US2] Playwright `tests/e2e/school/settings.spec.ts`: Sidr versus Nour digits, months, weekend, palette and typeface; a long school name stays legible beside the logo (V6, V7)
- [ ] T046 [P] [US2] Android test `android/app/src/test/java/com/manbitna/app/admin/settings/SettingsViewModelTest.kt` (only catalog choices are offered)

### Implementation for User Story 2

- [ ] T047 [US2] Settings validation in `crates/domain/src/settings.rs`, using `crates/design` for catalog checks (data-model.md `School.palette_id`, `School.typeface`)
- [ ] T048 [US2] Web settings page with the branding picker (009 #15), logo upload to R2 (≤ 512 KB PNG/SVG/WebP; data-model.md `School.logo_object_key`) and campuses, in `crates/app/src/web/admin/settings.rs` and `crates/app/templates/admin/settings.html`
- [ ] T049 [US2] Settings API in `crates/app/src/api/admin/settings.rs`: `GET /branding/catalog`, `GET`/`PATCH /admin/settings`, `PUT /admin/settings/logo`, campuses (data-model.md `Campus.name`)
- [ ] T050 [US2] Apply the school settings in rendering: the layout sets `data-palette`/`data-typeface`; Askama filters for digits, month names, calendar display and the school timezone (`chrono-tz` filtered to the supported zones), in `crates/app/src/render.rs`
- [ ] T051 [US2] Android settings, campuses and logo screens (Photo Picker), with theme switching from the context palette and typeface, in `android/app/src/main/java/com/manbitna/app/admin/settings/`

**Checkpoint**: both fixture schools look and format differently on both clients.

---

## Phase 5: User Story 3 - Guardians and students sign in to their own space (Priority: P2)

**Goal**: Guardian (child chooser) and student homes; refusal for unlinked children.

**Independent Test**: US3 acceptance scenarios. The sibling and payer checks become fully testable
once 002 adds guardian links.

### Tests for User Story 3 ⚠️

- [ ] T052 [P] [US3] Playwright `tests/e2e/family/homes.spec.ts`: a guardian lands on the child chooser, a student sees only their own space, and `/s/{slug}/guardian/child/{id}` returns 403 for an unlinked child

### Implementation for User Story 3

- [ ] T053 [US3] Guardian and student homes in `crates/app/templates/homes/guardian.html`, `student.html` and `crates/app/src/web/family.rs`. The child page asks `domain::policy` through a `RelationshipProvider` trait (implemented by 002; it denies everything until then)
- [ ] T054 [US3] API `GET /m/{membershipId}/children` and the guardian/student home payloads in `crates/app/src/api/family.rs` (empty list until 002)
- [ ] T055 [US3] Office notice for invitees without an email (data-model.md `Person.email` null), in `crates/app/templates/admin/people.html` and the Android people screen (US3 scenario 5)
- [ ] T056 [US3] Android guardian (child chooser) and student homes in `android/app/src/main/java/com/manbitna/app/home/family/`

**Checkpoint**: families and students reach their own spaces; unlinked access is refused.

---

## Phase 6: User Story 4 - One person, several roles or schools (Priority: P2)

**Goal**: Explicit context switching across roles and schools, with no leakage between them.

**Independent Test**: quickstart V8, V9.

### Tests for User Story 4 ⚠️

- [ ] T057 [P] [US4] Access tests `tests/access/tests/context.rs`: Amina's teacher context sees only her groups and her guardian context only her child; Yusuf's two schools never mix (V8, V9)
- [ ] T058 [P] [US4] Playwright `tests/e2e/auth/context-switch.spec.ts`: switching via `/choose` changes the header, navigation, counts and search results

### Implementation for User Story 4

- [ ] T059 [US4] `/choose` page and the header context switcher (009 #16, #17) in `crates/app/src/web/context.rs` and `crates/app/templates/context/choose.html`
- [ ] T060 [US4] API `GET /me` backed by `app.my_memberships` in `crates/app/src/api/context.rs`
- [ ] T061 [US4] Android context switcher with persistence of the active membership in `android/app/src/main/java/com/manbitna/app/context/`

**Checkpoint**: multi-role and multi-school people switch cleanly on both clients.

---

## Phase 7: User Story 5 - Removing a role or ending an assignment removes access (Priority: P2)

**Goal**: Ending roles and sessions, the last-manager guard and a visible audit trail.

**Independent Test**: quickstart V10, V11, V13.

### Tests for User Story 5 ⚠️

- [ ] T062 [P] [US5] Access tests `tests/access/tests/revocation.rs` (data-model.md `Membership.status`, `Membership.ends_on`, `Membership.ended_reason`, `Session.revoked_at`):
  - an ended membership is refused on the next request;
  - other memberships keep working;
  - the last manager cannot be removed.
- [ ] T063 [P] [US5] Playwright `tests/e2e/admin/revocation.spec.ts`: the end-role dialog requires a reason (009 #35); the last-manager refusal shows its Arabic message (V10, V11)

### Implementation for User Story 5

- [ ] T064 [US5] End membership (web + API `POST /admin/memberships/{id}/end`), mapping the trigger error to problem `last_manager`, in `crates/app/src/web/admin/memberships.rs` and `crates/app/src/api/admin/memberships.rs`
- [ ] T065 [US5] End all sessions of a person (`POST /admin/memberships/{id}/end-sessions`, `app.revoke_sessions`), plus the account page with sign-out-all, in `crates/app/src/web/account.rs` and `crates/app/templates/account/sessions.html`
- [ ] T066 [US5] Audit trail page and API (`GET /admin/audit` with filters; data-model.md `Audit event.action`, `Audit event.reason`, `Audit event.changes`) in `crates/app/src/web/admin/audit.rs` and `crates/app/src/api/admin/audit.rs`
- [ ] T067 [US5] Android end-role, end-sessions, account and audit screens in `android/app/src/main/java/com/manbitna/app/admin/memberships/` and `android/app/src/main/java/com/manbitna/app/admin/audit/`

**Checkpoint**: revocation takes effect on the next request, everywhere, with an audit trail.

---

## Phase 8: User Story 6 - Sensitive permissions are granted explicitly (Priority: P3)

**Goal**: Separate grants for tuition, salary visibility, guardian contacts and cover
announcements.

**Independent Test**: quickstart V12.

### Tests for User Story 6 ⚠️

- [ ] T068 [P] [US6] Access tests `tests/access/tests/grants.rs` (data-model.md `Permission grant.permission`, `Permission grant.reason`, `Permission grant.revoked_at`):
  - salary visibility is never a default, not even for directors;
  - tuition without salary opens tuition only;
  - grants and revocations require a reason.

### Implementation for User Story 6

- [ ] T069 [US6] Grants web and API (`POST /admin/grants`, `POST /admin/grants/{id}/revoke`) in `crates/app/src/web/admin/grants.rs` and `crates/app/src/api/admin/grants.rs`
- [ ] T070 [US6] Policy enforcement for the sensitive areas in `crates/domain/src/policy.rs`; the finance and director homes hide sections without the grant (`crates/app/templates/homes/*.html`)
- [ ] T071 [US6] Android grants screens in `android/app/src/main/java/com/manbitna/app/admin/grants/`

**Checkpoint**: sensitive areas open only with the matching grant.

---

## Phase 9: User Story 7 - Platform support with a school-approved, time-limited grant (Priority: P3)

**Goal**: An operator console without school data; time-limited, audited support access.

**Independent Test**: quickstart V14.

### Tests for User Story 7 ⚠️

- [ ] T072 [P] [US7] Access tests `tests/access/tests/support.rs` (data-model.md `Support grant.ends_at`):
  - operators are refused without a grant;
  - access is allowed during a grant, with a `support.access` audit entry per request;
  - access is refused after expiry;
  - grants longer than 7 days are refused.

### Implementation for User Story 7

- [ ] T073 [US7] Operator console `/ops` (operator sign-in; schools list from metadata only) in `crates/app/src/web/ops.rs` and `crates/app/templates/ops/*.html`
- [ ] T074 [US7] Support-grant administration (web + API `/admin/support-grants`) in `crates/app/src/web/admin/support.rs` and `crates/app/src/api/admin/support.rs`, plus `app.begin_operator_request` use in `crates/db/src/context.rs`
- [ ] T075 [US7] Android support-grant screens in `android/app/src/main/java/com/manbitna/app/admin/support/`

**Checkpoint**: support is possible without standing access to school records.

---

## Phase 10: Polish & Cross-Cutting Concerns

- [ ] T076 [P] Per-IP rate limiting of code requests through the `CODE_LIMITER` binding in `crates/worker/src/limits.rs`
- [ ] T077 [P] `usage_daily` collection (cron) and the operator alert at 70% of any free limit in `crates/worker/src/usage.rs` and `crates/app/templates/ops/usage.html` (research R14)
- [ ] T078 [P] Security-header and CSP test `tests/e2e/security/headers.spec.ts`
- [ ] T079 Performance check: JS ≤ 30 KB per page (009 budget report) and Worker CPU ≤ 5 ms on the common requests measured on staging; results recorded in `specs/001-school-workspace-access/checklists/performance.md`
- [ ] T080 Arabic-speaking staff review of every role home on web and Android (V18), with findings fixed and recorded in `specs/001-school-workspace-access/checklists/arabic-review.md`
- [ ] T081 Run quickstart V1–V19 and record the results in `specs/001-school-workspace-access/checklists/validation.md`
- [ ] T082 Update `README.md` with local run instructions (devserver, wrangler dev, migrations, seed)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** depends on 009 Phase 1. T001 (the spike) can start at once; it needs only the
  founder's accounts.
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

- **Setup**: T003–T008.
- **Crates**: T017–T019.
- **Isolation suites**: T026–T028.
- **Within each story**: the test tasks; the Android tasks alongside the web ones once the API
  exists.
- **After US1**: US5, US6 and US7 are independent of each other.

## Parallel Example: User Story 1

```text
Tests:    T029, T030, T031, T032 together
Server:   T033 → T034, T035, T036, T037, T038 (after T033) → T039, T040
Android:  T041 → T042 → T043 (after T036/T037 exist)
```

## Implementation Strategy

### MVP First

1. The spike (T001) and 009 Phases 1–2.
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
