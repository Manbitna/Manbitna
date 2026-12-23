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
| POST | `/s/{slug}/{role}/presence/{rid}/remind` | Remind outstanding | 005 FR-019 |
| GET/POST | `/s/{slug}/{role}/presence/{rid}/handover` | «سُلِّم» modal: who collected | FR-025 |
| GET/POST | `/s/{slug}/{role}/presence/{rid}/cancel` | Cancel modal with reason | FR-026 |
| POST | `/s/{slug}/{role}/presence/{rid}/close` | Close a non-urgent request | data model |
| — | existing call sheet, opened with `purpose=presence_request&request={rid}` | Calls and outcome | FR-024 |

### Changes to existing office pages

- `cover_cancel_confirm` (004): option block ticked by default, counts, exclusions with cause,
  optional waiting place, guardian text preview; the existing confirm POST carries
  `ask_guardians` and `waiting_place` (FR-009–FR-011). Shown only to request handlers.
- `office/today.html` («حصص اليوم»): urgent strip above the table and a rail badge while an urgent
  request is open; the cancelled row shows «ملغاة» and one link «ردود الأولياء n/m» (FR-022, FR-023).
- Student record: «طلب حضور وليّ الأمر» is the first page-header action and the running-request banner,
  with «ردود الأولياء n/m», sits above the tabs, both on every tab; on the guardians tab, per-row «اطلب
  الحضور» beside «اتصال» in a fixed end column (FR-022).
- Office home: the foundation renders the three card types (FR-046); 038 adds no block of its own.

## Guardian

| Method | Path | Page | Spec |
|---|---|---|---|
| GET | `/s/{slug}/{role}/presence/{rid}` | Request detail (same path, guardian projection) | FR-013–FR-017 |
| POST | `/s/{slug}/{role}/presence/{rid}/answer` | Answer; htmx swaps the answer block | FR-013–FR-015 |
| GET | `/s/{slug}/{role}/presence/{rid}/someone-else` | Someone-else sheet | FR-013 |

Home card and the child-page «طلبات المدرسة» list are rendered by the foundation (005 FR-033) with
038's card partial `templates/presence/_guardian_card.html` and list row `_child_row.html`.
