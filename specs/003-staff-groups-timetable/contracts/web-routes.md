# Web routes contract: 003 Staff, groups and weekly timetable

Server-rendered pages served by the Rust Worker (Askama + htmx). This is the web counterpart of
[openapi.yaml](openapi.yaml): URLs, what each page shows, who may open it, and the one JavaScript island.
Everything in [001 web-routes](../../001-school-workspace-access/contracts/web-routes.md) "Conventions"
applies and is not repeated: Arabic RTL document, context in the URL, 403 page with no data, forms that work
without JavaScript, htmx fragments on `HX-Request`, same-origin checks on unsafe methods, CSP, and the
30 KB compressed JavaScript budget.

UI components are cited by their number in
[009 components](../../009-design-system/contracts/components.md).

## Conventions (003)

- **Roles**:
  - "Office" means `director` or `administrator`. The role in the URL is the person's own active role,
    so office pages are `/s/{slug}/director/office/…` or `/s/{slug}/administrator/office/…`. In the
    tables `{role}` stands for that.
  - Teacher pages live under `/s/{slug}/teacher/…`, student pages under `/s/{slug}/student/…`, guardian
    pages under `/s/{slug}/guardian/child/{studentId}/…`.
- **Dates and times** are shown in the school timezone, with the school's digit system, month names and
  calendar (001 settings). The week starts on the school's first teaching day; weekend days are hidden
  unless a programme teaches them or the week holds a session on that day. *Amended 2026-12-20 (039 FR-010,
  FR-017)*: an extra session on a weekly rest day shows that day in every week view. A form's date field is `ui::date` (#9, native `<input type="date">`
  without JavaScript).
- **Date ranges are half-open** (`[starts_on, ends_on)`, as in 001, 002 and 004). Range fields on forms (year, term,
  holiday, special timetable, staff end) ask for the last covered day ("حتى"); the handler stores
  `ends_on = last day + 1`, and pages show `ends_on − 1` back as "حتى".
- **Times of day** (slot start and end, availability windows, a one-off time change) use a `time` field: #4 with
  `kind="time"`, a native `<input type="time" step="300">`, 5-minute steps. 009 has no such variant yet; 003 asks
  for it (plan, "003 needs from 009") and renders the same field from tokens until then.
- **Reasons**: every end, cancel, withdraw, override or transfer opens a dialog (#35) with a required
  reason of at least 3 characters. *Amended 2026-12-20 (039 FR-004, FR-026)*: for an extra one-off session,
  the reason in the add form and in the edit and cancel dialogs is optional.
- **Drafts are office-only.** A teacher, student or guardian request for any draft URL is a 403. Family and
  teacher pages read published sessions only.
- **No phone number or pay data** appears on any page of this feature, except the staff phone number, which
  is rendered only for holders of `contact_visibility` and for the staff member's own record (the number is
  002's `contact_numbers` row of the staff member's person, read through `app.reveal_contact_number`).
- **Problems** (clash, not assigned, stale revision) come back as a form error (#40) or a banner (#33) with
  the localised message; the page never shows a raw code.
- **Empty states** (#37) for every list: no groups, no staff, no slots, nothing today.
- **Phone widths**: tables (#31) turn into list rows (#22) below 600 px; the timetable editor becomes the
  day-by-day list described below.

## Office pages

### Calendar and structure (US1)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/calendar` | Academic years with terms, holidays and closures (drafts marked مسودة), programmes, rooms, in tabs | FR-001–FR-003 | #18, #22, #24, #9 (range) |
| `POST /s/{slug}/{role}/office/calendar/years` · `…/years/{id}` | Create or change a year | FR-001 | #4, #9 |
| `POST /s/{slug}/{role}/office/calendar/years/{id}/terms` · `…/terms/{termId}` | Add or change a term; overlap and taught-session errors shown on the field | FR-001 | #9 |
| `POST /s/{slug}/{role}/office/calendar/exceptions` · `…/{id}` | Draft and change a holiday or closure, or discard a draft. A draft is published from the drafts-to-publish page (US5) | FR-001, FR-014 | #9 (range), #8 |
| `POST /s/{slug}/{role}/office/calendar/exceptions/{id}/withdraw` | **US5.** Withdraw a published holiday or closure (reason); the sessions it cancelled return | FR-014 | #35 |
| `POST /s/{slug}/{role}/office/programmes` · `…/{id}` | Create, rename, set teaching days (day checkboxes), enable or disable | FR-002 | #10, #12 |
| `POST /s/{slug}/{role}/office/rooms` · `…/{id}` · `…/{id}/archive` | Create, rename, archive; campus select only if the school has campuses | FR-003 | #4, #8 |

### Staff (US2)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/staff` | Directory: name, title, kind, the person's system roles (001 memberships), active dates, current groups. Search with Arabic normalisation; filters for kind and "active on" | FR-004 | #31, #7, #24 |
| `GET /s/{slug}/{role}/office/staff?q=` | htmx fragment: table body rows (`hx-trigger="input changed delay:250ms"`) | FR-004 | |
| `GET /s/{slug}/{role}/office/staff/new` · `POST …/staff` | Add a staff member from an existing person or a new one; occasional and external require an end date. With invitation management permission, choose an app role instead of adding without login. A failed commit returns a localized 500 asking the user to check the directory; the server does not retry. If the operator resubmits the same submission ID after a committed save, the POST redirects to the saved employee without reissuing mail. | FR-004, FR-006, FR-022, FR-023 | #4, #8, #9 |
| `GET /s/{slug}/{role}/office/staff/{id}` | Details: dates, assignments, weekly availability grid, and the phone number (not emitted without `contact_visibility`) | FR-004, FR-005 | #30, #22 |
| `POST /s/{slug}/{role}/office/staff/{id}` | Change title or kind | FR-004 | #4 |
| `POST /s/{slug}/{role}/office/staff/{id}/end` | End from a date, with reason; the result banner says how many future sessions now need a teacher | FR-004 | #35, #33 |
| `POST /s/{slug}/{role}/office/staff/{id}/availability` | Replace weekly windows (rows of day, from, to) | FR-004 | #8, #4 |
| `POST /s/{slug}/{role}/office/staff/{id}/contact` | Set the phone number (needs `contact_visibility`; runs 002's number change, so the old number stays in the history) | FR-005 | #4 |

### Groups and rosters (US3)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/groups` | Groups by academic year and programme; student count against capacity | FR-008 | #31, #7, #25 |
| `POST /s/{slug}/{role}/office/groups` · `…/{id}` · `…/{id}/archive` | Create for a programme and academic year with optional activity dates, change label or capacity, archive (refused while the group has sessions from today) | FR-008 | #4, #8, #35 |
| `GET /s/{slug}/{role}/office/groups/{id}` | Group page: teachers with dates, roster as of a chosen date, membership history | FR-008–FR-010 | #30, #31, #9 |
| `POST /s/{slug}/{role}/office/groups/{id}/teachers` · `/teaching-assignments/{aid}/end` | Assign a teacher, including a past start during a still-active staff stint; redisplay the populated form with localised validation feedback on refusal. End an assignment from today or later (reason). | FR-008, FR-008c | #8, #9, #35 |
| `POST /s/{slug}/{role}/office/groups/{id}/enrolments` | Add one or more students (`student_ids`) from a date (FR-010a). Over capacity: the form comes back with a warning banner (#33) and a required reason field; sending it again overrides | FR-009, FR-010 | #7 (student search), #33, #5 |
| `POST /s/{slug}/{role}/office/enrolments/{id}/end` | End a membership from a date (reason) | FR-009 | #35 |
| `GET/POST /s/{slug}/{role}/office/enrolments/transfer` | Move a student to another group from a date; shows what stays in the old group | FR-009 | #8, #9, #5 |
| `GET /s/{slug}/{role}/office/students/{studentId}/groups` | A student's group history, linked from the 002 student page | 002 FR-019 | #22 |

### Timetable (US4, US5)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/timetables` | Versions: the current regular timetable, the draft (if any), special timetables with dates, history. Buttons: new draft from current, new special timetable | FR-011, FR-014 | #22, #24, #25 |
| `POST /s/{slug}/{role}/office/timetables` | Create a draft (blank or cloned) of kind regular or special | FR-011, FR-014 | #13, #9 (range), #8 |
| `GET /s/{slug}/{role}/office/timetables/{id}` | **Editor.** Week grid on desktop; day-by-day list on phones and without JavaScript. A banner (#33) lists warnings: availability, student overlaps, no teacher | FR-011, FR-012 | see below |
| `GET /s/{slug}/{role}/office/timetables/{id}/day/{weekday}` | htmx fragment: one day's slots as list rows (the no-JS and phone editor body) | FR-011 | #18, #22 |
| `POST /s/{slug}/{role}/office/timetables/{id}/slots` | Add a slot. A clash returns the form with a field-level message naming what is booked (group, room or teacher, and when); a missing assignment offers "assign this teacher and continue" | FR-011, FR-012 | #40, #33 |
| `POST /s/{slug}/{role}/office/timetable-slots/{slotId}` | Change a slot (sends `revision`); used by the form and by the grid island | FR-011 | |
| `POST /s/{slug}/{role}/office/timetable-slots/{slotId}/remove` | Remove from the draft | FR-011 | |
| `POST /s/{slug}/{role}/office/timetables/{id}` · `…/discard` | Change label or dates; discard a draft | FR-011 | #35 |
| `GET /s/{slug}/{role}/office/timetables/{id}/publish` | **Publish preview**: slot changes before and after, affected teachers and groups, counts of students and guardians, session counts, blocking items and warnings | FR-013 | #31, #25, #33 |
| `POST /s/{slug}/{role}/office/timetables/{id}/publish` | Publish after the preview; shows the generation progress banner until the last window is done | FR-013, FR-014 | #35, #33, #34 |
| `POST /s/{slug}/{role}/office/timetables/{id}/withdraw` | Withdraw a published version that has not started (reason) | FR-014 | #35 |

**The editor, in detail.**
- **Without JavaScript and on phones**: tabs for the days (#18) starting from the school's first teaching
  day; each shows the day's slots in time order as rows (#22) with group, teacher, room and time, and a
  "إضافة حصة" button that opens a sheet (#36) with the slot form. Every action is a normal form POST;
  with htmx the server returns only the day fragment.
- **On desktop with JavaScript**: the week grid (`ui::week_grid`, a feature-local composition of 009 tokens)
  with a column per teaching day and rows by time. The island `static/js/timetable-grid.js` (target
  ≤ 4 KB compressed) adds:
  - dragging a slot to a new day or time and dragging its bottom edge to resize, snapping to 5 minutes;
  - Arrow keys to move a focused slot and Shift+Arrow to resize it, announced in an `aria-live` region.
  Each gesture sends the same request as the form. On a clash, the server's message appears in a toast
  (#34) and the slot returns to its place. The island contains no timetable rules.
- **JavaScript on this page**: htmx (~15 KB) + `date-picker.js` (~2 KB) + `toast.js` (~1 KB) +
  `timetable-grid.js` (≤ 4 KB) ≈ 22 KB compressed, within the 30 KB budget. The island is loaded only on
  the editor page.
- **Grid colours**: neutral surfaces and `main_tint` for the selected slot; clash and warning marks use the
  banner hues plus an icon and a word, never colour alone.

### One-off changes and publishing on their own (US5)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/sessions?from=&to=&group=&teacher=&room=` | Day or week list of sessions with status (مجدولة · معدّلة · ملغاة); filters; each row has a "تعديل" action | FR-014 | #13 (day/week), #22, #24, #7 |
| `POST /s/{slug}/{role}/office/sessions/{id}/changes` | Draft a change of room, time or teacher, a cancel, or a restore, with reason (dialog) | FR-014, FR-015 | #35, #8 |
| `POST /s/{slug}/{role}/office/sessions/new` | Draft an extra one-off session | FR-014 | #8, #9, #5 |
| `GET /s/{slug}/{role}/office/changes` | **Drafts to publish**: drafted session changes and calendar exceptions with checkboxes, a count badge in the nav (#25), and "معاينة ونشر" | FR-014 | #10, #22, #25 |
| `POST /s/{slug}/{role}/office/changes/{id}/discard` | Discard a drafted change | FR-014 | |
| `GET /s/{slug}/{role}/office/changes/preview` · `POST …/publish` | Preview for the chosen drafts (same layout as the timetable preview), then publish them together as one publication | FR-013, FR-014 | #31, #35 |
| `GET /s/{slug}/{role}/office/publications` · `…/{id}` | Publication history with counts and generation progress | FR-013 | #22 |

### Today (US6, FR-020)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/today` | Groups that meet today in time order, with room and teacher; a banner for a holiday or closure; the list of sessions that lack a teacher or whose teacher has left, each linking to its change dialog | FR-020 | #22, #33, #24 |

The director's and administrator's homes (001 role homes) embed the same data. 003 fills these 001
`HomeSection` ids: `todays_groups` (director, "الأفواج اليوم", with the sessions that lack a teacher), `timetable`
(administrator, "الجدول"), `next_session` (teacher) and `todays_classes` (student). They link to
`…/office/today` and `…/office/timetables`. All four ids already exist in 001's `HomeSection.id` enum, so 003
adds nothing to it and only fills the sections.

### API-only operation: `GET /staff/free`

`GET /m/{membershipId}/staff/free?date=&start_time=&end_time=` (staff active and free at a time, from
`db::timetable::free_teachers`) has **no web page in 003**. No 003 story asks the office to search for a free
teacher: the timetable editor already blocks a clash and warns about availability, and the only consumer is
feature 004. 004's cover desk page builds its options in-process (`db::timetable::free_teachers` where it
fits, with its own absence checks: 004 T070, research R16), so it never calls this endpoint over HTTP. The
endpoint is the API form of the same rule for 004's Android cover desk (constitution: parity is by API). It is
open to the office only, and 004 adds its own absence and clash checks on top.

## Teacher pages (US6)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/teacher/` | Home: the **next session first** (group, time, room), then the rest of today. The `registers_due` section is filled by 004 and notices by 005 | FR-018, SC-005 | #22, #23 |
| `GET /s/{slug}/teacher/schedule?week=` | The teacher's week: today and the week, changed and cancelled sessions marked. Cover sessions appear without any 003 change once 004 replaces `app.session_teacher_of_record`, which the week reads | FR-018 | #13, #22, #24 |
| `GET /s/{slug}/teacher/groups` · `…/groups/{id}` | Groups with a current teaching assignment, and the roster as of today (names only) | FR-008 | #22, #31 |
| `GET /s/{slug}/teacher/me` | The teacher's own staff record: availability and, since it is their own, the phone number | FR-004 | #30 |

A teacher requesting another group, another staff record, any draft, or the staff directory gets the 403 page.

## Student and guardian pages (US6)

| Method & path | Purpose | Spec | Components |
|---|---|---|---|
| `GET /s/{slug}/student/` | Home: today's classes (`todays_classes`: time, group, room, teacher name) | FR-019 | #22 |
| `GET /s/{slug}/student/schedule?week=` | The student's own week | FR-019 | #13, #22 |
| `GET /s/{slug}/guardian/child/{studentId}/schedule?week=` | The child's week; 403 if the person has no active link to the child (002), re-checked on every request. Room, time and cancellation changes carry a visible mark and the usual value ("الغرفة ٣ بدل ٢") | FR-019 | #13, #22, #24 |

Families see published sessions only: no drafts, no holiday-cancelled sessions as rows (a holiday appears
as a banner on its days), and no teacher phone numbers. The guardian home (001) links each child to this
page.

## Marking changes (FR-019)

On every family and teacher list, a session whose room, time or teacher differs from the usual timetable
shows a status chip (#24 `neutral`) "معدّلة" and a second line with the usual value; a cancelled one shows
"ملغاة" with the reason text for an office cancellation. The word is always present, so colour is never the
only signal.

## htmx fragments

| Fragment | Trigger | Returns |
|---|---|---|
| `GET …/office/staff?q=` | Typing in the search box | Table body rows |
| `GET …/office/timetables/{id}/day/{weekday}` | Day tab, or after any slot action | The day's slot rows and the warning banner |
| `POST …/office/timetables/{id}/slots`, `POST …/office/timetable-slots/{slotId}` | Slot form or grid gesture | The updated day (or grid) fragment, with `HX-Trigger: toast` on success or a clash |
| `GET …/office/groups/{id}?on=` | Changing the roster date | The roster table |
| `GET …/office/sessions?…` | Filters or date change | The session list body |
| `GET …/office/publications/{id}` | Polled every 5 seconds while generation is pending | The progress banner, which stops polling when done |
