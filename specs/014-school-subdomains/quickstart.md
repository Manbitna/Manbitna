# Validate school addresses

Use the existing test database setup (`DATABASE_URL_OWNER` pointing to a disposable local
PostgreSQL instance, `MANBITNA_REQUIRE_DB=1`). Only the fictional `sidr` and `nour` schools are needed.

1. Run `cargo test -p app --test us1` for the real router, email sign-in, invitations and role
   homes. The school-host cases send requests to both addresses without changing public DNS.
2. Run `cargo test -p access-tests --test access -- school_hosts:: request_context::` for slug validation, the function allowlist and
   unforgeable context. The lookup must not expose records through an ordinary table read.
3. Run `python3 tools/deploy/test-render-wrangler.py` to check all three environments. Only production
   receives a wildcard route, and the exact demo/staging routes must take precedence.
4. After the separately approved production rollout, visit a provisioned school's root over
   HTTPS, sign in, follow a link, and reopen it in a new tab. Also open a legacy apex bookmark,
   the demo and staging. An unassigned school must not show a workspace.
5. For the short paths, confirm that school navigation and forms use paths like `/teacher/`,
   the matching legacy bookmark redirects with its query, and a legacy form still submits.
   Run `cargo test -p app --test register_web_contract --test attendance_records` to check the
   register's short form and sync URLs, same-origin checks, and offline response headers.

**Local validation (2026-12-04):** The app's `us1`, `http` and `inbox` suites and the database
`school_hosts`, `request_context`, `invitations` and `inbox_access` suites passed with a required,
disposable PostgreSQL database. The separate demo sign-in regression and both wasm Worker builds
passed. The broader `us4_us5` suite has an unrelated audit-filter assertion failure, also reproduced
on pre-feature code. Public DNS and TLS still require the approved production rollout.

**Short-path validation (2026-12-06):** The app's `us1`, `http`, `register_web_contract`,
`attendance_records`, `inbox` and `navigation_us1` suites and the database `school_hosts` and
`request_context` suites ran with required fixtures on local PostgreSQL 15. The product and demo
Worker builds, demo and mailbox suites, and rendered Worker configuration passed locally. The
service-worker checks exercised both register path formats and push subscription reuse with
simulated browser APIs. A production smoke test follows deployment.
