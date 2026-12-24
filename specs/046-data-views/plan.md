# Implementation Plan: One data view for every list

**Branch**: `046-data-views` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md) | **Mockups**: `design/mockups/046-data-views/`

## Summary

Build one data view per platform, then move the 64 lists onto it by kind. The web component and the phone components come first and are fixed by [contracts/README.md](contracts/README.md), so the list work can run in parallel on top of them. [contracts/lists.md](contracts/lists.md) says what each list shows.

## Technical Context

**Language/Version**: Rust (Workers), Kotlin with Compose, Swift with SwiftUI

**Primary Dependencies**: Askama, htmx, the 045 PDF renderer. No new dependency.

**Storage**: Postgres. No schema change expected. New reads are plain queries in `crates/db` under the existing row security.

**Testing**: `cargo test`, `access-tests`, Playwright, Paparazzi, `ManbitnaTests`

**Constraints**: 10 ms CPU and 50 subrequests per request; 30 KB of compressed JavaScript per page; pages work without JavaScript

**Scale/Scope**: 64 lists, all roles, three platforms, a few thousand rows per list at most

## Constitution Check

- I Arabic first: all layout uses logical properties; amounts are the one physical alignment (right). New strings in `locales/{ar,fr,en}.ftl` and both apps.
- II, III Tenant and access: no new way to read data. Counts, selected ids and prints use the list's own query, so its scope applies. Each list gets a negative access test (FR-026).
- IV History: printing stays audited. Nothing is edited in place.
- V Money: totals are summed as integers from the same rows.
- VII Phone first: rows are smaller, and the first row is on screen. No push event.
- VIII Simplicity: replaces about ten list styles with one. No new dependency, service or table.

Result: pass, no violation to justify.

## Decisions

| Question | Decision | Why |
|---|---|---|
| New macro or extend `table`? | A new `components/data-view.html` that reuses `cell_inner`, `status`, `Column`, `Cell` and `TableRow`. `table` stays for tables that are not lists | Lists can move one at a time without breaking the others |
| Whole row opens the record | The first text cell's link is stretched over the row with a pseudo-element; linked cells, the checkbox and actions sit above it | Works without JavaScript, and links stay real links |
| ⋯ menu | `<details>` with links and form buttons, closed on outside press and Escape by the script. Below 600 px the same markup is a bottom sheet | Works without JavaScript |
| Filters | One GET form. In line and panel are the same fields shown by a container query, never two copies | One source for the state, and no duplicate field names |
| Selection and print | One `<form method="post" action="{list}/print">` per list holding the state in hidden fields. Checkboxes point to it with `form=` | Printing a selection works without JavaScript |
| Counts | One statement per list with `count(*) filter (where …)`, using the list's own scope | One extra subrequest per page |
| Order | Default order keeps the list's cursor. Another order uses `offset` in the opaque cursor | Lists hold a few thousand rows at most, so keyset paging per column is not worth its code |
| Print | Extend `directory_print::Table`; each list gives its rows through the same function the page uses | The document cannot differ from the screen |
| Rules | Which rows belong to a view is decided in `crates/domain` where it is more than a column test | Founder's preference: rules in Rust, not Postgres |
| Phones | `MbDataView` in Android and iPhone around the existing `MbListRow`, `MbSearchField` and sheets | Existing rows, colours and gallery keep working |

## Project Structure

```text
crates/app/src/data_view.rs                       state parsing, view model, print rows (new)
crates/app/src/web/directory_print.rs             chips, numbers, day headings, total, ids
crates/app/templates/components/data-view.html    macro (new)
crates/app/templates/print/table.html
static/css/components/data-view.css               (new, linked like its siblings)
static/js/data-view.js                            at most 3 KB compressed (new)
crates/app/src/web/**, crates/app/src/api/**      one handler pair per list
crates/db/src/**                                  counts, orders, filters
android/app/src/main/java/com/manbitna/app/ui/components/DataView.kt   (new)
ios/Manbitna/UI/Components/DataView.swift         (new)
tests/access/tests/data_views.rs                  (new module of the `access` binary)
tests/e2e/data-views.spec.ts                      (new)
```

## Delivery

| Wave | Session | Lists | Starts when |
|---|---|---|---|
| 1 | `web-core` | Web component, print, Students as the reference (web and API) | now |
| 1 | `apps-core` | Android and iPhone components, gallery and snapshots | now |
| 2 | `queues` | 13 queues | both wave 1 branches are merged |
| 2 | `directories-school` | People, groups and school directories | same |
| 2 | `directories-rest` | Money, messages, teacher, family and operator directories | same |
| 2 | `day-lists` | 18 day lists | same |
| 2 | `settings-lists` | 12 settings lists | same |
| 3 | this feature's owner | Removal of old styles, measurements, docs | wave 2 is merged |

Wave 2 merges in the order the founder approved: queues, directories, day lists, settings lists. Run at most three sessions at once on one computer, because each worktree builds its own Rust, Android and iPhone output.

**Shared files in wave 2.** Each session changes only its lists' files. These files are shared, so add to them and do not reformat or reorder: `locales/*.ftl`, `http.rs`, `MainActivity.kt`, `tests/access/tests/main.rs`, `specs/README.md`. Each session puts its access tests in `tests/access/tests/data_views_<session>.rs`. A change to a shared component goes in its own commit titled `fix(046): …`, so that it is easy to find when merging.
