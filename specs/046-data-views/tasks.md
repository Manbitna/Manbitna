# Tasks: One data view for every list

**Input**: [spec.md](spec.md), [plan.md](plan.md), [contracts/README.md](contracts/README.md), [contracts/lists.md](contracts/lists.md), `design/mockups/046-data-views/`

Tick a task only when its check passes. Each session works on its own phase and its own files. `[P]` means it can run beside the task before it.

**Every list task includes**: web handler and template, API operation and OpenAPI file, Android screen, iPhone page, print, MCP filters where a tool exists, demo rows for each view (FR-031), strings in three languages, and the old template code of that list removed.

**Every list task is checked by**: an access test for rows, counts, forged `id` values and print (FR-026); a handler test for views, filters, order and old addresses (FR-018, FR-020); the updated Android and iPhone snapshots.

## Phase 1: Web core (session `web-core`, wave 1)

- [x] T001 [US2] `crates/app/src/data_view.rs`: `ListState`, `DataView`, `RowActions`, with unit tests for parsing, aliases, link building and unknown values (FR-018, FR-020)
- [x] T002 [US1] `components/data-view.html` and `static/css/components/data-view.css`: views with chevrons, bar, chips, table, phone rows, ⋯, selection bar, footer, empty and failed states (FR-001 to FR-006, FR-009 to FR-013, FR-021)
- [x] T003 [US2] `static/js/data-view.js`, at most 3 KB compressed, with its line in `tests/e2e/budget.spec.ts` (FR-004, FR-013, FR-016, FR-017, FR-021, FR-022)
- [x] T004 [US3] `directory_print::Table` and `print/table.html`: chips, right-aligned numbers, day headings, total, ids and `all`; new audit fields; the operator's mark in place of the letterhead (FR-023, FR-024, FR-027, FR-028)
- [x] T005 [US1] Section tabs on one line with «المزيد» in `components/navigation.html` (FR-007)
- [x] T006 Students on the web and in the API as the reference list, with counts, order, linked cells, print of a selection and cards up to 30 (FR-001 to FR-027)
- [x] T007 Data view in the component gallery (`/design`) in every state, and in the web component list used by `tokens parity`
- [x] T008 `tests/access/tests/data_views.rs` for Students, and `tests/e2e/data-views.spec.ts`: click areas, keyboard, no JavaScript, 1280, 768 and 390 px, axe (FR-010, FR-011, FR-029)
- [x] T009 "How to convert a list" in `specs/046-data-views/quickstart.md`, at most one page, written from the Students change

## Phase 2: Android and iPhone core (session `apps-core`, wave 1)

- [x] T010 [US1] Android `DataView.kt`: `MbDataView`, `MbDataViewState`, `MbDataRow`, `MbViewTabs`, `MbFilterSheet`, with unit tests for selection and state (FR-001 to FR-006, FR-009 to FR-013, FR-017, FR-021, FR-022)
- [x] T011 [P] [US1] iPhone `DataView.swift`: the same parts, names and tests
- [x] T012 Galleries and snapshots on both apps in every state, at normal and largest text size, right to left; `cargo run -p tokens -- parity` passes (FR-028, FR-029)
- [x] T013 Accessibility actions for select and each ⋯ item on both (FR-029)

**Checkpoint**: both branches merged. Wave 2 starts from the merged result.

## Phase 3: Queues (session `queues`, wave 2)

- [x] T014 [US1] Late registers with remind and bulk remind; it stops being a section tab and becomes a view (FR-008, FR-025)
- [x] T015 [US1] Cover desk, Teacher absences, Sessions hit by an absence
- [x] T016 [US1] Absent pupils, Register release
- [x] T017 [US1] Presence requests, Group presence request
- [x] T018 [US1] Drafts to publish, with bulk publish and discard (FR-025)
- [x] T019 [US2] Fee follow-up with its total
- [x] T020 [US1] Suggestions, Import rows, Possible duplicates (views, bar and footer only)

## Phase 4: Directories (sessions `directories-school` and `directories-rest`, wave 2)

`directories-school`:

- [x] T021 [US3] Students on Android and iPhone
- [x] T022 [US2] Guardians, Teachers, Employees
- [x] T023 [US2] People and access
- [x] T024 [US2] Groups, Group roster (office), Register office view, Inventory

`directories-rest`:

- [x] T025 [US2] Choose payer, Payer account, Charge details
- [x] T026 [US2] Notice drafts, Notice recipients
- [x] T027 [US4] My groups, Class roster with the behaviour note for selected pupils, Class progress (FR-025)
- [x] T028 [US4] Statement
- [x] T029 [US2] Schools, School people, Usage (web only)

## Phase 5: Day lists (session `day-lists`, wave 2)

- [x] T030 [US1] Sessions today without its two amber notices, Session search, Extra sessions; undelivered messages on Home and in الإشعارات (FR-006, FR-008, FR-014)
- [x] T031 [US2] Cover log, Import history, Audit log, Publications, Item history
- [x] T032 [US2] Reconciliation with its total
- [x] T033 [US2] Notices, Private threads, Notifications, Behaviour notes
- [x] T034 [US4] My registers, My absences
- [x] T035 [US4] Attendance, Recitation log, Absence in progress

## Phase 6: Settings lists (session `settings-lists`, wave 2)

- [x] T036 [US1] Years and terms, Closures, Programmes, Rooms, with edit in the modal (FR-013)
- [x] T037 [US1] Extra session types, Campuses, Fee schedules
- [x] T038 [US1] Sensitive permissions and Support access, with reasons in the reader's language (FR-030)
- [x] T039 [US1] Timetable versions, My details, Sessions and tokens

## Phase 7: Closing (this feature's owner, wave 3)

- [x] T044 First, after the day and settings lists are merged: fold `crates/app/src/queue.rs`, `web/listing.rs` and `web/list.rs` into one list helper, with no change in behaviour
- [x] T040 Remove list styles and macros that nothing uses, and add a test that fails when a list template does not use the data view (SC-001)
- [x] T041 Measure first-row position and row heights on all lists at 1280 x 900 and 390 x 844 (SC-002, SC-003)
- [x] T042 Print one selection and one filtered list per kind with a real renderer, and compare with the screen (SC-005)
- [x] T043 Update `specs/README.md` and `DESIGN.md`, and mark this spec as built

## Deviations

Add a line here when a list cannot follow `contracts/lists.md`, with the reason.

- T030, Sessions today: the first column is the group, not the time, because the first cell is the row's link. A row no longer shows the usual values and the reason of a change or cancellation; the page it opens does. The list keeps a date filter for the old `?date=` address. The iPhone has no office "today" screen, so there is nothing to convert there; Android's interval layout (028 M02) is replaced by the data view.
- T030, Session search: web only. `GET /sessions` still answers an array and no phone has the screen.
- T030, Extra sessions: the week summary line, the period and week controls and the web's side sheet are gone (old `period`, `week` and `filter` addresses still apply). «اطّلعت على الكل» stays as a button above the list, an icon on the phones.

Web core (Phase 1):

- ⋯ and the narrow filter panel are native `popover`s, not the `<details>` of plan.md: they sit above
  the list's container and close on Escape or an outside press. Without JavaScript the desktop menu
  opens centred.
- Without JavaScript the filter button says «عرض النتائج» with no count, the selection bar shows when
  a box is ticked but has no count or «تحديد الكل», and section tabs wrap as before.
- The web has no loading skeleton.
- Students: the list opens on enrolled pupils, so applicants moved to their own view. «يحتاجون متابعة»
  and the old `attention=` address cover enrolled pupils only, as the old figure did. The old web
  address `status=all` opens the default view; the API and `GET …/students/print` keep its meaning.
- A teacher and a finance officer are not shown a view with no one in it.
- A printed document says when it holds the selected rows only, and replaces a searched number with
  «•••».
- The product CSS budget went from 27 to 30 KB (`tools/tokens/src/budget.rs`): the data view adds
  about 2.3 KB while the old list styles are still used. Lower it when the last list is converted.
- The directory's statement budget went from 4 to 5 for the view counts.

Android and iPhone core (Phase 2):

- (T011): iPhone has no system Back that leaves selection. ✕ and the VoiceOver escape
  action do; the navigation back button still leaves the screen.
- (T012): iPhone has no in-app gallery and no snapshot library. Its gallery is the DEBUG
  `DataViewGallery.swift` previews plus a test that renders every state to PNG when `MB_SHOTS_DIR`
  is set. No iPhone golden images are committed.
- (contracts "Android and iPhone"): the component hands print to the screen (`onPrint`). The screen
  fetches the PDF and gives it to `printPdf` on Android or `PrintedPDF` on iPhone, both from 045.
- (contracts "Android and iPhone"): `bulk` is a list of actions, not one, because the
  drafts list needs publish and discard (FR-025). A danger action uses the danger button.

Directories rest (Phase 4, `directories-rest`):

- Choose payer is web only: the phones have no such screen. The phones' money lists offer no column
  sorting.
- Statement: a payment belongs to the payer, not to one child, so a list filtered to one child shows
  its charges alone. The views count and narrow charges; payments show in all three. The adjustments
  that sat under a charge's description are a column of their own, to keep rows one height. The API
  answers the whole statement when no `view` is given, so installed apps keep what they had. No MCP
  tool reads a guardian's statement.
- The charge tables of the guardian's child page are not a list of this phase and keep the old table.
- Notice recipients: the API sends `views` and `total` only when a `view` is asked for, because the
  installed apps refuse keys they do not know. The phones offer no sorting.
- Class progress: web only. The API has no group progress and the phones have no such screen; none was
  added. The older «incomplete», «homework» and «absent» choices stay as a filter beside the views.
- My groups and Class roster: the phones offer no sorting, and their ⋯ has no «Progress» entry (they
  have no class progress screen). The API adds results and views only when `view` is asked for.
- Operator lists (Schools, School people, Usage): a support access is a read-only transaction and the
  console has no school, so their documents add no browser time to the usage count, and no
  `directory.printed` entry is written. A School people print shows in the school's trail as one more
  `support.access`. Both need a new SQL function. Usage rows have no «Status» view and Schools no
  status view: `contracts/lists.md` gives them none.

Queues (Phase 3):

- Late registers opens on today, as the list contract says; the old page opened on the last seven days.
  Addresses with `from`/`to` still open that period. The page has no control for a period of several
  days any more: the date filter picks one day.
- Late registers: the reminder is sent from the row without the review dialog of 027 (046 US1,
  scenario 2). Without a teacher or once reminded the row has no button. A bulk reminder sends at most
  30 at a time (Worker subrequests).
- Late registers' view in today's sessions («سجلها متأخر») is Phase 5's (day-lists).
- Queues decide views, filters and order in Rust over the list's own rows (`crates/app/src/queue.rs`),
  so their counts add no statement.
- Absent pupils shows one day (today unless the date filter says otherwise) and at most 200 rows of it.
  Register release has no views; release stays one register at a time.
- Cover desk on the web and phones shows one day. A desk that opens on a date keeps it as a filter.
- Phones: a row refused by the server (confirm) shows the list's failed state, not the reason.
- Presence: the phones have no office presence-requests list page, so only the group request is a data view there.
- Presence: the class filter reads group requests; a single-pupil request has no class.
- Drafts: there is no discard. The product has no way to delete a draft (no DELETE grant), and 046 adds no migration.
- Drafts: a bulk publish takes the first 10 chosen; a draft with a pupil nobody can be reached for is left for its own page.
- Fee follow-up: the three figure cards are gone (FR-003). "Collected this month" stays on the home page and the reconciliation only.
- Fee follow-up: the programme filter and the by-pupil grouping have no control any more; old addresses that carry them still apply them on the web.
- Import rows: views and footer only. No search (rows are paged by row number in SQL), so there is no bar. On the web the views need no script.
- Possible duplicates: footer only (the list has no views or filters). Its total counts up to 100 pairs.
- Suggestions: a director's and a sender's lists are both the data view; the sender's opens on all.
- Lists read with a row limit (late registers, absent pupils, teacher absences, drafts, suggestions,
  presence requests, possible duplicates) say «200+» (duplicates «100+») in the footer and the view
  counts when the limit cut them. On phones only the footer total carries the «+», not the view counts.
- At 390 px a row with both a status chip and a row button leaves little of the second line: the time
  or date leads it, and the rest is cut, most of all while selecting.

Directories, school (T021–T024):

- Phones have no «message the guardian» item under ⋯, and the web has no «message» item for staff.
- Phones print student cards only when 30 or fewer are selected.
- Guardians, groups and inventory load the whole list and filter it in the app (up to 1,000, 1,000
  and 10,000 rows).
- The guardians print shows phone numbers to a role that may see contacts, as its screen does.
- People and access: ⋯ «invite» opens the invite dialog with
  the person chosen; the stats row is gone; the audience stays as the filter `show`; the name column
  does not sort; the phone chip shows the membership status.
- Groups filter by academic year, not term (`term` is still accepted). The web keeps its stats row.
  On phones the ⋯ holds the timetable only.
- Inventory: «retire» opens the item's page.
- The students search budget went from 5 to 7 statements: the phones' group names and the group
  choices.
- The group roster has a «joining later» view as well, shown when someone joins later. On phones the
  office's roster is its own screen, opened from the group's page.
- The office roster's ⋯ «transfer» opens the transfer page, not a sheet over the list.
- The teachers list shows each teacher's groups, not their account roles or «no account».
- People: «no form of address» is empty under the default «staff» audience in the demo school; it has rows under «everyone».
- Students on iPhone was not looked at on a running simulator (access to the simulator panel got no answer); its unit tests pass.
- Register office view: the views apply to a sent or read-only register; a register being filled keeps
  its own screen. ⋯ «history» opens the pupil's attendance. On the web the pupil Spotlight named is
  named above the list, not highlighted in its row.

Day, record and settings lists (Phases 5 and 6):

- Web only, because the phones have no such screen or no such data: Reconciliation, Publications, Fee
  schedules, Item history, Session search and Class progress.
- My details and Sessions and tokens stay cards on the phones: each has a few lines and its own actions.
- Notices opens on all received notices, not on the unread ones. The archive is a view, where it was a
  folder. The phones' child filter now offers what the server sends.
- Attendance (family): the «absent» view holds the excused absences too.
- Audit log: a date that cannot be read is ignored instead of refused.
- Behaviour notes: the printed list leaves out the text of the notes. The summary figures above the
  phones' list are gone.
- Import history has no selection bar on the web: the page is at the 30 KB script limit.
- Settings lists: a confirm button is no longer disabled until a reason is typed. The reason is
  required, and a missing one is reported beside its field.
- Android's my registers shows a count of 0 when the list could not be loaded; the iPhone shows none.

Closing (Phase 7):

- One web list helper (`crates/app/src/web/listing.rs`) draws, pages and prints every list;
  `crates/app/src/queue.rs` adds the lists decided in memory on top of it.
- SC-001: `data_view::tests::no_template_draws_a_list_of_its_own` names each table that is not a list,
  with its reason. An import's rows keep their own table, because each holds a decision form.
- SC-002 and SC-003 are checked over the demo school by `tests/e2e/demo/data-views-046.spec.ts` at
  1280 x 900 and 390 x 844. On a desktop a list in a narrow column uses the 72 px row.
- SC-003: the teacher's class page now shows the pupils above the week. On Timetables the week still
  comes first and the versions follow it; on My details the person's own facts come first.
- FR-031: the demo has no import and no support access, as before (010 FR-013). Views of today depend on
  the hour, and nothing waits for a handover. The walk names each of these with its reason.

## Amendment 2026-12-24: group roster columns (FR-032)

- [x] T-FR032a Web roster and its print show the students list's columns
- [x] T-FR032b Roster API gives the office `date_of_birth`, `status` and `primary_guardian` with `view` (003 openapi, iPhone sync)
- [x] T-FR032c Android and iPhone roster rows show birth date, guardian and status
