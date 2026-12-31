# Tasks: Connect to Your School

**Input**: Design documents from `specs/065-connect-to-school/`

**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/web-routes.md`, `quickstart.md`

**Organization**: Tasks are grouped by phase and user story so each slice is independently testable.

## Phase 1: Setup (Shared Translations & Access Inventories)

**Purpose**: Prepare shared Fluent copy and security test inventories before story implementation.

- [X] T001 [P] Add `vitrine-cta-connect`, `vitrine-cta-connect-short`, updated `vitrine-footer-member-note`, and all `connect-*` keys in `locales/ar.ftl`, `locales/fr.ftl`, and `locales/en.ftl`
- [X] T002 [P] Register `connect_handoffs` in `GLOBAL_TABLES` and `verify_connect_code`, `exchange_connect_grant`, `redeem_connect_ticket` in `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`
- [X] T003 [P] Add `connect_handoffs` to the excluded global tables lists in `tests/access/tests/demo_template.rs` and `tests/access/tests/demo_copy.rs`

---

## Phase 2: Foundational (Database & HTTP Security Prerequisites)

**Purpose**: Blocking schema, DB wrappers, host routing, same-site CSRF, and log redaction prerequisites.

- [X] T004 Create `migrations/0149_connect_to_school.sql` defining `public.connect_handoffs` with RLS enabled and zero `manbitna_app` grants (citing `data-model.md` for `ConnectHandoff.token_hash`, `ConnectHandoff.account_id`, `ConnectHandoff.school_id`, `ConnectHandoff.expires_at`, and `ConnectHandoff.used_at`), index `connect_handoffs_expires`, and `SECURITY DEFINER` functions `app.verify_connect_code`, `app.exchange_connect_grant`, and `app.redeem_connect_ticket` (`REVOKE ALL FROM PUBLIC`, `GRANT EXECUTE TO manbitna_app`)
- [X] T005 Add `ConnectSchool`, `ConnectMembership`, `ConnectVerification`, `verify_connect_code`, `exchange_connect_grant`, and `redeem_connect_ticket` wrappers in `crates/db/src/auth.rs`
- [X] T006 [P] Add `"/connect/enter"` to the `public_or_account` allowlist in `crates/app/src/school_host.rs` while leaving `/connect`, `/connect/code`, `/connect/schools`, and `/connect/handoff` blocked with `404` on school subdomains
- [X] T007 [P] Exempt `path == "/connect/enter" && is_same_site(request.headers())` alongside `/support/enter` in `crates/app/src/http.rs`
- [X] T008 [P] Redact `"ticket"` and `"grant"` fields in `secret()` and add unit-test assertions in `crates/app/src/invalid_log.rs`
- [X] T009 [P] Add logical-property `--mb-*` connect layout styles (`.connect-topbar`, `.connect-back`, `.connect-langs`, `.connect-actions`, `.connect-handoff`, `.connect-school-badge`, `.connect-host`, `.connect-empty`) to `static/css/components/pages.css` and regenerate `static/css/components.css` via `cargo run -p tokens`

**Checkpoint**: Database schema, DB wrappers, host/CSRF/log boundaries, and shared styles are ready.

---

## Phase 3: User Story 1 - Connect to a Single School by Email (Priority: P1)

**Goal**: Returning member enters email, verifies six-digit code (Arabic-Indic digits accepted), and lands signed in on their school's subdomain via an auto-submitting single-use 60-second POST handoff with zero session cookie written on `manbitna.com`.

**Independent Test**: Submit a single-school member's email on `/connect`, verify the six-digit code on `/connect/code`, and confirm `/connect/handoff` renders an auto-submitting POST form to `https://{slug}.manbitna.com/connect/enter` that sets `__Host-mb_session` only on the school subdomain.

- [X] T010 [P] [US1] Create `crates/app/templates/connect/email.html`, `crates/app/templates/connect/code.html`, and `crates/app/templates/connect/handoff.html` extending `layouts/base.html` with quiet top bar, uncoloured Manbitna mark, reused `inputs::field`/`inputs::code_input`, single-row actions on code step, nonce-guarded auto-submit form with fallback button, and zero inline styles/handlers
- [X] T011 [US1] Implement `GET/POST /connect`, `GET/POST /connect/code` (single-school `Ticket` branch with CSP `form-action 'self' {origin}`), `GET /connect/handoff` (`303 /connect`), and `GET/POST /connect/enter` (apex `404` when `school_hosts == true`; school host session cookie via `redeem_connect_ticket` and `auth::landing`) in `crates/app/src/web/connect.rs`, gated `#[cfg(not(feature = "demo"))]`
- [X] T012 [US1] Merge `connect::routes()` into `crates/app/src/web/mod.rs`

**Checkpoint**: Single-school email -> code -> handoff -> school session flow is complete.

---

## Phase 4: User Story 2 - Choose Among Multiple Schools (Priority: P1)

**Goal**: Verified member belonging to two or more active schools sees a full-screen school chooser with palette marks, roles, person names, and school hosts, picks one school, and receives a single-use 60-second handoff ticket for that school only.

**Independent Test**: Verify a code for a multi-school account, confirm `connect/schools.html` lists each school without setting a cookie on `manbitna.com`, submit one school to `POST /connect/handoff`, and verify an expired or reused grant returns `410 Gone` (`connect/expired.html`).

- [X] T013 [P] [US2] Create `crates/app/templates/connect/schools.html` (using `.switch-list`/`.switch-row`, `[data-pal="..."]` badge, `<bdi dir="ltr">` host, POST form per school row) and `crates/app/templates/connect/expired.html`
- [X] T014 [US2] Implement the multi-school `Grant` branch in `POST /connect/code`, `GET /connect/schools` (`303 /connect`), and `POST /connect/handoff` (atomic `exchange_connect_grant`, `410` expired view, CSP `form-action 'self' {origin}`) in `crates/app/src/web/connect.rs`

---

## Phase 5: User Story 3 - Privacy, Zero-Enumeration, and Tenant Boundaries (Priority: P2)

**Goal**: Guarantee identical responses before verification, empty state for accounts with zero active roles, rate limits and 5-attempt locking, single-use/expiry/cross-school ticket rejection, host separation, and demo-build exclusion.

**Independent Test**: Run `crates/app/tests/connect.rs` (no DB) and `tests/access/tests/connect.rs` (DB-backed) to verify every negative case passes.

- [X] T015 [P] [US3] Create `crates/app/templates/connect/empty.html` showing the no-active-role message, `<bdi dir="ltr">` email, and change-email action (zero mention of `/ops/`)
- [X] T016 [US3] Wire the `Empty` branch in `POST /connect/code` (zero handoff row, zero cookie, `no-store`) and ensure store-reviewer exclusion + identical responses + per-IP limiting in `crates/app/src/web/connect.rs`
- [X] T017 [P] [US3] Add `tests/access/tests/connect.rs` and register `mod connect;` in `tests/access/tests/main.rs` covering direct-access denial on `connect_handoffs`, attempt locking at 5, zero-school empty outcome, single-use grant exchange, unauthorized school refusal, cross-school ticket rejection, expired/replayed ticket rejection, ended membership refusal, and valid single-school redemption
- [X] T018 [P] [US3] Add `crates/app/tests/connect.rs` covering `GET /connect` (AR/FR/EN, RTL/LTR, CSP clean, `no-store`, zero `Set-Cookie`), invalid email `422`, `GET /connect/schools` & `/connect/handoff` `303 /connect`, school subdomain `404` on `/connect*`, apex `404` on `POST /connect/enter`, and cross-origin `403` without `Sec-Fetch-Site: same-site`

---

## Phase 6: User Story 4 - Public Website Entry Points (Priority: P2)

**Goal**: Update `manbitna.com` (`/`, `/fr`, `/en`) to remove the repeated header «جرّب منبتنا» button, add «الدخول إلى مدرستي» with `#i-school` icon alone at end of desktop header, compact «مدرستي» with `#i-school` beside `☰` on phones (plus full link inside drawer), and inline icon link in the footer member banner.

**Independent Test**: Render `/`, `/fr`, and `/en` in `crates/app/tests/vitrine.rs` and verify stylelint passes with zero errors.

- [X] T019 [US4] Update `crates/app/src/web/vitrine.rs` and `crates/app/templates/pages/vitrine.html` to pass `connect_href`, `cta_connect`, `cta_connect_short`, remove `.v-header-cta` (`cta_demo`), add desktop/compact/drawer/footer connect links with inline `#i-school` SVG paths from `static/icons.svg:48`
- [X] T020 [US4] Add logical-property, token-only styles for `.v-header-connect`, `.v-header-connect-short`, `.v-nav-connect`, and `.v-footer-connect` in `static/css/vitrine.css`
- [X] T021 [US4] Update `crates/app/tests/vitrine.rs` to assert header drops repeated `cta_demo`, `#i-school` / `/connect` links exist in header, drawer, and footer (preserving `?lang=fr` / `?lang=en`), and zero unresolved `vitrine-` or `connect-` keys

---

## Phase 7: Polish & Cross-Cutting Verification

**Purpose**: Run exports, linters, tests, update index, and inspect diff.

- [X] T022 Update `specs/README.md` with row `065` for `065-connect-to-school`
- [X] T023 Run `cargo run -p i18n-export && cargo test -p i18n`, `cargo run -p tokens -- check && cargo run -p tokens -- parity`, stylelint on `static/css/**/*.css`, `cargo test -p app --lib invalid_log`, `cargo test -p app --test vitrine --test connect --test demo_absent`, `cargo check -p app --features demo`, and `cargo test -p access-tests --no-run`

---

## Dependencies & Execution Order

- **Phase 1 (Setup)** -> independent, parallelizable (`T001`, `T002`, `T003`).
- **Phase 2 (Foundational)** -> `T004` before `T005`; `T006`, `T007`, `T008`, `T009` in parallel with `T004`/`T005`.
- **Phase 3 (US1)** -> depends on Phase 1 & Phase 2 (`T010`, `T011`, `T012`).
- **Phase 4 (US2)** -> depends on Phase 3 (`T013`, `T014`).
- **Phase 5 (US3)** -> depends on Phase 3 & Phase 4 (`T015`, `T016`, `T017`, `T018`).
- **Phase 6 (US4)** -> depends on Phase 1 (`T001`) only; parallelizable with Phases 2–5 (`T019`, `T020`, `T021`).
- **Phase 7 (Polish)** -> depends on all prior phases (`T022`, `T023`).

## Implementation Notes

- Demo data: no tenant school tables added; `connect_handoffs` is global owner-only (`GLOBAL_TABLES`), excluded from `demo_template.rs` and `demo_copy.rs`.
- Mobile apps: no new Android/iPhone screens required; both apps already sign in by email only.
- Mobile push: none added.
