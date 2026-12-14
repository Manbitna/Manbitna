# Research: Manbitna MCP Server (Director Role)

## R1. MCP Transport and Protocol Framing (Zero New Dependencies)

- **Decision**: Implement MCP Streamable HTTP (protocol version `2025-03-26`, JSON-RPC 2.0 over `POST /mcp`, returning `application/json`; `GET /mcp` and `DELETE /mcp` return `405 Method Not Allowed` for stateless operation) directly inside `crates/app/src/mcp/` using existing `axum` and `serde_json` dependencies.
- **Rationale**:
  - `crates/app` compiles to `wasm32-unknown-unknown` for Cloudflare Workers Free (10 ms CPU, small WASM bundle, 50 subrequests). Third-party Rust MCP SDKs (e.g. `rmcp`) pull in `tokio` runtime/process/transport features that bloat WASM or fail on `wasm32-unknown-unknown`.
  - Stateless Streamable HTTP JSON-RPC 2.0 requires only ~200 lines of plain `serde_json` framing (`initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/read`) with zero extra crates.
  - Works identically on Cloudflare Workers (`crates/worker`), local `devserver`, and native `cargo test`.
- **Alternatives considered**:
  - Adding an external Rust MCP crate (`rmcp`): rejected due to WASM compatibility risk, tokio dependency weight, and unnecessary SSE/stdio machinery.
  - Separate standalone MCP server binary/service: rejected because it duplicates deployment/IaC and adds an extra network hop on every tool call.

## R2. In-Process Dispatch to Existing `/api/v1/m/{membershipId}/...` Handlers

- **Decision**: Each MCP tool definition is a declarative entry mapping `(tool_name, title, description, input_schema, annotations, HTTP method, path template, query params, body builder)` that dispatches **in-process** to `crate::api::routes()` via `tower::ServiceExt::oneshot` (passing the verified Bearer PAT and the token's bound `membership_id`).
- **Rationale**:
  - `crates/app/src/api/` already exposes 184 routes covering every live director capability across features 001–006, 012–013, 018–021, 024–025.
  - In-process dispatch guarantees 100% behavioral parity with the web app and mobile apps: `Auth::begin` sets the unforgeable Postgres RLS context (`app.begin_request`), `domain::can` re-checks live permissions (`Tuition`, `ContactVisibility`, `ManageRoles`, `ManageSettings`), audit entries are written automatically, demo builds route mail/notices to the demo mailbox, and RFC 9457 `Problem` errors return localized messages + stable `code` + field `errors`.
  - `Db::single` on Cloudflare Workers returns its single Hyperdrive connection to the handle as soon as `resolve_mcp_token`'s `Lease` drops, so the dispatched API handler reuses the same connection with zero extra subrequests.
  - Zero duplicated validation or SQL logic.
- **Alternatives considered**:
  - Calling `crates/db` directly from each of ~110 MCP tool handlers: rejected because it would duplicate hundreds of lines of validation, permission checks, audit logging, and response shaping already maintained in `crates/app/src/api/`.

## R3. Personal Access Tokens (PATs) on `auth_sessions`

- **Decision**: Extend `client_kind` enum with `'mcp'` and add a nullable `scoped_membership_id uuid REFERENCES memberships(id)` column to `auth_sessions` (migration `0070_mcp_tokens.sql`).
  - `scoped_membership_id IS NOT NULL` is enforced for `client = 'mcp'` (and `NULL` for `web`/`android`/`ios`).
  - Add three `SECURITY DEFINER` functions in `app.*` (revoked from `PUBLIC`, granted `EXECUTE` to `manbitna_app`, added to `APP_CALLABLE_FUNCTIONS`):
    1. `app.create_mcp_token(p_session_token_hash, p_membership_id, p_new_token_hash, p_label, p_expires_at)` — verifies caller's interactive session owns active `director` membership `p_membership_id`, inserts `auth_sessions` row (`client = 'mcp'`), and appends an `audit_events` row (`mcp_token_created`).
    2. `app.revoke_mcp_token(p_session_token_hash, p_token_id, p_reason)` — verifies caller owns the `client = 'mcp'` token, sets `revoked_at = now()`, `revoked_reason`, and appends an `audit_events` row (`mcp_token_revoked`).
    3. `app.resolve_mcp_token(p_token_hash)` — validates an incoming `POST /mcp` Bearer token (`client = 'mcp'`, unrevoked, unexpired, active account, active `director` membership, non-closed school) and returns `(session_id, membership_id, school_id, school_slug)`.
  - Update `app.begin_request`: when `v_session.scoped_membership_id IS NOT NULL`, require `v_session.scoped_membership_id = p_membership_id` and `v_m.role = 'director'`, skip the 12-hour interactive idle timeout and 30-day rolling `expires_at` extension (respecting the PAT's fixed expiry), and refresh `last_seen_at` at most every 5 minutes.
  - Ensure `app.account_of_session` / `app.my_memberships` / `app.my_sessions` reject `client = 'mcp'` tokens as the calling session so an MCP token cannot modify account preferences or mint/revoke other tokens, while `app.my_sessions` still lists active MCP tokens for the director to inspect and revoke in Account!
- **Rationale**:
  - Reuses the exact `Token` (32-byte random, base64url on wire, SHA-256 in DB), `sign_out_all`, `end_sessions`, and role-revocation cascades already built around `auth_sessions`.
  - Enforces single-school, single-director-membership scoping inside PostgreSQL itself (`app.begin_request`), so even a direct `/api/v1/m/{otherMembershipId}` call with a PAT is impossible.
- **Alternatives considered**:
  - Separate `mcp_tokens` table with parallel `begin_request_mcp` path: rejected because it duplicates session revocation (`sign_out_all`, `end_sessions`, `role removed`) and doubles auth surface area.

## R4. Middleware, Subdomains, and Demo Compatibility

- **Decision**:
  - Update `Surface::of_path` in `crates/app/src/http.rs` to treat `/mcp` (and `/mcp/...`) as `Surface::Api`, exempting it from cookie-based `is_same_origin` CSRF checks while keeping security headers, request IDs, and RFC 9457 error formatting.
  - On school subdomains (`https://{slug}.manbitna.com/mcp`), verify `resolved.school_slug == host.slug`, returning `403` on mismatch (matching feature 014).
  - In demo builds (`#[cfg(feature = "demo")]`), directors signed into a demo school copy can create an MCP token from `/account` (or `/api/v1/auth/mcp-tokens`) and connect an MCP client directly to that demo copy; outbound messages go strictly to the demo mailbox (`crates/app/tests/demo_mailbox.rs`).
- **Rationale**: Zero special-case bypasses; full parity across main domain, school subdomains, and demo copies.
