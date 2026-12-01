# Performance budget record: 004 Attendance and teacher cover (T151, T152, V31)

Recorded against PostgreSQL 17 with `cargo test -p access-tests --test attendance_budget -- --nocapture`,
`cargo run -p tokens -- budget`, and `npx playwright test tests/e2e/budget.spec.ts`.

## SQL round trips and wall-clock latency (`tests/access/tests/attendance_budget.rs`)

Measured through a local TCP wire-protocol proxy counting Postgres `Q`/`S` query round trips on the
app connection (Sidr First A, 25 enrolled pupils, realistic seeded fixtures):

| Hot path | Hard Worker limit | Measured round trips | Measured local wall time | Status | Notes |
|---|---:|---:|---:|---|---|
| Register fetch (`registers::get_register`, 25 pupils) | 50 subrequests / 10 ms CPU | 2 | 6.55 ms | PASS | Single roster + marks + settings query pair |
| 25-pupil offline sync + submit (`registers::sync_batch`) | 50 subrequests / 10 ms CPU | 9 | 10.42 ms | PASS | Constant O(1) round trips independent of roster size (no per-pupil loop); Postgres `sha256` receipt + transactional outbox write in same transaction |
| Cover decision (`cover::decide`, 1 session) | 50 subrequests / 10 ms CPU | 9 | 7.53 ms | PASS | Eligibility re-check, assignment update, audit entry and outbox row in one transaction |

## CSS, JS island and service worker budgets (`cargo run -p tokens -- budget`, `tests/e2e/budget.spec.ts`)

| Asset / page | Budget | Measured | Status |
|---|---:|---:|---|
| Product CSS (`tokens + base + components + print`) | <= 25.0 KB gzip | 17.9 KB gzip (`components.css` 12.4 KB after stripping source comments in `tools/tokens`) | PASS |
| `static/js/register.js` (offline register island) | <= 6.0 KB gzip | 3.7 KB gzip | PASS |
| `static/sw/register.js` (register service worker) | <= 3.0 KB gzip | 1.1 KB gzip | PASS |
| `static/js/contact.js` (call-sheet beacon) | <= 0.5 KB gzip | 0.4 KB gzip | PASS |
| `/teacher/sessions/{id}/register` total JS | <= 30.0 KB gzip | 24.5 KB gzip (`htmx` 16.5 + `ui` 1.3 + `forms` 2.9 + `register` 3.7) | PASS |
| `/attendance/absent` total JS | <= 30.0 KB gzip | 21.2 KB gzip (`htmx` 16.5 + `ui` 1.3 + `forms` 2.9 + `contact` 0.4) | PASS |

## Staging Worker CPU (Cloudflare Workers observability)

**Pending staging measurement**: verifying Cloudflare Worker CPU milliseconds per request on
`staging.manbitna.com` (target <= 5 ms common paths, < 10 ms hard limit) awaits deployment and
Cloudflare Workers observability access on the staging environment.
