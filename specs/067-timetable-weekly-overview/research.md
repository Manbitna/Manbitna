# Research: Unified weekly timetable and overview (067)

## R1. Whole-week overview and on-demand day focus in `week_axis`

**Decision**: Replace the automatic `axis.one_open = axis.lanes > 2` collapse in `crates/app/src/schedule.rs` with an explicit `AxisMode` enum (`Overview` as default, `Focus` when `?view=focus` is requested). In `Overview`, group overlapping lessons per day into connected components: any component whose peak lane count is 1 or 2 emits normal `AxisLesson` cards, and any component whose peak lane count is 3 or more emits one `AxisCluster` card spanning from the earliest start to the latest end of that component.

**Rationale**: Automatic collapse hid six days of the week whenever any single hour had three concurrent lessons. Explicit `Overview` keeps all seven columns equal width by default while still preventing unreadable slivers. `Focus` preserves the exact 066 wide-day plus six narrow preview strips layout for busy days, and gives drag-and-drop full access to every overlapping lesson.

**Alternatives considered**:
- Always show all 5 to 8 concurrent cards inside a 130px column: rejected because Arabic group, teacher, and room names become unreadable at 1280px width.
- Hide 3+ overlaps behind an inline expanding `<details>` inside the table (the old 015 approach): rejected by founder during 066 round 2 because inline expansion distorts row heights and breaks the proportional time axis.
- Automatically switch to `Focus` on click of a cluster card without showing the list first: rejected by founder in 067 round 1/2 in favor of a centered cluster modal that supports both 2-click direct editing and a `تكبير يوم [اليوم]` button.

## R2. Cluster modal without exceeding JS or CPU budgets

**Decision**: Render the cluster window server-side as a centered `<dialog class="sheet">` (bottom sheet on narrow web and phones) driven by query parameter `?cluster=<weekday>-<start_min>-<end_min>`, progressively enhanced with htmx swaps targeting `#main`. Zero new drag/modal JavaScript is added to `static/js/timetable-grid.js` (currently 3,650 B gzipped).

**Rationale**: Matches the existing 066 server-rendered dialog pattern (`office/lesson_window.html`), stays well inside the 30 KB compressed JS budget and 10 ms Worker CPU limit, works without JavaScript, and reuses existing focus-trap and Escape-close sheet rules. Each row links directly to the 066 lesson action window (office) or read-only session/register page (authorised non-office), plus a `تكبير يوم [اليوم]` link to `?view=focus&day=<weekday>`.

**Alternatives considered**:
- Client-side JSON modal rendered by `timetable-grid.js`: rejected because it duplicates Arabic formatting, role checks, and status labels in JavaScript and grows the script bundle.
- Side drawer: rejected by founder design rule (centered modal on desktop, bottom sheet on narrow web and phones).

## R3. Compact segmented week selector and unified toolbar

**Decision**: Replace `wg::week_nav` (circle chevrons plus verbose Gregorian and Hijri date sentence) with the shipped `.of-week-nav` three-part segmented bar (`الأسبوع السابق`, `هذا الأسبوع`, `الأسبوع التالي`) across every dated web timetable, removing the long range sentence. Extend `WeekNav` with `is_current: bool` and `month_tag: String` (empty on the current week; compact month and year or cross-month span when off the current week). Standardize the single-row toolbar:
- Start side: subject filter `<select>` (office main week, regular timetable, draft) or version `<select>` (`الجدول الحالي` and open drafts on the office group timetable, moving it out of `nav::views_row` pills per round-1 founder decision), followed by the `[ الأسبوع | تركيز يوم ]` segmented toggle (`--mb-main-tint` active state) and optional `month_tag`.
- End side: `.of-week-nav` on dated screens, recurring lesson/group summary on the regular timetable, or `أوقات الحصص` button on prepared drafts.

In Arabic RTL, `الأسبوع السابق` sits on the start side (right) with a non-mirrored right-pointing arrow (`arrow-right`), and `الأسبوع التالي` sits on the end side (left) with a non-mirrored left-pointing arrow (`arrow-left`), matching the approved PR #196 group timetable bar and 067 mockup.

**Rationale**: Eliminates duplicate date text (day headers already display concise day and month dates), removes visual inconsistency between screens, and keeps the entire toolbar on one compact row at 1280px.

**Alternatives considered**:
- Keeping the Hijri/Gregorian range sentence in a subtitle line below the header: rejected because the founder explicitly asked to remove the long name on the right and keep the selector compact.
- Rendering version switches as pill tabs above the calendar panel: rejected by founder in 067 round 1 annotation in favor of the toolbar dropdown slot.

## R4. Zero database migrations and reusing 066 edit paths

**Decision**: No SQL migrations are needed. Existing `timetable_slots` effective dates (`valid_from`, `valid_to`), `timetable_changes`, `staff_availability`, and `reconcile_window` support every requirement.
- Office subject routes (`/office/groups/{id}/timetable`, `/office/staff/{id}/timetable`, `/office/rooms/{id}/timetable`) render with `week_axis` and wire into `timetable_week.rs` edit endpoints using a validated same-school `return_to` path (checked against an allowlist of office timetable prefixes so open redirects are impossible). Adding a lesson passes the viewed subject as a pre-filled query parameter.
- `/office/timetables/regular` loads the governing regular timetable's recurring slots (excluding one-off session overrides and ignoring active special timetables when reading slots for editing) and locks confirmation scope to `Scope::Weekly`, hiding `هذه المرة فقط`. Confirmed edits go through `db::timetable_changes::apply` with the regular timetable's `id`, preserving effective-dated history per Constitution IV.

**Rationale**: Zero schema risk, no new RLS policies or `APP_CALLABLE_FUNCTIONS` allowlist churn, and one shared domain/DB write path for clashes, swaps, notices, undo, and audit events.

**Alternatives considered**:
- Building a separate regular-timetable editor handler: rejected because duplicating clash, swap, and audit logic risks diverging behavior.
- Adding a user preference column for `view=week|focus`: out of scope per spec assumptions; default is always `week`.

## R5. Teacher unavailable hours on the office teacher timetable

**Decision**: On `/office/staff/{id}/timetable` (office viewers only), load the teacher's weekly availability via existing `db::staff::availability::list` (one extra query; stays within the 5-query target for common pages). Compute complementary unavailable intervals per weekday and pass them via `AxisInput::unavailable` to render subtle diagonal hatching visually distinct from school-wide closed hours.

**Rationale**: The approved mockup shows teacher availability hatching directly on the unified grid so the office sees immediately when a slot is outside the teacher's working hours before dragging or adding a lesson.

**Alternatives considered**:
- Shading only school-wide closed hours on teacher pages: rejected because it hides recorded teacher unavailability that 066 already warns on.
- Exposing availability hatching to guardians or students: rejected for privacy (FR-028).

## R6. CSS and icon budgets via retiring legacy timetable renderers

**Decision**: Current gzipped product CSS is 36,064 B (`tokens.css` 3,423 B + `base.css` 2,022 B + `components.css` 29,524 B + `print.css` 1,095 B), already slightly above the 35 KB constant in `tools/tokens/src/budget.rs` prior to this feature. Unifying every timetable onto `week_axis` allows deleting:
- Legacy `.of-week`, `.of-lesson`, and `.of-lesson[data-many]` rules from `static/css/components/office-redesign.css`.
- Legacy `wg::week_grid` / `.wg-overflow` / `.wg-c2-*..wg-c4-*` / `.wg-step` rules from `static/css/components/schedule.css` once all templates move to `week_axis`.
Add only compact cluster, focus-toggle, and unavailable-hatch rules (reusing existing `--mb-*` tokens and `.of-week-nav`), keeping net product CSS smaller than before and aiming strictly under 35 KB gzipped. Add the three icons (`maximize-2`, `minimize-2`, `layers`) to `design/tokens.json` and regenerate assets via `tools/tokens`.

**Rationale**: Retiring two redundant table layouts offsets the new cluster and toolbar styles and eliminates maintenance drift across three separate CSS blocks.

**Alternatives considered**:
- Leaving legacy `of-week` and `wg::week_grid` CSS in place: rejected because it violates the unification goal and increases stylesheet bloat.
- Raising `CSS_GZIP_MAX` further: deferred; first reclaim unused legacy CSS.

## R7. Android and iPhone parity and additive API delta

**Decision**: Reuse existing `/api/v1/m/{membershipId}/timetable/week` (which already filters by `subject=school|group|teacher|room` and `subjectId`) across mobile office group, teacher, room, and main week screens via `LessonChangeViewModel` / `LessonChangeModel`. Make two strictly additive, backwards-compatible changes:
- Accept optional query param `regular=true` on `GET /api/v1/m/{membershipId}/timetable/week` to return the governing regular timetable's recurring pattern and set optional `scopeLocked: "weekly"` on the response.
- Include optional `lessonCount` (integer) on each day entry in `Week.days` so Android and iPhone render the 7-day strip with counts without client-side recount drift.

Update shared mobile week navigation (`MbWeekNavigator` on iOS; `OfficeDayScreen`, `WeekTimetable`, `SubjectWeekScreen`, `FamilyWeek` on Android) to the three-part compact segmented bar (`السابق | هذا الأسبوع | التالي`, RTL arrows, school tint on current week, compact month tag off current week).

**Rationale**: Published Android and iPhone builds keep working unchanged because all new fields and parameters are optional and additive. Both apps share identical controls and copy (017 FR-003).

**Alternatives considered**:
- Adding a separate `/regular` API endpoint: rejected because `regular=true` reuses the exact same handler, response schema, and auth guard.
- Rendering a 7-column proportional grid on 390px phones: rejected in spec Out of Scope; phones keep the single-day list with the 7-day count strip.

## R8. Demo seed overlap placement and translation catalog

**Decision**: Verify `tools/seed/src/demo/timetable_changes.rs` (currently seeds 8 concurrent sessions on `day(18)`) places at least one 3+ (ideally 5+) concurrent slot in the default current demo week so cluster cards, the cluster modal, and day focus are visible on first load without stepping weeks. Add all new Arabic, French, and English strings to `locales/ar.ftl`, `locales/fr.ftl`, and `locales/en.ftl`, run `cargo run -p i18n-export`, and keep `cargo test -p i18n` green.

**Rationale**: Automated tests and founder demo walks should land immediately on a realistic clustered week with mixed normal, modified, cancelled, and extra sessions.

**Alternatives considered**:
- Leaving the 8-lesson day solely on `day(18)`: risks an empty or sparse default week depending on when a demo visitor opens the site.
