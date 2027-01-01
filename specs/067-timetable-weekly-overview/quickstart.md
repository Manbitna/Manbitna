# Quickstart Validation Guide: Unified weekly timetable and overview (067)

Runnable end-to-end checks once implementation is complete. Refer to [screens.md](contracts/screens.md), [openapi.yaml](contracts/openapi.yaml), and [data-model.md](data-model.md) for contract details.

## Prerequisites

- Local Postgres database configured with `DATABASE_URL_OWNER` and `MANBITNA_REQUIRE_DB=1` for DB-backed tests.
- Demo school seeded (including at least one slot with 3 or more concurrent lessons in the default current week, plus a mix of modified, cancelled, and extra sessions and an open Ramadan draft).
- Node + Playwright installed under `tests/e2e/` for web browser checks.
- Android and iOS build toolchains for mobile tests.

## Automated checks

Run only targeted suites matching the changed areas (per `AGENTS.md`):

```bash
# Translations
cargo run -p i18n-export && cargo test -p i18n

# Tokens, icons, mobile parity, and CSS/JS budgets
cargo run -p tokens -- build
cargo run -p tokens -- parity
cargo run -p tokens -- budget
# (If npm registry auth prevents build-static.sh locally, verify gzip sizes directly:)
for f in static/css/tokens.css static/css/base.css static/css/components.css static/css/print.css static/js/timetable-grid.js; do
  printf "%-32s %6d B\n" "$f" "$(gzip -c "$f" | wc -c)"
done

# Rust app & unit tests covering schedule, subject weeks, timetable changes, and regular edits
cargo test -p app --test timetable_changes_web
cargo test -p app --test timetable_changes_api

# Access & second-school isolation (requires DB)
MANBITNA_REQUIRE_DB=1 cargo test -p access-tests --test access -- timetable_changes:: demo_template::

# Playwright E2E timetable suite
npx --prefix tests/e2e playwright test tests/e2e/timetable/

# Android & iPhone unit tests covering timetable & subject week views
./gradlew -p android :app:testDebugUnitTest --tests "*Timetable*" --tests "*SubjectWeek*" --tests "*Schedule*"
xcodebuild test -project ios/Manbitna.xcodeproj -scheme Manbitna -only-testing:ManbitnaTests/SubjectWeekModelTests -only-testing:ManbitnaTests/TimetableEditorModelTests
```

## Manual end-to-end validation scenarios

1. **Whole-week overview & cluster modal (US1)**
   - Sign in as director and open `/s/{slug}/director/office/timetables`.
   - Confirm all seven days render at equal width (`1280px` viewport, zero horizontal overflow).
   - Confirm a slot with 3+ concurrent lessons renders as a cluster card showing count, time range, preview names, `+N أخرى`, and status dots with no clipped text.
   - Click the cluster card: verify a centered modal lists all lessons in uniform rows with state chips. Click a row to open the 066 edit dialog directly.
   - Re-open the cluster modal and click `تكبير يوم [اليوم]`: verify that day opens wide with overlapping lessons side by side and the other six days sit beside it as narrow preview strips.
   - Click the active zoomed day header or `الأسبوع` in the toolbar: verify the equal 7-day overview returns.

2. **Compact week selector (US2)**
   - Check office week, group timetable, teacher timetable, room timetable, teacher `جدولي`, and guardian timetable.
   - Confirm every dated view uses the 3-part segmented selector (`→ الأسبوع السابق | هذا الأسبوع | الأسبوع التالي ←`) with zero long Gregorian/Hijri date sentence beside it.
   - Confirm `هذا الأسبوع` carries the school tint on the current week.
   - Step forward to next week: verify day header dates update, the active tint clears, and a compact month/year tag appears. Click `هذا الأسبوع` to jump back and confirm the tag clears.

3. **Group, teacher, and room unified editing (US3)**
   - Open a group timetable that has an open draft (e.g. Ramadan): verify the version dropdown sits in the leading toolbar slot (no pills above the panel). Confirm switching updates the preview and returning to `الجدول الحالي` re-enables editing.
   - Open a group with no open draft: verify the version dropdown is absent.
   - Click a lesson on group, teacher, and room timetables: verify the 066 menu, live clash check, confirmation dialog, and undo toast return cleanly to that originating page.
   - On the teacher timetable, verify hours outside `staff_availability` show distinct diagonal hatching separate from school-wide closed hours.
   - Click `إضافة حصة` from each subject page and verify that subject is pre-filled.

4. **Regular timetable and prepared draft (US4)**
   - Open `/s/{slug}/director/office/timetables/regular`: verify no legacy `of-week` table appears, no date stepper appears, and the toolbar shows the recurring count summary.
   - Edit a lesson on the regular timetable: verify the confirmation dialog omits `هذه المرة فقط`, saves as `كل أسبوع`, and leaves past weeks and submitted registers unchanged.
   - Open a prepared draft: verify the `الأسبوع` / `تركيز يوم` toggle, subject filter, and `أوقات الحصص` control appear and function.

5. **Read-only role views & negative access (US5, FR-027)**
   - Sign in as teacher (`جدولي`), guardian (with 2+ linked children), and student: verify the unified scale calendar and compact week selector render with zero edit grips, edit menus, or version dropdowns.
   - Confirm a teacher still sees `إضافة حصة إضافية` in the header band.
   - Confirm a teacher, guardian, or student requesting `/office/...` timetable routes, draft `version` params, or `regular=true` API returns 404/403 without revealing whether records exist.
   - Confirm cross-school IDs and invalid `return_to` URLs are refused.

6. **Android & iPhone parity (US5, FR-025/026)**
   - On both apps, open office main week, group timetable, regular timetable, teacher self-view, and guardian timetable.
   - Verify the compact segmented week bar (omitted on regular timetable) and 7-day strip showing `lessonCount` per day.
   - Verify tapping a lesson opens the 066 edit sheet on office screens and stays read only for teachers and guardians.

7. **Second fixture school (FR-031)**
   - Repeat steps 1 and 2 on the second fixture school with different weekend days, operating hours, Arabic-Indic digits, and colour palette. Verify weekday order, rest-day shading, digit style, and active tint follow school configuration.
