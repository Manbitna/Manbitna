# Research: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Feature**: `011-ui-ux-overhaul` | **Date**: 2026-12-02

## R1: WebKit/Safari Cookies on Plain-HTTP Localhost vs Strict Production `__Host-`

- **Decision**: Keep `__Host-mb_session; HttpOnly; Secure; SameSite=Lax; Path=/` and `mb_demo; HttpOnly; Secure; SameSite=Lax; Path=/` completely unchanged in `crates/app` and `crates/worker`. Add a small HTTP loopback cookie-compatibility Tower layer inside `crates/devserver` only, active solely when the request is plain HTTP (`localhost` / `127.0.0.1` without `x-forwarded-proto: https`) and the `User-Agent` is WebKit/Safari (`AppleWebKit` without `Chrome` / `Chromium`). The layer strips `__Host-` -> `mb_session` and `; Secure` on outgoing `Set-Cookie` headers and maps incoming `mb_session` back to `__Host-mb_session`.
- **Rationale**: Chromium treats `http://localhost` as trustworthy for `__Host-` + `Secure` (and `tests/e2e/security/headers.spec.ts` plus `crates/app` unit/integration suites assert that exact contract). Safari and macOS `WKWebView` drop `Secure` / `__Host-` cookies over plain HTTP even on `localhost`, causing an infinite `POST /demo/enter` -> `303` -> `/` bounce. Scoping the translation to `devserver` plain-HTTP WebKit fixes local `cargo run -p devserver` and `docker compose up` in Safari/WKWebView with zero softening of production/staging Worker security.
- **Alternatives considered**:
  - Dropping `__Host-` and `Secure` globally in `crates/app`: rejected because it weakens production cookie security and breaks `headers.spec.ts`, `us1.rs` and `auth.rs` security assertions.
  - Requiring local HTTPS certificates for `docker compose up`: rejected because 010 US3 requires one zero-setup command with no browser certificate warnings.

## R2: Single-DOM Responsive Data Tables vs Dual-DOM (`table-wrap` + `table-list`)

- **Decision**: Provide two complementary mechanisms in `static/css/components/content.css`:
  1. Enhance 009's existing `content::table` macro (`ui::Column`, `ui::Cell`, `ui::TableRow`) with optional `href`, `sub` (secondary text), and `chip_kind` / `chip_label`, plus `data-full="true"` to lift the `28rem` internal height cap on full-page tables (used by `admin/audit`, `students/_rows.html`, `guardians_index.html`).
  2. Introduce `.table-responsive` on `<table class="table table-responsive">` (extending the proven `.mapping-table` pattern already in `static/css/components/imports.css:35-61`) for interactive operational tables that carry `data-testid` row hooks, inline forms or `<dialog>` elements (`office/groups`, `office/group` roster, `office/staff`, `office/today`, `office/sessions`, `office/changes`, `office/publications`, `attendance/office/*`, `attendance/teacher/my_registers`, `schedule/teacher_groups`). Above `600 px` it renders as a true sticky-header `<table>`; below `600 px` `thead` is visually hidden and `tbody`/`tr`/`td` stack as list rows with `td[data-label]::before` field labels.
- **Rationale**: Rendering interactive rows twice (`table-wrap` + `table-list`) duplicates HTML `id` attributes on dialogs/inputs (violating WCAG / `axe-core`), doubles Worker HTML size, and breaks E2E `locator('[data-testid=group-row]').toHaveCount(5)` assertions. A single semantic `<table class="table table-responsive">` renders once in the DOM, keeps every `id` and `data-testid` unique, and gives desktop aligned columns + mobile stacked rows in ~35 lines of CSS.
- **Alternatives considered**:
  - Duplicating interactive forms/dialogs in both `<table>` and `<ul>`: rejected due to duplicate DOM IDs and broken count selectors.
  - Keeping flex-row divs everywhere: rejected because desktop users face `900 px` empty horizontal voids and unaligned multi-attribute records.

## R3: Single `.school-header` Desktop Placement via App-Shell Grid

- **Decision**: Keep a single `<header class="school-header">` and `<button class="school-trigger">` in `layouts/app.html`, positioned via CSS Grid on `.app-shell` at `@media (min-width: 600px)` into column 1 (the `248 px` start sidebar column) directly above `.side-nav`, while `.app-main` occupies column 2 (`minmax(0, 1fr)`). Below `600 px`, `.app-shell` stays `display: block` so `.school-header` sits at the top of the mobile flow above `.page-header`.
- **Rationale**: Having two `.school-header` / `.school-trigger` elements in the DOM breaks Playwright strict-mode locators (`page.locator('.school-trigger')` in `entrance.spec.ts` and `navigation.spec.ts`), whereas placing the single `.school-header` in the sidebar column on desktop eliminates the redundant full-width top bar in `.app-main`, keeps the `⌄` switcher chevron right next to the school name (`248 px` wide instead of `1,136 px` away), and keeps all E2E locators 100% compatible.
- **Alternatives considered**:
  - Rendering a second `.school-header` inside `side_nav(..., with_header=true)`: rejected due to duplicate `.school-trigger` strict-mode collisions.

## R4: CSP-Safe Concurrent Slot Lanes on the Week Grid

- **Decision**: Compute connected overlap components per weekday in Rust (`WeekGrid::assign_lanes(&mut self)` in `crates/app/src/ui.rs`) using interval sweep over `[start_minutes, end_minutes)`. Assign each slot a 0-based `lane` and cluster `lanes` (`1..=4`) and append class `wg-c{lanes}-{lane}` to `GridSlot.classes`. Add 9 logical CSS rules (`wg-c2-0..1`, `wg-c3-0..2`, `wg-c4-0..3`) in `static/css/components/schedule.css` setting `inset-inline-start` and `inline-size` percentages.
- **Rationale**: Manbitna's strict CSP (`style-src 'self' 'nonce-...'`) forbids inline `style="..."` attributes without nonces, which is why `schedule.css` already encodes vertical position via `wg-h*` / `wg-m*` classes. Adding 9 lane classes costs `< 250 B` gzipped CSS, requires zero JavaScript, and makes concurrent classes on school timetables (`First A` + `First B` at `08:00–09:00`) immediately readable side by side.
- **Alternatives considered**:
  - Client-side JS overlap calculation: rejected because read-only schedules (`/schedule`, `/guardian/child/:id`) load no timetable JS island and must work with JS disabled.

## R5: Navigation Ownership & Sub-Navigation Without Breaking Role Bar Counts

- **Decision**: Keep the top-level `DEFS` entries in `crates/app/src/nav.rs` unchanged in count and order (preserving the teacher's 5-item phone bottom bar and `navigation_us1.rs` / `navigation.spec.ts` invariants), expand `also` path ownership on `today` (`cover`, `registers`, `office/attendance`) and `my-week` (`registers`, `sessions`, `absences`), remove redundant `back_href` on top-level sidebar destinations, and add `nav::tabs` bars on Inbox and Office Daily Operations.
- **Rationale**: Gives 1-click navigation across daily office queues and inbox views while keeping the primary sidebar calm and preserving all existing navigation access tests.
- **Alternatives considered**:
  - Adding 6 extra top-level sidebar items for every attendance sub-queue: rejected because it overflows the phone tab bar for teachers and bloats the director sidebar to 17 items.

## R6: Form Measure, Start-Aligned Checkboxes & Horizontal Filter Toolbars

- **Decision**:
  - Change `.check` in `static/css/components/choices.css` from `grid-template-columns: 1fr auto` to `grid-template-columns: auto 1fr` (`check-input`/`check-mark` in col 1, `check-label` in col 2), placing the `20 px` checkbox directly at inline-start beside its label (matching `.radio`) while keeping the full row clickable and `>= 44 px` tall.
  - Add `.filter-bar` (horizontal flex-wrap row with `align-items: flex-end`, `gap: var(--mb-space-3)`, compact search/select/date widths on `>= 600 px`) and `.form-body` (`max-inline-size: 42rem`) in `static/css/components/pages.css` so forms share one clean measure without width cliffs.
- **Rationale**: Eliminates `1,100 px` label-to-checkbox splits and `380 px`-tall stacked filter bars across the entire app with minimal CSS well inside the `25 KB` gzip budget.
- **Alternatives considered**:
  - Per-page custom CSS grids for every filter form: rejected (violates DRY and bloats `components.css`).
