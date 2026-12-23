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
5. The page is the page header and `dv::data_view(list)`, with `/js/data-view.js` in `page_head`. An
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

On the phones the screen owns loading, filtering and printing; `MbDataView` only draws. For print,
fetch the PDF and pass it to `printPdf` (`home/DirectoryPrint.kt`) or `PrintedPDF`
(`Pages/Directories/DirectoryPrint.swift`).

## Also

Strings in ar, fr and en (the shared ones are `dv-*`), demo rows for every view, and:

- a case in `tests/access/tests/data_views_<session>.rs`: counts, rows, forged ids, a second school, a
  teacher's reach, and the print's audit entry;
- a handler test for views, filters, order and old addresses.

## Limits and tests

- A page ships at most 30 KB of compressed JavaScript (constitution). A list page is at 28.7 KB, or
  29.4 KB with section tabs, so a list has no room for another script such as `toast.js` (1.3 KB).
- Set `DATABASE_URL_OWNER` to a local Postgres before any test or seed command, and unset
  `DATABASE_URL_APP`. A shell may already hold the address of a remote server.
- These `app` tests fail without 046 and are not run in CI with a database:
  `office_register_states_counts_submitter_and_corrections`,
  `pupil_who_left_after_a_past_session_remains_in_its_roster`,
  `the_office_pages_list_create_fill_over_capacity_and_transfer_with_forms_that_work_without_javascript`,
  `notification_categories_are_scoped_and_mandatory_categories_cannot_be_disabled`,
  `office_homes_show_only_the_blocks_their_access_allows`,
  `a_withdrawn_child_is_shown_with_the_not_enrolled_chip_and_history_only`,
  `the_office_homes_list_the_enrolment_queue_at_most_twenty_with_the_reason_in_words`,
  `cash_and_transfers_reconcile_with_the_reversal_negative_and_the_home_agrees`,
  `a_code_signs_a_director_in_to_their_home_and_works_once`,
  `homes_follow_the_role_and_the_grants`,
  `staff_onboarding_recovers_without_recreating_or_requeuing_on_a_single_connection`.
- In the browser suite, five phone specs fail when the desktop project ran first on the same database:
  `attendance-offline:478`, `redesign/register:11`, `redesign/session-manage:11`,
  `timetable/editor:33` and `timetable/index:35`. Run them on a fresh database.
- `OpenApiContractTest` in `android/api` counts the operations of each OpenAPI file: raise the number
  when you add a `print` operation, then run `./gradlew :api:test`. Gradle needs Java 17.
