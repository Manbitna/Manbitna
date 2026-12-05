# Performance budget record: 002 Student and family records (T117, T118, V21)

Recorded on 2026-12-01 against PostgreSQL 17 with `cargo test -p access-tests --test students_budget`
and `cargo run -p tokens -- budget`.

## SQL statement counts and subrequests (`tests/access/tests/students_budget.rs`)

All counts include `BEGIN`, `app.begin_request` (which computes `school_today` in the same query),
every handler statement and `COMMIT`/`ROLLBACK`. The test proxy counts the actual wire messages
after each connection drains, including a rollback queued when a read handler returns.
Every request runs with panicking stubs for email,
queues, R2, rate limiter and background jobs, proving **0 subrequests other than PostgreSQL**.

| Endpoint / operation | Plan budget | Measured | Status | Notes |
|---|---:|---:|---|---|
| Directory search (`GET /api/v1/m/{id}/students?q=…`) | 4 | 4 | PASS | `BEGIN`, `begin_request`, `db::search::students`, close |
| Student record — director (`GET /api/v1/m/{id}/students/{id}`) | 5 | 5 | PASS | `BEGIN`, `begin_request`, `get_bundle` (record + links + revealed numbers + scheduled), `groups`, close |
| Student record — teacher in reach (`GET /api/v1/m/{id}/students/{id}`) | 5 | 5 | PASS | Reach evaluated inside `get_bundle` |
| Enrol student with 2 guardians (`POST /api/v1/m/{id}/students`) | 6 | 6 | PASS | `BEGIN`, `begin_request`, `enrol_precheck`, CTE insert+audit, `get_bundle`, `COMMIT` |
| Verify a guardian/link (`db::guardians::verify`) | 5 | 5 | PASS | `BEGIN`, `begin_request`, verify CTE, `audit`, `COMMIT` |
| End a link (`db::links::end_at`) | 5 | 5 | PASS | `BEGIN`, `begin_request`, lock+periods+count, close+audit CTE, `COMMIT` |
| Change a link (`db::links::change_from`) | 5 | 6 | NOTED | +1 because `guardian_links_no_overlap` GiST exclusion constraint is non-deferrable, so `UPDATE` precedes `INSERT+audit` |
| Import chunk upload — 50 rows (`PUT …/chunks/0`) | 5 | 5 | PASS | `BEGIN`, `begin_request`, `chunk_context`, `put_chunk` (`unnest`), `COMMIT` |
| Import analyse — 50 rows (`POST …/analyse`) | 5 | 5 | PASS | `BEGIN`, `begin_request`, `app.analyse_import`, `get`, `COMMIT` |
| Import apply chunk — 50 rows (`POST …/apply`) | 6 | 5 | PASS | `BEGIN`, `begin_request`, `app.apply_import_chunk`, `get`, `COMMIT` |
| Child profile — guardian (`GET /api/v1/m/{id}/children/{id}`) | 4 | 4 | PASS | `BEGIN`, `begin_request`, `child_profile` (predicate + record + flags + groups), close |

## JavaScript budget (`tests/e2e/students/js-budget.spec.ts`, `cargo run -p tokens -- budget`)

| Asset / page | Budget | Measured | Status |
|---|---:|---:|---|
| `static/js/import.js` (gzip level 6) | <= 6.0 KB (6144 B) | 5.8 KB (5910 B) | PASS |
| Import pages total JS (with htmx + layout scripts) | <= 30.0 KB gzip | checked by `tokens budget` | PASS |
| `import.js` loaded on import pages only | import pages only | verified by `js-budget.spec.ts` | PASS |

## Staging Worker CPU (Cloudflare Workers observability)

**Pending staging measurement**: measuring Worker CPU milliseconds per request on
`staging.manbitna.com` (including a 50-row import chunk, target <= 5 ms common reads and < 10 ms hard
limit) requires Cloudflare Workers observability access on the deployed staging environment.
