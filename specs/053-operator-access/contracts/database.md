# Contract: database functions

All `SECURITY DEFINER`, fixed `search_path`, revoked from `PUBLIC`, granted to `manbitna_app`, and
listed in `APP_CALLABLE_FUNCTIONS`.

| Function | Context required | Does |
|---|---|---|
| `app.begin_request(token_hash, membership_id, request text default null)` | none | As today. For a bound session: checks the access, loads the membership, writes the context and a `support.request` audit event, sets read-only for `read` or `GET`/`HEAD`; print and export paths are exempt (they write only their audit line and usage count). Returns no row once ended. |
| `app.open_operator_access(school_id, level, reason, code_hmac)` | console | Consumes a fresh sign-in code, creates the access, the support membership if missing, the audit event and the notices, atomically. |
| `app.end_operator_access(access_id)` | console (own access) or a school manager | Sets `ended_at`, audit event, notices, revokes bound sessions. |
| `app.operator_access_members(access_id, search, role)` | console, own open access | Names and roles for the picker; audited. |
| `app.create_entry_ticket(access_id, membership_id, ticket_hash)` | console, own open access | 60 second single-use ticket. |
| `app.redeem_entry_ticket(ticket_hash, session_token_hash, client)` | none | Creates the bound session, once. Audits `support.impersonation_started` or `support.entered`. |
| `app.my_operator_accesses(token_hash)` | none | An operator's open accesses, for the apps. |
| `app.operator_school_health(school_id)` | console | Counts only: emails and pushes sent and failed, background work queued and failed, past accesses. |

Removed: `app.begin_operator_request`, `app.support_operators`.

## Notices

| Function or trigger | Called by | Does |
|---|---|---|
| `app.school_operator_accesses()` | app, direction only | The school's accesses with the operator's address. |
| `app.pending_operator_notices()` | app, system jobs | Unsent notices of the job's school. Up to 8 tries, each later than the last, over about a day. |
| `app.schools_with_operator_notices()` | app, every tick | Ids of schools with notices due. |
| `persons_operator_address` (trigger) | any write under an access | A changed address: notices to the other managers and to the old address. |
| `permission_grants_operator` (trigger) | any write under an access | A manager's permissions changed: notices to the other managers. |

`operator_access_notices` also has `subject_person_id` and `old_address`.
