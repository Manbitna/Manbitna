# Web routes contract: 039 Exceptional extra session

Server-rendered pages (Askama + htmx). Everything in the 001 and 003 web-routes "Conventions" applies:
Arabic RTL document, context in the URL, 403 with no data, forms that work without JavaScript, htmx
fragments on `HX-Request`, same-origin checks on unsafe methods, CSP, 30 KB JavaScript budget. `{role}` is
`director` or `administrator` ("the direction", spec Terms). No route here adds a navigation item (FR-006).

Founder UI rules: details open in a centred modal on desktop and a bottom sheet below 600 px, never a side
drawer; table rows have one uniform height; selected tabs and segments use the school tint, never ink. The
list's period and state filters use chips with a school-tint selected state, not the shipped `.seg` (whose
ink fill is a product-wide design-system fix outside 039).

## Teacher

| Route | What it does | Spec | Notes |
|---|---|---|---|
| `GET /s/{slug}/teacher/extra-sessions/new?group=&date=` | Add form. `group` given: prefilled and locked. Group list = groups assigned to her on the chosen date | FR-001, FR-004, FR-006 | Teacher is always herself |
| `POST /s/{slug}/teacher/extra-sessions/check` | htmx fragment: the check block under the room field, rendered for a teacher (no room holder, own pupils only) and the free-room chips | FR-011–FR-013 | `hx-trigger="change delay:300ms"` |
| `POST /s/{slug}/teacher/extra-sessions` | Save; re-runs the check; blocks stay on their field and keep the submitted values; success returns to «جدولي» with the banner «أُضيفت الحصة، وأُبلغت الإدارة.» | FR-011, FR-015 | Enqueues notify (R8) |
| `GET /s/{slug}/teacher/extra-sessions/{sessionId}/edit` · `POST …/{sessionId}` | Edit date, time, room, type, note, optional reason; refused after start or once the register has a mark | FR-025, FR-027 | Only sessions she added, while still assigned |
| `POST /s/{slug}/teacher/extra-sessions/{sessionId}/cancel` | Cancel dialog with optional reason | FR-026 | |
| Existing «جدولي» and group pages | New header action «إضافة حصة إضافية»; extra sessions carry the mark | FR-006, FR-017 | Shared templates, see plan "Shared files" |

## Direction

| Route | What it does | Spec | Notes |
|---|---|---|---|
| `GET /s/{slug}/{role}/office/extra-sessions?period=week\|month\|all&filter=unseen\|teachers\|office\|cancelled&week=` | «الحصص الإضافية» daily tab: uniform rows, week summary, header action «إضافة حصة إضافية» | FR-019, FR-024 | New tab in 027's daily tabs |
| `GET /s/{slug}/{role}/office/extra-sessions/{sessionId}` | htmx fragment: modal (desktop) or bottom sheet (narrow): facts, reason or «لم يذكر المعلّم سببًا», full check with names, history, actions | FR-020, FR-035 | Without htmx: a full page |
| `POST /s/{slug}/{role}/office/extra-sessions/{sessionId}/seen` · `POST …/extra-sessions/seen-all` | Mark seen for the current member | FR-021 | |
| `GET /s/{slug}/{role}/office/sessions/new` (003, extended) | Adds type, note, optional reason, the live check with names and the teacher picker (free teachers first); «تأكيد التغيير» or «حفظ المسودّة» | FR-002, FR-014 | 003 page |
| `POST /s/{slug}/{role}/office/extra-sessions/check` | htmx fragment: office check (all names) | FR-011, FR-013 | |
| `POST /s/{slug}/{role}/office/extra-sessions/{sessionId}` · `…/cancel` | Edit (including teacher) or cancel, optional reason | FR-025, FR-026 | |
| `GET /s/{slug}/{role}/admin/settings/extra-session-types` · `POST …` · `POST …/{typeId}` · `POST …/{typeId}/hide` · `…/show` | Session types: rename, add, hide, show; 1–12 active | FR-005a | Mounted beside the school settings page (`crates/app/src/web/admin/settings.rs`); final path follows that router |
| Office home (027) | Two card types in «يحتاج انتباهك»: new extra sessions; needing a decision | FR-045 | Foundation list; no own strip |

## Families and pupils

| Route | What it does | Spec |
|---|---|---|
| Existing child week (003 FR-019, 019) | Mark, type sub-line, note; cancelled style | FR-017, FR-018 |
| Existing notice page (005) | The automatic notice, update and cancel follow-up | FR-028–FR-031 |

## Error codes (field-level, localised)

`extra_group_not_reachable` (403 page, nothing revealed), `extra_teacher_busy`, `extra_group_busy`,
`extra_room_taken`, `extra_holiday`, `extra_outside_window`, `changes-error-outside-term` (003, reused),
`extra_not_editable`, `extra_type_inactive`, `extra_types_limit`.
