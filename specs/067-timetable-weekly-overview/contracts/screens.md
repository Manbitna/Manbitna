# Screen & Route Contracts: Unified weekly timetable and overview (067)

## Shared query parameters (web)

| Parameter | Values | Default | Behavior |
|---|---|---|---|
| `week` | `YYYY-MM-DD` | Week containing today | First day of the 7-day window (ignored on recurring regular timetable and drafts) |
| `view` | `week`, `focus` | `week` | `week` = equal 7-day overview with clusters; `focus` = one wide day plus 6 narrow strips |
| `day` | `1..7` (ISO weekday) | Today (or first teaching day) | Active day in `focus` mode and narrow-screen day picker |
| `subject` | `school`, `group:{id}`, `teacher:{id}`, `room:{id}` | `school` | Filter on office week, regular timetable, and drafts |
| `version` | `published` or draft UUID | `published` | Office group timetable only; ignored for non-office viewers; unknown draft returns 404 |
| `cluster` | `{weekday}-{startMin}-{endMin}` | none | Opens centered cluster modal for that overlap group |
| `return_to` | validated same-school timetable path | origin | Returns user to originating timetable after edit, confirm, cancel, or undo |

## Desktop web screens

| Screen | Route | Leading toolbar slot | View switch | End toolbar slot | Editable? | Notes |
|---|---|---|---|---|---|---|
| Office main week | `/s/{slug}/{role}/office/timetables` | Subject filter (`كل المدرسة`, groups, teachers, rooms) | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | Yes (066 drag + modals) | Default `Overview` with cluster cards |
| Office group timetable | `/s/{slug}/{role}/office/groups/{id}/timetable` | Version dropdown (`الجدول الحالي` / open drafts; omitted if no draft) | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | Yes on published (066); draft preview read-only | No version pills above panel; `إضافة حصة` pre-fills group |
| Office teacher timetable | `/s/{slug}/{role}/office/staff/{id}/timetable` | Version dropdown (`الجدول الحالي` / open drafts; omitted if no draft) | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | Yes on published (066); draft preview read-only | Hatches `staff_availability` unavailable hours; `إضافة حصة` pre-fills teacher |
| Office room timetable | `/s/{slug}/{role}/office/rooms/{id}` | Version dropdown (`الجدول الحالي` / open drafts; omitted if no draft) | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | Yes on published (066); draft preview read-only | `إضافة حصة` pre-fills room |
| Office regular timetable | `/s/{slug}/{role}/office/timetables/regular` | Subject filter | `الأسبوع` / `تركيز يوم` | Recurring count (`N حصة متكررة · M مجموعة`) | Yes (`Scope::Weekly` locked) | No date stepper; hides `هذه المرة فقط`; effective-dated history |
| Office prepared draft | `/s/{slug}/{role}/office/timetables/{id}` | Subject filter | `الأسبوع` / `تركيز يوم` | `أوقات الحصص` button | Yes (draft only) | Retains change bar, warnings, and publish flow |
| Teacher self-view (`جدولي`) | `/s/{slug}/teacher/schedule` | None | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | No (header keeps `إضافة حصة إضافية`) | Read-only scale calendar |
| Teacher group week | `/s/{slug}/teacher/groups/{id}` | None | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | No | Read-only scale calendar |
| Guardian child timetable | `/s/{slug}/guardian/child/{id}/schedule` | None | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | No | Child switcher pills above panel |
| Student / office student timetable | `/s/{slug}/{role}/students/{id}/timetable` | Version dropdown for office only (when open drafts exist); None for non-office | `الأسبوع` / `تركيز يوم` | Compact `.of-week-nav` | No | Read-only scale calendar; overlap label preserved |

## Toolbar visual rules

- Single row on desktop (`flex-wrap` on narrow widths).
- Active `الأسبوع` / `تركيز يوم` segment and active `هذا الأسبوع` button use `--mb-main-tint` and `--mb-main-text` (never solid black).
- RTL arrow direction: `الأسبوع السابق` on the right with right-pointing arrow (`→`), `الأسبوع التالي` on the left with left-pointing arrow (`←`).
- No verbose Gregorian/Hijri date-range sentence beside `.of-week-nav`.
- Optional compact `month_tag` pill displays only when `is_current` is false.

## Cluster modal contract

- Centered `<dialog class="sheet">` on desktop; bottom sheet below 600px. Never a side drawer.
- Header: `N حصص متزامنة`, subtitle `{day} {short_date} · {start}–{end}`, close button.
- Body: uniform rows ordered by `(start, end, group)` displaying group name, time, teacher, room, and state chip (`معدّلة`, `ملغاة`, `إضافية` where applicable).
- Row click: opens 066 lesson action modal (office) or session page (non-office when permitted).
- Footer: `تكبير يوم [اليوم]` button (desktop only, links to `?view=focus&day={weekday}`) at start; `إغلاق` at end.

## Access & negative rules

- Directors and administrators alone may open drafts, see the group version dropdown, view teacher unavailability hatching, inspect room/teacher occupancy clashes, or invoke edit actions.
- Teachers, guardians, and students receive 404 on `/office/...` timetable routes, drafts, and unknown/other-school subject IDs, revealing nothing about existence.
- `return_to` validation rejects external URLs, other schools, and non-timetable paths.

## Android and iPhone parity

| Screen | Android | iPhone | Contract |
|---|---|---|---|
| Office main week | `OfficeDayScreen.kt` | `OfficeDayView.swift` | Compact 3-part segmented week bar + 7-day strip with `lessonCount` + single-day list + 066 edit sheet |
| Office group / teacher / room timetable | `SubjectWeekScreen.kt` | `SubjectWeekView.swift` | Same compact week bar + count strip + version picker (group with drafts) + 066 edit sheet for office |
| Office regular timetable | `OfficeDayScreen.kt` (`regular=true`) | `OfficeDayView.swift` (`regular=true`) | Omits week stepper; recurring weekday strip with counts; edit sheet locked to `weekly` |
| Teacher self-view | `TeacherWeekScreen.kt` | `SubjectWeekView.swift` | Compact week bar + count strip + read-only cards |
| Guardian / student timetable | `FamilyWeek.kt` | `FamilyWeekView.swift` | Compact week bar + child switcher + count strip + read-only cards |

Both platforms keep identical Arabic/French/English Fluent strings and obey `DESIGN.md` Phone screens rules (one row of buttons, school-tinted selected segment, no stacked drawers).
