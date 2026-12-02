# UI & Component Contract Amendments

**Feature**: `011-ui-ux-overhaul` | **Extends**: `specs/009-design-system/contracts/components.md` and `specs/010-demo-school/contracts/web-routes.md`

## 1. Signed-In App Shell (`layouts/app.html`, `navigation.css`)

- **DOM**: Exactly one `.school-header` (containing `.school-trigger`) and one `.side-nav` / `.bottom-bar` pair exist per signed-in page.
- **Desktop (`>= 600 px`)**: `.app-shell` uses a 2-column CSS Grid (`var(--mb-sidenav) minmax(0, 1fr)`). Column 1 stacks `.school-header` (`compact` feel, `surface` background, `1 px` inline-end border) directly above sticky `.side-nav`. Column 2 holds `.app-main` (`demo-strip` if demo -> `.page-header` -> `.app-page`).
- **Phone (`< 600 px`)**: `.app-shell` is `display: block`: `demo-strip` (if demo) -> `.school-header` -> `.app-main` -> fixed `.bottom-bar` (`56 px`).
- **Person Display Name**: `page::display_name_for_lang(lang, name_ar, name_latin)` selects `name_ar` for `Lang::Ar` and `name_latin` (falling back to `name_ar`) for `Lang::Fr` / `Lang::En`.

## 2. Demo Entrance & Demo Strip (`demo/entrance.html`, `demo/_bar.html`, `demo.css`)

- **Default Language**: `GET /` without `?lang=` defaults to `Lang::Ar` (`dir="rtl"`), ignoring `Accept-Language`. Explicit `?lang=ar|fr|en` switches language and direction.
- **Entrance Anatomy**: Brand mark (`.auth-mark`) -> `h1.t-title` -> intro -> warning banner (`#i-triangle-alert`) -> language pills -> aligned `.demo-personas` rows (`.demo-persona-form { flex: 1; inline-size: 100%; }`, forward-pointing `#i-chevron-right` with `data-mirror="true"`) -> concise "Things to try" section.
- **Demo Strip**: Single compact horizontal bar on desktop (`>= 600 px`) with `44 px` control targets, styled `.btn[data-size="small"]`, and an inline `<details class="demo-strip-try">` popover panel that does not force a second row when closed.
- **Local Loopback WebKit Cookie Bridge (`crates/devserver` only)**: On plain-HTTP loopback requests from WebKit (`AppleWebKit` without `Chrome`/`Chromium`), rewrites `__Host-mb_session` <-> `mb_session` and strips `; Secure` so Safari/WKWebView stores local session and demo visit cookies.

## 3. Responsive Data Tables (`content.css`, `components/content.html`)

- **`content::table` (#31)**: Supports `Cell.href`, `Cell.sub`, `Cell.chip_kind` + `Cell.chip_label`, and `full=true` (`max-block-size: none` for full-page tables).
- **`.table-responsive`**: Single-DOM `<table>` variant for interactive rows with forms/dialogs/`data-testid`s:
  - `>= 600 px`: Standard sticky-header table (`display: table`), `tabular-nums`, aligned cells, `.td-actions` inline-end action cluster.
  - `< 600 px`: Visually hidden `thead`; `tr` renders as a bordered list-row block (`padding: var(--mb-space-3) var(--mb-space-4)`); `td[data-label]::before` renders the column label in `t-caption` `fg2` when non-primary.

## 4. Layout & Form Primitives (`pages.css`, `choices.css`, `actions.css`)

- **`.check`**: `grid-template-columns: auto 1fr` (`20 px` checkbox in column 1, label in column 2, `min-block-size: 44px`).
- **`.filter-bar`**: Flex-wrap toolbar (`align-items: flex-end; gap: var(--mb-space-3)`), giving `.search` `flex: 2 1 15rem`, `.field`/`.date` `flex: 1 1 11rem`, and submit buttons `flex: 0 0 auto`.
- **`.form-body`**: Bounded form measure (`max-inline-size: 42rem`) applied consistently across single-column forms and settings sections.
- **`.btn[data-size="small"]`**: `min-block-size: var(--mb-target)` (`44 px` touch target), `padding-inline: var(--mb-space-3)`, `font-size: var(--mb-small-size)`.

## 5. Attendance Register & Inbox Convergence (`register.css`, `attendance/**`, `inbox/**`)

- Zero `.btn-ghost`, `.btn-secondary`, `.btn-primary`, `.btn-danger`, or `.input` classes remain; all convert to `data-variant` buttons and `.field`/`.field-input` or 009 macros.
- Zero undefined CSS variables (`--mb-surface-2` -> `var(--mb-surface)`, `--mb-r-sm` -> `var(--mb-radius-control)`).
- Teacher Register uses status shape icons + Arabic words on all 4 segments and sets `.att-sticky-bar` `inset-block-end: calc(56px + var(--mb-hair) + env(safe-area-inset-bottom))` below `600 px` with `z-index: var(--mb-z-header)` so `إرسال السجل` sits cleanly above `.bottom-bar`.
- Inbox replaces its 7-button cluster with `nav::tabs` plus a primary `إشعار جديد` / compose header action.
