---

description: "Tasks for 010-demo-school"
---

# Tasks: Demo School

**Input**: Design documents from `/specs/010-demo-school/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/web-routes.md](contracts/web-routes.md), [contracts/openapi.yaml](contracts/openapi.yaml)
- Features 001, 002 and 003 (US1–US4) built, plus the 009 components cited by number in the web
  routes. Later features add their demo data under their own tasks (FR-014).

**Tests**: Required. The constitution asks for tenant isolation and access tests. The demo adds
copy fidelity, isolation between copies, erasure and "absent from the product" tests. Each story
lists its tests first; they must fail before the implementation makes them pass.

**Citations**: A task that implements a constrained field cites it as data-model.md `Entity.field`.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US6 from [spec.md](spec.md). Setup, Foundational and Polish tasks carry no story
  label.

---

## Phase 1: Setup (Shared Infrastructure)

- [x] T001 Add the Cargo feature `demo` to `crates/app/Cargo.toml`, `crates/db/Cargo.toml`, `crates/worker/Cargo.toml` and `crates/devserver/Cargo.toml`. `worker` and `devserver` forward it to `app` and `db`. Create the empty, feature-gated modules `crates/app/src/demo/mod.rs` and `crates/db/src/demo.rs` (`#[cfg(feature = "demo")]`), and the template folder `crates/app/templates/demo/` (research R1)
- [x] T002 [P] Teach the migration tool a second folder: in `tools/migrate/src/`, `up --demo` applies `migrations/demo/*.sql` (named `D001_…`) after the product migrations and records them in the same ledger with a `demo/` prefix. `up` without `--demo` never reads that folder, and `status` lists both. Add unit tests (research R1)
- [x] T003 [P] Add the `seed demo-template` subcommand skeleton in `tools/seed/src/main.rs` with the module tree `tools/seed/src/demo/` (`mod.rs`, `names.rs`, `school.rs`, `people.rs`, `families.rs`, `groups.rs`, `timetable.rs`, `personas.rs`) and a deterministic xorshift generator with a fixed seed in `tools/seed/src/demo/rng.rs` (research R7)
- [x] T004 [P] Add the CI building blocks to `.github/workflows/ci.yml`:
  - a `demo` matrix leg that builds `-p app -p devserver --features demo` and runs `cargo test -p app --features demo` and the access suite against a database migrated with `--demo`;
  - a step that fails if `.github/workflows/deploy.yml`'s staging or production jobs mention `--features demo` or `--demo` (research R1).

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: no story work starts before this phase is complete.

- [x] T005 Product migration `migrations/0027_school_maintenance.sql` (research R4):
  - data-model.md `School maintenance.xid` and `School maintenance.school_id`;
  - `app.begin_school_maintenance(uuid)`, revoked from every role;
  - `app.in_maintenance(uuid)`, revoked from PUBLIC;
  - the one-line bypass at the top of the trigger functions listed in data-model.md: those of `audit_events`, `student_status_changes`, `calendar_exceptions`, `groups`, `teaching_assignments`, `timetables`, `timetable_slots`, `sessions`, `session_changes` and `staff`;
  - the daily purge of finished-transaction rows, added to the existing request-context purge.
- [x] T006 [P] Access tests `tests/access/tests/school_maintenance.rs`:
  - `manbitna_app` cannot call `app.begin_school_maintenance` or insert into the mark;
  - outside a window every guard behaves as before (the existing suites stay green);
  - a window opened by an owner-level test function for school A lets A's audit rows be deleted and leaves B's protected;
  - the window ends with the transaction;
  - every trigger function on a table with `school_id` that can refuse a write starts with the `app.in_maintenance` check (read from `pg_proc`), so a later migration that replaces a guard without it fails this test.
- [x] T007 Demo migration `migrations/demo/D001_demo.sql`, tables (data-model.md). These fields have constraints:
  - `Demo template.school_id`, `Demo template.version`, `Demo template.anchor_week`;
  - `Demo copy.school_id`, `Demo copy.template_version`, `Demo copy.week_shift`, `Demo copy.salt`;
  - `Demo persona.key`, `Demo persona.membership_id`;
  - `Demo visit.token_hash`, `Demo visit.school_id`;
  - `Demo mailbox message.kind`, `Demo mailbox message.recipient`;
  - `Entry counts.address_hash`, `Entry counts.copies`;
  - `Daily counts.day`.

  RLS goes on the tenant tables (`demo_personas`, `demo_mailbox`) through `app.enable_tenant_rls`. The platform tables get no grant to `manbitna_app`.
- [x] T008 Demo migration functions in `migrations/demo/D001_demo.sql`, per data-model.md "Functions":
  - `app.demo_map`;
  - `app.demo_new_copy`: catalog-driven copy in foreign-key order, uuid mapping, week shift, account emails, recomputed year labels, foreign-key cycles in two steps, the per-address limit and capacity of research R8;
  - `app.demo_erase_copy`;
  - `app.demo_enter`, `app.demo_start_over`, `app.demo_store_message`, `app.demo_erase_expired`, `app.demo_personas`, `app.demo_counts`, `app.demo_check_database`.

  Each function is revoked from PUBLIC. EXECUTE goes to `manbitna_app` exactly for the functions data-model.md marks.
- [x] T009 [P] Allowlist test `DEMO_APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`, with its test in `tests/access/tests/demo_functions.rs`. In a `--demo` database, the functions `manbitna_app` may execute are exactly the product allowlist plus this list. In a product database, none of the `app.demo_*` functions exist.
- [x] T010 Template generator in `tools/seed/src/demo/`, content per data-model.md "Template content":
  - the school, calendar, programmes, rooms, staff with availability and numbers, about 60 families with about 100 students (each case listed there), 8 groups with teachers and enrolments (one full), a published timetable with the term's sessions materialised, and the 7 personas;
  - fictional Arabic names with Latin spellings in `names.rs`;
  - written around the anchor week (data-model.md `Demo template.anchor_week`) with no Hijri-fixed holiday (research R3);
  - idempotent: an unchanged version is a no-op, a new version erases and rewrites the template (data-model.md `Demo template.version`); `--erase-copies` also erases every copy, for a release that cannot keep them (research R9, FR-017).
- [x] T011 Repository calls in `crates/db/src/demo.rs` (feature-gated): `new_copy`, `enter`, `start_over`, `store_message`, `erase_expired`, `personas`, `counts` and `check_database`, each one statement, with typed errors for `demo_busy`, `demo_rate_limited`, `demo_copy_ended` and `demo_unknown_persona`.

**Checkpoint**: `migrate up --demo` then `seed demo-template` writes the template. A copy can be made and erased from SQL.

---

## Phase 3: User Story 1 - Try the school as any role, in one click (Priority: P1) 🎯 MVP

**Goal**: The entrance, a role pick that opens the visitor's copy as that persona, the demo bar and
role changes, all absent from builds without the feature.

**Independent Test**: quickstart V1–V5.

### Tests for User Story 1 ⚠️

- [x] T012 [P] [US1] `crates/app/tests/demo_absent.rs` (default features, V5, FR-001, SC-008): `/demo/enter`, `/demo/role`, `/demo/mailbox`, `/demo/mailbox/{id}`, `/demo/start-over` and `/api/v1/demo/*` answer 404, and `/` redirects to `/sign-in`
- [x] T013 [P] [US1] `crates/app/tests/demo.rs` (`--features demo`, V1–V4):
  - the entrance lists the seven personas in ar, fr and en with the warning;
  - entering as each persona lands on that persona's home with the demo bar;
  - a role change keeps the copy and revokes the previous session;
  - a guardian gets 403 on a director page;
  - `/sign-in` redirects to `/` and the invitation page refuses acceptance;
  - responses carry `X-Robots-Tag: noindex, nofollow`.
- [x] T014 [P] [US1] Playwright project `demo` in `playwright.config.ts`: a devserver started with `MANBITNA_DEMO=1` and `--features demo` on its own port. Spec `tests/e2e/demo/entrance.spec.ts` (V1–V4): pick each persona on desktop and phone, the demo bar on every page reached from each home's links, role change. No `toHaveScreenshot` (009 research R8)

### Implementation for User Story 1

- [x] T015 [US1] Entrance and enter in `crates/app/src/demo/entrance.rs` with `crates/app/templates/demo/entrance.html`:
  - `GET /` lists the personas (009 #22 list rows, #33 warning banner) and the language switch.
  - `POST /demo/enter` sets the `mb_demo` cookie (research R5: `HttpOnly`, `Secure`, `SameSite=Lax`, 30 days) and the ordinary session cookie, then redirects 303 to the persona's home.
  - The error banners are busy, rate limited and copy ended.
- [x] T016 [US1] Role change `POST /demo/role` in `crates/app/src/demo/entrance.rs`
- [x] T017 [US1] The demo bar `crates/app/templates/demo/_bar.html`:
  - Include it from `crates/app/templates/layouts/app.html` only in demo builds, through a `demo: bool` on the layout set at compile time.
  - Content: the words, the warning, a persona select posting to `/demo/role`, the mailbox link and the start-over dialog (#35). On phones the actions move into a menu.
  - Styles go in `static/css/demo.css`, linked by the base layout only in demo builds (not in the product bundle, which stays within its 25 KB budget). The bar is hidden in print.
  The mailbox link joins the bar with T040, when the mailbox page exists.
- [x] T018 [US1] Demo-build behaviour in `crates/app/src/demo/mod.rs`:
  - the `/sign-in` redirect;
  - the invitation page notice instead of acceptance;
  - the `X-Robots-Tag` header and the `noindex` meta;
  - the startup guard calling `app.demo_check_database` (research R1).
- [x] T019 [US1] Wire the demo router into `crates/app/src/lib.rs`, `crates/worker/src/lib.rs` and `crates/devserver/src/main.rs` behind `#[cfg(feature = "demo")]`. In the devserver, `MANBITNA_DEMO=1` with `MANBITNA_FRESH_DATABASE=1` runs `migrate up --demo` and `seed demo-template` instead of the fixtures, and `MANBITNA_BIND` sets the listen address.
- [x] T020 [US1] Fluent strings for the entrance, the personas' one-line descriptions, the bar, the banners and the invitation notice in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then re-run `tools/i18n-export`
- [x] T021 [US1] API operations `GET /demo/personas`, `POST /demo/enter` and `POST /demo/role` in `crates/app/src/demo/api.rs`, per `contracts/openapi.yaml`
- [X] T022 [US1] Android: when the server answers `GET /demo/personas`, the app shows the role picker instead of the sign-in screen and the demo bar above every screen (change role, mailbox, start over), in `android/app/src/main/java/com/manbitna/app/demo/` (FR-006, research R13)

**Checkpoint**: A visitor picks any role and uses the product in their copy; a default build has no demo route.

---

## Phase 4: User Story 2 - My copy is mine, and it cleans itself up (Priority: P1)

**Goal**: Copies isolated from one another and from the template; start over; expiry and erasure;
limits and capacity.

**Independent Test**: quickstart V6–V9 and V13.

### Tests for User Story 2 ⚠️

- [x] T023 [P] [US2] `tests/access/tests/demo_copy.rs` (FR-008, SC-003; data-model.md "Copy rules"):
  - a copy of the full template has, per table, as many rows as the template;
  - every uuid in the copy except `school_id` points to a row of the copy, and none to the template;
  - every date column moved by exactly `Demo copy.week_shift` weeks, and `time` columns did not;
  - personas resolve to memberships of the copy;
  - two copies made the same day share no id;
  - the template is unchanged after copies are made and used.
- [x] T024 [P] [US2] `tests/access/tests/demo_erase.rs` (FR-010, SC-006): erasing a copy leaves 0 rows in every table with its `school_id`, removes its accounts, sessions and visits, and leaves other copies and the template intact; `demo_erase_expired` erases only copies idle for 7 days (last use from `auth_sessions.last_seen_at`) and at most `max` per call
- [x] T025 [P] [US2] `tests/access/tests/demo_limits.rs` (FR-007, FR-016, V13):
  - the 11th copy in an hour from one address is refused with `demo_rate_limited`;
  - at `DEMO_MAX_COPIES` the least recently used copy idle for 24 hours is erased, else `demo_busy`;
  - counts and salts older than 24 hours are pruned;
  - `demo_daily` counts creations, erasures and refusals.
- [x] T026 [P] [US2] `tests/access/tests/demo_isolation.rs`:
  - a session of copy A reads nothing of copy B through every product read path in the access suite's matrix;
  - no account has memberships in two copies;
  - `demo_enter` with a visit of copy A and a persona key cannot open copy B.
- [x] T027 [P] [US2] Playwright `tests/e2e/demo/copies.spec.ts` (V6–V8): two browser contexts enrol a student with the same name and withdraw different students, each sees only its own change, start over restores the template data for one of them, reopening keeps the copy

### Implementation for User Story 2

- [x] T028 [US2] Start over `POST /demo/start-over` in `crates/app/src/demo/entrance.rs` with the confirmation dialog (009 #35) in the bar, and the "continue where you left off" and "copy ended" states of the entrance (FR-009, FR-017)
- [x] T029 [US2] Cleanup job `demo.erase_expired` (every tick, `app.demo_erase_expired(5)`) in the dispatch table of `crates/worker/src/schedule.rs` behind `#[cfg(feature = "demo")]`, and the matching dev timer in `crates/devserver/src/main.rs` (research R8). **No cron trigger added.**
- [x] T030 [US2] Address hashing for the per-address limit in `crates/app/src/demo/entrance.rs`: read `CF-Connecting-IP` on Workers and the peer address on the devserver, and pass the address to `demo_new_copy`, which hashes it with the daily salt. Nothing else about the visitor is stored (FR-016)
- [x] T031 [US2] API operation `POST /demo/start-over` in `crates/app/src/demo/api.rs`

**Checkpoint**: Many visitors can use the demo at once without seeing each other; copies vanish after 7 idle days.

---

## Phase 5: User Story 3 - Run the whole demo on my computer with one command (Priority: P1)

**Goal**: `docker compose up` starts a working demo on any computer with Docker.

**Independent Test**: quickstart V14.

### Tests for User Story 3 ⚠️

- [x] T032 [P] [US3] CI job `demo-compose` in `.github/workflows/ci.yml`: build the image, `docker compose up -d`, wait for `/` to answer, post a role pick with curl and follow it to a 200 home page, then `docker compose down`

### Implementation for User Story 3

- [ ] T063 [US3] Add and document a Windows launcher that builds the demo on the host and runs only
  a disposable loopback-bound database in Docker; check startup, cleanup and failure reporting (US3).

- [x] T033 [US3] `Dockerfile` (research R10):
  - build stage `rust:1-bookworm` with BuildKit cache mounts, building `devserver --features demo`, `migrate` and `seed` in release mode;
  - runtime stage `debian:bookworm-slim` with the binaries, `static/`, `migrations/` and `locales/`, running as a non-root user.
- [x] T034 [US3] `tools/demo/entrypoint.sh`: wait for the database, then `migrate up --demo`, `seed demo-template` and `devserver` on `0.0.0.0:8787`. Print the address. Exit with a clear message when the port is taken.
- [x] T035 [US3] `compose.yaml`: `postgres:17` with trust authentication on the internal network only and no volume, plus the app built from the `Dockerfile`, published on `${MANBITNA_PORT:-8787}`. A health check gates the app on the database.
- [x] T036 [US3] `.dockerignore`, which excludes `target/`, `node_modules/`, `.claude/`, `android/`, `docs/` and `demo/`. Add the "Try the demo" section to `README.md`: `docker compose up --build`, the address, stop and start, offline use.

**Checkpoint**: One command on any computer with Docker gives the demo.

---

## Phase 6: User Story 4 - See the messages the school would have sent (Priority: P2)

**Goal**: The demo mailbox replaces every delivery.

**Independent Test**: quickstart V10.

### Tests for User Story 4 ⚠️

- [x] T037 [P] [US4] `crates/app/tests/demo_mailbox.rs`:
  - an invitation in a copy is stored in `demo_mailbox` with recipient, kind, subject and body, and nothing reaches the email queue;
  - the mailbox lists only the copy's messages, newest first;
  - a demo build wires no outbound sender. The test enumerates the `Mailer` and any later outbound port, and fails when one is not the demo implementation (research R6).
- [x] T038 [P] [US4] Playwright `tests/e2e/demo/mailbox.spec.ts` (V10): invite a teacher, open the mailbox, read the invitation in the sheet and as a page without JavaScript

### Implementation for User Story 4

- [x] T039 [US4] `DemoMailer` in `crates/app/src/demo/mailer.rs` implementing `crates/app/src/mail.rs` `Mailer` through `app.demo_store_message` (data-model.md `Demo mailbox message.kind`, `Demo mailbox message.recipient`), wired in demo builds of the Worker and the devserver in place of the queue and dev mailers
- [x] T040 [US4] Mailbox pages `GET /demo/mailbox` and `GET /demo/mailbox/{id}` in `crates/app/src/demo/mailbox.rs` with `crates/app/templates/demo/mailbox.html` and `_message.html` (009 #22, #36 sheet, #37 empty state), and `GET /demo/mailbox` in `crates/app/src/demo/api.rs`
- [x] T041 [US4] Fluent strings for the mailbox and message kinds in `locales/*.ftl`; re-run `tools/i18n-export`

---

## Phase 7: User Story 5 - A school that looks real, today (Priority: P2)

**Goal**: Any visit date shows a current teaching week, with history behind it and events ahead,
and the template covers every shipped feature.

**Independent Test**: quickstart V11 and V15.

### Tests for User Story 5 ⚠️

- [x] T042 [P] [US5] `tests/access/tests/demo_dates.rs` (FR-011, V11): copies made with `today` on a Sunday, a Thursday, a Friday, a date in August and a date two years ahead each have a term containing that week, sessions on its teaching days, no session on the weekend, the academic year label recomputed, and the anchor week's weekday alignment kept
- [x] T043 [P] [US5] Template coverage test `tests/access/tests/demo_template.rs` (FR-014, V15): after `seed demo-template`, every table of the seed's `TENANT_TABLES` holds template rows, except the commented allow-list of data-model.md; it also checks that the template holds the content counts of data-model.md "Template content"
- [x] T044 [P] [US5] Import in a demo (FR-013, V16) in `crates/app/tests/demo.rs`: any uploaded file is refused, and the sample rosters (`tools/seed/fixtures/roster-sample*`) are offered and import into the copy

### Implementation for User Story 5

- [x] T045 [US5] In demo builds, the import start page (002 `crates/app/src/web/students/import.rs`) offers the sample rosters as one-click choices and refuses other files, server-side and in the island, with a Fluent message
- [x] T046 [US5] Add the rule to `AGENTS.md`: "A feature that adds school data adds its demo data in `tools/seed/src/demo/` in the same change; the template coverage test enforces it." Also add a line to `.specify/templates/tasks-template.md`'s Polish phase example.

---

## Phase 8: User Story 6 - Suggested things to try (Priority: P3)

**Goal**: Per-persona suggestions that open the right page.

**Independent Test**: quickstart V17.

- [x] T047 [P] [US6] Test in `crates/app/tests/demo.rs`: for each persona, every suggestion's path answers 200 for that persona in a fresh copy
- [x] T048 [US6] `crates/app/src/demo/try_list.rs` and its rendering on the entrance and in the bar's menu: suggestions for the shipped features only (002 enrol, import, transfer; 003 groups, timetable), with Fluent titles in ar, fr and en

---

## Phase 9: Polish & Cross-Cutting Concerns

- [X] T049 [P] Web demo environment `infra/envs/demo/` (research R11): Neon project, Worker `manbitna-demo` with the custom domain `demo.manbitna.com`, Hyperdrive and the timetable queue. It has no email queue and no email secret. Add the `demo` job to `.github/workflows/deploy.yml`: build with `--features demo`, `migrate up --demo`, `seed demo-template`. Gate it on `INFRA_READY`. Record it in `infra/README.md`.
- [x] T050 [P] Operator console of the demo deployment: the daily counts and live copies through `app.demo_counts` on `/ops/usage`, in demo builds only (FR-016)
- [ ] T051 Run quickstart V12 on the demo environment once it exists (copy time, Worker CPU, subrequests) and record it in `specs/010-demo-school/checklists/validation.md`. **Pending the founder's accounts**.
- [X] T052 Run quickstart V1–V17 locally (V12 excepted) and record the results in `specs/010-demo-school/checklists/validation.md`
- [ ] T053 The founder's director and two staff members review the demo school for realism (SC-009) and their notes become template changes
- [x] T054 Update `specs/README.md` (010 status) and the README's "Try the demo" section

---

## Dependencies & Execution Order

- **Setup (T001–T004)** → **Foundational (T005–T011)** → stories.
- **US1 (T012–T022)** is the MVP. **US2 (T023–T031)** depends on US1's entrance. **US3
  (T032–T036)** depends on US1 and US2 working in the devserver.
- **US4** depends on US1. **US5** depends on Foundational. **US6** depends on US1.
- **Polish:** T049 and T051 wait for the founder's accounts; T053 waits for people.
- **Within each story:** tests first, then the implementation.

## Parallel opportunities

- **Setup:** T002, T003 and T004 can run in parallel.
- **Foundational:** T006 and T009 can run in parallel once T005 and T007/T008 exist.
- **Story tests:** each story's tests are marked [P].
- **Docker (T033–T036) and the mailbox (T037–T041)** touch different files from US2 and can run in
  parallel with it once US1 is done.

## Implementation strategy

1. **MVP:** Setup, Foundational and US1 make a working demo in the devserver.
2. **Before showing anyone outside the team:** US2, because isolation and expiry are needed then.
3. **US3** gives every tester the one-command demo.
4. **US4, US5 and US6** add the messages, realism checks and guidance.
5. **The web demo (T049)** goes live with the founder's accounts.
