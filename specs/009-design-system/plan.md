# Implementation Plan: Design System and Brand

**Branch**: `009-design-system` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/009-design-system/spec.md`

## Summary

One visual language for the server-rendered web pages and the native Android app.

- **One source of truth.** Two files in the repository hold everything: `design/tokens.json`
  (foundations) and `design/catalog.json` (eight palettes, two typefaces).
- **One generator.** A small Rust tool turns them into:
  - CSS custom properties for the web;
  - Kotlin constants for the Compose theme;
  - Rust constants for the server (catalog validation, emails).

  It also fails the build if any palette or neutral misses its contrast threshold.
- **Components.** Each component is defined once in a contract document and built twice:
  - as Askama partials with htmx conventions on the web;
  - as Compose functions on Android.

  Both are covered by visual regression and accessibility tests.
- **Reference.** A browsable reference page (`/design`) renders the real web components from the
  same tokens. A debug "Showcase" screen does the same on Android.

## Technical Context

**Language/Version**:
- Rust stable for the generator, the server constants and the web templates.
- CSS (no preprocessor, no JavaScript build step).
- Kotlin 2.x with Jetpack Compose for Android.

**Primary Dependencies**:
- Askama and htmx 2 (from feature 001).
- Lucide icons (ISC licence), a subset copied into the repository.
- Readex Pro and Rubik (SIL OFL 1.1).
- Dev only:
  - `fonttools` for font subsetting;
  - `resvg` for PNG exports;
  - Playwright + axe-core for web tests;
  - Paparazzi for Compose screenshot tests.

**Storage**:
- Tokens and catalog are versioned files in the repository.
- A school's choice lives in `schools.palette_id` and `schools.typeface` (feature 001).
- A person's appearance choice lives in `accounts.appearance` (added here).

**Testing**:
- Generator unit tests (contrast maths, derivation).
- Web: Playwright visual snapshots of `/design` (every component × 2 typefaces × light/dark ×
  3 palettes) and axe-core with no violations.
- Android: Paparazzi snapshots of the Showcase screen in the same matrix, plus Compose
  accessibility checks.
- Manual: TalkBack in Arabic, 200% text size, black-and-white printing.

**Target Platform**:
- Browsers from feature 001.
- Android 8.0+ (API 26, needed for variable fonts in Compose).

**Project Type**: Design-system layer shared by a web service with server-rendered pages and a
native Android app.

**Performance Goals**:
- Web: CSS for tokens and components ≤ 35 KB gzip (raised from 25 KB, then 30 KB; the reasons are in `tools/tokens/src/budget.rs`). Each typeface ≤ 100 KB as a variable woff2
  subset, and a page loads only its school's typeface.
- Icons as one inline SVG sprite ≤ 15 KB gzip.
- No added JavaScript beyond the 30 KB budget (htmx plus small islands).
- Android: both typefaces add ≤ 700 KB to the app; Showcase code ships in debug builds only.

**Constraints**:
- Arabic RTL first.
- Fully flat: no shadows, no gradients. 6 px control corners, 1 px lines.
- 44 px (web) / 48 dp (Android) targets.
- WCAG 2.2 AA contrast in light and dark.
- Fonts and icons self-hosted, with no third-party CDN.
- Free tooling only.

**Scale/Scope**:
- 8 palettes, 2 typefaces, ~70 foundation values.
- 41 components (see [contracts/components.md](contracts/components.md)).
- ~60 icons, 16 brand asset entries (see [contracts/brand-assets.md](contracts/brand-assets.md)).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / section | How this plan complies | Status |
|---|---|---|
| I. Arabic first, RTL | Components are designed RTL first with logical properties and mirrored directional icons. Line heights suit vowel marks. LTR fields for emails, phones and IDs. Arabic labels for screen readers. Arabic review in done criteria. | ✅ |
| II. One school, one tenant | The catalog is platform-level and read-only to schools. A school's choice is a column on its own row (RLS from 001). A page renders one school's palette only. | ✅ |
| III. Access follows relationships | Palette and typeface changes require the settings permission from 001. | ✅ |
| IV. History preserved | Branding changes are audited (001). A retired palette stays valid for the schools already using it and ids are never deleted, so nothing is silently remapped. | ✅ |
| V. Money ledger | Receipts follow FR-029 formatting only; no ledger change. | ✅ n/a |
| VI. Configured per school, curated catalog | Palettes and typefaces come only from `design/catalog.json`, checked in CI. Both fixture schools use different entries. | ✅ |
| VII. Phone-first | One-handed attendance control. 48 dp targets. Tested at 200% text. | ✅ |
| VIII. Pilot-first simplicity | A ~400-line generator replaces three hand-maintained copies. No component framework on the web. See Complexity Tracking. | ✅ |
| Data protection | No personal data in tokens or the reference. The reference uses fictional samples. | ✅ |
| Technology constraints | No JS build step (the generator outputs plain CSS). Fonts and icons self-hosted. Free tools. JS budget untouched. Android parity: every component has a Compose counterpart. | ✅ |
| Free-tier request limits | Tokens, fonts and icons are static files served by Workers Static Assets, so they cost no Worker CPU. `/design` exists only on the devserver and staging; production never serves it. | ✅ |
| Infrastructure as code (v1.5.0) | 009 adds no cloud resource. `/design` runs on the staging Worker that 001's OpenTofu code creates; the CI workflow is a file in the repository. | ✅ |
| Spec-driven workflow | Contracts precede implementation. Tests for RTL, contrast and accessibility are required. | ✅ |

**Gate result**: PASS (re-checked against constitution v1.5.1 on 2026-11-30).

**Post-design re-check**: PASS. `data-model.md` keeps the school's choice in the 001 tables and
adds only `accounts.appearance`. The contracts define one component inventory for both clients,
with every derived palette value proven by the generator's checks (research R2).

## Project Structure

### Documentation (this feature)

```text
specs/009-design-system/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── tokens.schema.json   # Shape of design/tokens.json and design/catalog.json
│   ├── components.md        # The component contract: anatomy, variants, states, RTL, a11y, per-client API
│   └── brand-assets.md      # Logo, icon and favicon inventory and usage rules
└── tasks.md                 # /speckit-tasks
```

### Source Code (repository root)

```text
design/
├── tokens.json               # Foundations (source of truth)
├── catalog.json              # Palettes + typefaces (source of truth)
└── icons/                    # Selected Lucide SVGs + LICENSE (ISC)
tools/
├── tokens/                   # Rust CLI: `check` (contrast), `build` (generate), `verify` (CI: outputs up to date)
├── brand/                    # Rust CLI (resvg): exports brand/export/* and the web app manifest icons
└── fonts/subset.sh           # fonttools subsetting into static/fonts and res/font
crates/
├── design/                   # Generated Rust: catalog constants, palette lookup, typeface enum
└── app/templates/
    ├── components/           # Askama macros, one file per component group
    └── design/               # /design reference pages (dev and staging)
static/
├── css/tokens.css            # Generated: :root foundations, [data-palette], [data-typeface], dark mode
├── css/base.css              # Reset, typography, layout primitives (cascade layers)
├── css/components.css        # Component styles
├── fonts/                    # readex-pro.woff2, rubik.woff2 (subsets) + OFL.txt
├── js/                       # Small islands: date-picker.js, toast.js
├── icons.svg                 # Generated sprite
└── manifest.webmanifest      # Installable web app (Arabic name, RTL, icons from brand/export)
android/app/src/
├── main/java/com/manbitna/app/ui/
│   ├── theme/Tokens.kt       # Generated
│   ├── theme/MbTheme.kt      # Palette, typeface, dark mode, RTL CompositionLocals
│   └── components/           # Mb* composables, one file per component group
├── main/res/font/            # readex_pro.ttf, rubik.ttf (variable)
├── main/res/drawable/        # ic_*.xml (generated from design/icons), launcher icon
└── debug/java/com/manbitna/app/showcase/   # Showcase screen (debug builds only)
brand/
├── source/                   # mark.svg (master geometry), lockup sources
└── export/                   # Generated PNG/SVG/ICO/adaptive-icon files (see contracts/brand-assets.md)
tests/e2e/design/             # Playwright visual + axe suites for /design
```

**Structure Decision**:
- **Sources:** `design/` holds the only sources of design values.
- **Generated, not edited:** everything under `static/css/tokens.css`, `crates/design`,
  `Tokens.kt`, `res/drawable/ic_*` and `brand/export` is produced by `tools/tokens` and
  `tools/brand`. CI fails if a generated file differs from a fresh build.
- **Components:** they live with each client, but both implement the same
  [contracts/components.md](contracts/components.md).

## Complexity Tracking

| Choice | Why needed | Simpler alternative rejected because |
|---|---|---|
| A custom token generator (`tools/tokens`) | One source must feed CSS, Kotlin and Rust, and must derive dark variants and check contrast. | Style Dictionary needs a Node build step and plugins for the checks. Hand-copying values across three languages drifts. |
| Two component implementations | Founder decision: web pages plus native Android (constitution v1.2.0/v1.3.0). | A single cross-platform UI was rejected by the founder. Mitigation: one contract, shared tokens, and mirrored visual tests. |
| Paparazzi screenshot tests | Visual parity on Android without running an emulator in CI (free-tier CI minutes). | Emulator-based tests are slow and costly in CI. |

### Scroll indicators (FR-034)

Hide web scrollbars in shared CSS, including the walkthrough; hide SwiftUI scroll indicators on
scrollable surfaces. Compose scroll containers do not display scrollbars by default. Preserve
scroll behavior and verify overflowing content remains reachable on web and native clients.

### Dates, ranges, pickers and rows (FR-036 to FR-041)

- **Web formatter**: `SchoolFormat` (`crates/app/src/render.rs`) stays the only one. `date` is the record date,
  `session_day` and `datetime` are the two new forms, `time_range` is the isolated range (`schedule::span`
  calls it). `new` knows the school's day and drops the current year; `of` (notices, emails) and
  `console` do not, so stored notices keep the year; emails keep 050's wording, which the message date completes. Sorting reads a date without a year as the current year.
- **Notices**: the facts queries already carry month names, calendar and zone where 050 needed them; the
  others gain the same three columns. No migration.
- **API**: contracts keep ISO dates and `HH:MM`. Only display strings (`second`, `sessionLabel`) change.
- **Apps**: the same three forms and the same range in `SchoolDates.kt` and `SchoolDates.swift`; one date
  picker with a month and year choice, one time picker, one button row.
- **Lists**: the data view draws a table's declared percentages as they are when all its columns fit beside the
  checkbox and actions columns, and scales them down when they do not (`DataView::fitted`), so a set of
  columns a person chose (056) fits too. Cells clamp at two lines inside the 56 px row. Amends 046 FR-005 and 056 FR-009.
