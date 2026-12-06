# Tasks: School subdomains

## Phase 1: Setup

- [x] T001 [P] Add production-only wildcard DNS and Worker routing with explicit exclusions in `infra/modules/cloudflare/`, `infra/envs/production/` and `tools/deploy/render-wrangler.sh`; add an offline rendered-config check and update `infra/README.md` (FR-001, FR-005).

## Phase 2: Foundation

- [x] T002 [P] Enforce [data-model.md `schools.slug`](data-model.md), expose the exact nonclosed-host lookup in `migrations/0058_school_hosts.sql`, add its typed wrapper in `crates/db/src/context.rs` and extend the allowlist and tests in `tests/access/` (FR-001, FR-006).
- [x] T003 Resolve the deployment's trusted origin and classify exact hostnames in `crates/app/src/school_host.rs`; enable school routing only for production in `crates/worker/src/runtime.rs`. Keep the security headers in `crates/app/src/lib.rs` outside the host guard (FR-001, FR-003, FR-005).

## Phase 3: US1 - Open the school by name (P1)

**Independent test:** Sign in on each fixture hostname, follow a local link, and reopen the root.

- [x] T004 [US1] Cover school roots, sign-in, role choice and old apex links in `crates/app/tests/us1.rs`; implement host-aware landing in `crates/app/src/web/auth.rs` and `crates/app/src/web/context.rs` (FR-001, FR-002, FR-005).
- [x] T005 [US1] Generate invitation and inbox email links from the trusted school slug in `crates/app/src/people.rs` and `crates/app/src/inbox/delivery.rs`, using the existing school-scoped delivery query in `crates/db/src/inbox/dispatch.rs` (FR-002).

## Phase 4: US2 - Keep two school visits separate (P1)

**Independent test:** With both single-school and dual-school accounts, use school A's address for
a school B link or form. Check the refusal and the unchanged record, not just the redirect.

- [x] T006 [US2] Enforce the host/path match and block platform-only routes in `crates/app/src/school_host.rs`; keep authorized school switching and sign-out local to the intended host in `crates/app/src/page.rs` and the existing web handlers. Cover foreign reads/writes, sibling origins, and independent sessions in `crates/app/tests/us1.rs` (FR-003, FR-004).
- [x] T007 [US2] Check the host before previewing or consuming an invitation in `crates/app/src/web/invitations.rs`, resolving a notice through `crates/app/src/auth.rs`, or serving a logo through `crates/app/src/school_host.rs`. Cover wrong-host requests with the existing app test harness (FR-002, FR-003).

## Phase 5: Integration

- [x] T008 Run the targeted app, access and edge checks in `specs/014-school-subdomains/quickstart.md`; verify product/demo compilation and document any live checks still pending.

## Phase 6: Short role paths on school subdomains

- [x] T009 Update two-school router, invitation, notice and register coverage in
  `crates/app/tests/us1.rs`, `crates/app/tests/register_web_contract.rs` and
  `crates/app/tests/attendance_records.rs` (FR-002, FR-003, FR-005, FR-007).
- [x] T010 Dispatch short paths to existing role routes and canonicalize matching legacy reads
  in `crates/app/src/{lib,school_host,http}.rs`. Keep school membership, origin checks and legacy
  writes enforced by the existing handlers (FR-003, FR-004, FR-005, FR-007).
- [x] T011 Use the school-aware path formatter in `crates/app/src/page.rs`,
  `crates/app/src/nav.rs` and school web handlers. Generate the canonical browser link from
  `crates/app/src/api/context.rs` and document it in `specs/001-school-workspace-access/contracts/openapi.yaml`.
  Preserve offline register and web push behavior in `static/{js,sw}/` and update
  `specs/005-school-inbox/contracts/web-routes.md` (FR-002, FR-004, FR-005, FR-007).
- [x] T012 Run short-path and compatibility checks from
  `specs/014-school-subdomains/quickstart.md` (SC-001, SC-002, SC-003).

## Dependencies and delivery

T001 and T002 are independent. T003 uses T002's lookup. After T003, the US1 sign-in and outbound
link paths can be built independently; US2's protected routes and token-link checks are separate
entry points. Both stories must pass before exposing the wildcard. T008 checks the combination.
T009 defines the short-path regression cases before T010 and T011. T012 verifies the combined change.
