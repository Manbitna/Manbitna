# Data Model: Design System and Brand

**Feature**: 009-design-system | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

Design values live in two versioned files validated by
[contracts/tokens.schema.json](contracts/tokens.schema.json). The database stores only which catalog
entries a school uses (feature 001) and a person's appearance choice.

## Catalog (`design/catalog.json`)

### Palette

| Field | Type | Rules |
|---|---|---|
| id | string | `^[a-z]{3,12}$`, stable forever (stored in `schools.palette_id`) |
| name_ar / name_en | string | Shown in the settings picker |
| status | `offered` \| `retired` | Retired palettes are hidden from the picker; schools still using one keep it until they choose another (FR-010). Entries are never deleted |
| light.main | hex | White text on it ≥ 4.5:1 |
| light.second | hex | The icon's page lines (exact colour) |
| light.second_ui | hex | Small marks on white ≥ 3:1; derived (R2) |
| dark.main | hex | White text ≥ 4.5:1 and ≥ 3:1 against the dark page; derived |
| dark.second | hex | ≥ 3:1 against the dark page |
| dark.second_ui | hex | Same as `dark.second` unless that fails |

**Derived for both modes by the generator**:

| Value | Definition |
|---|---|
| `main_pressed` | Main, 8% lower OKLCH lightness |
| `main_tint` | Main at 10% over the page; selected rows, focus backgrounds |
| `main_text` | Main, used as text (links and quiet buttons); ≥ 4.5:1 on the page, `surface` and `raised` (panels, dialogs, sheets), darkened or lightened until it is |

**Launch values**: research R2 table (eight palettes, all checks passing).

**Lifecycle**:

```text
proposed ──(check passes, reviewed)──▶ offered ──(operator decision)──▶ retired
```

A retired palette keeps all its colour values, so schools that still use it render exactly as
before. Removing an entry is refused by `tools/tokens check`, which compares the catalog with the
previous commit's: an id, once published, never disappears.

### Typeface

| Field | Type | Rules |
|---|---|---|
| id | `readex_pro` \| `rubik` | Stored in `schools.typeface` |
| family | string | `Readex Pro`, `Rubik` |
| weights | int[] | Used weights: 400, 500, 600, 700 |
| web_file / android_file | path | `static/fonts/*.woff2`, `res/font/*.ttf` |
| coverage | list | Arabic (with marks), Latin-1, Arabic-Indic and Western digits; checked by `tools/tokens check` against a sample string set |

## Foundations (`design/tokens.json`)

### Neutral colours

| Token | Light | Dark | Use and contrast |
|---|---|---|---|
| `bg` | #FFFFFF | #0E1012 | Page |
| `surface` | #F5F6F7 | #16191C | Quiet panels, sidebars, table headers |
| `raised` | #FFFFFF | #1D2125 | Dialogs and sheets (flat; separated by the scrim) |
| `fg` | #121417 | #EDEFF1 | Primary text (18.5:1 / 16.5:1) |
| `fg2` | #5C6168 | #A1A7AE | Secondary text (6.2:1 / 7.9:1) |
| `stone` | #868C94 | #6B7179 | Control boundaries, inactive icons (3.4:1 / 3.9:1) |
| `line` | #E3E5E8 | #2A2E33 | Dividers only (decorative) |
| `ink` | #121417 | #EDEFF1 | Actions outside a school; the uncoloured icon |
| `on_main` | #FFFFFF | #FFFFFF | Text on a palette main. On the ink palette (outside a school) it is `bg` (#FFFFFF / #0E1012), because dark-mode ink is light |
| `on_status` | #FFFFFF | #0E1012 | Text and icons on status fills (dark status colours are light, so dark text holds ≥ 6.8:1) |
| `scrim` | #121417 at 48% | #000000 at 60% | Behind dialogs and sheets |
| `focus` | #121417 | #EDEFF1 | 2 px focus ring, 2 px offset |

### Status colours (fixed for all schools, FR-013)

Light values were darkened on 2026-12-12 so the status colour as text on its own tint (12–14% over the panel) reaches 4.5:1 on every client; `tokens check` now enforces it.

| Status | Word | Shape | Light | Dark | Contrast |
|---|---|---|---|---|---|
| present | حاضر | check | #1F6D44 | #4FBF8B | 6.3:1 white text / 4.8:1 as text on its tint / 8.3:1 on dark page |
| absent | غائب | cross | #AF3026 | #F2766B | 6.4:1 / 4.8:1 / 6.9:1 |
| late | متأخر | clock | #88550E | #E2A54E | 6.3:1 / 4.8:1 / 8.8:1 |
| excused | غياب بعذر | dash in circle | #4D6280 | #9DB0CC | 6.2:1 / 4.8:1 / 8.6:1 |
| unmarked | لم يُسجَّل | empty dashed circle | `stone` | `stone` | Boundary 3.4:1 / 3.9:1 |

The same hues serve feedback: error = absent, warning = late, success = present, info = excused.

### Type scale

| Token | Size / line height | Weight | Use |
|---|---|---|---|
| `hero` | 48 / 64 | 700 | Website only |
| `display` | 32 / 44 | 600 | Screen titles such as "اليوم" |
| `title` | 24 / 36 | 600 | Section titles, dialog titles |
| `heading` | 18 / 28 | 600 | Card and list headings, notice titles |
| `body` | 16 / 28 | 400 | Running text (1.75) |
| `body_strong` | 16 / 28 | 500 | Names in lists, button labels |
| `small` | 14 / 23 | 400 | Secondary lines, meta |
| `caption` | 12 / 19 | 500 | Labels, timestamps, table headers |
| `mono` | 14 / 20 | 400 | Codes, IDs (system monospace; Latin only) |

On Android, sizes are in `sp` and line heights scale with them. Numbers in tables use tabular
figures.

### Spacing, size, shape

| Group | Tokens |
|---|---|
| Space | `1`=4, `2`=8, `3`=12, `4`=16, `5`=20, `6`=24, `8`=32, `10`=40, `12`=48, `16`=64 (px / dp) |
| Control height | `control`=44 px web, 48 dp Android; `control_lg`=52 (full-width phone actions) |
| Touch target | min 44 px web, 48 dp Android, even when the visual control is smaller |
| Radius | `control`=6, `panel`=12 (sheets, dialogs, panels), `pill`=999 (chips, badges) |
| Line | `hair`=1 px; focus ring 2 px; selected-tab indicator 2 px |
| Elevation | None. Overlays are separated only by `scrim` |
| Icon | 16, 20, 24 px; stroke 1.75 |

### Motion

| Token | Value | Use |
|---|---|---|
| `fast` | 120 ms | Pressed, hover, toggles |
| `base` | 200 ms | Sheets, dialogs, toasts |
| `ease` | cubic-bezier(0.2, 0, 0, 1) | Everything |

With reduced motion set on the device, all durations become 0 and nothing slides.

### Layout

| Token | Value |
|---|---|
| Breakpoints | `phone` < 600, `tablet` 600–1023, `desktop` ≥ 1024 |
| Page gutter | 16 (phone), 24 (tablet), 32 (desktop) |
| Content max width | 1200 (office pages), 680 (reading: notices, threads) |
| Side navigation | 248 wide on desktop, at the start (right) edge |
| Layers (z) | header 10, sheet 30, dialog 40, toast 50 |

## Database touch points

| Table.column | Owner | Rule |
|---|---|---|
| `schools.palette_id` | 001 | Must be an `offered` id (or the school's current retired id) |
| `schools.typeface` | 001 | `readex_pro` \| `rubik` |
| `accounts.appearance` | **added by 009** | `system` (default) \| `light` \| `dark` (research R7) |

## Relationships

```text
catalog.json ──generates──▶ tokens.css · crates/design · Tokens.kt
School ──palette_id──▶ Palette            School ──typeface──▶ Typeface
Account ──appearance──▶ light | dark | system
Component (contract) ──uses──▶ foundation tokens + current palette + current typeface
```
