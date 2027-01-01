# Data Model: Unified weekly timetable and overview (067)

## Database changes

None. This feature adds zero migrations, zero tables, zero columns, zero enums, and zero SQL functions. All persistent records reuse existing schema from features 003, 019, and 066:
- `timetables` and `timetable_slots` (effective-dated `valid_from` / `valid_to`)
- `timetable_changes` (append-only change and undo ledger)
- `sessions` (dated instances and one-off overrides)
- `staff_availability` (weekly teacher availability windows)

No new personal-data fields are introduced.

## Server view models (`crates/app/src/schedule.rs`, `crates/app/src/ui.rs`)

### `AxisMode`
Controls how `week_axis` lays out the seven columns on desktop.
- `Overview` (default): equal width for all seven days; overlap groups with peak lanes `>= 3` collapse into an `AxisCluster`.
- `Focus`: selected day expands wide showing every lesson side by side (`AxisLesson`, horizontal scroll above 8 lanes); the other six days become narrow preview strips (`narrow = true`).

### `AxisCluster`
Transient view struct computed per day in `AxisMode::Overview` when a connected overlap component has peak lanes `>= 3`. Not persisted.
- `id`: deterministic key `<weekday>-<start_min>-<end_min>` used in `?cluster=`
- `classes`: placement classes (`wg-h* wg-m* wg-lh* wg-lm*`) spanning earliest start to latest end
- `count`: total lessons in the overlap group
- `time_range`: formatted `start–end` in the school's digits and bidi isolation
- `preview_names`: up to 2 group names (1 when card height is compact)
- `more_count`: `count - preview_names.len()` rendered as `+N أخرى`
- `has_modified`: true if any non-cancelled lesson inside is modified
- `has_cancelled`: true if any lesson inside is cancelled
- `has_extra`: true if any lesson inside is an extra session
- `href`: link opening the server-rendered cluster dialog (`?cluster=<id>`) keeping current query state
- `full`: tooltip / screen reader summary naming count, time span, and included groups

### `ClusterDialog`
Rendered as a centered `<dialog class="sheet">` on desktop (bottom sheet on narrow web and phones) when `?cluster=` matches an overlap group on the displayed week.
- `title`: localised `N حصص متزامنة`
- `subtitle`: day label, concise date, and combined time range
- `rows`: `Vec<ClusterLessonRow>` ordered by `(start, end, group)`
  - `group`, `time`, `teacher`, `room`, `mark`, `mark_tone` (`late`, `absent`, `present`, or empty)
  - `href`: 066 lesson action link for editable office viewers, or read-only session/register link otherwise (empty for families/students without session access)
- `zoom_href`: `?view=focus&day=<weekday>` for the `تكبير يوم [اليوم]` footer button
- `close_href`: current URL with `cluster` removed

### `AxisUnavailable`
Per-weekday complementary intervals computed from `staff_availability` for the office teacher timetable only.
- `weekday`: ISO weekday `1..=7`
- `classes`: placement classes clamped to `[lo, hi]` of the axis, rendered behind lessons with a distinct hatched pattern separate from school-wide closed hours

### `CompactWeekNav` (extending `WeekNav`)
Replaces verbose Gregorian/Hijri labels on every dated timetable.
- `previous`: URL for `week - 7 days`
- `current`: URL for the week containing today
- `next`: URL for `week + 7 days`
- `is_current`: true when today falls inside the displayed 7-day range (controls school tint on `هذا الأسبوع`)
- `month_tag`: empty when `is_current` is true; otherwise compact localised month and year (e.g. `جانفي 2027` or `ديسمبر / جانفي 2027` when crossing a month boundary)

### `ToolbarSelect`
Unified leading `<select>` inside the single-row toolbar.
- `Subject`: used on office main week, regular timetable, and drafts (`كل المدرسة`, grouped by groups, teachers, rooms)
- `Version`: used on any office subject timetable (group, teacher, room, or office student view) only when at least one open draft exists (`الجدول الحالي` plus open drafts); omitted when no draft exists or for non-office viewers

### `TimetableOrigin`
Validated return target passed through 066 edit dialogs and POST forms so edits initiated from group, teacher, room, or regular pages return cleanly to the originating screen.
- Allowed prefixes: `/s/{slug}/{role}/office/timetables`, `/office/timetables/regular`, `/office/groups/{uuid}/timetable`, `/office/staff/{uuid}/timetable`, `/office/rooms/{uuid}`
- Any other value is rejected and defaults to `/office/timetables` (prevents open redirects)

### `RegularScopeLock`
Boolean mode set on `/office/timetables/regular` and API `regular=true`.
- Forces confirmation dialog and apply handler to use `Scope::Weekly`
- Hides the `هذه المرة فقط` radio option
- Applies changes via the governing regular timetable's `id` even if a temporary special timetable covers today

## Mobile API / View-Model additions (additive, backwards compatible)

### `TimetableWeek` (JSON schema `Week`)
- Existing fields unchanged: `from`, `openDay`, `timetable`, `days`, `lessons`, `hours`, `movedAway`, `preparing`, `recent`
- New optional field: `scopeLocked?: "weekly"` (present when queried with `regular=true`)

### `TimetableDay` (item of `Week.days`)
- Existing fields unchanged: `date`, `rest`, `holiday`
- New optional field: `lessonCount?: integer` (total non-holiday lessons on that date, displayed inside the mobile 7-day strip)

## View state transitions

1. `Overview` (default) -> click cluster card -> `Overview` + `ClusterDialog` open.
2. `ClusterDialog` open -> click lesson row -> 066 lesson action modal (office) or session page (non-office).
3. `ClusterDialog` open -> click `تكبير يوم [اليوم]` -> `Focus` on that day, `ClusterDialog` closed.
4. `Overview` -> click `تركيز يوم` or any day header -> `Focus` on that day (today if toggled from toolbar on current week, else first teaching day).
5. `Focus` on day D -> click another narrow day strip or header D2 -> `Focus` on D2.
6. `Focus` on day D -> click `الأسبوع` or header D -> `Overview`.
7. Any state on current week -> click `الأسبوع السابق` or `الأسبوع التالي` -> same mode, new week, `is_current = false`, `month_tag` populated.
8. Any state off current week -> click `هذا الأسبوع` -> same mode, current week, `is_current = true`, `month_tag = ""`.
