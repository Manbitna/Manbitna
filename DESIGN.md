---
name: Manbitna
description: Arabic-first school operations, in each school's own colours (Waha style)
colors:
  primary: "#121417"
  primary-pressed: "#0F1114"
  primary-tint: "#DFDCD5"
  on-primary: "#F6F2EA"
  accent: "#C9B48A"
  accent-ui: "#9B875F"
  sidr-main: "#0F5A50"
  sidr-second: "#C4913A"
  nour-main: "#2F3E9E"
  nour-second: "#E8765C"
  zaytoun-main: "#4D5B23"
  zaytoun-second: "#E3A82B"
  rumman-main: "#8A1F3D"
  rumman-second: "#E7A977"
  bahr-main: "#0E6474"
  bahr-second: "#E6C27A"
  layl-main: "#1E2A44"
  layl-second: "#6BA6D9"
  teen-main: "#8C3B23"
  teen-second: "#A8C47A"
  khuzama-main: "#4B2F7A"
  khuzama-second: "#C9A0DC"
  sand-page: "#F6F2EA"
  surface: "#FFFDF9"
  raised: "#FFFFFF"
  sunken: "#EFE8DB"
  ink-text: "#221E18"
  text-secondary: "#575044"
  stone: "#6E6556"
  line: "#ECE4D6"
  line-strong: "#DDD3C2"
  rail: "#EFE8DB"
  present: "#1F6D44"
  absent: "#AF3026"
  late: "#88550E"
  excused: "#4D6280"
  dark-page: "#141210"
  dark-surface: "#1C1916"
  dark-text: "#F2EDE4"
typography:
  hero:
    fontFamily: "Noto Kufi Arabic, IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "3rem"
    fontWeight: 700
    lineHeight: "4rem"
  display:
    fontFamily: "Noto Kufi Arabic, IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "2rem"
    fontWeight: 600
    lineHeight: "2.75rem"
  title:
    fontFamily: "Noto Kufi Arabic, IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: "2.25rem"
  heading:
    fontFamily: "Noto Kufi Arabic, IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    lineHeight: "1.75rem"
  body:
    fontFamily: "IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: "1.75rem"
  body-strong:
    fontFamily: "IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 600
    lineHeight: "1.75rem"
  small:
    fontFamily: "IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: "1.4375rem"
  caption:
    fontFamily: "IBM Plex Sans Arabic, Noto Sans Arabic, system-ui, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: "1.1875rem"
  mono:
    fontFamily: "ui-monospace, SF Mono, Cascadia Mono, Menlo, Consolas, monospace"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: "1.25rem"
rounded:
  control: "10px"
  card: "18px"
  panel: "20px"
  sheet: "24px"
  pill: "999px"
spacing:
  "1": "4px"
  "2": "8px"
  "3": "12px"
  "4": "16px"
  "5": "20px"
  "6": "24px"
  "8": "32px"
  "10": "40px"
  "12": "48px"
  "16": "64px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.body-strong}"
    rounded: "{rounded.control}"
    padding: "0 20px"
    height: "44px"
  button-primary-hover:
    backgroundColor: "{colors.primary-pressed}"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink-text}"
    rounded: "{rounded.control}"
    padding: "0 20px"
    height: "44px"
  button-secondary-hover:
    backgroundColor: "{colors.sunken}"
  button-tinted:
    backgroundColor: "{colors.primary-tint}"
    textColor: "{colors.primary}"
    rounded: "{rounded.control}"
    height: "44px"
  button-danger:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.absent}"
    rounded: "{rounded.control}"
    height: "44px"
  button-disabled:
    backgroundColor: "{colors.sunken}"
    textColor: "{colors.stone}"
  field:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink-text}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "44px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.card}"
    padding: "16px 20px"
  header-band:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.panel}"
    padding: "20px 24px"
  side-item:
    textColor: "{colors.text-secondary}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "44px"
  side-item-current:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.primary}"
  chip:
    typography: "{typography.small}"
    rounded: "{rounded.pill}"
    padding: "0 12px 0 8px"
    height: "28px"
  register-mark:
    backgroundColor: "{colors.sand-page}"
    textColor: "{colors.ink-text}"
    typography: "{typography.caption}"
    rounded: "{rounded.control}"
    height: "48px"
---

# Design System: Manbitna

`design/tokens.json`, `design/catalog.json` (turned into web, Android and iPhone values by `tools/tokens`) and spec 012 are normative. This file is derived from them and from the shipped CSS; regenerate it with `/impeccable document` when they change.

## Overview

**Creative North Star: not named yet.** The founder will choose it after the first `/impeccable audit`. Until then this file describes the system as built.

Manbitna's shipped style is Waha (واحة): warm, calm and comfortably spaced, for people running a school day in Arabic. Pages sit on warm sand paper. Content lives on slightly lighter cards with soft, sand-tinted shadows and generous rounding. Each school's own colour fills the header band at the top of every page, carries the primary actions and marks the current place in the navigation. A faint geometric lattice in the school's second colour fades across that band. Headings and large figures use Noto Kufi Arabic; everything else uses IBM Plex Sans Arabic.

Everything is right to left first. Layout uses logical properties only, directional icons mirror, and numbers, IDs, times and amounts stay in their natural direction inside Arabic text. The office desk gets wide tables and a side rail; teachers and families get one-column phone screens with large tap targets. Light and dark mode are both first-class, with every palette checked for contrast in both.

Two looks have been rejected and must not come back. One is 009's flat, monochrome, hairline-only system, which the founder judged "reads like a wireframe". The other is mockup direction C, rejected as "too much".

Daftar (دفتر) is a second style defined in spec 012 (US7) and not yet built. It will restyle the same Waha screens with a cool grey canvas, white panels, a near-black desktop rail, one UI typeface with tabular figures and tighter spacing (reference: `design/mockups/012-redesign/direction-b.html`). In `design/catalog.json` it is marked `preview` and still shares Waha's neutrals. Nothing built for Waha may need to be redone to add it.

**Key Characteristics:**
- Warm sand page, lighter cards, soft sand-tinted shadows.
- The school's colour lives in the header band, primary buttons and current navigation, and nowhere decorative.
- Kufi for headings and figures, Plex for reading and controls.
- Generous rounding (10px controls, 18px cards).
- Attendance always shown as colour plus icon plus word.
- RTL native; LTR islands for numbers and Latin.

## Colors

A warm neutral ground holds one school colour and its accent, chosen from a curated catalog of eight palettes, plus four fixed attendance colours that never change between schools.

### Primary
- **School main** (`primary`, ink outside a school; per palette, e.g. Sidr deep teal `sidr-main`): fills the header band, primary buttons and the field focus border, and colours links and the current navigation item. Every palette also defines a pressed shade and a pale tint for tinted buttons and count tiles.
- **Ink** (`primary`): the uncoloured state used on screens outside any school (sign-in, operator console) and for the Manbitna mark there.

### Secondary
- **School second** (`accent`, per palette, e.g. Sidr gold `sidr-second`): the lattice in the header band and small highlights. A darker `second_ui` variant is used when the accent must carry text or UI meaning on a light surface.

### Tertiary
- **Attendance colours** (`present` green, `absent` red, `late` amber, `excused` slate blue): fixed across all schools and palettes, with lighter values in dark mode. They tint chips, counts and register marks through colour mixing. Absent red doubles as the danger colour.

### Neutral
- **Sand page** (`sand-page`): the page background in light mode.
- **Surface** (`surface`): cards, inputs, secondary buttons.
- **Raised** (`raised`): sheets and dialogs above cards.
- **Sunken** (`sunken`, same value as `rail`): disabled controls, read-only fields, neutral chips, the desktop rail.
- **Ink text** (`ink-text`) and **secondary text** (`text-secondary`): body copy and supporting copy.
- **Stone** (`stone`): input borders, unmarked state, disabled text.
- **Line** and **strong line** (`line`, `line-strong`): dividers inside cards; outlines of secondary buttons and the rail edge.
- Dark mode swaps to a warm near-black page (`dark-page`), surface (`dark-surface`) and cream text (`dark-text`); the full dark set is in `design/catalog.json`.

### Named Rules
**The Catalog Rule.** A school's colours come only from the eight named palettes in `design/catalog.json`. No screen, setting or import accepts a free colour, and no stylesheet writes a colour literal (stylelint enforces `--mb-*` variables only).

**The Never Colour Alone Rule.** An attendance state is always shown as its colour, its icon and its word together (حاضر، غائب، متأخر، بعذر). Unmarked is stone with a dashed-circle icon, never an empty colour.

**The School Colour Has a Job Rule.** The school main appears where it means something: the band that says where you are, the action to take, the place you are in. It is not used for decoration.

## Typography

**Display Font:** Noto Kufi Arabic (falls back to IBM Plex Sans Arabic, then Noto Sans Arabic)
**Body Font:** IBM Plex Sans Arabic (400 and 600), falling back to Noto Sans Arabic and system UI
**Label/Mono Font:** system monospace stack, for IDs and codes only

**Character:** Kufi gives headings and big numbers a structured, architectural voice; Plex keeps long Arabic lists and forms quiet and legible. Metric-adjusted fallback faces stop layout shifting while the web fonts load.

### Hierarchy
- **Hero** (700, 3rem/4rem): web only; entrance and demo pages.
- **Display** (600, 2rem/2.75rem): page-level figures and stat values (stat values set at 700).
- **Title** (600, 1.5rem/2.25rem): page titles in the header band.
- **Heading** (600, 1.125rem/1.75rem): card titles and section heads.
- **Body** (400, 1rem/1.75rem): all reading text and controls. The tall line height is for Arabic diacritics.
- **Body strong** (600, same size): names, button labels, emphasised values.
- **Small** (400, 0.875rem/1.4375rem): supporting text, chips, card footers.
- **Caption** (500, 0.75rem/1.1875rem): rail section labels and register mark words.
- **Mono** (400, 0.875rem): codes and IDs where character shape matters.

Reading columns stop at 680px; office pages stop at 1200px.

### Named Rules
**The Kufi for Headings Rule.** Noto Kufi Arabic is used only for headings and large figures. Body text, labels, inputs and tables are always Plex.

**The Tabular Figures Rule.** Times, amounts, counts and number fields use tabular figures so columns line up, and they sit in left-to-right isolates inside Arabic text.

## Layout

Phone first below 600px, with one column, a school-coloured header at the top and 16px gutters. From 600px the shell becomes a grid: a 248px sticky side rail on the start side (right in Arabic) holding the school, sectioned navigation, global search and the signed-in person, and the page beside it with 24px gutters. From 1024px gutters grow to 32px and office lists become full data tables, which fall back to stacked rows on phones.

Spacing follows a 4px base scale (4, 8, 12, 16, 20, 24, 32, 40, 48, 64). Cards pad 16px by 20px; card internals stack at 12px; page sections stack at 16 to 24px. Homes are a grid of cards opened by the header band, showing what needs attention today first; long lists never appear inline and end with a "view all" link.

Tap targets are at least 44px on the web and 48px on Android. Every control stays inside the screen width at 200% text size.

## Elevation & Depth

Waha is lifted, not flat. Depth comes from three things together: lighter surfaces on the sand page, soft two-layer shadows tinted with warm brown rather than grey, and a strong line where an edge needs to read in dark mode or print.

### Shadow Vocabulary
- **Card** (`box-shadow: 0 1px 2px rgba(74, 54, 24, 0.05), 0 12px 32px -14px rgba(74, 54, 24, 0.16)`; 2dp on Android): every card, the current rail item, raised controls.
- **Raised** (`box-shadow: 0 2px 6px rgba(74, 54, 24, 0.08), 0 24px 48px -18px rgba(74, 54, 24, 0.24)`; 6dp on Android): sheets, dialogs, menus, toasts.

### Named Rules
**The Warm Shadow Rule.** Shadows are always tinted with the warm brown `rgba(74, 54, 24, …)` and are long and soft. A neutral grey or black drop shadow is wrong in Waha.

## Shapes

Corners are generously rounded and consistent by size: 10px for controls (buttons, inputs, nav items, register marks, count tiles), 18px for cards, 20px for the header band and panels on tablet and desktop, 24px for bottom sheets, and full pills for chips. On phones the header band runs edge to edge with no rounding. Borders are 1px hairlines; focus and invalid states thicken to 2px and give the pixel back in padding so nothing moves.

The one recurring motif is the lattice: an eight-point geometric star-and-square tile (`static/img/lattice.svg`, 56px repeat) masked to fade across a school-coloured band from the end side. It appears on page header bands (homes, lists, the register), the demo entrance hero and the palette preview bands in school settings. Its opacity is 0.42 in light and 0.3 in dark for Waha.

## Components

### Buttons
- **Shape:** gently rounded rectangle (10px), 44px tall, 20px inline padding, label in body strong. Wide buttons fill the row at 52px.
- **Primary:** school main fill with on-main text.
- **Hover / Focus:** hover and press move to the pressed shade over 120ms; focus is a 2px ink outline offset 2px.
- **Secondary:** surface fill with a strong-line outline, darkening to sunken on hover. **Tinted:** main tint fill with main text. **Quiet:** text only in main text colour, underlined on hover and focus. **Danger:** surface with absent-red text and outline; the confirm button in a destructive dialog fills red. **Ink:** for screens outside a school.
- **Disabled:** sunken fill and stone text, kept discoverable with `aria-disabled`. **Loading:** the label stays and a spinner replaces the icon.

### Chips
- **Style:** pill, 28px tall, small text at 600, fill mixed 14% from its colour into the surface and text mixed 80% toward ink. Attendance chips carry their icon.
- **State:** neutral and unmarked chips use the sunken fill and secondary text.

### Cards / Containers
- **Corner Style:** 18px.
- **Background:** surface on the sand page.
- **Shadow Strategy:** the card shadow (see Elevation & Depth).
- **Border:** 1px line.
- **Internal Padding:** 16px by 20px; the footer is separated by a hairline and holds secondary text.

### Inputs / Fields
- **Style:** surface fill, 1px stone border, 10px corners, 44px tall, label above.
- **Focus:** the border becomes 2px school main with no outline glow.
- **Error / Disabled:** invalid is a 2px absent-red border with a message below; disabled is sunken with stone text; read-only is sunken with no border. Email, phone, ID and URL fields are left to right; amount fields put the currency at the right end of the number.

### Lists (data view)
Every list on the web, Android and iPhone is the one data view (`components/data-view.html`, `ui/components/DataView.kt`, `UI/Components/DataView.swift`).
- **Bar:** views with their counts, then search, filters in line when there is room, and icon buttons for filter, print and clear. Views that overflow fade under a chevron. The selected view uses the main tint.
- **Rows:** 56px in a wide table, one height for the whole table, where a long name, date or term wraps to two lines. 72px on a phone or in a narrow column, growing when the details need a second line or when a status and a labelled button move under the text. The data view scales declared column widths down until every column fits, so headers never overlap. The first cell opens the record; only the first column selects. Details stay on the page the row opens. Links have no underline.
- **Actions:** at most one button on a row, the rest under ⋯.
- **Selection bar on phones:** one row of the search row's height, so no row moves when selecting starts. The first box takes every result; the actions are icons.
- **Sheets on phones:** as tall as their content, up to 90% of the screen, and they never refresh the page. A field's choices open under it, not in a second sheet. The row menu uses the settings row: icon tile, label, chevron, with dangerous actions in a card of their own.
- **Printing:** the document holds the selection, or every result of the view, search and filters.

### Navigation
- **Desktop and tablet:** a sunken side rail with a strong-line edge. Sections have caption-size labels; items are 44px rows in secondary text. The current item is a surface pill with the card shadow and main-coloured text; hover is a half-transparent surface.
- **Phone:** the rail is hidden; the school header turns school main with on-main text, and navigation moves to a bottom bar.
- **Header band:** every page opens with a school-coloured band holding the title, subtitle and add actions. Its first action is an on-main filled button; later actions are outlined. Icon buttons in the band sit on a 12% on-main wash.

### Register marks (signature)
The teacher's register is the most used screen. Each pupil row has four joined radio segments (حاضر، غائب، متأخر، بعذر), each 48px tall with an icon above a caption-size word on phones (icon beside a small word, 88px wide, from 600px), on the page colour with stone borders. Hover and press lift a segment to the surface colour. One tap selects; the selected segment fills with its attendance colour and on-status text, and keeps that fill when the register is locked. A pupil starts unmarked, "mark the rest present" is one deliberate action, and live progress chips at the top count each state.

### Decision rows (signature)
Director homes open on decisions: a 50px rounded count tile (main tint with main text, or late and ok tones), a title and detail, and an action that drops under the text on phones.

## Phone screens

Rules from the founder's review of the pupil, teacher and progress screens (048). Check every new or changed Android and iPhone screen against them.

- **Say each thing once.** The page title is in the app bar, never a heading in the body. A header carries who or what the page is about; facts below do not repeat its name, number or status.
- **One school-coloured block.** A record's header holds identity, its main actions or figures. Do not stack a name band and a card of the same colour.
- **Never stack buttons.** A sheet or dialog ends in one row: Cancel beside the primary action at the end, any
  other action (restore, clear) as a quiet button at the start. A lone action spans the width. A column of two
  or more buttons, or buttons of different widths piled up, is not acceptable on any platform.
- **Build the approved mockup.** When a feature has mockups, compare each built screen with them side by side;
  a difference is a bug unless it was agreed.
- **Fill the width or move to the bar.** A button never sits alone at one side with empty space beside it. A list's add action is «+» in the app bar; a tab's main action spans the page; export and print are icons.
- **Row actions start where the name starts.** The one or two frequent ones are labelled buttons of equal width; the rest, and anything destructive, sit behind «⋮». No rows of bare icons, and no text link beside them.
- **Short facts go side by side,** in one card of two columns. Full-width label and value rows are for long values.
- **A bar keeps as much room under its controls as above them.** Nothing sits on the green's edge.
- **A pull never tears the header.** A school-coloured header that scrolls stretches with the pull
  (`MbHeaderBand(stretches: true)` on iPhone). Pull every such screen down before calling it done.
- **One way back.** A header that draws its own back hides the app bar. Creating something is its own page or a sheet, never a form that replaces the list with a return link.
- **A control sits above everything it changes.** The progress month is in the top bar because it changes the figures and every tab.
- **One row of tabs.** A second choice is a menu on the title it changes.
- **Links look like links.** A row that opens something else has a heading or a chevron that says so.
- **One mark per state.** If the day switcher shows today, the grid below needs no outline too.
- **Every page sits on the page ground,** pushed pages included.
- **Look before calling it done,** in Arabic on a phone, with a short page, an empty one and a long name. A design that is not obvious is mocked up first (`/speckit-mockup`).

## Do's and Don'ts

### Do:
- **Do** take every colour, radius, shadow and size from the generated `--mb-*` variables (`static/css/tokens.css`, generated from `design/tokens.json` and `design/catalog.json` by `tools/tokens`); Android and iPhone use the same generated values.
- **Do** use logical properties (`inline`, `block`, `start`, `end`) only, and mirror the icons marked `mirror: true` in `design/tokens.json`.
- **Do** wrap times, IDs, phone numbers and amounts in left-to-right isolates (`<bdi>` or `dir="ltr"`), and build every time range with `SchoolFormat::time_range` or the apps' helper: the isolate alone still reverses Arabic-Indic digits.
- **Do** write dates in one of three forms: record date «3 ديسمبر 2026», session day «الخميس 3 ديسمبر», moment «الخميس 3 ديسمبر 14:30». Never show an ISO date or a time zone name.
- **Do** show attendance as colour, icon and word together, every time.
- **Do** keep targets at least 44px on the web and 48px on Android.
- **Do** check a new screen in light and dark, in at least two palettes, and at 200% text.
- **Do** keep the same screens on Android and iPhone; `cargo run -p tokens -- parity` fails when they differ.

### Don't:
- **Don't** return to 009's flat, monochrome, hairline-only look; the founder rejected it as a wireframe.
- **Don't** add direction C's density of ornament; it was rejected as "too much".
- **Don't** accept free colours, fonts or styles from a school, or write colour literals in CSS.
- **Don't** use Noto Kufi Arabic for body text, labels or tables.
- **Don't** use grey or black drop shadows; Waha shadows are warm.
- **Don't** use the lattice outside a school-coloured band (page header bands, the demo entrance hero, palette previews).
- **Don't** colour the Manbitna mark outside a school; there it is ink.
