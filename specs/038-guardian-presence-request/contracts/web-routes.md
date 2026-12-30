# Web routes: 038

Server-rendered (Askama + htmx), same prefix as every role page: `/s/{slug}/{role}/…`. Dialogs are a
centred modal on desktop and a bottom sheet on narrow screens; no side drawer (FR-038). Every route
re-checks access at read; office routes answer only request handlers (FR-005).

## Office (director, administrator)

| Method | Path | Page or fragment | Spec |
|---|---|---|---|
| GET | `/s/{slug}/{role}/students/{id}/presence/new?urgency=urgent\|non_urgent&guardian={gid}` | Compose modal from the band action or a guardian row | FR-001–FR-008 |
| POST | `/s/{slug}/{role}/students/{id}/presence` | Send; redirects to tracking | FR-001–FR-008 |
| GET | `/s/{slug}/{role}/presence` | Open requests list (rows one line) | FR-021 |
| GET | `/s/{slug}/{role}/presence/{rid}` | Tracking page of one pupil request, with history | FR-021, FR-032 |
| GET | `/s/{slug}/{role}/presence/groups/{gid}` | Group tracking: counts, rows by what needs action | FR-021 |
| GET | `/s/{slug}/{role}/presence/groups/{gid}/print` | Printable collection list, no reason; appends `printed` | FR-025 |
| POST | `/s/{slug}/{role}/presence/{rid}/remind?back=` | Remind outstanding; the answer says how many were reminded and how many need a call | 005 FR-019, FR-065 |
| GET/POST | `/s/{slug}/{role}/presence/{rid}/handover?back=` | «سُلِّم» modal: who collected. `back` (`<group id>?<view and search>`), also taken by the call sheet, returns to the group list | FR-025, FR-065 |
| GET/POST | `/s/{slug}/{role}/presence/{rid}/cancel` | Cancel modal with reason | FR-026 |
| POST | `/s/{slug}/{role}/presence/{rid}/close` | Close a non-urgent request | data model |
| — | existing call sheet, opened with `purpose=presence_request&request={rid}` | Calls and outcome | FR-024 |

### Changes to existing office pages

- `cover_cancel_confirm` (004): removed on 2026-12-29; the direction uses the one confirmation of FR-047, and nobody
  else cancels from the desk (FR-048).
- `office/today.html` («حصص اليوم»): urgent strip above the table and a rail badge while an urgent
  request is open; the cancelled row shows «ملغاة» and one link «ردود الأولياء n/m» (FR-022, FR-023).
- Student record: «طلب حضور وليّ الأمر» is the first page-header action and the running-request banner,
  with «ردود الأولياء n/m», sits above the tabs, both on every tab; on the guardians tab, per-row «اطلب
  الحضور» beside «اتصال» in a fixed end column (FR-022).
- Office home: the foundation renders the three card types (FR-046); 038 adds no block of its own.

## Cancelling a session *(added 2026-12-22; FR-047 to FR-062)*

| Method | Path | Page | Who | Spec |
|---|---|---|---|---|
| GET | `/s/{slug}/{role}/sessions/{id}/cancel` | Confirmation: session, reason, call the guardians, notice. Writes nothing | Direction; the session's own teacher | FR-047 to FR-056 |
| POST | same | Cancels, then opens the session's own page with a banner, or the group tracking when guardians were called | same | FR-047, FR-061 |
| POST | `/s/{slug}/{role}/sessions/{id}/restore` | Restores | Direction | FR-059 |
| GET/POST | `/s/{slug}/{role}/sessions/{id}/call-guardians` | Group request after a cancellation; POST redirects to group tracking | Direction | FR-057 |
| GET | `/s/{slug}/{role}/office/timetables/{tid}/slots/{slot}/cancel` | Choice of date for a weekly slot, next session chosen; continues to the confirmation | Direction | FR-051 |

A refusal re-renders the confirmation with what was chosen. 409 when the session changed or is already
cancelled, 403 when the person may not cancel it, 404 for a session they may not see.

Pages that gain the action (FR-052): `office/today`, the office home table, `office/sessions`, the weeks of a
group, teacher and room, `office/timetables` (published), the dated session page, `teacher/schedule`, the
teacher's Home, `extra-sessions`. The cover desk's cancel button opens the same confirmation. The change
form drops its `cancel` option and links here. On wide screens a block of a week carries a corner link; no
new script. The former POST routes that cancelled an extra session are gone: its page links here too.

## Guardian

| Method | Path | Page | Spec |
|---|---|---|---|
| GET | `/s/{slug}/{role}/presence/{rid}` | Request detail (same path, guardian projection) | FR-013–FR-017 |
| POST | `/s/{slug}/{role}/presence/{rid}/answer` | Answer; htmx swaps the answer block | FR-013–FR-015 |
| GET | `/s/{slug}/{role}/presence/{rid}/someone-else` | Someone-else sheet | FR-013 |

Home card and the child-page «طلبات المدرسة» list are rendered by the foundation (005 FR-033) with
038's card partial `templates/presence/_guardian_card.html` and list row `_child_row.html`.
