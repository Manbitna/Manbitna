# Validation record: 009 Design system and brand

**Date**: 2026-12-01  
**Spec**: [spec.md](../spec.md) | **Quickstart**: [quickstart.md](../quickstart.md)

## Automated & Build Scenarios (D1–D8, D10–D15)

| # | Scenario | Command / Evidence | Result |
|---|---|---|---|
| D1 | Catalog contrast & stability | `cargo run -q -p tokens -- check`; `cargo test -p tokens` (`colour.rs`, `schema.rs`, `check.rs`) | PASS — all 8 palettes pass WCAG AA light/dark checks, neutrals/statuses pass, broken fixture & dropped-id stability tests pass |
| D2 | No custom values | `cargo test -p tokens`; `MbBrandingPicker` filters `offered \|\| current`; web `components-branding.spec.ts` | PASS — picker offers only catalog entries |
| D3 | School look | Playwright `school-look.spec.ts`; Paparazzi `SchoolLookTest` (`sidrReadexPro`, `nourRubik`) | PASS — distinct palette, typeface, coloured book-and-arch icon per school |
| D4 | Outside a school | Playwright `school-look.spec.ts`; Paparazzi `SchoolLookTest.outsideSchoolInk`; `AppearanceTest.outsideSchoolResolvesToInkInBothModes` | PASS — ink actions and uncoloured icon in light and dark |
| D5 | Parity | `cargo run -q -p tokens -- parity`; `cargo test -p tokens --test parity` | PASS — all 41 contract components present on web and Android |
| D6 | Visual regression | `npx playwright test tests/e2e/design/ --project desktop --project phone` (458 passed, 4 skipped); `./gradlew :app:verifyPaparazziDebug` (39 golden snapshots verified) | PASS |
| D7 | Accessibility (automatic) | Playwright `a11y.spec.ts` (axe-core 0 violations, 44 px targets); Robolectric `A11ySemanticsTest` (all 6 showcases pass Arabic label + 48 dp target checks); `:app:compileDebugAndroidTestKotlin` (`A11yTest.kt`) | PASS |
| D8 | Text size 200% | Playwright `text-scale.spec.ts` (attendance, messages, inputs at 200% zoom); Paparazzi `TextScaleTest` (`attendanceAt200Percent`, `messagesAt200Percent`, `inputsAt200Percent` at fontScale 2.0) | PASS — no clipped text, all actions reachable |
| D10 | Greyscale | Playwright `greyscale.spec.ts` (status chips + attendance control) | PASS — every status carries shape and word |
| D11 | Dark mode | Playwright `appearance.spec.ts`; Android `AppearanceTest` (7 unit tests); `AppearanceSetting.kt` | PASS — `system` follows device, `light` overrides dark device, `layl` dark tokens apply |
| D12 | RTL details | Playwright `components-navigation.spec.ts`, `components-inputs.spec.ts`; Android `AppearanceTest.arabicIndicDigitsConvertToAscii`, `autoMirrored` VectorDrawables | PASS — directional icons mirrored, emails/IDs LTR isolated, Arabic-Indic digits normalised |
| D13 | Budgets | `cargo run -q -p tokens -- budget`; `npx stylelint "static/css/**/*.css"`; Android `:app:compileReleaseKotlin` (Showcase in `src/debug/` only) | PASS — CSS, fonts, icon sprite and page JS all within budget |
| D14 | Print | Playwright `print.spec.ts` (Sidr Western digits, Nour Arabic-Indic digits, light tokens, reprint mark "نسخة", ≥ 9 pt, ≥ 0.5 pt lines, A4/A5); Android `PrintDocument.kt` | PASS |
| D15 | Brand assets | `cargo run -q -p brand -- check` | PASS — 60 files up to date, wordmarks marked `draft` pending FR-011 |

## Human-Gated Scenarios (Pending Sign-off)

| # | Scenario | Status | Reference |
|---|---|---|---|
| D9 | Screen reader (TalkBack Arabic & NVDA/VoiceOver) | PENDING HUMAN SIGN-OFF | [talkback.md](talkback.md) |
| D16 | Arabic-speaking staff review of `/design` in both typefaces | PENDING HUMAN SIGN-OFF | `tasks.md` T083 |
