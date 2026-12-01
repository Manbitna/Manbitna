# Performance Check: 001 School Workspace, Sign-in and Role-Based Access

**Recorded**: 2026-12-01 | **Task**: T086 | **Spec**: [spec.md](../spec.md)

## Asset & Client Budgets (measured via `cargo run -p tokens -- budget` and Gradle)

| Metric | Measured | Budget | Status |
|---|---|---|---|
| CSS (product pages: `tokens` + `base` + `components` + `print`) | 24.8 KB gzip | ≤ 25.0 KB gzip | PASS |
| Font `readex-pro.woff2` | 80.4 KB raw | ≤ 100.0 KB raw | PASS |
| Font `rubik.woff2` | 67.2 KB raw | ≤ 100.0 KB raw | PASS |
| Icon sprite `static/icons.svg` | 3.6 KB gzip (21.6 KB raw) | ≤ 15.0 KB gzip | PASS |
| Page JS (001 pages: `htmx.min.js` + `ui.js` / `forms.js` / `branding.js`) | 16.5–20.9 KB gzip | ≤ 30.0 KB gzip | PASS |
| Heaviest product page JS (`/students/import`) | 26.5 KB gzip | ≤ 30.0 KB gzip | PASS |
| Android debug APK (`:app:assembleDebug`) | 13 MB (unminified debug) | < 15 MB download | PASS |

## Staging Worker Observability (pending Cloudflare console read)

| Metric | Measured | Target | Status |
|---|---|---|---|
| Common request Worker CPU on `staging.manbitna.com` | Pending Cloudflare Workers Observability read | ≤ 5 ms (hard cap 10 ms) | PENDING |
| DB round trips per authenticated request | 4–5 (`BEGIN`, `begin_request`, 1–2 queries, `COMMIT`) | ≤ 5 | Verified by design & access suite |
