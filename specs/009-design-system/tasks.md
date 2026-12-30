---

description: "Tasks for 009-design-system"
---

# Tasks: Design System and Brand

**Input**: Design documents from `/specs/009-design-system/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/tokens.schema.json](contracts/tokens.schema.json),
  [contracts/components.md](contracts/components.md),
  [contracts/brand-assets.md](contracts/brand-assets.md)

**Tests**: Required. The plan (research R8) and the constitution's Development Workflow mandate
contrast, visual-regression, accessibility and RTL tests. Each story lists its tests first; they
must fail before the implementation makes them pass.

**Shared with 001**: Phase 1 creates the Rust workspace, the `app`/`devserver` crates and the
Android project. Feature 001's tasks build on them.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US6 from [spec.md](spec.md).

## Path Conventions

Repository root, as in [plan.md](plan.md) → Project Structure:
`design/`, `tools/`, `crates/`, `static/`, `android/`, `brand/`, `tests/e2e/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Workspace, sources of truth and client skeletons.

- [x] T001 Create the Cargo workspace in `Cargo.toml` with members `crates/design`, `crates/app`, `crates/devserver`, `tools/tokens`, `tools/brand`; set edition, `[profile.release]` (opt-level "z", lto, strip) and the `wasm32-unknown-unknown` notes from 001 research R1
- [x] T002 [P] Create `design/catalog.json` with the eight launch palettes from research R2 (fields per data-model.md `Palette.id`, `Palette.name_ar`, `Palette.name_en`, `Palette.status`, `Palette.light.main`, `Palette.light.second`, `Palette.light.second_ui`, `Palette.dark.main`, `Palette.dark.second`, `Palette.dark.second_ui`), the two typefaces (data-model.md `Typeface.id`, `Typeface.family`, `Typeface.weights`, `Typeface.web_file`, `Typeface.android_file`) and `default_typeface: "readex_pro"` (spec FR-011)
- [x] T003 [P] Create `design/tokens.json` with every foundation value from data-model.md (Neutral colours, Status colours, Type scale, Spacing/size/shape, Motion, Layout tables), conforming to `contracts/tokens.schema.json`
- [x] T004 [P] Copy the selected Lucide icons (about 60; research R4) into `design/icons/*.svg` with `design/icons/LICENSE` (ISC). List each in `design/tokens.json` `icons[]` with its `mirror` flag
- [x] T005 [P] Add the Readex Pro and Rubik variable font sources with `design/fonts/OFL.txt` under `design/fonts/` (research R3)
- [x] T006 [P] Create the Android project in `android/`: Gradle with Kotlin 2.x, Compose, `minSdk 26`, latest `targetSdk`, package `com.manbitna.app`, `supportsRtl="true"`, Arabic default locale via the per-app language config (001 research R11)
- [x] T007 Create `crates/app` (axum `Router`, Askama setup, `templates/` folder, static file serving hook) and `crates/devserver` (tokio binary serving the router and `static/` on `localhost:8787`)
- [x] T008 [P] Create the main CI workflow `.github/workflows/ci.yml` (001 T016 extends it): `cargo test --workspace`, `tokens check --previous` against the catalog of the commit before the push (`github.event.before`), `tokens verify`, the Playwright design suite, `./gradlew :app:verifyPaparazziDebug`, the budget report

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: The token generator, generated outputs, base styles, theme, and the first visible
deliverable: the `/design` reference with foundations.

**⚠️ CRITICAL**: No user-story work starts before this phase is complete.

### Tests for the foundation

- [x] T009 [P] Write unit tests for WCAG contrast, OKLCH round-trips and lightness-shift derivation in `tools/tokens/tests/colour.rs`. They must reproduce the research R2 table values (e.g. sidr dark main #2D6A57, 6.34:1 with white, 3.01:1 on #0E1012)
- [x] T010 [P] Write schema tests in `tools/tokens/tests/schema.rs`: valid catalog accepted; malformed hex, unknown typeface id and missing `second_ui` rejected (contracts/tokens.schema.json)
- [x] T011 [P] Write check-rule tests in `tools/tokens/tests/check.rs`: a fixture palette with white-on-main < 4.5:1 fails (data-model.md `Palette.light.main`, `Palette.dark.main`); `second_ui` < 3:1 fails (data-model.md `Palette.light.second_ui`); a catalog that drops an id present in the previous catalog fails, while a `retired` entry keeping its values passes (data-model.md `Palette.id`, `Palette.status`)

### Generator

- [x] T012 Implement colour maths (sRGB↔OKLCH, WCAG contrast, lightness shift with gamut clamp) in `tools/tokens/src/colour.rs`
- [x] T013 Implement schema loading and validation of `design/tokens.json` and `design/catalog.json` against `contracts/tokens.schema.json` in `tools/tokens/src/schema.rs`
- [x] T014 Implement `tokens derive` (writes derived `second_ui` and dark values into `design/catalog.json`, and computes `main_pressed`, `main_tint`, `main_text` per data-model.md Palette derived values) in `tools/tokens/src/derive.rs`
- [x] T015 Implement `tokens check`: every palette rule in both modes (data-model.md `Palette.light.*`, `Palette.dark.*`), the neutral and status contrast figures from data-model.md, typeface coverage against a sample string set (data-model.md `Typeface.coverage`), and catalog stability: with `--previous <file>`, every id of the previous catalog is still present, and retired entries keep their colour values (data-model.md `Palette.id`, `Palette.status`); in `tools/tokens/src/check.rs`
- [x] T016 [P] Implement the CSS generator in `tools/tokens/src/gen_css.rs`, writing `static/css/tokens.css`:
  - `@layer tokens`;
  - `:root` foundations;
  - `[data-palette="<id>"]` blocks;
  - `[data-typeface="<id>"]` font stacks;
  - dark values under `@media (prefers-color-scheme: dark)` guarded by `:root:not([data-theme="light"])` and again under `[data-theme="dark"]`;
  - light values forced in `@media print`.
- [x] T017 [P] Implement the Kotlin generator in `tools/tokens/src/gen_kotlin.rs`, writing `android/app/src/main/java/com/manbitna/app/ui/theme/Tokens.kt`: palettes, neutrals, status colours, type scale in sp, spacing in dp, motion
- [x] T018 [P] Implement the Rust generator in `tools/tokens/src/gen_rust.rs`, writing `crates/design/src/generated.rs`: `Palette` and `Typeface` enums with `from_id`, colour constants, `is_offered()` (used by 001 settings validation for `schools.palette_id` and `schools.typeface`)
- [x] T019 [P] Implement icon outputs in `tools/tokens/src/gen_icons.rs`: SVG sprite `static/icons.svg` (symbols with `data-mirror`) and `android/app/src/main/res/drawable/ic_<name>.xml` VectorDrawables with `autoMirrored` per `icons[].mirror`
- [x] T020 Implement the CLI (`check`, `derive`, `build`, `verify`) in `tools/tokens/src/main.rs`; `verify` fails when any generated file differs from a fresh build
- [x] T021 [P] Create the font subsetting script `tools/fonts/subset.sh` (fonttools; Arabic, Arabic Presentation Forms, Basic Latin, Latin-1, digits, punctuation), producing `static/fonts/readex-pro.woff2`, `static/fonts/rubik.woff2` and `android/app/src/main/res/font/readex_pro.ttf`, `rubik.ttf` within the plan's budgets (research R3)
- [x] T022 Run `tokens derive` then `tokens build`; commit the generated `static/css/tokens.css`, `crates/design/src/generated.rs`, `Tokens.kt`, `static/icons.svg` and drawables

### Base layers

- [x] T023 [P] Write `static/css/base.css`: layers `reset`, `base`, `components`, `utilities`; type scale classes from data-model.md Type scale; logical properties only; focus ring; reduced-motion rule; tabular-figure utility
- [x] T024 [P] Add a stylelint config forbidding physical properties (`margin-left`, `left`, `text-align: left` …) and colour literals outside `tokens.css` in `.stylelintrc.json`
- [x] T025 Create the base Askama layout `crates/app/templates/layouts/base.html`: `<html lang dir data-palette data-typeface data-theme>` taken from layout variables (001 T057 fills them from the school row and the account), `@font-face` for both typefaces with `font-display: swap`, the CSS links, `<link rel="manifest" href="/manifest.webmanifest">`, the sprite inlined once, and a `speculationrules` script with nonce
- [x] T026 Create `MbTheme` in `android/app/src/main/java/com/manbitna/app/ui/theme/MbTheme.kt`: palette, typeface (`FontFamily` with `FontVariation.weight` 400–700), appearance, `LocalMbColors`, `LocalMbType`, `LocalMbSpacing`; RTL from locale; reduced motion from system settings

### First deliverable: `/design` foundations

- [x] T027 Add the `/design` routes (devserver and staging only, never production) in `crates/app/src/design.rs`, with query switches `palette`, `typeface`, `theme`
- [x] T028 Create the foundation pages in `crates/app/templates/design/`: `colours.html` (neutrals, status, all eight palettes with contrast figures from `crates/design`), `type.html` (scale in both typefaces, Arabic sample text, both digit systems), `space.html` (spacing, radius, lines, motion), `icons.html` (all icons, mirrored ones flagged)
- [x] T029 Create the debug Showcase activity skeleton with foundation screens in `android/app/src/debug/java/com/manbitna/app/showcase/ShowcaseActivity.kt`
- [x] T030 Render the `/design` foundation pages to `design/reference-snapshot/index.html` and publish that file as a private page for founder review (research R9)

**Checkpoint**: `tokens check` passes, generated files are committed and verified, and `/design`
shows the foundations in both typefaces, light and dark, with any palette.

---

## Phase 3: User Story 1 - Each school looks like itself (Priority: P1) 🎯 MVP

**Goal**: A school's palette and typeface drive every screen and the icon, on web and Android.

**Independent Test**: quickstart D2, D3, D4. Two fixture schools with different palettes and
typefaces show only their own look; outside a school everything is ink.

### Tests for User Story 1 ⚠️

- [x] T031 [P] [US1] Playwright test `tests/e2e/design/school-look.spec.ts`: `/design?palette=sidr&typeface=readex_pro` versus `nour`/`rubik`, checking the computed colours of the primary button, selected tab, unread dot and mark, and the font family; the same page with no palette is all ink (D3, D4)
- [x] T032 [P] [US1] Paparazzi test `android/app/src/test/java/com/manbitna/app/showcase/SchoolLookTest.kt` rendering the header, a button and the mark for sidr/readex_pro and nour/rubik (D3)

### Implementation for User Story 1

- [x] T033 [P] [US1] Web mark (#27: `manbitna`, `school`, `logo`, `lockup_ar`, `lockup_lat`; one colour below 24 px) in `crates/app/templates/components/brand.html` with styles in `static/css/components/brand.css`
- [x] T034 [P] [US1] Android `MbMark` (#27) in `android/app/src/main/java/com/manbitna/app/ui/components/Brand.kt`
- [x] T035 [P] [US1] Web button (#1) with all variants and states in `crates/app/templates/components/actions.html` and `static/css/components/actions.css`
- [x] T036 [P] [US1] Android `MbButton` (#1) in `android/app/src/main/java/com/manbitna/app/ui/components/Actions.kt`
- [x] T037 [US1] Web school header (#16) and tabs (#18) in `crates/app/templates/components/navigation.html` with `static/css/components/navigation.css`
- [x] T038 [US1] Android `MbSchoolHeader` (#16) and `MbTabs` (#18) in `android/app/src/main/java/com/manbitna/app/ui/components/Navigation.kt`
- [x] T039 [P] [US1] Web and Android count badge (#25) in `crates/app/templates/components/content.html` and `android/.../ui/components/Content.kt`
- [x] T040 [US1] Branding picker (#15), web in `crates/app/templates/components/branding.html` and Android `MbBrandingPicker` in `android/.../ui/components/Branding.kt`. It offers only palettes with data-model.md `Palette.status` = `offered` (plus the school's current one) and both typefaces (data-model.md `Typeface.id`), with a live preview
- [x] T041 [US1] Add the `school-look` section to `/design` (`crates/app/templates/design/school.html`) and the Showcase, driven by the `palette`/`typeface` query switches and leaving both unset for the "outside a school" view. Reading them from the school row (data-model.md `schools.palette_id`, `schools.typeface`) belongs to 001 T057

**Checkpoint**: US1 is demonstrable on `/design` and in the Showcase.

---

## Phase 4: User Story 2 - The same controls behave the same everywhere (Priority: P1)

**Goal**: The full component inventory of [contracts/components.md](contracts/components.md) on
both clients.

**Independent Test**: quickstart D5, D6, D12. Side-by-side parity for every component; visual
suites green; RTL details correct.

### Tests for User Story 2 ⚠️

- [x] T042 [P] [US2] Playwright visual suite `tests/e2e/design/components-*.spec.ts`: every component group page × {readex_pro, rubik} × {light, dark} × {sidr, layl, khuzama}, plus mirroring of back/send icons, LTR email inside Arabic, and an Arabic-Indic code typed into #6 (D6, D12)
- [x] T043 [P] [US2] Paparazzi suite `android/app/src/test/java/com/manbitna/app/showcase/ComponentsTest.kt` with the same matrix (D6)
- [x] T044 [P] [US2] Parity checklist generator `tools/tokens/src/parity.rs`, which lists every component id in `contracts/components.md` and fails when a web macro or an Android composable is missing (D5)

### Implementation for User Story 2 (web)

- [x] T045 [P] [US2] Web icon button (#2) and link (#3) in `crates/app/templates/components/actions.html`
- [x] T046 [P] [US2] Web inputs #4 text field (incl. `ltr`, `number`, `amount`), #5 text area, #6 one-time code, #7 search, #8 select, #40 field message, in `crates/app/templates/components/inputs.html` and `static/css/components/inputs.css`
- [x] T047 [P] [US2] Web choice inputs #10 checkbox, #11 radio group, #12 switch, #13 segmented control, in `crates/app/templates/components/choices.html` and `static/css/components/choices.css`
- [x] T048 [P] [US2] Web date picker #9, with the calendar island `static/js/date-picker.js` (school weekends, Hijri under Gregorian, month-name style; native input fallback), in `crates/app/templates/components/date.html`
- [x] T049 [P] [US2] Web attendance control #14 in `crates/app/templates/components/attendance.html` and `static/css/components/attendance.css` (radio semantics; shape and word per data-model.md Status colours)
- [x] T050 [P] [US2] Web navigation #17 context switcher, #19 bottom tab bar, #20 side navigation, #21 page header, in `crates/app/templates/components/navigation.html`
- [x] T051 [P] [US2] Web content #22 list row, #23 section header, #24 status chip, #26 avatar, #30 details list, #31 data table (sticky header, `aria-sort`, list fallback below 600 px), in `crates/app/templates/components/content.html` and `static/css/components/content.css`
- [x] T052 [P] [US2] Web #28 notice (item and detail with the acknowledgement block) and #29 message thread with composer, in `crates/app/templates/components/messages.html` and `static/css/components/messages.css`
- [x] T053 [P] [US2] Web feedback #33 banner, #34 toast (`HX-Trigger` handler `static/js/toast.js`), #35 dialog (native `<dialog>`, reason-required gate), #36 bottom sheet, #37 empty state, #38 loading, #39 sync indicator, in `crates/app/templates/components/feedback.html` and `static/css/components/feedback.css`

### Implementation for User Story 2 (Android)

- [x] T054 [P] [US2] Android `MbIconButton` (#2) and `MbLink` (#3) in `android/.../ui/components/Actions.kt`
- [x] T055 [P] [US2] Android inputs #4–#8 and #40 (`MbTextField`, `MbTextArea`, `MbCodeInput` accepting Arabic-Indic digits, `MbSearchField`, `MbSelect`) in `android/.../ui/components/Inputs.kt`
- [x] T056 [P] [US2] Android choice inputs #10–#13 in `android/.../ui/components/Choices.kt`
- [x] T057 [P] [US2] Android `MbDatePicker` (#9, custom; research R6) in `android/.../ui/components/DatePicker.kt`
- [x] T058 [P] [US2] Android `MbAttendanceControl` (#14) in `android/.../ui/components/Attendance.kt`
- [x] T059 [P] [US2] Android navigation #17, #19, #20 (`MbNavigationRail` for tablets), #21 in `android/.../ui/components/Navigation.kt`
- [x] T060 [P] [US2] Android content #22–#24, #26, #30, #31 (`MbTable` read-only for tablets) in `android/.../ui/components/Content.kt`
- [x] T061 [P] [US2] Android `MbNoticeItem`, `MbNotice`, `MbThread`, `MbComposer` (#28, #29) in `android/.../ui/components/Messages.kt`
- [x] T062 [P] [US2] Android feedback #33–#39 (`MbBanner`, `MbToastHost`, `MbDialog` with required reason, `MbBottomSheet`, `MbEmptyState`, `MbSkeleton`, `MbSpinner`, `MbSyncIndicator`) in `android/.../ui/components/Feedback.kt`

### Reference

- [x] T063 [US2] Component pages in `crates/app/templates/design/components/*.html` (one per group, every component in every state) and the matching Showcase screens in `android/app/src/debug/java/com/manbitna/app/showcase/`

**Checkpoint**: the parity checker is green, the visual suites have approved baselines, and
`/design` and the Showcase cover all 41 components.

---

## Phase 5: User Story 3 - Readable and usable for everyone (Priority: P1)

**Goal**: Contrast, targets, labels, text scaling and colour independence, enforced by tests.

**Independent Test**: quickstart D7, D8, D9, D10.

### Tests for User Story 3 ⚠️

- [x] T064 [P] [US3] axe-core run in `tests/e2e/design/a11y.spec.ts` over every `/design` page in the matrix, zero violations allowed, plus a bounding-box check that every interactive element offers a target of at least 44 × 44 px (axe's own rule checks only 24 px) (D7)
- [x] T065 [P] [US3] Compose semantics tests `android/app/src/androidTest/java/com/manbitna/app/showcase/A11yTest.kt` (and JVM Robolectric mirror `A11ySemanticsTest.kt`): every clickable node has an Arabic content description and a ≥ 48 dp touch target (D7)
- [x] T066 [P] [US3] Text-scale tests: Playwright at 200% zoom for the attendance, notice and inputs pages (`tests/e2e/design/text-scale.spec.ts`) and Paparazzi at font scale 2.0 (`android/.../showcase/TextScaleTest.kt`), with no clipped text (D8)
- [x] T067 [P] [US3] Greyscale snapshot test `tests/e2e/design/greyscale.spec.ts` (CSS filter) for status chips and the attendance control (D10)

### Implementation for User Story 3

- [x] T068 [US3] Fix every finding from T064–T067 in the affected component files under `crates/app/templates/components/`, `static/css/components/` and `android/app/src/main/java/com/manbitna/app/ui/components/`
- [x] T069 [US3] Write the manual TalkBack (Arabic) checklist for the register and a notice in `specs/009-design-system/checklists/talkback.md` (D9)

**Checkpoint**: the accessibility suites are green on both clients.

---

## Phase 6: User Story 4 - Dark mode that keeps the school's identity (Priority: P2)

**Goal**: Dark tokens, palette dark values and a per-person appearance override.

**Independent Test**: quickstart D11.

### Tests for User Story 4 ⚠️

- [x] T070 [P] [US4] Playwright `tests/e2e/design/appearance.spec.ts`: with the device dark and the account `system`, dark tokens and data-model.md `Palette.dark.main` apply; with the account `light`, light tokens apply; `layl` dark buttons meet thresholds (D11)
- [x] T071 [P] [US4] Android unit test `android/app/src/test/java/com/manbitna/app/ui/theme/AppearanceTest.kt`: `MbTheme` picks dark or light from the device and the override

### Implementation for User Story 4

- [x] T072 [US4] Migration `migrations/NNNN_account_appearance.sql` (the next free number) adding data-model.md `accounts.appearance` (`system` | `light` | `dark`, default `system`) and exposing it through 001's `app.begin_request` actor (the column is in 001's `0003` and the actor already carries it since `0007`; `0013_account_preferences.sql` adds the functions that read and change it without a school context)
- [x] T073 [US4] Appearance setting on the web account page (`crates/app/templates/account/appearance.html`, posting to `POST /account/preferences`; sets `data-theme`) and in the Android account screen (`android/.../account/AppearanceSetting.kt`, through `PATCH /me` of 001 `contracts/openapi.yaml`), saved to data-model.md `accounts.appearance`

**Checkpoint**: dark mode works on both clients with every palette.

---

## Phase 7: User Story 5 - Manbitna's own brand assets (Priority: P2)

**Goal**: The 16 assets of [contracts/brand-assets.md](contracts/brand-assets.md), generated from
one master.

**Independent Test**: quickstart D15.

### Tests for User Story 5 ⚠️

- [x] T074 [P] [US5] Inventory test `tools/brand/tests/inventory.rs`: every file in contracts/brand-assets.md exists with the right size and colourway; wordmarks carry `draft` while spec FR-011 is undecided (D15)

### Implementation for User Story 5

- [x] T075 [US5] Create the master `brand/source/mark.svg` (geometry unchanged, two paths `book` and `pages`) and the lockup sources `brand/source/lockup-ar.svg`, `brand/source/lockup-lat.svg` (live Readex Pro text, marked `draft`)
- [x] T076 [US5] Implement `tools/brand` (resvg) in `tools/brand/src/main.rs` exporting items 1–16 of contracts/brand-assets.md into `brand/export/` (Android adaptive and monochrome XML into `android/app/src/main/res/`), and writing `static/manifest.webmanifest` (name مَنبِتنا, `lang` `ar`, `dir` `rtl`, the icons of item 9)
- [x] T077 [US5] Archive the previous kit into `brand/archive/` (no deletions) and update the links in `README.md` and `brand/` to the new exports

**Checkpoint**: the asset set is complete, apart from final wordmark outlines that wait for FR-011.

---

## Phase 8: User Story 6 - Printed documents carry the school's identity (Priority: P3)

**Goal**: Printable documents in school identity, legible in greyscale.

**Independent Test**: quickstart D14.

### Tests for User Story 6 ⚠️

- [x] T078 [P] [US6] Playwright print-media test `tests/e2e/design/print.spec.ts`: a receipt renders light, with the school's digits, "نسخة" on reprint, minimum 9 pt text and no interactive controls (D14)

### Implementation for User Story 6

- [x] T079 [US6] Printable document (#32) macro `crates/app/templates/components/document.html` and print stylesheet `static/css/print.css` (`@page` A4/A5, 15 mm margins, LTR isolates for numbers and references)
- [x] T080 [US6] Android print entry point `android/.../ui/components/PrintDocument.kt`, opening the web document through the Android print framework

**Checkpoint**: receipts print correctly for both fixture schools.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [x] T081 [P] Budget report `tools/tokens/src/budget.rs`: CSS ≤ 25 KB gzip, each font ≤ 100 KB, sprite ≤ 15 KB, page JS ≤ 30 KB; fails CI when over (D13). Page JS is computed from the scripts each `/design` page template references, not from a manifest
- [x] T082 [P] Nightly CI job running the visual and a11y suites for all eight palettes in `.github/workflows/design-nightly.yml` (research R8)
- [ ] T083 Arabic-speaking staff review of `/design` in both typefaces, with findings fixed and recorded in `specs/009-design-system/checklists/arabic-review.md` (D16, SC-006)
- [ ] T084 Re-render `design/reference-snapshot/index.html` (components, dark mode, school look), republish it to the founder's review page and retire the outdated proposal page (snapshot re-rendered; founder republish pending)
- [ ] T085 Run every scenario of `specs/009-design-system/quickstart.md` (D1–D16) and record the results in `specs/009-design-system/checklists/validation.md` (D1–D8, D10–D15 verified and recorded; manual D9 TalkBack and D16 Arabic staff review pending human sign-off)
- [x] T086 File picker (#41), requested by 002 (roster import) and 001 (logo): web macro in `crates/app/templates/components/inputs.html` with styles in `static/css/components/inputs.css` and its `/design` specimen, Android `MbFilePicker` in `android/app/src/main/java/com/manbitna/app/ui/components/Inputs.kt`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** has no dependencies.
- **Phase 2** depends on Phase 1 and blocks every story.
- **US1 (Phase 3)** depends on Phase 2. It is the MVP.
- **US2 (Phase 4)** depends on Phase 2. It reuses the US1 button, mark, header and tabs.
- **US3 (Phase 5)** depends on the components of US1 and US2 existing.
- **US4 (Phase 6)** depends on Phase 2. T072 also needs 001's migrations folder and
  `app.begin_request` (001 Phase 2).
- **US5 (Phase 7)** depends on Phase 1 only and can run alongside the others.
- **US6 (Phase 8)** depends on US2's details list and table.
- **Polish** depends on all of the above.

### Within Each User Story

Tests first (they must fail), then the web and Android implementations (parallel with each
other), then the reference pages.

### Parallel Opportunities

- **Setup**: T002–T006 and T008.
- **Generator**: T016–T019 and T021.
- **US1**: web and Android pairs T033/T034 and T035/T036.
- **US2**: every component-group task (T045–T062).
- **US5**: can run alongside US2–US4.

## Parallel Example: User Story 2

```text
Web:      T045, T046, T047, T048, T049, T050, T051, T052, T053   (one file per group)
Android:  T054, T055, T056, T057, T058, T059, T060, T061, T062
Then:     T063 reference pages, after both sides are done
```

## Implementation Strategy

### MVP First

1. Phases 1–2: the founder sees the generated foundations on `/design` (T030).
2. Phase 3 (US1): school look on both clients. Stop and validate D2–D4.

### Incremental Delivery

US2 (component inventory, needed by 001 screens) → US3 (accessibility gates) → US4 (dark mode)
→ US5 (brand assets, independent) → US6 (print).

### Cross-feature order with 001

1. 009 Phases 1–2 first.
2. 001's runtime spike and migrations can start in parallel.
3. 001 screens consume 009 US1 and US2 components as they land.

## Notes

- Generated files (`tokens.css`, `generated.rs`, `Tokens.kt`, icon outputs, `brand/export`) are
  never edited by hand. Change `design/*.json` and rebuild.
- Commit after each task with the feature and requirement, e.g.
  `feat(009): attendance control (FR-024)`. Push to `main` (AGENTS.md).

### Scroll indicators (FR-034)

- [X] Hide scrollbars in shared web and walkthrough styles while preserving scrolling.
- [X] Hide SwiftUI scroll indicators on scrollable surfaces; confirm Android uses indicator-free containers.
- [ ] Verify vertical and horizontal scrolling and content reachability on supported clients.

### Forms refused before sending (FR-035)

- [X] Stop invalid sends in `static/js/form-check.js` (added by `forms.js`), keep unreadable dates and accept eight digits in
  `static/js/date-picker.js`, mark the required fields; page tests in `tests/e2e/forms.spec.ts`.

### Dates, ranges, pickers and rows (FR-036 to FR-041)

- [X] Web formatter: `session_day`, `datetime`, `time_range`; every page, card, notice and email uses them.
- [ ] Android and iPhone: the same forms in `SchoolDates`, and every caller.
- [ ] Phone date picker with a month and year choice, time picker, no typed dates or times (FR-038).
- [ ] The focused field and search results stay above the Android keyboard (FR-039).
- [X] Phone rows with a status and a button stack; web column widths and two-line cells (FR-040).
- [ ] One button row on the phones; no stacked buttons (`DESIGN.md`, "Phone screens").
- [X] «مجموعة» in every visible label (FR-041).
