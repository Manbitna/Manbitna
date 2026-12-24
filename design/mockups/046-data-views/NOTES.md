# 046 Data views: notes

Status: screens approved in round 1. Comments from rounds 2 to 4 applied, approved; spec in `specs/046-data-views/`.

- `index.html`: what is wrong today, the pattern, where to click, 11 web frames, 10 phone frames, states, inventory, decisions
- `INVENTORY.md`: the 64 lists, one row each
- `before/`: screenshots of the demo school at commit 1ab32928
- `overview.jpg`: the whole page

## Screens drawn

| Role | Web | Phones |
|---|---|---|
| Director, administrator | Students, late registers, sessions today, rooms (with edit dialog), sensitive permissions | Students, filter sheet, late registers, sessions today with its ⋯ sheet |
| Finance officer | Fee follow-up | Fee follow-up |
| Teacher | Class roster (two pupils selected), my registers | My registers, class roster |
| Guardian, student, adult learner | Attendance, statement | Attendance, statement |

Entry points do not change. Every list keeps its address and its place in the navigation.

## What the product already gives

- Web: the `table`, `row` and `status` macros in `components/content.html`. The table macro already supports sorting, but no page uses it.
- Android and iPhone: `MbListRow`, `MbStatusChip` and `MbEmptyState`, used by most lists.
- The dialog and bottom sheet from the modal rule, and the custom date picker.

## Measured

Position of the first row, from the top of the page (web) or screen (phone).

| | Today | Mockup |
|---|---|---|
| Web, office lists | 259 to 745 px | 300 to 408 px |
| Phone | 645 to 1,189 px on the 12 lists with no full row visible | 226 to 325 px (325 with a filter chip showing) |
| Web row height | 28 to 156 px | 56 px |
| Phone row height | up to 366 px | 72 px |

The mockup phones have no demo banner, which today's figures include.

## Decided (founder, round 1, 2026-12-23)

The founder's note was "All look good to me", so the seven recommendations stand:

1. Views with counts replace the figure cards on lists. Money keeps one line of totals. Amends 012 FR-031.
2. Section tabs stay on one line, with the rest under «المزيد». Settings pages stop being tabs. Amends 015 FR-007.
3. A row has one button at most, plus ⋯. Changing and cancelling a session move into ⋯. Check against 038 FR-047 to FR-064.
4. Web rows have no second line.
5. Name, date and amount columns sort.
6. Delivery order: shared component, queues, directories, day lists, settings lists. Android and iPhone move with each group.
7. Late registers become a view, and undelivered messages go to Home and الإشعارات. Sessions today loses its two amber notices.

The founder asked for three additions, drawn for round 2:

- Every list prints, and the print follows the filters and the selection.
- Every list can be selected.
- Search and filters look and apply the same way everywhere.

## Decided (founder, round 2, 2026-12-23)

- Filters sit in line when there is room, with a shorter search field. They move behind a button only on small screens.
- Filter and print are icon buttons.
- Selecting must not take over the row: a click on the row opens details.

How it is drawn: the search field is at most 320 px wide. Filters collapse below 800 px of list width. Icon buttons are 44 px, with a tooltip and a spoken label. Buttons that send or change something keep their word. The first column only selects, the last column only acts, and the rest of the row opens the record.

## Decided (founder, round 3, 2026-12-23)

- Avoid flat text buttons. Clearing filters is an icon button. «عرض المزيد», «تحديد الكل» and «مسح التصفية» on an empty result are outlined buttons.
- When views do not fit, the row fades out under a chevron on the side that has more. The chevron scrolls the row, and swiping works too. Android and iPhone do the same.

## Decided (founder, round 4, 2026-12-23)

- No underlines in lists. A linked cell takes the school colour on hover, and a focus ring shows it to keyboard users.

## Printing, selecting and filtering

- Bar order on every list: search, filters, print. Phones add a select icon at the end.
- Search applies as you type. In-line filters apply when changed. In the panel or sheet, they apply with «عرض النتائج (n)» and show as removable chips. Settings lists have no search or filters.
- View, search, filters and order live in the page address, so reload, back and print all read the same state.
- A selection survives «عرض المزيد» and is cleared by a new view, search or filter. «تحديد الكل (n)» selects every result, loaded or not.
- Print uses the selection if there is one, otherwise all results of the current state.

What 045 (merged, 285d4c3e) already gives: the renderer, letterhead, footer, page numbers, audit entry, 1,000 row limit, the "busy" message, and `directory_print::Table` with `print/table.html`.

What `directory_print::Table` still needs:

- several chips instead of the one search text, on a line under the title when there are many
- number columns aligned to the right
- day headings for day lists and a total for money lists
- a list of selected ids, in the POST body for the web, Android and iPhone (018's API takes a query string today)

Printed columns match the screen. Students keep the columns chosen in 045: birth date and guardians, no phone and no group.

## Decided with the go-ahead for the spec (2026-12-23)

The founder approved writing the spec with these four recommendations.

8. Do cells that name another record (group, guardian, teacher, room) open that record? Recommended: yes on the web, with the rest of the row opening its own record. On phones a tap always opens the row's record. This is one reading of the round 2 comment "navigate to the details of each cell".
9. What happens past 1,000 rows? Recommended: keep the 045 limit and its note. This mostly concerns the audit log.
10. Is the print allowance still fine? Recommended: keep the 045 decision, start free and pay when `/ops/usage` shows the need. Free is 10 browser minutes a day and one document every 10 seconds, shared by all schools.
11. How do cards print from a selection? Recommended: up to 30 print directly. Above 30, the existing page of batches opens.

## For the spec

- Counts on views need a query per list. They must fit the 10 ms CPU and 50 subrequest limits.
- Pages must work without JavaScript: views are links, filters are a form with a «عرض النتائج» button, shown beside the in-line filters when JavaScript is off, and selection is a form of checkboxes.
- 013 FR-017 still says "side panel", which the dialog rule replaced.
- Android and iPhone change together for every list (017 FR-003).
- MCP: list tools need the same filters and sorting where a list gains them.
- Access tests: a view count must never include records the person cannot open.
- Demo data: archived pupils, a session without a teacher, a cancelled session, and permission reasons in Arabic. Today the reasons are stored in English (`crates/db/src/invitations.rs:323`).
- Printing re-checks access for every selected id and writes one audit entry with the list, filters and row count.
- MCP has no print tool today. Decide in the spec whether it stays that way.
- No new outgoing message, so no demo mailbox port and no push event.

## Not covered

- Administrator and adult learner were not crawled. They share the office and family lists.
- The operator console was read in code only.
- Android and iPhone were read in code, not run.
- Week grids, chat, the Quran map and home cards are out of scope.
