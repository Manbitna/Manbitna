# Web routes: office redesign and scanning

Prefix `/s/{slug}/{role}/`. All pages server-rendered (Askama), htmx fragments for in-page updates, no-JS fallbacks where a form exists today. Every route re-checks the current school and role.

## Pages (existing routes restyled)

| View | Route | Notes |
|---|---|---|
| 1 Home | `` (home) | overdue count from `schedule::overdue_registers`; scan and announce actions; fees only with `Tuition` |
| 2 Today | `office/today` | one chronological table; entrance scan action; recent entrances block |
| 3 Late registers | `registers/outstanding` | `?from&to` range; reminder review dialog (`register/remind`) |
| 4 Session search | `office/sessions` | `?from&to&q&room&status` inclusive 1–31 days; extra session form |
| 5 Weekly overview | `office/timetables` | `?cell=day,interval` reveals simultaneous table fragment |
| 6 Groups | `office/groups/{id}` | `?as_of=date`; transfer and end dialogs |
| 7 Group week | `office/groups/{id}/week` | `?week=date&ret=…` |
| 8 Messages | `inbox` | `?folder=inbox|sent|drafts|private|archive`; compose, save draft, review |
| 9 Calendar | `office/calendar` | `?tab=year|closures|programmes|rooms` |
| 10 Session | `sessions/{sessionId}/register` | canonical dated page, `?ret=` return path |
| 11 Scanner | see below | entrance and class |

**verify** exact current paths for groups week and calendar tabs against `crates/app/src/web/office/*`; adjust this table in the first task of M2/M3 rather than inventing routes.

## New routes

| Route | Method | Purpose |
|---|---|---|
| `office/scan` | GET | Entrance scanner page (view 11, entrance). Requires entrance authority, else 404 |
| `office/scan` | POST | htmx: submit `scan_id`, `code`, optional `session_id`; returns result fragment (same outcomes as API) |
| `sessions/{sessionId}/scan` | GET, POST | Scoped scanner for one register |
| `office/scan/recent` | GET | htmx fragment: recent entrance acceptances |
| `sessions/{sessionId}/scan/recent` | GET | htmx fragment: this register only |

Fragments carry `aria-live="polite"`; the result line is announced without moving focus. Camera permission is requested when the user starts scanning (button), not on page load.

## Return context

`ret` is a same-school absolute path, ≤ 512 bytes, validated by a shared helper; otherwise ignored. Pages show the named destination ("العودة إلى سجلات الحضور المتأخرة"). Query, group, dates and selection live in the URL so refresh and back restore them.

## Session page state matrix

Follows screens.md section 10. The scan button is rendered only when the operator has session-scan authority. Closed window with manual work allowed renders it `disabled` with visible text from the actual cutoff. The button never links to entrance mode.

## Static assets

`static/js/scan.js` (page script), `static/js/vendor/qr-decode.js` (lazy), `static/css/scan.css` (scanner page only). Budgets in `tests/e2e/budget.spec.ts`.
