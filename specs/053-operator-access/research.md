# Research: Operator Access

## R1. Where an access takes effect

**Decision**: a session row gains `operator_access_id`; `app.begin_request` has a branch for such
sessions and builds the normal context for `scoped_membership_id`.

**Rationale**: web pages, JSON API, apps and jobs all enter through this function, so they work
with no per-handler change. `scoped_membership_id` already exists (MCP tokens, migration 0071).

**Alternatives**: a second entry function called by operator-aware handlers (today's
`begin_operator_request`). Every handler would need it, which is why the current grant only reaches
one page.

## R2. Acting as "Manbitna support"

**Decision**: opening an access creates, once per school and operator, a person named دعم منبتنا and
a membership with the new role `support`, no account, all permission grants. The request context
says `director`.

**Rationale**: policies read the context, so support gets director rights everywhere. Queries that
list or notify members by role skip `support` without being told. History has a real author to
show (FR-012). With no account, only an operator session can reach the membership.

**Alternatives**: role `director` with a flag (every "who are the directors" query would include
it); impersonation only (cannot serve a school that has no director yet).

## R3. Recording the operator

**Decision**: the context carries `operator_account_id` and `operator_access_id`; a
`BEFORE INSERT` trigger on `audit_events` copies them in, sets `actor_kind = 'operator'` and
`actor_account_id` to the operator, and keeps `actor_membership_id` as the member.
`app.begin_request` writes one `support.request` event with the method and path.

**Rationale**: no audit call site changes, and no code path can forget. The request line covers
"every request" (FR-017) and records each print and export (FR-009).

**Alternatives**: passing an actor through the 47 audit call sites; logging in server logs only,
which the school cannot read.

## R4. Read level and untouched read state

**Decision**: `app.begin_request` sets `transaction_read_only` when the level is `read`, or when the
request is `GET` or `HEAD` under any access. Print and export paths are exempt: they change nothing in
the school and must write their audit line and usage count.

**Rationale**: one line enforces FR-007 and FR-016 on every surface. Verified on Postgres 17 on
2026-12-26: a `SECURITY DEFINER` function can set it, its own earlier writes commit, and the
application role cannot switch it back.

**Consequence**: a `GET` that writes (marking something seen) fails under an access until it skips
the write. The route walk in the quickstart finds them.

**Alternatives**: a check in each write path; fails open when one is missed.

## R5. Getting from the console to the school

**Decision**: web: the console posts a single-use ticket (60 seconds) to the school's address,
which creates the bound session and its cookie there. Apps: an operator with open accesses gets
them from the API and asks for a bound token.

**Rationale**: each school address has its own browser session (014), so a cookie from the console
does not carry over. A posted ticket keeps the secret out of URLs and logs.

**Alternatives**: a second email code at the school address (slow, and the access already took
one); a ticket in the URL.

## R6. Telling the school

**Decision**: the transaction that opens or ends an access writes one notice per director and
manager into a new outbox, drained like the existing ones, for email and the notification centre.
These notices ignore preferences and go first when the email quota is short.

**Rationale**: FR-003 says an access must not open if its notice cannot be recorded, which only a
same-transaction write guarantees.

## R7. Exports and salary

**Decision**: nothing to build. The bound session has whatever the membership has.

## R8. Removing support grants

**Decision**: revoke open grants, drop `app.begin_operator_request`, revoke writes on
`support_grants`, keep the rows. `app.support_operators` stays because the history names operators
through it. The old API keeps `GET` (history) and answers
`410` to creating or revoking, so installed apps do not crash.

## R9. Ending

**Decision**: no expiry. `app.begin_request` checks on every request that the access is not ended,
the operator is still a platform operator with an enabled account, and the school is not closed.

**Rationale**: no job is needed to sweep anything, and nothing survives an end.

## R10. Console layout

**Decision**: the console uses the staff app's shell (side rail, page header, cards, data views)
with its own two destinations and the ink colour of screens outside a school.
