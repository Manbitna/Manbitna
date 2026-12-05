# UI and route contracts: 013 UI ergonomics

Prefix `B = /s/{slug}/{role}`. All routes exist unless marked **new**. Every page renders fully
without JavaScript; htmx only replaces a panel of the same page.

## Week tables (US1)

| Method | Path | Change | Access |
|---|---|---|---|
| GET | `/s/{slug}/teacher/schedule` | `?week=YYYY-MM-DD&day=1..7` | teacher, own sessions |
| GET | `/s/{slug}/student/schedule` | same | student, own enrolments |
| GET | `/s/{slug}/guardian/child/{student_id}/schedule` | same | verified guardian of the child |
| GET | `/s/{slug}/teacher/groups/{id}` | `?week=&day=`; own sessions of the group only | teacher of the group |
| GET | `B/office/timetables/{id}` | seven days, `?day=` | `ViewDraftTimetable` |
| GET | `B/office/timetables/{id}/day/{weekday}` | weekday may be any of 1..7 | `ViewDraftTimetable` |
| GET | `B/office/timetables/{id}/publish` | preview grid from the plan's slots | `PublishTimetable` |

`week` is validated and snapped to the school's week start; `day` outside 1..7 is ignored. Invalid
values never error. Week navigation and day switcher are ordinary links.

Grid markup contract:

- A `<table class="wg">` with one `<th scope="col">` per day (full day name, date in dated grids),
  a time axis column, today's column marked `aria-current="date"`.
- Shaded day: class `wg-day--shaded` plus a visible reason; never colour alone.
- Session: link with group, `<bdi>` time range, room, marks as icon + word.
- Below 600 px only the selected day's column and the switcher are displayed (CSS, server-selected).
  Feature 015 extends this to narrow timetable containers; overlap counts offer access to each
  lesson when lanes cannot fit, without reducing which days a role may see.

## Readable records (US2)

No route changes. Templates under `attendance/office`, `attendance/family`, `attendance/teacher`
and `inbox/{status,list}.html` use `.table` with `data-record-layout="state"`: below 600 px each
row shows the identity and its deciding state on the first line. Register correction forms are
`.sheet` dialogs opened by `<a href="#correct-{student}" data-sheet-open>`.

## Timetables page (US5)

| Method | Path | Change | Access |
|---|---|---|---|
| GET | `B/office/timetables` | new layout; `?day=` for the preview on phones | `ViewDraftTimetable` |
| POST | `B/office/timetables` | default `clone_from_id` = version in force; refusal re-renders with the create sheet open | `ManageTimetable` |

Publishing is reached only from `GET B/office/timetables/{id}/publish` (FR-026).

## Header actions and sheets (US3)

Header: `.band > .band-titles + .band-actions`; primary action labelled with icon and word; it is
rendered only when the viewer has the permission of the form's POST.

Sheet: `<dialog class="sheet action-sheet" id="{form-id}" aria-labelledby="{form-id}-title">` in the
page, `open` when the server re-renders after a refusal or a picker search for that form. Desktop
≥ 600 px: side panel at the inline end; below: bottom sheet. Close link `href="#"` plus the existing
`data-sheet-close`.

Pages and their sheets (FR-023): group detail (add pupil; transfer and end membership per row),
groups (create group), people (add person, invite), calendar (room, programme, year, exception),
campuses, grants, support access, timetables (prepare). Students index, staff and inbox keep their
dedicated pages; their header entry becomes labelled.

## People (US4)

| Method | Path | Change | Access |
|---|---|---|---|
| GET | `B/admin/people` | `?q=&show=&filter=without-email\|address-unset\|invited&cursor=` | `ViewPeople` |
| GET | `B/admin/people/{person_id}/edit` | **new**: full page without JS; with `HX-Request` only the form | `ManagePeople` |
| POST | `B/admin/people/{person_id}` | **new**: combined email + form of address; 422 re-renders the form with values; success 303 to the list with its context (htmx: `HX-Redirect`) | `ManagePeople`, guardian-email visibility |

Return context is an allowlist of `q`, `show`, `filter`, `cursor`; no free return URL. Existing
single-field POST routes stay for compatibility.

## Rail (US6)

No route or markup change. `static/css/demo.css`, desktop screens only: the strip is sticky at the
top and 48 px tall; shell and main minimum heights and the rail's height and sticky offset subtract
48 px; rail section headings use `--mb-caption-line`.
