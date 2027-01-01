# 067 · Unified weekly timetable and overview: mockup notes

Status: approved by the founder on 2027-01-01 (round 2). Open `index.html` over HTTP from the repo root. Every frame is live: toggle between week overview and day focus, click any day header, open the 5-lesson cluster modal, step weeks, switch subject filters, or edit lessons inside group and regular timetables. All schools, teachers, groups, and rooms are fictional. Today is Friday 1 January 2027.

## Decided, founder, round 2

- Approved with zero annotations. Ready for `/speckit-specify` (`067-timetable-weekly-overview`).

## Decided, founder, round 1

- Overall layout, whole-week overview, cluster modal, day focus, segmented week selector, and unified screens approved with one change: move the group timetable version selector (`الجدول الحالي` / `مسوّدة رمضان`) out of the pills above the panel and into the toolbar dropdown slot where the global table shows the group/teacher/room picker.

## The problem

After 066, the office week view forces one day wide whenever any time slot holds three or more concurrent lessons, collapsing the other six days into narrow 70px strips. Staff lost the week overview at a glance.

The product also carries three separate timetable renderers: `week_axis` on the office week and drafts, the legacy `of-week` table on group and regular timetables, and `wg::week_grid` on teacher, room, and family views. Editing works only on the `week_axis` screens.

Finally, PR #196 introduced a clean segmented week selector (`.of-week-nav`) on the group timetable, while leaving a long Gregorian and Hijri date sentence beside it.

## The proposal

1. **Whole-Week Overview by default, Day Focus on demand.** Equal 7-day columns sit side by side. One or two overlapping lessons draw as cards. Three or more overlapping lessons collapse into a cluster card showing the lesson count, time range, first two group names, and small dots for modified, cancelled, or extra sessions. Clicking a cluster card opens a centered modal listing every lesson inside it, each editable in place, with a button to zoom that day. Staff can also switch directly between `الأسبوع` and `تركيز يوم` in the toolbar or click any day header.
2. **Compact segmented week selector everywhere.** Every dated timetable uses `.of-week-nav` (`الأسبوع السابق`, `هذا الأسبوع`, `الأسبوع التالي`) without the long week-range sentence. Day headers carry the short dates, and a small month/year pill appears only when viewing a week other than the current week.
3. **One timetable component across all screens.** Office week, group, teacher, room, regular timetable, draft, teacher self-view, and guardian view all render with `week_axis`. Editable office screens share the same 066 modals and drag gestures. Teacher and guardian views stay read only.

## Screens drawn

- Office main week (`/office/timetables`): Whole-Week Overview, 5-lesson cluster modal, Day Focus on Friday, next-week state, and filtered single-teacher state.
- Office record pages: Group timetable (plus direct 066 edit modal), Teacher timetable (with unavailable hours hatched), and Room timetable.
- Regular timetable (`/office/timetables/regular`) and Ramadan draft (`/office/timetables/{id}`), both using the unified scale grid and overview/focus switch.
- Read-only web views: Teacher (`جدولي`) and Guardian (with child switcher pills).
- Android and iPhone parity frames: Office group timetable, office regular timetable, and guardian timetable.

## What is replaced

- Forced `one_open` collapse inside `crates/app/src/schedule.rs` (`week_axis`).
- Legacy `of-week` table in `crates/app/templates/schedule/subject_week.html` and `crates/app/templates/office/timetables.html`.
- Legacy `wg::week_grid` in `crates/app/templates/schedule/week.html`, `subject_week.html`, and `teacher_group.html`.
- Verbose bilingual week-range sentence next to `.of-week-nav`.

## What the product already gives

- `week_axis`, overlap lane layout, and drag-and-drop island (`static/js/timetable-grid.js`) from 066.
- 066 change, swap, cancel, and undo endpoints and dialogs.
- `.of-week-nav` / `.of-week-btn` segmented control styles in `static/css/components/office-redesign.css`.
- Subject week access checks in `crates/app/src/web/subject_week.rs`.

## Entry points

- Office sidebar `الجدول` -> `/office/timetables` (default Whole-Week Overview).
- Group page tab `الجدول` -> `/office/groups/{id}/timetable`.
- Teacher page tab `الجدول` -> `/office/staff/{id}/timetable`.
- Room page tab `الجدول` -> `/office/rooms/{id}/timetable`.
- Office `النسخ والمسوّدات` -> Regular timetable `/office/timetables/regular` and prepared drafts `/office/timetables/{id}`.
- Teacher `جدولي` and Guardian `الجدول` (read only).

## Open product questions

1. **Default mode on the office week?** Recommended: Whole-Week Overview. Staff can zoom any day in one click; optionally remember the choice per user later if requested.
2. **Cluster card click behavior?** Recommended: open a centered modal listing the lessons with direct edit links and a `تكبير يوم [اليوم]` button, instead of immediately collapsing the week.
3. **Date range text on the week bar?** Recommended: remove the verbose sentence and rely on day header dates, showing a small month/year pill only outside the current week.
4. **Regular timetable edits?** Recommended: apply straight to `كل أسبوع` without showing the `هذه المرة فقط` choice, keeping effective-date history under Constitution IV.
5. **Student timetable on the office side?** Recommended: move it to the same read-only `week_axis` grid in the same change so legacy `wg::week_grid` can be removed.
6. **Phone behavior for week overview vs day focus?** Recommended: phones keep the single-day list with the 7-day count strip and adopt the compact segmented week bar. Android and iPhone share the same change.

## Checklist for the spec

- Demo seed coverage: verify the demo school includes at least one slot with 3+ concurrent lessons so cluster cards and Day Focus appear in demos and automated tests.
- Demo mailbox port: no new outbound channels; reuses 066 delayed notification and demo mailbox behavior.
- Android and iPhone parity (017 FR-003): update `WeekTimetable.kt`, `SubjectWeekScreen.kt`, `FamilyWeek.kt`, and matching SwiftUI views to adopt the compact segmented week bar and 7-day count strip.
- MCP parity: keep `timetable_week_get` returning the week data needed by all views; no breaking change required.
- Push events: unchanged (reuses 066).
- Access tests: verify read-only roles (teacher, guardian, student) cannot invoke edit dialogs or POST routes from group, teacher, room, or regular timetable URLs, and verify cross-school isolation on every unified route.
- History preservation (Constitution IV): regular timetable edits create effective-dated records rather than mutating past weeks.
