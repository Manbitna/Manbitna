# Data Model: Manbitna MCP Server (Director Role)

## Schema Changes (`migrations/0070_mcp_tokens.sql`)

### 1. `client_kind` Enum Extension

Add `'mcp'` to `public.client_kind`:
- Existing values: `'web'`, `'android'`, `'ios'`
- New value: `'mcp'`

### 2. `auth_sessions` Column & Constraints

Add one nullable column to `public.auth_sessions`:

| Column | Type | Constraints | Purpose |
|---|---|---|---|
| `scoped_membership_id` | `uuid` | `REFERENCES public.memberships (id)` | Binds an MCP personal access token to exactly one membership in one school. `NULL` for interactive (`web`/`android`/`ios`) sessions. |

Table constraints:
- `auth_sessions_mcp_scope`: `(client = 'mcp' AND scoped_membership_id IS NOT NULL) OR (client <> 'mcp' AND scoped_membership_id IS NULL)`
- Index: `CREATE INDEX auth_sessions_scoped_membership ON auth_sessions (scoped_membership_id) WHERE scoped_membership_id IS NOT NULL;`

### 3. `SECURITY DEFINER` Functions (`app.*`)

All new functions are `REVOKE ALL ON FUNCTION ... FROM PUBLIC; GRANT EXECUTE ON FUNCTION ... TO manbitna_app;` and added to `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`.

| Function | Signature | Behavior |
|---|---|---|
| `app.create_mcp_token` | `(p_session_token_hash bytea, p_membership_id uuid, p_new_token_hash bytea, p_label text, p_expires_at timestamptz) RETURNS uuid` | Verifies caller has an active non-MCP session (`client <> 'mcp'`), owns active `director` membership `p_membership_id` in a non-closed school, validates `btrim(p_label) <> ''` and `p_expires_at > now()` and `p_expires_at <= now() + interval '365 days'`, inserts `auth_sessions` (`client = 'mcp'`, `scoped_membership_id = p_membership_id`, `device_label = btrim(p_label)`), inserts `audit_events` (`action = 'mcp_token_created'`), returns token `id`. |
| `app.revoke_mcp_token` | `(p_session_token_hash bytea, p_token_id uuid, p_reason text) RETURNS boolean` | Verifies caller has an active non-MCP session owning `p_token_id` (`client = 'mcp'`, `revoked_at IS NULL`), sets `revoked_at = now()`, `revoked_reason = coalesce(nullif(btrim(p_reason), ''), 'revoked by owner')`, inserts `audit_events` (`action = 'mcp_token_revoked'`), returns `true`. |
| `app.list_mcp_tokens` | `(p_session_token_hash bytea) RETURNS TABLE (id uuid, membership_id uuid, school_id uuid, school_slug text, school_name_ar text, label text, created_at timestamptz, last_seen_at timestamptz, expires_at timestamptz)` | Lists active (unrevoked, unexpired) MCP tokens for the caller's non-MCP session account. |
| `app.resolve_mcp_token` | `(p_token_hash bytea) RETURNS TABLE (session_id uuid, membership_id uuid, school_id uuid, school_slug text)` | Resolves an incoming `POST /mcp` Bearer token hash when `client = 'mcp'`, `scoped_membership_id IS NOT NULL`, unrevoked, unexpired, active account, active `director` membership (within `starts_on`/`ends_on`), non-closed school. Returns 0 rows otherwise. |

### 4. Updated Existing Functions

- `app.begin_request(p_token_hash, p_membership_id)`:
  - If `v_session.scoped_membership_id IS NOT NULL`:
    - Reject (return empty) if `v_session.scoped_membership_id <> p_membership_id` OR `v_m.role <> 'director'`.
    - Do not enforce the 12-hour interactive idle timeout and do not extend `expires_at`; update `last_seen_at = now()` if older than 5 minutes.
  - Otherwise: unchanged.
- `app.account_of_session` / `app.my_memberships` / `app.my_sessions`:
  - Reject `client = 'mcp'` as the calling session (`s.client <> 'mcp'`) so an MCP PAT cannot access account-wide settings, list other schools' memberships, or mint/revoke tokens.

## State Transitions

```text
[Director active interactive session]
        │
        ▼  create_mcp_token(membership_id, label, expires_at)
   [Active PAT]  ──(every POST /mcp call)──▶ resolve_mcp_token + begin_request (live role & permission check)
        │
        ├──(revoke_mcp_token / sign_out_all / end_sessions / membership ended)──▶ [Revoked PAT] (401 immediately)
        └──(now() >= expires_at)──▶ [Expired PAT] (401 immediately)
```
