# Implementation Plan: Manbitna MCP Server (Director Role)

**Branch**: `dogganidhal-manbitna-mcp-server` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/026-mcp-server/spec.md`

## Summary

Add a remote-hosted Model Context Protocol (MCP) Streamable HTTP server (`POST /mcp`) directly inside `crates/app` with full director web-app parity across all 9 live operational domains, authenticated via revocable, expiring Personal Access Tokens (PATs) stored in `auth_sessions` (`client = 'mcp'`, bound to a single `scoped_membership_id`). MCP tools dispatch in-process to the existing `/api/v1/m/{membershipId}/...` Axum router, preserving every RLS policy, live permission check, ledger invariant, audit trail entry, and demo mailbox guarantee with zero new crate dependencies.

## Technical Context

**Language/Version**: Rust (edition 2024, workspace resolver 3)

**Primary Dependencies**: Existing workspace crates only (`axum`, `tower`, `serde`, `serde_json`, `tokio-postgres`, `uuid`, `chrono`, `i18n`, `domain`, `db`, `arabic`) — zero new external dependencies.

**Storage**: PostgreSQL (Neon / local Postgres); migration `0070_mcp_tokens.sql` adds `'mcp'` to `client_kind`, `scoped_membership_id` to `auth_sessions`, and 4 `SECURITY DEFINER` functions in `app.*`.

**Testing**: `cargo test -p app`, `cargo test -p access-tests --test access -- mcp::`, `cargo check -p worker --target wasm32-unknown-unknown`.

**Target Platform**: Cloudflare Workers (`wasm32-unknown-unknown`) and native `devserver` (macOS/Linux).

**Project Type**: Backend web service & MCP endpoint inside existing Rust workspace (`crates/db`, `crates/app`).

**Performance Goals**: Common MCP `tools/call` completes in ≤ 5 ms CPU and ≤ 5 DB round trips (within Cloudflare Workers Free limits).

**Constraints**: 10 ms CPU / 50 subrequests per request on Cloudflare Workers Free; zero new JS; full RTL Arabic Fluent copy for `/account` token management UI.

**Scale/Scope**: 150+ director MCP tools + 4 read-only MCP resources covering features 001–006, 010, 012–014, 018–021, 025.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Arabic First, RTL by Default**: PASS — `/account` MCP token UI uses Fluent strings (`locales/ar/main.ftl`, `fr`, `en`) with no hard-coded copy; MCP errors return localized Problem titles + stable error codes; Arabic-tolerant search is reused directly.
- **II. One School, One Tenant**: PASS — every PAT has `scoped_membership_id` enforced inside `app.begin_request` and `app.resolve_mcp_token`; cross-school access is impossible and tested in `tests/access/tests/mcp.rs`.
- **III. Access Follows Verified Relationships**: PASS — `app.begin_request` re-reads membership status, `director` role, and live `permission_grants` (`tuition`, `contact_visibility`, `manage_roles`, `salary_visibility`) on every single `tools/call`. Negative tests cover non-director roles, revoked memberships, and revoked permissions.
- **IV. History Is Preserved, Never Rewritten**: PASS — PAT creation and revocation append `audit_events` rows; all domain mutations run through existing handlers that enforce immutable history and mandatory reasons.
- **V. Money Is a Ledger**: PASS — all tuition tools pass exact integer minor units and currency metadata through `api::tuition` unmodified.
- **VI. Configured per School**: PASS — zero pilot hard-coding; tested against two fixture schools with different currencies and settings.
- **VII. Phone-First / VIII. Pilot-First Simplicity**: PASS — zero new dependencies, zero new services, reuses `auth_sessions` and `api::routes()` in-process.
- **Database & Demo Rules (`AGENTS.md`)**: PASS — all new `app.*` SQL functions are revoked from `PUBLIC`, granted to `manbitna_app`, and added to `APP_CALLABLE_FUNCTIONS`; no new school-domain table is added (PATs live in `auth_sessions`), and demo builds route all outbound messages to the demo mailbox.
- **Access Test Binary Rule (`AGENTS.md`)**: PASS — new suite is `tests/access/tests/mcp.rs` with `mod mcp;` in `tests/access/tests/main.rs`.

## Project Structure

### Documentation (this feature)

```text
specs/026-mcp-server/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── mcp.md
└── checklists/
    └── requirements.md
```

### Source Code (repository root)

```text
migrations/
└── 0070_mcp_tokens.sql          # client_kind 'mcp', scoped_membership_id, app.*_mcp_token*, updated begin_request

crates/db/src/
├── mcp.rs                       # DB wrappers for create/list/revoke/resolve MCP tokens
└── lib.rs                       # pub mod mcp;

crates/app/src/
├── http.rs                      # Treat /mcp as Surface::Api (Bearer auth, no cookie CSRF check)
├── lib.rs                       # pub mod mcp; merge mcp::routes() into router
├── api/
│   └── auth.rs                  # /api/v1/auth/mcp-tokens list/create/revoke endpoints
├── web/
│   └── account.rs               # /account MCP token management UI (create/show-once/revoke)
└── mcp/
    ├── mod.rs                   # Streamable HTTP handler (POST/GET/DELETE /mcp), JSON-RPC 2.0 dispatch
    ├── protocol.rs              # MCP 2025-03-26 request/response/tool/resource types
    ├── dispatch.rs              # In-process oneshot dispatcher to api::routes() + error mapping
    └── catalog.rs               # Declarative director tool catalog (9 domains) & 4 read resources

templates/account/
└── sessions.html                # RTL Arabic MCP token management section on /account

locales/{ar,fr,en}/
└── main.ftl                     # Fluent strings for MCP token management UI & errors

tests/access/
├── src/lib.rs                   # Add new app.* functions to APP_CALLABLE_FUNCTIONS
└── tests/
    ├── main.rs                  # mod mcp;
    └── mcp.rs                   # Full tenant-isolation, permission-revocation, PAT & director parity suite
```

**Structure Decision**: Keep the MCP server inside `crates/app/src/mcp/` and PAT persistence inside `crates/db/src/mcp.rs` so it shares the single Axum router, runs natively and on Cloudflare Workers (`wasm32-unknown-unknown`), and dispatches in-process to `crates/app/src/api/`.

## Complexity Tracking

No constitution violations; zero new dependencies or services introduced.
