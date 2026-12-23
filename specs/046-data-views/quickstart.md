# How to convert a list

Students is the reference. Read `crates/app/src/web/students/directory.rs` next to these steps.

## Web

1. Declare the list's `ListDef`: views (the first is the default), filter names, sort keys, and aliases
   for the old address parameters. Read the address with `ListState::parse`; nothing else reads it.
2. Decide which rows belong to a view in Rust. Count all views in one statement with
   `count(*) FILTER (WHERE …)` over the list's own scope. The extra statement raises the list's budget
   in its `*_budget.rs` test by one.
3. Build a `DataView`: at most five views and six columns. The first cell is the row's name and the
   link to its record; a cell that names a group, guardian, teacher or room is a `Cell::link` when the
   person may open it. `second` is the line under the name on phones. A column `width` is one of the
   steps in `data-view.css` (the CSP refuses `style`).
4. Put the frequent action in `RowActions::button` and the rest under `items`. A write is a `post`
   action, so it works without JavaScript.
5. The page is the page header and `dv::data_view(list)`, with `/js/data-view.js` in `page_head`, and `/js/tabs.js` beside it
   when the page has section tabs. An
   `HX-Request` gets `Fragment { v }`, the list alone. Delete the old rows template.
6. Call `counted()` so the footer says how many of the total are shown.

## Print

Post the same state plus `id`s. Read the ids through the list's own query, so a forged or unreachable
id prints nothing; an `id` that cannot be parsed still means "a selection". Build
`directory_print::Table` with `state.chips(…)`, `filters: state.filters_in_use()` (names only, for the
audit entry) and `selected`.
Every role that sees the list prints it, with the columns its screen shows. A `Bulk` action that is
not a document sets `same_tab`, or the form opens it in a new tab. An empty `print` draws no checkboxes. Money lists fill `total`, queues `days`, number columns `numeric`.

## API, MCP and apps

Accept `view`, the filters and `sort`; answer `views: [{key, count}]` and `total`, and keep the old
parameters working. Add a `POST …/print` with the state and `ids`. Update the OpenAPI file, run
`ios/ManbitnaAPI/sync-contracts.sh`, and add the filters to the MCP tool if the list has one.

## Also

Strings in ar, fr and en (the shared ones are `dv-*`), demo rows for every view, and:

- a case in `tests/access/tests/data_views.rs`: counts, rows, forged ids, a second school, a
  teacher's reach, and the print's audit entry;
- a handler test for views, filters, order and old addresses.
