# Implementation Plan: Demo School

**Branch**: `010-demo-school` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/010-demo-school/spec.md`

## Summary

**Host-run demo:** Offer a Windows PowerShell launcher for developers whose Docker VM cannot
compile Rust: a separate Compose project exposes a disposable PostgreSQL only on loopback, while
the existing demo devserver builds and runs on the host with its fresh-database path. Stop the
database when the launcher exits. Keep the existing Docker-only path and its CI contract.

Feature 010 builds a fictional demo school that anyone can try by picking a role, with each visitor
working in a separate copy.
- **Where it runs:** on any computer with one command (`docker compose up`), and at a demo address
  once the founder's accounts exist.
- **What it shows:** everything the product has shipped.
- **What it never does:** send a message or keep data after 7 days without use.

Technical approach. The stack and conventions are those of the
[001 plan](../001-school-workspace-access/plan.md); only the additions are described here.
- **Compiled out of the product.** A Cargo feature `demo` and a separate migration folder,
  `migrations/demo/`, hold everything demo. Staging and production builds and databases never
  contain it (research R1).
- **One SQL call copies the school.** `app.demo_new_copy` walks the catalog's foreign-key order. It
  inserts every template row under the new school id and maps each uuid deterministically. It moves
  every date by whole weeks, so the visitor's "today" falls in the template's anchor week, a teaching
  week in term (R2, R3).
- **Erasure through a maintenance window.** A product migration adds a per-transaction, per-school
  maintenance mark. The append-only and guard triggers honour the mark, so a whole school can be
  copied or erased; feature 008 reuses it for deletion after exit (R4).
- **The product's own access path.** A role pick creates an ordinary session for a persona account
  of the visitor's copy. Every policy, RLS rule and access test applies unchanged. No account is
  ever created from a typed address, so copies never meet (R5).
- **Nothing leaves.** The demo `Mailer` stores messages in the copy's demo mailbox. The demo
  deployment has no email queue and no provider secret (R6).
- **A generated template.** `seed demo-template` writes a deterministic, fictional school of about
  100 students. A test fails CI when a feature's tenant table has no demo rows (R7, FR-014).
- **Free tier.** Copying and erasing are single database calls, and the cleanup erases 5 copies per
  tick. Copies are capped at 150, about 2 MB each. New copies are limited to 10 per hour per
  address (R8).

## Technical Context

**Language/Version**: Rust stable, as in 001; SQL for PostgreSQL 17; a Dockerfile and a Compose
file for the local demo.

**Primary Dependencies**:
- Those of 001. **No new Rust crate.** The deterministic generator is a few lines of xorshift, and
  UUIDs come from the existing `uuid` crate.
- Docker images, pinned by tag in the repository: `rust:1-bookworm` (build), `debian:bookworm-slim`
  (runtime), `postgres:17`.

**Storage**: PostgreSQL 17.
- Product migration `0027_school_maintenance.sql` adds the maintenance mark and updates the guard
  triggers.
- The demo migration `migrations/demo/D001_demo.sql` adds:
  - the tables `demo_template`, `demo_copies`, `demo_personas`, `demo_visits`, `demo_mailbox`,
    `demo_entry_counts`, `demo_salt` and `demo_daily`;
  - the functions `demo_new_copy`, `demo_erase_copy`, `demo_enter`, `demo_store_message`,
    `demo_erase_expired` and `demo_counts`.
- No new R2 or Queue resource. The demo environment uses the timetable queue like any environment.

**Testing**:
- **Access suite** (`tests/access/tests/demo_*.rs`, which run against a database migrated with
  `--demo`):
  - copy fidelity: every table, references inside the copy, dates moved by whole weeks;
  - isolation between two copies;
  - erasure leaves zero rows;
  - the maintenance mark cannot be forged by `manbitna_app`;
  - the limits and capacity rules;
  - FR-014's template coverage check.
- **App tests:**
  - `crates/app/tests/demo_absent.rs` (default features): every demo route answers 404.
  - `crates/app/tests/demo.rs` (`--features demo`): enter, change role, mailbox and start over
    through the router.
- **Playwright** project `demo`, run against a devserver built with `--features demo`:
  - the entrance and each persona's home, plus the demo bar on every page reached;
  - two browsers isolated from each other;
  - start over;
  - the mailbox after an invitation;
  - things to try.
- **CI:**
  - a job builds the Docker image and runs the compose stack with a smoke test: the entrance
    answers, a role pick lands on a home page;
  - a step checks that the staging and production deploy jobs never use the demo feature.

**Target Platform**:
- The local demo runs on any computer with Docker; the devserver serves on `0.0.0.0:8787` inside
  the container.
- The web demo runs on Cloudflare Workers with Neon, as its own environment `infra/envs/demo`, gated
  by `INFRA_READY` like staging and production.
- Android reaches a demo deployment through the `/demo/*` API, pending the SDK.

**Project Type**: The existing web service, Android app and tools; feature additions only.

**Performance Goals**:
- **Creating a copy:** one database call of under 2 s on Neon Free for the full template. Worker CPU
  stays under 5 ms. At most 4 subrequests: rate check and create, enter, home page read.
- **Entering an existing copy:** 2 statements.
- **Erasing a copy:** one call of under 1 s.
- **Cleanup tick:** at most 10 subrequests.

**Constraints**:
- FR-001: no demo code in staging or production builds, and no demo tables in their databases.
- FR-012: no outbound message from a demo deployment.
- FR-016: no visitor data beyond a daily-salted address hash, kept for 24 hours.
- Each copy is a school like any other, so constitution I and II apply to it unchanged.

**Scale/Scope**:
- 1 template; up to 150 live copies, each of about 5,000 rows (about 2 MB).
- 7 personas.
- About 10 new pages and fragments: the entrance, the demo bar, the mailbox list and message, and
  the start-over dialog.
- 5 API operations.
- The local demo is ready in about 8 minutes on the first build and in about 1 minute after that.

## Constitution Check

*GATE: checked before Phase 0 research and again after Phase 1 design.*

| Principle (constitution v1.5.1) | How 010 complies |
|---|---|
| I. Arabic first, RTL | The entrance, the demo bar and the mailbox are Fluent strings in ar (default), fr and en, built from 009 components. The template's names are Arabic, with Latin spellings. |
| II. One school, one tenant | Each copy is a separate school (tenant). Copying and erasing happen inside the database under the owner role, one school at a time. No query reads across copies. The template is a school of its own and is never entered. |
| III. Access from relationships, rechecked at read time | Personas sign in through 001's ordinary sessions. Access is the product's own (R5). Accounts are never shared between copies. |
| IV. Never rewrite history | Inside a copy, corrections stay new records. Erasing a whole school (demo expiry, and later 008's exit) is deletion of the school, not a rewrite. It happens only inside a per-school maintenance window that the app role cannot open (R4). |
| V. Money in a ledger; pay independent of tuition | The template's later money data goes through 006 and 007's own ledgers. 010 adds no money logic. |
| Fictional data only | The template is generated from fictional name lists. Imports in a demo accept only the sample rosters. Visitors are warned on every page, and their copies are erased after 7 days. |
| No secrets in the repo | The demo needs no secret. The address-hash salt is generated in the database. The web demo has no email secret. |
| Stack | Rust on Workers, Askama and htmx, Neon. Docker is used only to run the local demo, not in production. |
| Infrastructure as code | `infra/envs/demo` uses the same modules as staging and production, and the deploy job is gated by `INFRA_READY`. Nothing is set up by hand. |
| Free tier | One call per copy and per erasure, a capped number of copies, and a per-address limit (R8). |
| Database rule (AGENTS.md) | New functions are revoked from PUBLIC. `demo_enter`, `demo_store_message` and the copy, erase and count functions are granted to `manbitna_app` only in the demo migration. They are listed in a separate `DEMO_APP_CALLABLE_FUNCTIONS` allowlist test, beside `APP_CALLABLE_FUNCTIONS`. `app.begin_school_maintenance` is granted to no one. |

**Result**: passes; one justified addition is under Complexity Tracking.

## Interfaces with other features

- **001**:
  - 010 reuses `auth_sessions`, `begin_request` and the `Mailer` port.
  - 010 adds the demo build's `/sign-in` redirect to the entrance and the closed invitation
    acceptance.
  - The cron dispatch table gains `demo.erase_expired`, in demo builds only.
- **002 and 003**: their seed fixtures stay for tests. The demo template is generated separately in
  `tools/seed/src/demo/`, with the same rules (fictional names, the import's sample rosters).
- **Every later feature**: adds a module under `tools/seed/src/demo/` for its tables (FR-014). The
  template coverage test fails until the module exists. AGENTS.md states the rule.
- **008**: its prospect demo (US2) is a copy with a name, a logo and a longer expiry. Its deletion
  after exit uses the maintenance window of R4.

## Project Structure

### Documentation (this feature)

```text
specs/010-demo-school/
├── plan.md              # This file
├── research.md          # R1–R13
├── data-model.md        # Demo tables, the maintenance mark, copy and erase rules
├── quickstart.md        # Validation scenarios V1–V14
├── contracts/
│   ├── web-routes.md    # Entrance, demo bar, mailbox, start over
│   └── openapi.yaml     # /demo/* for Android (demo builds only)
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (additions to the 001 layout)

```text
compose.yaml                      # the local demo: database + app (R10)
Dockerfile                        # multi-stage build of devserver --features demo, migrate, seed
tools/demo/entrypoint.sh          # wait for the database, migrate --demo, seed demo-template, serve
migrations/
├── 0027_school_maintenance.sql   # the maintenance mark and the guard-trigger changes (R4)
└── demo/D001_demo.sql            # demo tables and functions (R1, R2, R5, R6, R8)
tools/migrate/src/                # `up --demo` applies migrations/demo after the product ones
tools/seed/src/demo/              # `seed demo-template`: school, calendar, staff, families, groups, timetable
crates/app/src/demo/              # #[cfg(feature = "demo")]: entrance, enter, role, mailbox, start over,
                                  # DemoMailer, things to try, startup guard
crates/app/templates/demo/        # entrance.html, _bar.html, mailbox.html, _message.html
crates/app/templates/layouts/app.html   # includes demo/_bar.html in demo builds
crates/db/src/demo.rs             # demo_* calls (feature-gated)
crates/worker/src/schedule.rs     # `demo.erase_expired` row (demo builds only)
crates/devserver/src/main.rs      # demo feature passthrough; bind address from MANBITNA_BIND
infra/envs/demo/                  # the web demo environment (R11)
.github/workflows/deploy.yml      # demo job; check that staging and production never use the demo feature
.github/workflows/ci.yml          # demo build, demo tests, compose smoke test
tests/access/tests/demo_*.rs      # copy, isolation, erasure, limits, coverage
crates/app/tests/demo_absent.rs   # default build: every demo route is 404
crates/app/tests/demo.rs          # demo build: the flows through the router
tests/e2e/demo/                   # Playwright project `demo`
```

**Structure Decision**: The demo is a feature-gated module of the existing crates, plus a migration
folder that only demo databases receive, so it shares every page and rule with the product and
cannot leak into it.

## Complexity Tracking

| Addition | Why needed | Simpler alternative rejected because |
|---|---|---|
| Maintenance mark honoured by the guard triggers (0027) | Copying a school with a published timetable and erasing a school both meet guards that exist to protect history | Disabling triggers needs DDL locks or a superuser; soft deletes fail FR-010; and 008 needs the same mark for deletion after exit |
| A second migration folder (`migrations/demo/`) | FR-001: demo functions must not exist in production databases | A runtime flag would leave no-password entry functions in production databases |

## Open risks

- **Copy time on Neon Free.** The copy is a few thousand rows in one call. If it exceeds the
  budget, the first quickstart measurement (V12) splits it into steps (FR-018) with a progress page.
- **Catalog-driven copying meets a table that cannot be copied blindly**, for example one holding a
  uuid that points outside the school. The copy fidelity test lists every column of uuid type and
  fails on an unmapped reference. Such a table is then excluded or special-cased in the function,
  with a comment.
- **Later features' outbound channels** (005 push, 004 alerts) must use ports that the demo build
  replaces. The "no outbound sender wired" test (R6) covers each new port.
