---
description: "Task list for Manbitna MCP Server (Director Role)"
---

# Tasks: Manbitna MCP Server (Director Role)

**Input**: Design documents from `/specs/026-mcp-server/`
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/mcp.md`, `quickstart.md`

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: User story label (`[US1]`–`[US7]`)

---

## Phase 1: Foundational Database & Auth Layer (Blocking Prerequisites)

**Purpose**: Extend `auth_sessions` for single-membership director Personal Access Tokens (`client = 'mcp'`) and update `app.begin_request` + `Surface::of_path` before any MCP endpoint or tool is exposed.

- [x] T001 Create migration `migrations/0070_mcp_tokens.sql` adding `'mcp'` to `public.client_kind` (see `data-model.md` `client_kind`), nullable `auth_sessions.scoped_membership_id` with `auth_sessions_mcp_scope` constraint and partial index (see `data-model.md` `auth_sessions.scoped_membership_id`), `SECURITY DEFINER` functions `app.create_mcp_token`, `app.revoke_mcp_token`, `app.list_mcp_tokens`, `app.resolve_mcp_token` (revoked from `PUBLIC`, granted `EXECUTE` to `manbitna_app`), updated `app.begin_request` enforcing `scoped_membership_id` and `role = 'director'`, and excluding `client = 'mcp'` from `app.account_of_session` / `app.my_memberships` / `app.my_sessions`
- [x] T002 Register `create_mcp_token`, `revoke_mcp_token`, `list_mcp_tokens`, and `resolve_mcp_token` in `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`
- [x] T003 [P] Add `crates/db/src/mcp.rs` and export `pub mod mcp;` in `crates/db/src/lib.rs` with typed wrappers `create_token`, `list_tokens`, `revoke_token`, and `resolve_token`
- [x] T004 [P] Update `Surface::of_path` in `crates/app/src/http.rs` so `/mcp` and `/mcp/*` use `Surface::Api` (Bearer auth, exempt from cookie CSRF `is_same_origin`, RFC 9457 error formatting)

**Checkpoint**: Database schema, `app.*` functions, `db::mcp`, and HTTP surface plumbing compile and pass `request_context::`.

---

## Phase 2: User Story 1 - Connect as a School Director and Review Today's School State (Priority: P1) 🎯 MVP

**Goal**: Directors can create/list/revoke scoped PATs from `/account` and `/api/v1/auth/mcp-tokens`, connect an MCP client to `POST /mcp` (Streamable HTTP JSON-RPC 2.0), and inspect context, director home summary, and Arabic-tolerant search.

**Independent Test**: Create a director PAT, run `initialize`, `tools/list`, `resources/list`, `resources/read`, and `tools/call` for `school_get_context`, `school_get_home_summary`, and `school_search`; verify tenant isolation, non-director refusal, and immediate revocation.

- [x] T005 [P] [US1] Add PAT management endpoints (`GET /api/v1/auth/mcp-tokens`, `POST /api/v1/auth/mcp-tokens`, `POST /api/v1/auth/mcp-tokens/{tokenId}/revoke`) in `crates/app/src/api/auth.rs`
- [x] T006 [P] [US1] Add Fluent strings for MCP token management UI and errors in `locales/ar/main.ftl`, `locales/fr/main.ftl`, and `locales/en/main.ftl`
- [x] T007 [US1] Add MCP token management section (`POST /account/mcp-tokens`, `POST /account/mcp-tokens/{tokenId}/revoke`, show-once revealed token notice) in `crates/app/src/web/account.rs` and `templates/account/sessions.html` (depends on T003, T006)
- [x] T008 [P] [US1] Implement MCP `2025-03-26` JSON-RPC 2.0 protocol types (`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/read`, tool annotations) in `crates/app/src/mcp/protocol.rs`
- [x] T009 [P] [US1] Implement in-process Axum `oneshot` dispatcher to `crate::api::routes()` with path template interpolation, query-string encoding, JSON body forwarding, and RFC 9457 Problem → MCP `isError` mapping in `crates/app/src/mcp/dispatch.rs`
- [x] T010 [US1] Implement Streamable HTTP handler (`POST /mcp`, `GET`/`DELETE /mcp` → 405, Bearer PAT resolution via `db::mcp::resolve_token`, school subdomain verification) in `crates/app/src/mcp/mod.rs` and mount `mcp::routes()` in `crates/app/src/lib.rs` (depends on T003, T004, T008, T009)
- [x] T011 [US1] Add Domain 1 tools (`school_get_context`, `school_get_home_summary`, `school_search`) and 4 read-only MCP resources (`manbitna://context`, `manbitna://home`, `manbitna://today`, `manbitna://settings`) in `crates/app/src/mcp/catalog.rs`

**Checkpoint**: User Story 1 (MVP) works end-to-end: PAT creation/revocation + Streamable HTTP MCP server + context/home/search tools & resources.

---

## Phase 3: User Story 2 - Manage Students, Guardians, and Family Links (Priority: P2)

**Goal**: Full director parity for students, guardians, family links, duplicates, bulk imports, and QR attendance check-in.

- [x] T012 [US2] Add Domain 2 (Students, Guardians, Links, Duplicates, Imports, QR Check-in — 30 tools per `contracts/mcp.md`) with JSON Schema `inputSchema` and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 4: User Story 3 - Manage Staff, Groups, Rooms, Academic Calendar, and Timetables (Priority: P2)

**Goal**: Full director parity for staff, groups, enrolments, academic years/terms/programmes/rooms/exceptions, weekly timetables, publications, and daily schedule changes.

- [x] T013 [US3] Add Domain 3 (Staff, Groups, Rooms & Calendar — 37 tools) and Domain 4 (Timetables & Daily Schedule — 27 tools per `contracts/mcp.md`) with JSON Schema `inputSchema` and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 5: User Story 4 - Oversee Teacher Absences, Cover Desk, and Student Attendance (Priority: P2)

**Goal**: Full director parity for teacher absences, cover desk, attendance registers, audited corrections, family release, absent-pupil contact attempts, and attendance settings.

- [x] T014 [US4] Add Domain 5 (Absences, Cover & Attendance — 27 tools per `contracts/mcp.md`) with JSON Schema `inputSchema` and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 6: User Story 5 - Communicate via the School Inbox and Notices (Priority: P3)

**Goal**: Full director parity for notices, drafts, audience previews, publishing, acknowledgement follow-up, reminders, private threads, and inbox settings.

- [x] T015 [US5] Add Domain 6 (School Inbox & Notices — 22 tools per `contracts/mcp.md`) with JSON Schema `inputSchema` and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 7: User Story 6 - Manage Family Tuition, Payments, and Reconciliation (Priority: P3)

**Goal**: Full director parity for tuition summary, fee schedules, monthly generation, charges, adjustments, payers, desk payments, allocations, reversals, refunds, reconciliation, and tuition settings (gated by `tuition` permission).

- [x] T016 [US6] Add Domain 7 (Family Tuition & Reconciliation — 18 tools per `contracts/mcp.md`) with integer minor-unit schemas and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 8: User Story 7 - Manage School Inventory, Administration, Settings, and Audit Trail (Priority: P3)

**Goal**: Full director parity for numbered school inventory, people, invitations, memberships, permission grants, school settings, campuses, operator support grants, and audit trail.

- [x] T017 [US7] Add Domain 8 (School Inventory — 7 tools) and Domain 9 (Administration, Settings, Support Grants & Audit — 20 tools per `contracts/mcp.md`) with JSON Schema `inputSchema` and safety annotations to `crates/app/src/mcp/catalog.rs`

---

## Phase 9: Verification, Security Tests & Polish

**Purpose**: Prove tenant isolation, live permission revocation, PAT security, multi-school parity, demo safety, Fluent completeness, and WASM Worker compilation.

- [x] T018 Add unit tests in `crates/app/src/mcp/catalog.rs` verifying every tool has unique name, valid JSON Schema, valid path template placeholders, and non-empty description
- [x] T019 Create comprehensive access & integration test suite `tests/access/tests/mcp.rs` and declare `mod mcp;` in `tests/access/tests/main.rs` covering: PAT creation/list/revoke/audit, non-director refusal, cross-school & cross-membership refusal, PAT blocked on `/api/v1/me`, live revocation of `tuition`/`contact_visibility`/`manage_roles`, subdomain mismatch 403, two-school fixture parity, and end-to-end director tool calls across all 9 domains
- [x] T020 Run full verification suite: `cargo test -p app -- mcp`, `cargo test -p access-tests --test access -- mcp::`, `cargo test -p access-tests --test access -- request_context::`, Fluent completeness check, and `cargo check -p worker --target wasm32-unknown-unknown`
- [x] T021 Verify demo safety (`crates/app/tests/demo_mailbox.rs` and `cargo check -p app --features demo`); no new tenant table is added so `demo_template.rs` remains green

---

## Dependencies & Execution Order

- **Phase 1 (T001–T004)** blocks all subsequent phases.
- **Phase 2 (T005–T011)** delivers the full MVP (PAT management + Streamable HTTP MCP endpoint + Domain 1).
- **Phases 3–8 (T012–T017)** add the remaining 8 director domains into `crates/app/src/mcp/catalog.rs` (all reusing the Phase 2 dispatcher).
- **Phase 9 (T018–T021)** validates protocol, security, multi-school parity, demo isolation, and `wasm32-unknown-unknown` Worker build.
