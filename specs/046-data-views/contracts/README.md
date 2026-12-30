# Component and API contract

The mockup `design/mockups/046-data-views/index.html` is the visual reference: its `.dv*` CSS has the sizes, and its section "Where to click" has the click areas. Where the text here and the mockup differ, this file wins. Lists are in [lists.md](lists.md).

## Address

| Name | Meaning |
|---|---|
| `view` | Key of the selected view. Absent or unknown: the first view |
| `q` | Search text |
| one name per filter | As in `lists.md`; absent or empty means all. Dates are ISO |
| `sort` | Column key, with a leading `-` for descending. Absent or unknown: the list's default |
| `cursor` | Opaque. Dropped whenever anything above changes |

Existing names keep working as aliases (for example Students `status=archived` is `view=archived`, and `attention=…` still filters). An unknown value never fails the page.

## Web

`crates/app/src/data_view.rs`:

- `ListState` parses the address against the list's definition, and builds links (`with_view`, `with_sort`, `without(filter)`, `cleared`), the hidden fields of the print form, and the chips of the document. It is the only place that reads or writes these names.
- `DataView` is what the macro draws: views (key, label, count, link, selected), search (label, value), filters (name, label, choices, value), columns, rows, loaded and total counts, next page link, print address, bulk action, empty state.
- `RowActions` on a row: at most one button (label, icon, form action or link) and the ⋯ items (label, icon, link or form, danger).

Macro `data_view(v)` in `components/data-view.html`. With `HX-Request`, the handler returns the whole data view fragment, so the counts, chips and footer stay in step with the rows. The search field keeps its focus and caret.

- Search: `input changed delay:250ms`. Filters in line: on change. Without JavaScript a submit button shows beside them.
- «عرض المزيد» appends rows with JavaScript and opens the next page without it.
- Selection lives in the page. «تحديد الكل (n)» sends `all=1` with the state instead of ids.
- The table keeps `<th scope>`, `aria-sort`, a caption, and row checkboxes named after the record.
- Below 600 px the same rows show as the phone list, 72 px or more. There is one set of actions and checkboxes in the page, not one per layout.
- Columns marked optional are hidden when the list is under 800 px wide.

## Print

`POST {list address}/print`, form encoded: the state above, then either repeated `id` (at most 1,000) or `all=1`, or neither (every result). The answer is the 045 PDF, `429` when the renderer is busy.

`directory_print::Table` gains: chips (view, filters, search, order, count), a numeric flag per column, day headings, and a total. The handler fetches rows through the list's own query. With ids it adds `id = any($ids)` to that query, so an id out of reach returns nothing.

Audit `directory.printed`: list, names of the filters in use, `selected` true or false, row count.

## API

- Each list operation gains the `view`, filter and `sort` parameters of `lists.md`, and answers `views: [{key, count}]` and `total` beside its items. All additions are optional, so released apps keep working.
- Each list gains `POST /m/{membershipId}/{list path}/print` with JSON `{view, q, sort, filters: {name: value}, ids: [uuid], all: bool}`, every field optional, answering `application/pdf`. The two `GET` operations of 018 stay for released apps.
- Edit the OpenAPI file of the feature that owns the list, then run `ios/ManbitnaAPI/sync-contracts.sh`.
- MCP list tools gain the same filters and `sort`. No print tool.

## Android and iPhone

`MbDataView` (Android `DataView.kt`, iPhone `DataView.swift`), same parts and names on both:

| Part | Holds |
|---|---|
| `MbDataView` | views, bar, chips, rows, footer, selection bar, empty, loading and failed states |
| `MbDataViewState` | view, `q`, filters, order, selection (`ids` or all), selecting on or off |
| `MbDataRow` | id, title, second line, trailing (amount, chip), one button, ⋯ items, day heading |
| `MbViewTabs` | the views, with the fading chevron at each end that has more |
| `MbFilterSheet` | the filters, «عرض النتائج (n)», «مسح» |

- Tap opens the record. Press and hold or the select icon starts selecting; then a tap ticks. Back or ✕ leaves selection.
- ⋯ opens the existing bottom sheet.
- VoiceOver and TalkBack get "select" and each ⋯ item as custom actions, because press and hold is not discoverable there.
- Print calls the API operation and hands the PDF to the existing print code (`PrintDocument.kt`, Quick Look).
- State survives rotation and returning from a record. It is not saved between launches.
