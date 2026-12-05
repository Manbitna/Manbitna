# Contract: screens and components (web and Android)

The visual reference is `design/mockups/012-redesign/direction-a.html` (Waha). Both clients
implement the same structure; names below are the web macro / Compose composable pair checked by
`tokens parity`.

## Shell

| Part | Web | Android |
|---|---|---|
| Header band with lattice | `nav::header_band(title, subtitle, actions)` — main colour ground, `.lattice` layer | `MbHeaderBand` |
| Navigation column (≥ 1024 px) | `nav::side_nav` with `sections[]`, search box, person foot | — |
| Bottom bar (< 600 px) | `nav::bottom_bar`, ≤ 5 entries incl. "more" | `MbBottomBar` |
| Focused task frame | `layouts/task.html`: back, title, sticky primary action, no bottom bar | `MbTaskScaffold` |
| Child switcher | `family::child_switcher(children, selected)` | `MbChildSwitcher` |
| Demo strip | `demo/_bar.html`: one row ≤ 48 px, menu sheet | `DemoBar` |

## Blocks

| Block | Web macro | Compose |
|---|---|---|
| Decision list (count + label + one action) | `home::decisions` | `MbDecisionList` |
| Attendance numbers (4 states / expected) | `home::today_marks` | `MbTodayMarks` |
| Timeline with "now" marker | `home::timeline` | `MbTimeline` |
| Capacity tiles | `home::group_tiles` | `MbGroupTiles` |
| Week strip (5 days, mark icon + word) | `family::week_strip` | `MbWeekStrip` |
| Summary numbers row | `content::stat_row` | `MbStatRow` |
| Table / phone list | `content::table` (single DOM, sticky header) | `MbList` |
| Status chip (tint + icon + word) | `content::status` | `MbStatusChip` |
| Register row (4 segments) | `attendance::register_row` | `MbRegisterRow` |
| Register progress | `attendance::progress` | `MbRegisterProgress` |
| Empty state with action | `feedback::empty` | `MbEmptyState` |
| Form section (title, 1–2 columns) | `inputs::section` | `MbFormSection` |

## Rules both clients follow

1. Primary action: filled, `--mb-main` / `on_main`. Secondary: outlined or tinted. Links only
   navigate (FR-032).
2. Attendance: every mark shows colour + icon + word (FR-036); order in registers is unmarked,
   absent, late, excused, present (FR-028).
3. Home blocks list ≤ 5 rows and end with "view all (N)" (FR-026).
4. Times, IDs, amounts, phone numbers are bidi-isolated (`<bdi>` / `⁨…⁩`).
5. Kufi only for Arabic headings and large figures; Latin text in the UI face (edge case: FR/EN).
6. Tap targets ≥ 44 px web / 48 dp Android; text ≥ 15 px reading, ≥ 12 px meta.

## Routes (web)

No route changes except `GET /s/{slug}/{role}/search?q=` (htmx partial, research R10) and the
guardian home taking `?child={student_id}` to select a child (default: first child). Every other
route keeps its path, method and form field names (offline register contract, research R8).
