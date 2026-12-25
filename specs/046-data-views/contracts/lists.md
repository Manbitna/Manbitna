# What each list shows

Row button and ⋯ items: [INVENTORY.md](../../../design/mockups/046-data-views/INVENTORY.md). Every list keeps the filters it has today; this table adds to them. The first view is the default. "—" means none.

Rules for all rows:

- A view needs data the product already stores. If the data is missing, leave the view out and record it in `tasks.md` under "Deviations". Do not add a column to the database for a view.
- A list with one possible view shows no views row.
- Columns are today's columns, one fact per column, at most six on the web. A second fact that was under a name gets its own column or moves to the record's page.
- Sorting: name, date and amount columns.

## Queues (session `queues`)

| List | Views | Filters |
|---|---|---|
| Late registers | today, last 7 days, teacher not reminded | teacher, date, progress |
| Cover desk | to decide, decided | date, teacher |
| Absent pupils | to call, called, all | date, group |
| Teacher absences | reported, confirmed, past | teacher, from, to |
| Register release | — | group, date |
| Presence requests | no answer, answered, closed | date, group |
| Group presence request | no answer, coming, all | — |
| Sessions hit by an absence | to decide, decided | — |
| Drafts to publish | — | group |
| Possible duplicates | — | — |
| Import rows | to decide, errors, ready | — |
| Fee follow-up | overdue, due this month, paid, all | month, group |
| Suggestions | open, answered, all | — |

Bulk: late registers, remind. Drafts, publish and discard. Fee follow-up shows the total of the current results.

## Directories, session `directories-school`

| List | Views | Filters |
|---|---|---|
| Students (done in `web-core`; apps here) | enrolled, needs follow-up, awaiting enrolment, archived | group, guardian (has none, not verified), insurance (office; 049) |
| Guardians | all, number not verified | — |
| Teachers | current, contract ending, ended | kind, insurance (049) |
| Employees | current, contract ending, ended | kind, insurance (049) |
| People and access | today's facets as views, five at most, the rest as a filter | role, insurance (049) |
| Groups | active, archived | programme, term |
| Group roster (office) | current, ended | — |
| Register, office view | all, absent, late | — |
| Inventory | today's states as views | today's filters |

The office's group roster has the students list's name, birth date, guardian, school ID and status columns (FR-032).

Bulk: students, print cards; students, teachers, employees and people, mark insured or not insured (049).

## Directories, session `directories-rest`

| List | Views | Filters |
|---|---|---|
| Choose payer | with a balance, all | — |
| Payer account (charges, payments) | — | month |
| Charge details (instalments, adjustments, allocations) | — | — |
| Notice drafts | — | — |
| Notice recipients | not opened, opened, all | — |
| My groups | — | — |
| Class roster | all, missing repetition, absent twice or more | — |
| Class progress | all, needs attention | — |
| Statement (guardian) | outstanding, paid, all | child, month |
| Schools (operator) | — | — |
| School people (operator) | — | school |
| Usage (operator) | — | — |

Bulk: class roster, behaviour note. Money lists show their total. Several short tables on one page (payer account, charge details) share one bar when they share filters; otherwise each has its own print icon.

## Day lists (session `day-lists`)

| List | Views | Filters |
|---|---|---|
| Sessions today | all, register late, no teacher, cancelled | teacher, room |
| Session search | all, no teacher, cancelled | today's five |
| Extra sessions | upcoming, not seen, past | group, date |
| Cover log | — | — |
| Import history | — | — |
| Audit log | — | today's filters |
| Publications | — | — |
| Item history | — | — |
| Reconciliation | — | from, to |
| Notices | unread, all, archived | — |
| Private threads | today's queues as views | — |
| Notifications | today's filters as views | — |
| Behaviour notes | today's quick buttons as views | group, kind |
| My registers | to do, sent | group, date |
| My absences | upcoming, past | — |
| Attendance (family) | all, absent, late | child, date |
| Recitation log | — | date |
| Absence in progress | — | — |

Money (reconciliation) shows its total. Sessions today and Session search follow 038 for cancelling.

## Settings lists (session `settings-lists`)

No views, search or filters: print, and select on phones.

Sensitive permissions, Support access, Timetables (the versions; the week overview stays), Years and terms, Closures, Programmes, Rooms, Extra session types, Campuses, Fee schedules, My details, Sessions and tokens.

Every edit form that unfolds inside a row today moves to the modal or bottom sheet. Permission reasons are stored in English today (`crates/db/src/invitations.rs`): show them through a message key, and leave stored rows as they are.
