# Research: Design System and Brand

**Feature**: 009-design-system | **Date**: 2026-11-30 | **Plan**: [plan.md](plan.md)

Each item uses the format **Decision / Rationale / Alternatives considered**. No open questions
remain. Manbitna's own default typeface is a founder decision deferred by the spec (FR-011); the
plan uses Readex Pro until then.

---

## R1. One source for design values

**Decision**:
- `design/tokens.json` holds the foundations and `design/catalog.json` holds the palettes and
  typefaces. Both follow [contracts/tokens.schema.json](contracts/tokens.schema.json).
- A Rust CLI, `tools/tokens`, does three things:
  - **`check`** validates the schema and every contrast rule (R2);
  - **`build`** writes `static/css/tokens.css`, `crates/design/src/generated.rs`,
    `android/.../theme/Tokens.kt` and the icon outputs (R4);
  - **`verify`** runs in CI and fails if any generated file differs from a fresh build.

**Rationale**: three languages consume the same values, and generated files stay identical by
construction. The checks live where the values are produced.

**Alternatives considered**:
- **Style Dictionary**: capable, but adds a Node build step and custom plugins for the contrast
  rules.
- **Hand-maintained copies**: drift is certain.
- **Figma as the source**: no paid tools, and design lives in the repository under Spec Kit.

## R2. Colour derivation and checks

**Decision**:
- **The gate is WCAG 2.2 contrast:**
  - main colour with white text ≥ 4.5:1;
  - second-colour mark shade ≥ 3:1 on the page;
  - control boundaries and icons ≥ 3:1;
  - text ≥ 4.5:1;
  - each rule is checked in light (page `#FFFFFF`) and dark (page `#0E1012`).
- **Derivation happens in OKLCH**, keeping hue and chroma and shifting lightness only.
  - The **second-colour mark shade** is darkened until ≥ 3:1 on white.
  - The **dark-mode main colour** is lightened until it stands out from the dark page (≥ 3:1)
    while still holding white text (≥ 4.5:1). Every launch palette lands at about 6.3:1 with
    white text and 3.0:1 against the page.
  - The **dark-mode second colour** is used as is when ≥ 3:1 on the dark page. All eight pass.
- **Derived values are written into `catalog.json`** by `tools/tokens derive` and reviewed like
  any other change. They are not recomputed silently at build time.

**Computed launch catalog** (verified by script on 2026-11-30):

| Palette | Main | Second | Mark shade (light) | Main (dark) | White on main | Dark main vs page |
|---|---|---|---|---|---|---|
| sidr · السدر | #1D5C4A | #C9A227 | #B38E14 | #2D6A57 | 7.83 | 3.01 |
| nour · النور | #2F3E9E | #E8765C | #E37158 | #4457BA | 9.12 | 3.01 |
| zaytoun · الزيتون | #4D5B23 | #E3A82B | #BE8A16 | #57652D | 7.40 | 3.00 |
| rumman · الرمّان | #8A1F3D | #E7A977 | #C18554 | #A53953 | 8.96 | 3.00 |
| bahr · البحر | #0E6474 | #E6C27A | #B18E46 | #166979 | 6.79 | 3.02 |
| layl · الليل | #1E2A44 | #6BA6D9 | #5D98CA | #51607D | 14.29 | 3.01 |
| teen · الطين | #8C3B23 | #A8C47A | #829C54 | #9A4830 | 7.60 | 3.04 |
| khuzama · الخزامى | #4B2F7A | #C9A0DC | #AC84BF | #6C519F | 10.57 | 3.01 |

Every mark shade is ≥ 3.07:1 on white; every second colour is ≥ 6.5:1 on the dark page.

**Rationale**: WCAG 2.2 is the standard schools and app stores recognise. OKLCH lightness shifts
keep each palette's character, where mixing with black or white turns it muddy.

**Alternatives considered**:
- **APCA**: tracked for the future, but not yet a standard, so it is not the gate.
- **HSL lightness**: perceptually uneven.
- **Manual dark palettes**: error-prone across eight palettes.

## R3. Typefaces

**Decision**:
- **Web.**
  - Self-hosted variable woff2: Readex Pro (weights 160–700) and Rubik (300–900).
  - Each is subset with fonttools to Arabic, Arabic Presentation Forms, Basic Latin, Latin-1
    (French accents), Arabic-Indic digits and common punctuation.
  - `font-display: swap`. Only the school's typeface is referenced on its pages, so only one
    downloads.
  - Budget ≤ 100 KB each.
- **Android.** Both variable TTFs are bundled in `res/font`. `MbTheme` builds a `FontFamily` with
  `FontVariation.weight` for 400, 500, 600 and 700. API 26+ is required, which matches
  `minSdk 26`.
- **Fallback.** System Arabic sans (Noto Sans Arabic on Android), then `system-ui`, for any
  missing glyph.
- **Layout rule.** Screens are laid out for Rubik's wider letters (spec, brand page). Visual tests
  run in both typefaces.

**Rationale**: no dependency on Google Fonts or Play Services at runtime, which also covers
Huawei devices without Google services. Variable fonts give every weight in one file.

**Alternatives considered**:
- **Google Fonts CDN**: a third-party request, and slower in Algeria.
- **Android downloadable fonts**: need Google Play Services.
- **Static weights**: more files and larger downloads.

## R4. Icons

**Decision**:
- **Set**: Lucide (ISC licence), 24 px grid, stroke 1.75, round caps.
- **Selection**: about 60 icons, copied into `design/icons/` with the licence. Adding an icon is a
  reviewed change.
- **Web output**: `tools/tokens build` writes one SVG sprite (`static/icons.svg`, used via
  `<svg><use href>`).
- **Android output**: VectorDrawables (`res/drawable/ic_*.xml`).
- **RTL**: each icon is flagged `mirror: true|false` in `tokens.json`.
  - Mirrored: back, forward, send, reply, list-indent and similar.
  - Not mirrored: clock, check, calendar, media and similar.
  - Mirroring uses `transform: scaleX(-1)` under `[dir=rtl]` on the web and `autoMirrored` on
    Android.

**Rationale**: a quiet line style that matches the flat system, with a permissive licence and
easy to subset.

**Alternatives considered**:
- **Material Symbols**: recognisably Google, and heavier.
- **Tabler**: similar, but stroke style less consistent at 16 px.
- **Drawing our own**: not a pilot priority.

## R5. Web components

**Decision**:
- **Markup.** Askama macros, one file per group (`actions.html`, `inputs.html`, …). Pages call
  macros with typed arguments. Every macro outputs semantic HTML first (`<button>`, `<input>`,
  `<dialog>`, `<table>`) and works without JavaScript.
- **CSS cascade layers:**

  | Layer | Contents |
  |---|---|
  | `reset` | Browser reset |
  | `tokens` (generated) | Foundation values, palettes, typefaces, dark mode |
  | `base` | Typography and layout primitives |
  | `components` | Component styles |
  | `utilities` | Small helpers |

- **Logical properties only** (`margin-inline-start`, `inset-inline-end`). Physical properties
  are linted out.
- **Theming through root attributes:** `<html lang dir data-palette data-typeface data-theme>`.
  `data-theme` is absent for "follow device" (`prefers-color-scheme`), `light` or `dark`.
- **Interactivity** follows htmx conventions:
  - `hx-indicator` drives the loading state;
  - `hx-disabled-elt` prevents double submits;
  - validation errors come back as fragments that replace the field group;
  - toasts arrive through the `HX-Trigger` header.
- **Small islands, no framework:** native `<dialog>` for dialogs and sheets, the attendance
  offline queue (feature 004), and the code input's paste and auto-advance behaviour.

**Rationale**: fits the 30 KB JS budget and "no JavaScript build step"; semantic HTML gives
accessibility for free.

**Alternatives considered**:
- **Web Components**: need more JavaScript, with little benefit for server-rendered pages.
- **A CSS framework**: utility class soup, and RTL handled as an afterthought.

## R6. Android components

**Decision**:
- **Theme.** `MbTheme(palette, typeface, appearance)` provides `LocalMbColors`, `LocalMbType` and
  `LocalMbSpacing`.
  - `LayoutDirection.Rtl` comes from the locale (Arabic default).
  - Text sizes are in `sp`, so system font scaling applies.
- **Components.** `Mb*` functions on Compose Foundation. Material 3 is used only where it saves
  real work without imposing its look (modal bottom sheet scaffolding, text input behaviour),
  restyled with our tokens.
- **Pressed state.** Ripple is replaced by our pressed colours.
- **Touch targets.** Minimum 48 dp via `minimumInteractiveComponentSize`.
- **Date picker.** Custom: Material's picker can't show Hijri dates, school weekends or Maghreb
  month names.
- **Showcase.** A debug-only screen renders every component in every state. Paparazzi
  photographs it in the test matrix.

**Rationale**: a native feel with our flat look. Material's elevation and shapes conflict with
the spec (no shadows), so we keep only its behaviour where useful.

**Alternatives considered**:
- **Full Material 3 theming**: fighting tonal surfaces and elevation everywhere.
- **Views/XML**: legacy.

## R7. Dark mode and the person's choice

**Decision**:
- **The choice.** `accounts.appearance` (`system` | `light` | `dark`), default `system`,
  editable on the account page and in the app (FR-019).
  - Web: `data-theme` is set from it, and absent for `system`.
  - Android: it overrides `isSystemInDarkTheme()`.
- **What changes in dark mode.** Palettes switch to their dark values (R2). Neutrals and status
  colours switch to the dark set (data model).
- **Printing.** Always light (`@media print` resets to light tokens).

**Rationale**: the spec requires following the device unless the person chooses otherwise.
Printing in dark mode wastes toner and is hard to read.

**Alternatives considered**:
- **Device-only**: no override for someone who wants light at night on a shared phone.
- **A per-school default**: appearance is personal, not branding.

## R8. Testing the system

**Decision**:
- **Web:** Playwright visits `/design` with every combination of:
  - typeface: `readex_pro` or `rubik`;
  - theme: light or dark;
  - palette: `sidr`, `layl` (darkest) or `khuzama` (lightest second colour).

  Each combination gets a screenshot per component group plus an axe-core run with zero
  violations allowed. A separate check fails the build if CSS exceeds 25 KB gzip, a font
  exceeds 100 KB, or a page's JS exceeds 30 KB.
- **Android:** Paparazzi snapshots of the Showcase in the same matrix, plus Compose
  semantics tests that every interactive node has an Arabic content description and a 48 dp
  target. Text scaling is tested at 2.0 for the teacher home and the register.
- **Generator:** unit tests for the contrast maths, OKLCH round-trips and schema errors.
- **Manual, per release:**
  - TalkBack in Arabic on the register and a notice;
  - a black-and-white print of a receipt;
  - an Arabic-speaking staff review of new components (SC-006).

- **Where screenshots are compared.** Baselines are made and compared only inside the official
  Playwright container (`mcr.microsoft.com/playwright`, same version as `@playwright/test`): CI
  compares, and the manual `visual-baselines` workflow regenerates them. Other machines render
  system fonts differently, so local runs skip pixel comparisons (`VISUAL` unset) but still run
  every behaviour assertion.
- **App pages are not pixel-tested.** Pages with live data (dates, generated numbers, names
  entered by a test) change from run to run, so their specs assert structure, text and behaviour;
  pixel baselines exist only for the static `/design` reference.

**Rationale**: covers SC-002, SC-004, SC-005 and SC-006 automatically where possible. Three
palettes (typical, darkest, lightest second colour) catch the extremes without testing all 8 ×
2 × 2 on every run. The nightly job runs all eight.

**Alternatives considered**:
- **Emulator-based screenshots**: slow and costly in CI.
- **Manual-only review**: misses regressions.

## R9. The browsable reference

**Decision**:
- **Web.** `/design` on the devserver and on staging (not in production) renders every
  foundation and component from the real Askama macros, with switches for palette, typeface and
  theme. Because it uses the shipping components, it can't drift (FR-033).
- **Android.** The debug Showcase covers the Compose components; its Paparazzi images are linked
  from `/design` for side-by-side comparison.
- **Sharing.** A snapshot of `/design` can be published as a private page for the founder's
  review.

**Rationale**: one reference that is always current, built from the same code it documents.

**Alternatives considered**:
- **Storybook**: a JS toolchain for a server-rendered project.
- **A separate hand-written style guide**: drifts.

## R10. Brand assets

**Decision**:
- **Master file.** `brand/source/mark.svg` holds the icon geometry, unchanged from the original
  kit.
- **Exports.** `tools/brand` (a script using `resvg`) writes:
  - SVG and PNG icons in ink, white and each palette;
  - the Android adaptive launcher icon (foreground plus a solid background layer);
  - Play Store icon (512 px) and feature graphic (1024×500);
  - favicons (SVG, 32 px PNG, ICO with 16/32/48);
  - the two lockups.
- **Wordmark.** `مَنبِتنا` and `Manbitna` are converted to outlines (paths) only after the FR-011
  typeface decision. Until then, working lockups use live Readex Pro text and are marked "draft".
- **Old kit.** `brand/` files from the previous identity move to `brand/archive/` when the new
  exports land.

**Rationale**: every asset is reproducible from one master and stays consistent with the tokens.

**Alternatives considered**: hand-exported files from a design tool, which are not
reproducible.

## R11. Printable documents

**Decision**:
- **Print stylesheet.**
  - `@page` sizes A4 and A5, with 15 mm margins.
  - Light tokens forced.
  - School identity at the top right.
  - Tabular digits.
  - Navigation and interactive controls hidden.
  - Amounts and references in LTR isolates.
- **Greyscale legibility.**
  - No information carried by colour.
  - Lines at least 0.5 pt.
  - Text at least 9 pt.

**Rationale**: receipts are printed from the browser (constitution v1.2.0), so legibility
depends on CSS alone.

**Alternatives considered**: server-side PDF, which is out of scope for the pilot.
