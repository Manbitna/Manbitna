# Validate school addresses

Use the existing test database setup (`DATABASE_URL_OWNER` pointing to a disposable local
PostgreSQL instance, `MANBITNA_REQUIRE_DB=1`). Only the fictional `sidr` and `nour` schools are needed.

1. Run `cargo test -p app --test us1` for the real router, email sign-in, invitations and role
   homes. The school-host cases send requests to both addresses without changing public DNS.
2. Run `cargo test -p access-tests --test school_hosts --test request_context` for slug validation, the function allowlist and
   unforgeable context. The lookup must not expose records through an ordinary table read.
3. Run `python3 tools/deploy/test-render-wrangler.py` to check all three environments. Only production
   receives a wildcard route, and the exact demo/staging routes must take precedence.
4. After the separately approved production rollout, visit a provisioned school's root over
   HTTPS, sign in, follow a link, and reopen it in a new tab. Also open a legacy apex bookmark,
   the demo and staging. An unassigned school must not show a workspace.

**Local validation (2026-12-04):** The app's `us1`, `http` and `inbox` suites and the database
`school_hosts`, `request_context`, `invitations` and `inbox_access` suites passed with a required,
disposable PostgreSQL database. The separate demo sign-in regression and both wasm Worker builds
passed. The broader `us4_us5` suite has an unrelated audit-filter assertion failure, also reproduced
on pre-feature code. Public DNS and TLS still require the approved production rollout.
