# Implementation Plan: UI Ergonomics (Week Tables, Readable Records, Reachable Actions)

**Branch**: `013-ui-ergonomics` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/013-ui-ergonomics/spec.md`

## Summary

**2026-12-14 amendment (FR-044–FR-046):** Add an office all-groups calendar backed by the
existing authorised dated-session read and shared week grid, with a session detail page for every
state and explicit school/role checks. Preserve recurring timetable editing and the sessions list.
Fit the time axis to actual sessions and refine calendar layout. Correct shared dialog and sheet
spacing and surface outlines using existing tokens, regenerate the CSS bundle, and verify RTL,
narrow screens, access, keyboard focus, overlap and scrolling. No schema or dependency changes.
The all-groups calendar is web-only for this office-desk workflow; the existing phone apps retain
their per-subject schedules and dated session lists. A native all-groups calendar is deferred until
the office needs it on a phone; the web view remains usable at phone widths.
The office routes are `GET /s/{slug}/{role}/office/sessions/week?week=YYYY-MM-DD` for the
seven-day calendar and `GET /s/{slug}/{role}/office/sessions/{id}` for a dated session. Both use
`ViewSchedule` and the request's school-scoped transaction; an unknown or other-school session
returns not found. The week date is interpreted in the school's configured week and timezone.

Fix six founder-reported problems in the Waha web UI without new data or dependencies:

- **Week tables** (US1): extend the existing `week_grid` component (`crates/app/src/ui.rs`,
  `templates/components/week_grid.html`) to seven display days, dated weeks, typed session marks
  and a server-selected phone day; render every timetable through it instead of the day list
  ([01](research.md#01-week-tables-research), [X4](research.md#x4-display-days-are-not-teaching-days)).
- **Readable records** (US2): one paired-state table modifier on the existing `.table`, applied to
  the office register and the audited attendance/inbox lists; the register gains its submitter
  through one extra join ([02](research.md#02-readable-records-research)).
- **Timetables page** (US5): date-aware server classification, a current-timetable card with a
  compact `week_grid` preview, special periods as a dated list, history folded
  ([03](research.md#03-weekly-timetable-index)).
- **Rail** (US6): a CSS-only correction in `static/css/demo.css` for the 48 px demo strip
  ([04](research.md#04-rail-plan-research)).
- **Add actions** (US3): labelled header actions at the band's end edge open the page's existing
  forms moved into pre-rendered sheets, no-JS via `:target`
  ([X1](research.md#x1-panels-for-add-forms-are-pre-rendered-sheets-opened-by-a-link),
  [05](research.md#05-reachable-add-actions)).
- **People** (US4): one directory table with access state and facet counts, one fetched edit
  dialog with an atomic two-field save ([X2](research.md#x2-per-row-editors-are-fetched-with-a-page-fallback),
  [X3](research.md#x3-sign-in-addresses-are-not-school-data), [06](research.md#06-people-directory-research)).

## Technical Context

**Language/Version**: Rust stable (edition 2024; `wasm32-unknown-unknown` for the Worker); CSS with
logical properties and `--mb-*` tokens; Fluent catalogues `ar`, `fr`, `en`.

**Primary Dependencies**: Existing crates (`askama`, `axum`, `i18n`, `db`, `domain`, `design`) and
htmx. No new Rust, npm or Gradle dependency.

**Storage**: PostgreSQL 17. **No migration.** New reads only: one role-scoped calendar metadata read
(week tables), one submitter join (register), batched preview slots (timetables page), facet
counts and account-link/invitation flags (people). Demo seed: one weekend programme and session.

**Testing**: `cargo test --workspace --exclude access-tests`; `cargo test -p access-tests` with
`DATABASE_URL_OWNER` and `MANBITNA_REQUIRE_DB=1` (normal and `MANBITNA_TEST_DEMO=1`);
`cargo test -p app --features demo --lib --test demo --test demo_mailbox`;
`cargo run -q -p tokens -- verify` and `budget`; `npx stylelint "static/css/**/*.css"`;
Playwright `tests/e2e` (product and `MANBITNA_E2E_DEMO=1` projects).

**Target Platform**: Cloudflare Workers, devserver and Docker demo; browsers 320 px to desktop,
light and dark, RTL and LTR.

**Project Type**: Server-rendered web application (Android parity is a later milestone, FR-043).

**Performance Goals**: Worker ≤ 10 ms CPU and ≤ 50 subrequests per request; constant query count
per page (no per-row reads); product CSS ≤ 25 KB gzip; page JS ≤ 30 KB gzip.

**Constraints**: Strict CSP (no inline styles or handlers; nonced scripts only); no hard-coded
user-facing strings; generated `static/css/components.css` never hand-edited; existing form field
names and test IDs kept where tests or the offline register rely on them.

**Scale/Scope**: About 40 templates, 12 handlers, 6 component CSS sources, 3 locales; 6 screens
redesigned, ~25 screens adjusted.

## Constitution Check

*GATE: passed before Phase 0; re-checked after Phase 1 design.*

| Principle (Constitution v1.6.0) | Compliance |
|---|---|
| I. Arabic first, RTL | New copy only in `locales/*.ftl`; logical CSS; times, dates and IDs in `<bdi>`; full Arabic day names in the phone switcher (FR-007, FR-040). |
| II. One school, one tenant | New reads run in the request transaction under `app.current_school_id()`; the people dialog never touches cross-school `accounts` (X3). |
| III. Access follows relationships | Week tables reuse each role's guarded session read; the calendar read is scoped to the viewer's programmes; header actions follow their POST's permission; guardian email visibility unchanged (FR-020, FR-033). |
| IV. History never rewritten | Corrections stay append-only and are shown with before/after (FR-014); people edits keep their audit events. |
| V. Money is a ledger | Not touched. |
| VI. Configured per school | Week start and rest days come from the school calendar; nothing pilot-specific is hard-coded (X4). |
| VII. Phone-first, frugal | Phone day view, bottom sheets, 44 px targets, budgets enforced; no new JS library. |
| VIII. Pilot-first simplicity | No migration, dependency or new component family; existing `week_grid`, `.table`, `.sheet` and `.band-actions` are extended (X1, X5). |

No new personal-data field. No new SQL function, so the `APP_CALLABLE_FUNCTIONS` allowlist is
unchanged.

## Delivery and parallel work

| Stream | Items | Owner | Notes |
|---|---|---|---|
| **A Timetables** | US1 then US5 | one agent | Shares `office/timetable.rs`, `week_grid`, `schedule.css`; US5 reuses US1's grid builder. |
| **B Records** | US2 | one agent | `templates/attendance/**`, `db/registers.rs`, `content.css`, `register.css`, two inbox lists. |
| **C Actions and people** | US3 then US4 | one agent | Shares `admin/people.rs`, `admin/people.html`, `ui.js`, `navigation.html`, `feedback.html`. |
| **D Rail** | US6 | coordinator | `static/css/demo.css` and its tests only. |

Streams touch disjoint handlers and templates except: `locales/{ar,fr,en}.ftl` (each stream adds a
`## 013 <stream>` section), `templates/office/timetables.html` (stream A owns it and builds its
create sheet with stream C's sheet pattern), and the generated `static/css/components.css`
(regenerated at the end of each stream and once more at integration).

## Project Structure

### Documentation (this feature)

```text
specs/013-ui-ergonomics/
├── plan.md
├── research.md          # X1–X7 + item notes 01–06
├── data-model.md        # view models and read additions (no schema change)
├── quickstart.md
├── contracts/
│   └── ui-screens.md    # routes, query parameters, UI contracts per screen
├── checklists/
│   └── requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
design/mockups/013-ui-ergonomics/       # approved references 01–06, today/ screenshots
crates/
├── app/src/
│   ├── ui.rs                           # WeekGrid: seven days, marks, lanes/overflow, phone day
│   ├── schedule.rs                     # dated-grid adapter (day list kept for queues)
│   ├── people.rs                       # combined email + form-of-address update
│   └── web/{teacher,family,office,admin}/…
├── app/templates/
│   ├── components/{week_grid,navigation,feedback,content}.html
│   ├── schedule/{week,teacher_group}.html
│   ├── office/{timetables,timetable_editor,timetable_day,_grid,publish_preview,group,groups,calendar}.html
│   ├── office/{groups/_roster,calendar/_rooms,calendar/_programmes,calendar/_years}.html
│   ├── attendance/{office,family,teacher}/…
│   ├── admin/{people,_people_rows,campuses,grants,support}.html, admin/_person_edit.html (new)
│   └── inbox/{status,list}.html
├── db/src/{registers,persons}.rs, db/src/timetable/{reads,slots,preview}.rs
static/
├── css/components/{schedule,content,register,navigation,feedback,pages}.css, css/demo.css
├── css/components.css                  # regenerated
└── js/{ui,timetable-grid}.js
locales/{ar,fr,en}.ftl
tools/seed/src/demo/{school,people,timetable,attendance}.rs
tests/{access/tests,e2e}/…, crates/app/tests/…
```

**Structure Decision**: existing layout; one new template partial (`admin/_person_edit.html`), no
new crate, module tree or route family.

## Complexity Tracking

No constitution violations to justify.

## Web navigation and record targets (FR-047–FR-049)

Use CSS geometry for the shared native disclosure indicator. Keep direction-aware SVGs for
horizontal navigation. Move settings and People subpages to the existing permission-filtered
navigation model and render the hierarchy in the rail and phone overflow. Give other same-area
page links distinct section-navigation styling and keep in-page tab semantics for panels.
Enhance the existing primary record anchors with one delegated listener in the web shell.
Shared tables already designate the first cell as the primary link for the phone layout.
Mark primary anchors in custom record tables explicitly.

The constitution check passes with the existing translated labels, school and role paths,
and route guards. The work is web interaction only and changes no schema, school records,
mobile feature availability, data exposure, or dependencies. Verify restricted navigation,
RTL/LTR, phone layout, keyboard access, independent controls, and asset budgets.
