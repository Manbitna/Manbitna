# Implementation Plan: Unified weekly timetable and overview

**Branch**: `067-timetable-weekly-overview` | **Date**: 2027-01-01 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from [spec.md](spec.md) and approved round-2 mockups in [design/mockups/067-timetable-weekly-overview/](../../design/mockups/067-timetable-weekly-overview/index.html)

## Summary

Replace the forced single-day collapse in `week_axis` with an explicit whole-week overview (default, seven equal columns, cluster cards for 3+ overlapping lessons opening a centered modal) plus on-demand day focus. Standardize every dated timetable onto the compact three-part segmented week selector (`.of-week-nav`) without the verbose Gregorian/Hijri sentence. Unify group, teacher, room, regular, draft, teacher self-view, guardian, and student timetables onto `week_axis`, wiring office subject and regular screens directly into the existing 066 edit engine with zero database migrations. Update Android and iPhone timetable screens together with additive `regular=true`, `scopeLocked`, and `lessonCount` API fields.

## Technical Context

**Language/Version**: Rust (Cloudflare Workers, Askama + htmx), existing plain JavaScript island (`timetable-grid.js`), Kotlin/Compose, Swift/SwiftUI

**Primary Dependencies**: none new (reuses 003, 019, and 066 crates and components)

**Storage**: PostgreSQL, zero new migrations or schema changes

**Testing**: `cargo test -p i18n`, `cargo test -p app --test timetable_changes_web`, `cargo test -p app --test timetable_changes_api`, `access-tests` (`timetable_changes::`, `demo_template::`), Playwright `tests/e2e/timetable/`, Android/iOS unit tests, `tokens budget` and `tokens parity`

**Target Platform**: Cloudflare Workers Free, evergreen browsers, Android and iPhone apps

**Project Type**: Server-rendered web application with JSON API and two native mobile apps

**Performance Goals**: Common timetable pages within 5 DB round trips; zero new client-side modal JS

**Constraints**: 10 ms CPU, 50 subrequests per request; compressed page JS under 30 KB (`timetable-grid.js` ~3.7 KB); total product CSS strictly under 35 KB gzipped (reclaimed by deleting legacy `of-week` and `wg::week_grid` styles)

**Scale/Scope**: Pilot school (~150 lessons/week, up to 100 groups); busy slots up to 8+ concurrent lessons

## Constitution Check

| Principle | Status | How it is met |
|---|---|---|
| I Arabic first | Pass | All new strings in `locales/{ar,fr,en}.ftl`, RTL-first arrows (`→` previous, `←` next), school digit style and bidi isolation preserved |
| II One tenant | Pass | Zero new tables; existing tenant-scoped reads and validated same-school `return_to` paths; cross-school isolation tested on every unified route |
| III Access | Pass | Office-only edits, drafts, version dropdown, availability hatching, and occupancy clashes; teachers, guardians, and students read only with 404/403 negative tests |
| IV History | Pass | Regular timetable edits apply via 066 `Scope::Weekly` effective-dated slot rows; past weeks, submitted registers, and audit history stay untouched |
| V Money | Pass | Not affected |
| VI Per school | Pass | Honors school weekend order, lesson hours, digit style, timezone, and palette tint; validated on second fixture school |
| VII Phone-first | Pass | Android and iPhone parity delivered together (017 FR-003); no new push/email events (reuses 066 delayed notices and Home card) |
| VIII Simplicity | Pass | No new dependency, migration, queue, or JS framework; retires two redundant legacy timetable renderers |

Passes before and after design. No violations to justify.

## Key decisions

Details and alternatives are recorded in [research.md](research.md).

1. **Explicit `AxisMode` (`Overview` default, `Focus` opt-in)** in `week_axis` with connected overlap groups collapsing at peak lanes `>= 3` into `AxisCluster` cards (R1).
2. **Server-rendered cluster dialog** via `?cluster=<weekday>-<start>-<end>` plus htmx swap, avoiding extra JS bundle growth (R2).
3. **Compact `.of-week-nav` and unified single-row toolbar** removing verbose bilingual week text and moving group version selector into the leading toolbar `<select>` (R3).
4. **Zero migrations**: office subject and regular routes reuse `timetable_week.rs` / `db::timetable_changes` with validated `return_to` and `RegularScopeLock` (R4).
5. **Teacher availability hatching** from existing `db::staff::availability::list` on office teacher views only (R5).
6. **CSS budget neutrality**: retiring legacy `.of-week` and `wg::week_grid` CSS offsets cluster/toggle/hatch styles to keep total product CSS under 35 KB gzipped (R6).
7. **Additive API delta** (`regular`, `scopeLocked`, `lessonCount`) for Android and iPhone parity without breaking published clients (R7).
8. **Demo overlap check & Fluent export** ensuring 3+ concurrent lessons render in the default current demo week (R8).

## Project Structure

### Documentation (this feature)

```text
specs/067-timetable-weekly-overview/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── screens.md
│   └── openapi.yaml
└── tasks.md                 (created by /speckit-tasks)
```

### Source files touched or retired

```text
design/tokens.json                           add maximize-2, minimize-2, layers icons
locales/{ar,fr,en}.ftl                       new view toggle, cluster modal, month tag, regular summary keys
crates/app/src/schedule.rs                   AxisMode, AxisCluster, ClusterDialog, AxisUnavailable in week_axis
crates/app/src/ui.rs                         CompactWeekNav fields (is_current, month_tag); retire unused Grid* types after migration
crates/app/src/timetable_changes.rs          regular=true reader, lessonCount, scopeLocked JSON fields
crates/app/src/api/timetable_changes.rs      additive regular query param & scopeLocked validation
crates/app/src/web/office/timetable_week.rs  Overview/Focus toggle, ?cluster= handler, validated return_to, regular lock
crates/app/src/web/office/timetable.rs       /office/timetables/regular onto week_axis + weekly-locked edits; retire old overview builder
crates/app/src/web/subject_week.rs           group/teacher/room/student onto week_axis, toolbar version dropdown, teacher unavailability
crates/app/src/web/teacher/schedule.rs       teacher self-view onto week_axis + compact week nav
crates/app/src/web/teacher/groups.rs         teacher group week onto week_axis + compact week nav
crates/app/src/web/family/schedule.rs        guardian child timetable onto week_axis + compact week nav
crates/app/templates/components/week_grid.html   cluster card, focus toggle, compact .of-week-nav, cluster modal; retire legacy week_grid macro
crates/app/templates/office/timetable_week.html  single-row toolbar + cluster modal include
crates/app/templates/office/timetable_prepared.html  add view toggle + subject filter
crates/app/templates/office/timetables.html      regular timetable unified onto week_axis (retire legacy of-week table)
crates/app/templates/schedule/subject_week.html  unified week_axis (retire legacy of-week & wg::week_grid branches)
crates/app/templates/schedule/week.html          unified week_axis
crates/app/templates/schedule/teacher_group.html unified week_axis
static/css/components/office-redesign.css    retire legacy .of-week / .of-lesson rules
static/css/components/schedule.css           add cluster/toggle/unavailable rules; retire legacy .wg-overflow / .wg-c2..c4 / .wg-step
android/app/src/main/java/com/manbitna/app/
  timetable/OfficeDayScreen.kt               compact 3-part segmented week bar, 7-day count strip, regular mode
  timetable/LessonChangeViewModel.kt         regular=true & scopeLocked support
  schedule/SubjectWeekScreen.kt              unified week bar, count strip, office edit sheet wiring
  schedule/WeekTimetable.kt, FamilyWeek.kt   compact week bar & count strip
  schedule/TeacherWeekScreen.kt              compact week bar & count strip (read only)
ios/Manbitna/
  UI/Components/WeekNavigator.swift          compact 3-part segmented week bar (RTL arrows, school tint, month tag)
  Pages/Staff/OfficeDayView.swift            7-day count strip & regular mode
  Pages/Schedule/SubjectWeekView.swift       unified week bar, count strip, office edit sheet wiring
  Pages/Family/FamilyWeekView.swift          compact week bar & count strip
tools/seed/src/demo/timetable_changes.rs     ensure 3+ concurrent slot sits in default current demo week
tests/e2e/timetable/                         update & add overview, cluster modal, focus toggle, unified edit specs
crates/app/tests/timetable_changes_web.rs    overview/focus/cluster/subject/regular/return_to & negative access tests
crates/app/tests/timetable_changes_api.rs    regular=true, scopeLocked, lessonCount API tests
```

## Delivery Slices

| Slice | Contents | Stories | Spec amendments |
|---|---|---|---|
| 1. Engine & toolbar | `AxisMode`, `AxisCluster`, `ClusterDialog`, `CompactWeekNav`, icons, Fluent keys, demo default-week overlap check | US1, US2 | 066 FR-004, FR-006 |
| 2. Office main & draft | Wire `timetable_week.rs` and `timetable_prepared.html` to Overview default, cluster modal, Day Focus, and compact week selector | US1, US2, US4 | 066 FR-004, FR-006 |
| 3. Subject & regular unification | Move group (with toolbar version dropdown), teacher (with unavailable hatching), room, and regular timetable (`Scope::Weekly` locked) onto `week_axis` with 066 editing and validated `return_to` | US3, US4 | 019 FR-007, FR-013; 027 FR-006; 048 FR-014 |
| 4. Read-only web & CSS cleanup | Move teacher `جدولي`, teacher group, guardian, and student views onto `week_axis`; retire legacy `of-week` and `wg::week_grid` templates and CSS; verify budgets | US5 | 013 FR-001, FR-006, FR-007 |
| 5. API & mobile parity | Additive `regular`, `scopeLocked`, `lessonCount` API delta; Android and iPhone compact week bar, 7-day count strip, and office subject/regular edit sheets | US5 | 019 FR-007, 017 parity check |

## Risks

| Risk | Mitigation |
|---|---|
| Product CSS is currently ~36.0 KB gzipped vs 35 KB target | Delete legacy `.of-week`, `.of-lesson`, `.wg-overflow`, `.wg-c2..c4`, and `.wg-step` rules in Slice 4; verify gzip totals |
| Open-redirect risk via `return_to` on unified edit forms | Strict allowlist validator matching only same-school office timetable prefixes |
| Regular timetable edit accidentally targets an active special timetable | Pass `regular=true` context so slots and `timetable_id` resolve strictly from the governing regular timetable |
| Published mobile apps receiving new fields | Keep `regular`, `scopeLocked`, and `lessonCount` strictly optional and backwards compatible |
| Demo default week lacking 3+ overlaps | Verify `day(18)` offset or seed a 5-lesson cluster inside the default current demo week |
| Non-office users reaching drafts or edit windows via unified routes | Keep role checks on every route and add negative tests for teacher, guardian, student, and other-school IDs |

## Complexity Tracking

No constitution violations to justify.
