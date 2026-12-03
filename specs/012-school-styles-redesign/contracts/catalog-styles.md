# Contract: catalog styles and generated tokens

Owner: `tools/tokens`. Consumers: web (`static/css/tokens.css`, `crates/design`), Android
(`Tokens.kt`, `MbTheme.kt`). This is the seam both implementation sessions build on; it lands
before they start.

## Catalog JSON (additions to the 009 schema)

```json
{
  "styles": [
    {
      "id": "waha", "name_ar": "واحة", "name_en": "Waha", "status": "offered",
      "neutrals": {
        "light": { "bg": "#F6F2EA", "surface": "#FFFDF9", "raised": "#FFFFFF", "sunken": "#EFE8DB",
                   "fg": "#221E18", "fg2": "#575044", "stone": "#6E6556", "line": "#ECE4D6",
                   "line_strong": "#DDD3C2", "rail": "#EFE8DB", "on_rail": "#221E18" },
        "dark":  { "...": "warm near-black set, neutral not navy" }
      },
      "radius": { "control": 10, "card": 18, "panel": 20, "sheet": 24, "pill": 999 },
      "shadow": { "card": { "css": "0 1px 2px …, 0 12px 32px -14px …", "elevation_dp": 2 },
                  "raised": { "css": "…", "elevation_dp": 6 } },
      "density": "comfortable",
      "fonts": { "heading": "noto_kufi_arabic", "ui": "ibm_plex_sans_arabic" },
      "lattice_opacity": { "light": 0.22, "dark": 0.16 }
    },
    { "id": "daftar", "status": "preview", "...": "filled in the Daftar milestone" }
  ],
  "default_style": "waha",
  "typefaces": [
    { "id": "noto_kufi_arabic", "family": "Noto Kufi Arabic",
      "files": [ { "weight": "400 700", "web_file": "static/fonts/noto-kufi-arabic.woff2",
                   "android_file": "android/app/src/main/res/font/noto_kufi_arabic.ttf" } ] },
    { "id": "ibm_plex_sans_arabic", "family": "IBM Plex Sans Arabic",
      "files": [ { "weight": "400", "web_file": "static/fonts/plex-arabic-400.woff2",
                   "android_file": "android/app/src/main/res/font/plex_arabic_400.ttf" },
                 { "weight": "600", "web_file": "static/fonts/plex-arabic-600.woff2",
                   "android_file": "android/app/src/main/res/font/plex_arabic_600.ttf" } ] }
  ]
}
```

Values shown are the Waha reference (`design/mockups/012-redesign/direction-a.html`); the dark
set and final shadows are fixed when the tokens land and checked by `tokens check`.

## Generated CSS custom properties (names consumers may rely on)

Existing names keep their meaning (`--mb-bg`, `--mb-surface`, `--mb-raised`, `--mb-fg`,
`--mb-fg2`, `--mb-stone`, `--mb-line`, `--mb-main*`, `--mb-second*`, `--mb-on-main`, status
colours, type scale, space scale). New names:

| Property | Meaning |
|---|---|
| `--mb-sunken` | recessed areas (progress tracks, inset wells) |
| `--mb-line-strong` | stronger divider, input borders |
| `--mb-rail`, `--mb-on-rail` | desktop navigation column ground and text |
| `--mb-radius-card`, `--mb-radius-sheet` | card and sheet corners (`--mb-radius-control`, `--mb-radius-panel`, `--mb-radius-pill` keep their names) |
| `--mb-shadow-card`, `--mb-shadow-raised` | elevation |
| `--mb-font-heading`, `--mb-font-ui` | families; `--mb-font` aliases `--mb-font-ui` for existing rules |
| `--mb-lattice-opacity` | header lattice strength, 0 = off |
| `--mb-density` | `1` comfortable, `0.75` compact; multiplies in-card spacing |

Selectors: `:root[data-style="<id>"]` for each style, with matching dark (`@media` and
`[data-theme="dark"]`) and print variants. `data-typeface` is removed from `<html>`.

## Generated Kotlin

`enum class MbStyle { Waha, Daftar }`, `MbStyle.default`, per-style `neutralsLight/Dark`,
`radius`, `elevation`, `headingFamily`/`uiFamily` (`FontFamily` built from `res/font` files),
`latticeAlpha`. `MbTypefaceId` is removed. `MbTheme(style, palette, dark)` replaces
`MbTheme(typeface, palette, dark)`.

## Checks (CI)

- `tokens check`: every palette × style × mode passes FR-010; every font file passes coverage;
  styles have unique ids; `default_style` exists and is `offered`.
- `tokens verify`: generated files current.
- `tokens budget`: product CSS ≤ 25 KB gzip; each `static/fonts/*.woff2` ≤ 100 KB.
- `tools/fonts/subset.sh`: Android TTF total ≤ 700 KB.
