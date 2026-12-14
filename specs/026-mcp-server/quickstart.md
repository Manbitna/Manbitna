# Quickstart & Validation Guide: Manbitna MCP Server (Director Role)

## Prerequisites

- PostgreSQL running locally with `DATABASE_URL` (or `cargo test -p access-tests` harness).
- Migrations applied through `0070_mcp_tokens.sql`.

## Automated Verification

1. **Access, Tenant Isolation, Permission & MCP Protocol Tests**:
   ```bash
   cargo test -p access-tests --test access -- mcp::
   ```
   Verifies:
   - PAT creation (shown once, hashed in DB, audited), listing, and immediate revocation.
   - Non-director role cannot create or use an MCP token.
   - PAT cannot be used against another school or another membership (direct API or `/mcp`).
   - PAT cannot call `/api/v1/me` or create/revoke other tokens.
   - Live revocation of `tuition`, `contact_visibility`, and `manage_roles` takes effect on the very next `tools/call`.
   - Subdomain mismatch (`school-b.manbitna.com/mcp` with School A PAT) is refused with `403`.
   - Multi-school parity across two fixture schools with different currencies/settings.
   - End-to-end director journeys across all 9 domains (context/search, students/guardians, staff/groups/calendar, timetables/schedule, absences/cover/attendance, inbox/notices, tuition/payments/reversals, inventory, administration/audit).

2. **Database Function Allowlist & Architecture Checks**:
   ```bash
   cargo test -p access-tests --test access -- request_context::
   cargo test -p app -- mcp
   ```

3. **WASM / Workers Build Check**:
   ```bash
   cargo check -p worker --target wasm32-unknown-unknown
   ```

## Manual Smoke Test (Local Devserver)

1. Start the devserver (`cargo run -p devserver`).
2. Sign in as a school director, open `/account`, create an MCP token (e.g. label `Claude Desktop`), and copy the revealed token.
3. Point any MCP Streamable HTTP client at `http://localhost:<port>/mcp` with header `Authorization: Bearer <token>`, or test with `curl`:
   ```bash
   curl -sS -X POST http://localhost:3000/mcp \
     -H "Authorization: Bearer $MANBITNA_MCP_TOKEN" \
     -H "Content-Type: application/json" \
     -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"curl","version":"1"}}}'
   ```
4. Call `tools/list` and `tools/call` (`school_get_home_summary`, `school_search`), then revoke the token in `/account` and confirm the next call returns `401`.
