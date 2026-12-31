# Data Model: Connect to Your School (065)

No personal data fields are added beyond the existing `accounts.email` used by feature `001`. No IP address, email address, or raw token is stored in the new table.

## Entity: `ConnectHandoff`

Table: `public.connect_handoffs` (owner-only; row-level security enabled; zero privileges granted to `manbitna_app`).

| Field | SQL Type | Constraints | Purpose |
|-------|----------|-------------|---------|
| `ConnectHandoff.token_hash` | `bytea` | `PRIMARY KEY`, `CHECK (octet_length(token_hash) = 32)` | `SHA-256` hash of the 32-byte random opaque grant or ticket. Raw tokens are never stored. |
| `ConnectHandoff.account_id` | `uuid` | `NOT NULL`, `REFERENCES public.accounts (id)` | Verified account that passed six-digit OTP verification. |
| `ConnectHandoff.school_id` | `uuid` | `NULL`, `REFERENCES public.schools (id)` | `NULL` for a 5-minute school-choice grant; target school UUID for a 60-second school-entry ticket. |
| `ConnectHandoff.expires_at` | `timestamptz` | `NOT NULL` | `now() + interval '5 minutes'` for a grant (`school_id IS NULL`); `now() + interval '60 seconds'` for a ticket (`school_id IS NOT NULL`). |
| `ConnectHandoff.used_at` | `timestamptz` | `NULL` | Set atomically when consumed (`UPDATE ... WHERE used_at IS NULL AND expires_at > now() RETURNING *`). |

Index: `connect_handoffs_expires ON public.connect_handoffs (expires_at)` to support opportunistic cleanup of rows where `expires_at < now() - interval '1 day'`.

## State Transitions

```text
OTP verified on manbitna.com (/connect/code)
  |-- 0 active non-support schools --> outcome: "empty" (0 rows inserted)
  |-- 1 active non-support school  --> ConnectHandoff (school_id = S, expires_at = +60s, used_at = NULL)
  |                                      --> POST /connect/enter on S -> used_at = now() -> auth_sessions row
  |-- 2+ active non-support schools -> ConnectHandoff (school_id = NULL, expires_at = +5m, used_at = NULL)
                                         --> POST /connect/handoff with chosen slug S
                                             --> grant used_at = now()
                                             --> new ConnectHandoff (school_id = S, expires_at = +60s, used_at = NULL)
                                             --> POST /connect/enter on S -> used_at = now() -> auth_sessions row
```

## SQL Functions (`SECURITY DEFINER`, `search_path = pg_catalog, public, pg_temp`)

All functions are revoked from `PUBLIC` and granted `EXECUTE` to `manbitna_app` (and listed in `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`).

### `app.verify_connect_code(p_email citext, p_code_hmac bytea, p_token_hash bytea)`

- Returns `TABLE (outcome text, school_id uuid, school_slug text, school_name_ar text, school_name_latin text, palette_id text, role text, person_name_ar text, person_name_latin text, person_form_of_address text)`.
- Validates `sign_in_codes` with the exact same lock/attempt rules as `app.verify_sign_in_code` (not consumed, unexpired, `attempts < 5`, matching `code_hmac`; wrong code increments `attempts` on all outstanding codes for `p_email` and returns 0 rows).
- Checks `accounts` (`disabled_at IS NULL`) and consumes `sign_in_codes.consumed_at = now()`.
- Purges stale rows from `public.connect_handoffs` (`expires_at < now() - interval '1 day'`).
- Reads active non-support memberships from `app.account_memberships(NULL, v_account_id)` filtered by `role <> 'support'`.
- Branching:
  - 0 distinct schools: returns 1 row with `outcome = 'empty'` and all school/role columns `NULL`; inserts nothing into `connect_handoffs`.
  - 1 distinct school: inserts 1 ticket row (`school_id = single_school`, `expires_at = now() + interval '60 seconds'`), returns all memberships of that school with `outcome = 'ticket'`.
  - 2+ distinct schools: inserts 1 grant row (`school_id = NULL`, `expires_at = now() + interval '5 minutes'`), returns all memberships across those schools with `outcome = 'grant'`.

### `app.exchange_connect_grant(p_grant_hash bytea, p_school_slug text, p_ticket_hash bytea)`

- Returns `TABLE (school_id uuid, school_slug text, school_name_ar text, school_name_latin text, palette_id text)`.
- Atomically consumes one unused, unexpired grant (`school_id IS NULL AND used_at IS NULL AND expires_at > now()`) via `UPDATE ... SET used_at = now() RETURNING *`.
- Verifies the account is still enabled (`disabled_at IS NULL`) and has at least one active non-support membership in the non-closed school matching `p_school_slug`.
- If invalid, returns 0 rows (grant remains consumed).
- On success, inserts one ticket row (`token_hash = p_ticket_hash`, `account_id = v_grant.account_id`, `school_id = target_school`, `expires_at = now() + interval '60 seconds'`) and returns the target school display fields.

### `app.redeem_connect_ticket(p_ticket_hash bytea, p_school_slug text, p_session_token_hash bytea, p_client public.client_kind, p_device_label text DEFAULT NULL)`

- Returns `SETOF app.membership_choice`.
- Atomically marks one unused, unexpired, school-bound ticket used (`school_id IS NOT NULL AND used_at IS NULL AND expires_at > now()`).
- Verifies `schools.id = v_ticket.school_id`, `schools.slug = p_school_slug`, `schools.status <> 'closed'`, account is enabled, and at least one active non-support membership exists for `(v_ticket.account_id, v_ticket.school_id)`.
- On failure (missing, replayed, expired, cross-school mismatch, closed school, disabled account, or ended membership): returns 0 rows and inserts no session.
- On success: calls `app.start_session(v_ticket.account_id, p_session_token_hash, p_client, p_device_label)` and returns only the rows matching `school_id = v_ticket.school_id` and `role <> 'support'`.
