# Implementation Plan: School Styles Redesign (Waha and Daftar)

**Branch**: `012-school-styles-redesign` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/012-school-styles-redesign/spec.md`

## Summary

Replace 009's flat monochrome look with the Waha style everywhere (web and Android), rebuild role
homes around "what needs me today", regroup navigation, and make the register, lists and forms
fast and legible; keep Daftar as a second style that later becomes a school setting.

Technical approach:

- **Styles are a token dimension** next to palettes in `design/catalog.json`; `tools/tokens`
  generates per-style CSS blocks, Kotlin and Rust from one source ([R1](research.md#r1-a-style-is-a-new-dimension-of-the-existing-token-catalog)).
- **Fonts**: Noto Kufi Arabic (variable 400–700, 78 KB web) for headings and figures, IBM Plex
  Sans Arabic 400/600 (40/43 KB) for UI; budgets unchanged ([R2](research.md#r2-typefaces-noto-kufi-arabic-variable--ibm-plex-sans-arabic-two-static-weights)).
- **Signature lattice** as one SVG mask tinted with each palette's accent ([R3](research.md#r3-the-lattice-is-an-accent-coloured-svg-mask-not-an-image-per-palette)).
- **Typeface choice retired** but the stored column and API field stay for installed apps; the
  school style column arrives only with Daftar ([R13](research.md#r13-retire-the-typeface-choice-without-breaking-stored-data-or-installed-apps), [R14](research.md#r14-the-schools-style-is-stored-only-when-a-second-style-is-offered)).
- **Homes** reuse existing reads plus three small aggregates; navigation gains sections; the
  register is restyled around its offline hooks; one table component everywhere ([R6–R12](research.md#r6-navigation-gains-sections-children-leave-the-nav)).
- **One new stored value**: `persons.form_of_address` for gendered titles, carried on the request
  actor and in the app context ([R11](research.md#r11-gendered-titles-from-a-persons-form-of-address), [R18](research.md#r18-how-the-signed-in-persons-form-of-address-reaches-every-page-and-the-app)).
- **Demo data** fills every home block at any hour ([R16](research.md#r16-demo-data-that-fills-every-home-at-any-hour)).
- **Android** mounts its bottom bar and routes to its already-built teacher and family screens,
  restyled from the same tokens ([R17](research.md#r17-android-reach-the-screens-that-already-exist-then-restyle)).

## Technical Context

**Language/Version**: Rust stable (edition 2024, `wasm32-unknown-unknown` for the Worker); Kotlin
(Jetpack Compose) for Android; CSS with logical properties and `--mb-*` tokens; Fluent (`.ftl`)
catalogs `ar`, `fr`, `en`.

**Primary Dependencies**: Existing workspace crates (`askama`, `axum`, `i18n`, `arabic`, `design`,
`db`, `domain`, `tokens`), htmx, Compose. New assets only: two OFL fonts. fontTools (`pyftsubset`)
as a developer tool for `tools/fonts/subset.sh`. No new Rust, npm or Gradle dependencies.

**Storage**: PostgreSQL 17. One migration (`0057`, `persons.form_of_address`); demo template
`D004` if the copy step needs a new rule. Daftar milestone: `0058` (`schools.style`).

**Testing**: `cargo test --workspace` (with `MANBITNA_REQUIRE_DB=1`), access suites
(`tests/access`, normal and `MANBITNA_TEST_DEMO=1`), `cargo run -p tokens -- check|verify|budget`,
`cargo run -p i18n-export -- --check`, `npx stylelint "static/css/**/*.css"`, Playwright
(`tests/e2e`, including `/design` visual baselines and the attendance offline spec), Android
`:app:testDemoDebugUnitTest`, `verifyPaparazziDebug`, `assembleDemo`.

**Target Platform**: Cloudflare Workers + devserver/Docker demo; browsers from 320 px to desktop,
light and dark; Android (Compose) phones.

**Project Type**: Server-rendered web application with a shared design-token generator and a
native Android client.

**Performance Goals**: Product CSS ≤ 25 KB gzip (today 18.9 KB); page JS ≤ 30 KB gzip; each web
font file ≤ 100 KB; Android font TTFs ≤ 700 KB total (444 KB planned); Worker CPU ≤ 5 ms target,
≤ 10 ms hard; ≤ 5 DB round trips on homes.

**Constraints**: Strict CSP (no inline styles, nonced scripts only); no hex outside `tokens.css`;
no hard-coded user-facing strings; offline register contract unchanged (`register.js`, form field
names, data hooks); installed Android apps keep working (API fields kept).

**Scale/Scope**: ~180 Askama templates, 19 component CSS sources, ~40 Compose components and
screens, 3 locales, 8 palettes × 2 styles × 2 modes.

## Constitution Check

*GATE: passed before Phase 0; re-checked after Phase 1 design.*

| Principle (Constitution v1.6.0) | Compliance |
|---|---|
| I. Arabic first, RTL | Every new string in `locales/*.ftl`; Kufi only for Arabic text and figures; bidi isolation rules in [ui-screens](contracts/ui-screens.md); gendered titles agree (FR-019). |
| II. One school, one tenant | New reads run inside the existing request transaction (`app.current_school_id()`); no cross-school query. |
| III. Access follows relationships | Every home count comes from a read already guarded for that role (R7); search composes existing guarded searches (R10); no new permission. |
| IV. History never rewritten | Registers, corrections and audit untouched; `form_of_address` edits go through the existing audited person update. |
| V. Money is a ledger | No money logic; tuition blocks hidden until 006 exists. |
| VI. Configured per school | Palettes and styles come only from the catalog (v1.6.0 wording); contrast checked for every palette × style × mode; second fixture school covered by `tokens check` and access tests. |
| VII. Phone-first, frugal | Budgets unchanged and enforced (CSS, JS, fonts, Android fonts); Kufi not loaded by Daftar; register reachable and faster on phones. |
| VIII. Pilot-first simplicity | No new dependencies; style column deferred until a second style is offered (R14); existing reads reused. |

New personal-data field (`form_of_address`) is justified by FR-019 (constitution: "no new
personal-data field without spec justification").

## Delivery and parallel work

| Milestone | Scope | Where | Starts after |
|---|---|---|---|
| **M0 Foundations** | Catalog styles + re-tuned السدر, fonts, generator (CSS/Kotlin/Rust), typeface retirement in Rust and settings, minimal Android compile fix, lattice asset, `/design` reference in Waha (light/dark, table, form, register row, header band) | this branch | plan + tasks |
| **M1 Web** | Data (`0057`, aggregates, search, demo seed), shell and nav sections, homes (US1, US3 web), register (US2 web), lists, forms, demo strip, gendered titles, all screens restyled (US4), palettes in settings (US5) | session "web", own worktree from M0 | M0 committed |
| **M2 Android** | `MbTheme(style…)`, components restyled, bottom bar mounted, teacher home + register, guardian home with child switcher, Paparazzi baselines (US6) | session "android", own worktree from M0 | M0 committed |
| **M3 Daftar** | `daftar` values, `0058` style column, settings picker, Daftar variants (US7) | later | M1 and M2 merged |
| **M4 Director home review** | FR-044 to FR-051 (clarification 2026-12-10): due-only register count, decision rows by urgency with a reachable calm state, one fact per place, 5-minute block refresh (an htmx `hx-trigger` on the home grid, `every 300s` plus `visibilitychange`, no new island), remind-oldest reusing 004's reminder route, then Android and iPhone | branch `director-home-ux`, web then apps | M1 merged |

M1 and M2 touch disjoint trees (`crates/`, `migrations/`, `tools/seed/`, `static/`, `locales/`,
`tests/` vs `android/`). The only shared generated file, `Tokens.kt`, is produced in M0 and not
edited by hand afterwards; if M1 changes a token, M2 picks it up on merge.

## Project Structure

### Documentation (this feature)

```text
specs/012-school-styles-redesign/
├── plan.md
├── research.md          # R1–R17
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── catalog-styles.md   # catalog JSON, generated token names, checks
│   └── ui-screens.md       # shell, blocks, rules, routes (web + Android)
├── checklists/
│   └── requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
design/
├── catalog.json, tokens.json      # styles, re-tuned palettes, typefaces
├── fonts/                         # Noto Kufi Arabic VF, IBM Plex Sans Arabic 400/600, OFL
└── mockups/012-redesign/          # approved references (A, B), brief, comparison page
tools/tokens/src/                  # schema, model, derive, gen_css, gen_kotlin, gen_rust, check, budget
tools/fonts/subset.sh
specs/009-design-system/contracts/tokens.schema.json   # extended
static/
├── css/tokens.css (generated), base.css, components/*.css, demo.css
├── fonts/                         # noto-kufi-arabic.woff2, plex-arabic-400/600.woff2
├── img/lattice.svg
└── sw/register.js                 # cache name bump
crates/
├── design/src/generated.rs        # Style enum
├── app/src/{layout,page,nav,homes,school,design*,ui_forms}.rs, web/**, api/**
├── app/templates/{layouts,components,homes,family,attendance,students,office,admin,demo,design}/
├── db/src/{registers,inbox,staff,persons,settings,context}.rs
└── domain/src/settings.rs
migrations/0057_person_form_of_address.sql
tools/seed/src/demo/{school,people,names,attendance,inbox,mod}.rs
locales/{ar,fr,en}.ftl
tests/{access,e2e,arch}/
android/app/src/main/java/com/manbitna/app/{ui/theme,ui/components,home,attendance,schedule,MainActivity.kt}
android/app/src/main/res/{font,drawable}/
```

**Structure Decision**: existing layout; no new crate, module tree or app module.

## Complexity Tracking

No constitution violations to justify.

## Amendment 2026-12-29: homes open on today's work (issue 168)

Same structure, no new table, crate or client. The office rows stay in one builder
(`homes::decision_rows`) for the page and the JSON; the pupils to contact join it, and reach the
installed phone apps as `absentToContact` because a new `Decision.id` would stop them decoding the
summary. `db::homes::office` reads the register state of each session of today and the pupils to
contact in its one statement, with the predicate of the menu count. The finance home reads
the figures, the last payments and today's receipts within the round-trip budget of FR-040. The selected child is a cookie of the
school host, checked against the linked children at each read, so a stale or forged value opens the
first child.
