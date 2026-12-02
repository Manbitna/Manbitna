# Implementation Plan: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Branch**: `011-ui-ux-overhaul` | **Date**: 2026-12-02 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/011-ui-ux-overhaul/spec.md`

## Summary

Feature 011 resolves all 19 UI/UX, alignment, tabular-layout, design-system drift and browser-entry findings across Manbitna's web application and demo school (features 001–005, 009 and 010):
- **Arabic-first & WebKit demo entry**: `GET /` defaults to Arabic RTL unless `?lang=` is passed; a local loopback WebKit cookie bridge in `crates/devserver` lets Safari/WKWebView enter `http://localhost` copies in one click while keeping production `__Host-` + `Secure` cookies untouched ([research R1](research.md#r1-webkitsafari-cookies-on-plain-http-localhost-vs-strict-production-__host-)).
- **Cohesive app shell**: Single `.school-header` positioned in the desktop sidebar column via CSS Grid, compact single-row `.demo-strip`, forward-pointing directional chevrons (`#i-chevron-right` with `data-mirror="true"`), and language-aware Latin/Arabic person names ([research R3](research.md#r3-single-school-header-desktop-placement-via-app-shell-grid)).
- **Tabular desktop workspaces**: Upgraded `content::table` (`Cell` links, subtitles, chips, `data-full`) plus single-DOM `.table-responsive` across 15 directories and operational queues, single-list group rosters, compact People rows, and localized Arabic Audit Trail actions ([research R2](research.md#r2-single-dom-responsive-data-tables-vs-dual-dom-table-wrap--table-list)).
- **004 & 005 convergence**: Elimination of all 122 non-existent `.btn-*`/`.input` classes and undefined `--mb-*` tokens, `nav::tabs` on School Inbox with a primary "New notice" CTA, shape+word attendance segments, and mobile bottom-bar clearance on sticky register submit bars.
- **Balanced forms, non-overlapping timetables & live role homes**: Start-aligned checkboxes, horizontal `.filter-bar` toolbars, `.form-body` measure caps, progressive Guardian 2/3 disclosures, CSP-safe concurrent slot lane splitting (`wg-c{lanes}-{lane}`) on `WeekGrid`, shared daily-operations tabs under `Today`, clickable Teacher Home due registers, rolling missing-register counts and recent notices on Role Homes ([research R4–R6](research.md)).

## Technical Context

**Language/Version**: Rust stable (`edition = "2024"`, `wasm32-unknown-unknown` target compatible); Vanilla CSS (logical properties, `--mb-*` tokens); progressive-enhancement Vanilla JS islands; Fluent (`.ftl`) catalogs (`ar`, `fr`, `en`).

**Primary Dependencies**: Existing workspace crates only (`askama`, `axum`, `chrono`, `i18n`, `arabic`, `design`, `db`, `domain`, `tokens`). **Zero new Rust or npm dependencies.**

**Storage**: PostgreSQL 17 (read-only reuse of existing `db::registers`, `db::absences`, `db::inbox`, `db::audit` queries; **no schema migrations**).

**Testing**: `cargo test --workspace`, `cargo run -p tokens -- verify`, `cargo run -p tokens -- budget`, `cargo run -p i18n-export -- --check`, `npx stylelint "static/css/**/*.css"`, Playwright E2E + live Chrome & WebKit verification.

**Target Platform**: Cloudflare Workers (`wasm32-unknown-unknown`) + local `devserver` / Docker Compose (`010`), desktop (`>= 600 px`) and phone (`< 600 px`, down to `320 px` and `200%` text zoom), light and dark themes across all 8 catalog palettes.

**Project Type**: Server-rendered Rust web application (Askama + htmx) with shared design-token generator (`tools/tokens`).

**Performance Goals**: Product CSS bundle (`tokens.css` + `base.css` + `components.css` + `print.css`) `<= 25.0 KB` gzip; per-page JS `<= 30.0 KB` gzip; Worker CPU `<= 5 ms` target (`<= 10 ms` hard ceiling); `<= 5` DB round trips on common pages.

**Constraints**: Strict CSP (no inline `style` or un-nonced `<script>`), logical CSS properties only (`.stylelintrc.json`), zero hex/rgb literals outside `tokens.css`, zero `U+2014` em-dashes in UI text, zero hardcoded user-facing strings outside `locales/*.ftl`.

**Scale/Scope**: ~45 Askama templates, ~12 component CSS modules, ~15 Rust web view-model modules, 3 Fluent locale files, and `crates/devserver`.

## Constitution Check

*GATE: Passed before Phase 0 research and re-verified after Phase 1 design.*

| Principle (Constitution v1.5.1) | Compliance |
|---|---|
| I. Arabic First, RTL by Default | Fixes `GET /` to render Arabic RTL first regardless of browser `Accept-Language`; fixes backwards RTL chevrons; localizes raw English audit event codes; removes hardcoded punctuation/em-dashes; all new labels live in `locales/{ar,fr,en}.ftl` and pass `i18n-export --check`. |
| II. One School, One Tenant | Unchanged: every query runs inside `app.begin_request` transaction scoping. |
| III. Access Follows Verified Relationships | Preserves all `domain::can` checks and `navigation_us1.rs` invariants (zero 403 links offered to any role; phone numbers remain behind `contact_visibility`). |
| IV. History Is Preserved, Never Rewritten | Group detail separates active roster from historical ended memberships without hiding authorized history; audit trail remains append-only and gains localized Arabic display. |
| V. Money Is a Ledger | No money or ledger logic touched; duplicate empty tuition cards on Director Home are deduplicated cleanly. |
| VI. Configured per School | Uses only `--mb-*` tokens and `SchoolFormat` (date/digit preferences) across all 8 catalog palettes and both typefaces. |
| VII. Phone-First for Teachers & Families | Unblocks mobile register submission (`att-sticky-bar` clears `56 px` `.bottom-bar`), turns Teacher Home register lines into 1-tap links, and ensures `< 600 px` stacked row fallbacks on every table. |
| VIII. Pilot-First Simplicity | Zero new dependencies, zero migrations, reuses existing 009 tokens/macros and CSS logical primitives. |

## Project Structure

### Documentation (this feature)

```text
specs/011-ui-ux-overhaul/
├── plan.md              # Implementation plan
├── research.md          # Phase 0 architectural decisions (R1–R6)
├── data-model.md        # Phase 1 view-model entities & field constraints
├── quickstart.md        # Phase 1 build, budget & browser verification guide
├── contracts/
│   └── ui-overhaul.md   # Shell, table, form, register & inbox UI contracts
├── checklists/
│   └── requirements.md  # Spec quality validation checklist
└── tasks.md             # Phase 2 dependency-ordered parallel task list
```

### Source Code (repository root)

```text
locales/
├── ar.ftl               # Arabic primary strings (table headers, audit actions, tabs)
├── fr.ftl               # French translations
└── en.ftl               # English translations

static/css/
├── demo.css             # Entrance alignment & single-row demo strip
├── design.css           # /design reference toolbar select height & code bidi
├── components/
│   ├── actions.css      # data-size="small" compact button
│   ├── choices.css      # Start-aligned .check (auto 1fr)
│   ├── content.css      # Rich content::table, .table-responsive, .avatar line-height
│   ├── navigation.css   # Desktop sidebar .school-header grid placement
│   ├── office.css       # Clean schedule/group disclosure & table helpers
│   ├── pages.css        # .filter-bar, .form-body, compact .person grid
│   ├── register.css     # Fixed tokens, shape+word register segments, mobile sticky bar offset
│   ├── schedule.css     # WeekGrid concurrent lane classes wg-c{2..4}-{0..3}, .tt-slot width
│   └── students.css     # Single-gutter .student-header alignment, guardian disclosures
└── components.css       # Generated by `cargo run -p tokens -- generate`

crates/
├── devserver/src/main.rs # Loopback plain-HTTP WebKit cookie compatibility layer
└── app/
    ├── src/
    │   ├── ui.rs        # Cell links/subs/chips, WeekGrid::assign_lanes
    │   ├── nav.rs       # `today` and `my-week` owned child paths (`also`)
    │   ├── page.rs      # Language-aware display_name_for_lang in Shell
    │   ├── demo/        # Arabic-first entrance default & try-list polish
    │   └── web/         # Updated view-models for homes, audit, students, office, attendance, inbox
    ├── templates/       # Updated Askama templates across layouts, demo, homes, students, office, attendance, inbox, admin
    └── tests/           # Updated & added integration tests

tests/e2e/               # Updated selectors where desktop rows became <table> + new UI/UX checks
```

**Structure Decision**: Existing Cargo workspace (`crates/app`, `crates/devserver`, `tools/tokens`), root `locales/*.ftl`, and `static/css/components/*.css` modular stylesheet architecture are preserved with zero new crates or directories.

## Complexity Tracking

No Constitution Check violations. Zero new dependencies, zero schema changes, and net reduction of ad-hoc template CSS Drift.

