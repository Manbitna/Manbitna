# Quickstart & validation: 009 Design system and brand

How to build the design system and prove it meets the spec. Values are in
[data-model.md](data-model.md); components in [contracts/components.md](contracts/components.md);
assets in [contracts/brand-assets.md](contracts/brand-assets.md).

## Prerequisites

- **Rust** stable, for `tools/tokens` and `tools/brand`.
- **Python 3 with `fonttools`**, for font subsetting (dev only).
- **Playwright with axe-core** (dev only), plus the devserver from feature 001.
- **JDK 17 and the Android SDK.** Paparazzi runs on the JVM, so no emulator is needed.

## Build

```bash
cargo run -p tokens -- check     # schema + every contrast rule (light and dark)
cargo run -p tokens -- build     # writes tokens.css, crates/design, Tokens.kt, icons
cargo run -p tokens -- verify    # CI: fails if generated files are stale
cargo run -p brand  -- export    # writes brand/export/* (wordmarks stay "draft" until FR-011)
cargo run -p devserver           # then open http://localhost:8787/design
```

## Validation scenarios

| # | Scenario | Steps | Expected outcome | Spec |
|---|---|---|---|---|
| D1 | Catalog contrast | `tokens check` | All 8 palettes pass: white on main ≥ 4.5:1 (light and dark); mark shades ≥ 3:1; dark mains ≥ 3:1 against the page. Neutrals and statuses pass. A deliberately broken palette in a test fixture fails the check, and so does a catalog that drops an id present in the previous commit | FR-007, FR-010, SC-002 |
| D2 | No custom values | Try to save a school with `palette_id = "custom"` or a hex value, through the web settings and through the API | Refused (001 contract); the picker offers only catalog entries | FR-009 |
| D3 | School look | Open the same screens for Sidr (sidr, Readex Pro) and Nour (nour, Rubik) on web and Android | Each shows only its own palette, typeface and coloured icon; a school with a logo shows the logo instead | US1, FR-005 |
| D4 | Outside a school | Open sign-in and the operator console | Ink icon and ink actions; no palette colour anywhere | US1-4, FR-001 |
| D5 | Parity | Compare `/design` with the Android Showcase screenshots for every component | Same anatomy, variants, states and Arabic wording | US2, FR-020 |
| D6 | Visual regression | `npx playwright test tests/e2e/design`; `./gradlew :app:verifyPaparazziDebug` | No unreviewed visual change in the matrix: typefaces × themes × {sidr, layl, khuzama} | FR-032 |
| D7 | Accessibility (automatic) | Same Playwright run with axe plus a target-size measurement (axe alone checks only 24 px); Compose semantics tests | Zero violations; every control has an Arabic name and a 44 px / 48 dp target | FR-030, SC-004 |
| D8 | Text size 200% | Teacher home and register at 200% (browser zoom and Android font scale 2.0) | No clipped text, no unreachable action | FR-031, SC-005 |
| D9 | Screen reader | TalkBack (Arabic) through a notice and the register | Labels, roles and states announced in Arabic, e.g. "أمين بن علي، الحضور: غائب" | US3-4 |
| D10 | Greyscale | Screenshot the register and the status chips in greyscale | Every status identifiable by shape and word | FR-013, US3-2 |
| D11 | Dark mode | Device dark, account `system`; then account `light` | Dark tokens and dark palette values in the first case; light in the second | FR-019, US4 |
| D12 | RTL details | Back/send icons; an email inside an Arabic sentence; a code typed with Arabic-Indic digits | Icons mirrored; email reads LTR; code accepted | FR-016, FR-021 |
| D13 | Budgets | Build report | CSS ≤ 25 KB gzip; each font ≤ 100 KB; sprite ≤ 15 KB; page JS ≤ 30 KB | Plan |
| D14 | Print | Print a Sidr receipt (Arabic-Indic digits off) and a Nour receipt (on) in black and white | Legible, correct digits, light theme, "نسخة" on reprint | FR-029, SC-008 |
| D15 | Brand assets | `brand export`, then check the inventory | All 16 entries present; lockups marked `draft` until FR-011 is decided | FR-002–FR-004, SC-007 |
| D16 | Arabic review | Staff review `/design` in both typefaces | No direction, vowel-mark or truncation defects | SC-006 |

## Done when

D1–D16 pass, the generated files are up to date in CI, and the `/design` reference shows every
component of the contract in both typefaces, both themes and any catalog palette.
