# Implementation Plan: Timetables where you look for them

**Branch**: `019-timetable-access` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/019-timetable-access/spec.md`

## Summary

Give every group, teacher, student and room a timetable page reached from its own page, with links
between them inside each week, on web, Android and iPhone. No new table and no migration. Published
weeks come from the session reads that already exist; the office's draft view reuses the editor's
`governing` projection; access adds one policy action and widens one, on the existing teacher
reach checks. Calendar shading gets a subject-scoped read, because the current office read ignores
the group. Teachers keep their own week and their groups' weeks, and can now open a pupil's week;
guardians switch child inside the timetable. Details and alternatives are in
[research.md](research.md).

## Technical Context

**Language/Version**: Rust (stable, edition 2024) on Cloudflare Workers; Kotlin with Jetpack
Compose; Swift with SwiftUI.

**Primary Dependencies**: Askama + htmx, axum, tokio-postgres, Fluent; existing `:api` and
`ManbitnaAPI` clients. No new dependency.

**Storage**: Postgres on Neon. Reads only: `sessions`, `timetables`, `timetable_slots`,
`group_enrolments`, `teaching_assignments`, `staff`, `rooms`, `calendar_exceptions`,
`guardian_links`. No migration, no new SQL function.

**Testing**: `cargo test` (domain policy matrix, db reads against the fixture schools,
`tests/access`), Playwright (`tests/e2e/timetable/`), Android unit and `connectedDebugAndroidTest`,
XCTest and XCUITest, `cargo run -p tokens -- parity`.

**Target Platform**: Web (desktop office, phone for families and teachers), Android, iPhone.

**Project Type**: Web service with server-rendered pages and a JSON API, plus two native apps.

**Performance Goals**: A published subject week uses at most five queries after `begin_request`
(subject facts, reach or the teacher's groups today, which also give the link set and the
viewer's staff ids, sessions, calendar shading). A draft view adds the version and slot reads,
and the student's enrolments for a student subject: at most eight. Each fits the 10 ms CPU and
50 subrequest budget; a budget test on the slowest page (office student week, draft view) checks
it.

**Constraints**: One school per request (row-level security); access re-checked on every read;
drafts never leave the office; Arabic first, right to left; no hard-coded strings.

**Scale/Scope**: Pilot school, ~100 students, ~15 groups, ~10 rooms; a week is at most ~60 sessions.
Four subject kinds × three platforms; six web routes, three new API endpoints and one widened.

## Constitution Check

*Gate before Phase 0, re-checked after Phase 1: passes, no exceptions.*

- **I. Arabic first**: new labels (timetable action, draft switch, child switcher, empty states,
  room page) go into `locales/` for Arabic, French and English; the week table already handles RTL
  and the one-day phone view (013). Arabic review of the new labels is a task.
- **II. One tenant**: every read runs in the request's school context; `tests/access` checks a
  director of school B gets the uniform refusal for each subject kind of school A, on web and API.
- **III. Verified relationships**: teacher reach is the existing `TeacherReachesGroup` and
  `TeacherReachesStudent`, evaluated at today and re-checked on every read; `family_week` folds the
  teacher reach into its single query. Negative tests: unrelated pupil, pupil of a group whose
  assignment ended today, expired cover substitute (gets no group or pupil week), teacher who is
  also a guardian (each role sees only its own reach), guardian link ended today, sibling under
  another guardian, second school. Refusals reveal nothing (R2).
- **IV. History**: read-only feature; past weeks read the sessions as they were. Drafts are
  projected, never written.
- **V. Money**: not touched.
- **VI. Per-school configuration**: weekend days, week start, timezone and programmes come from the
  school; the second fixture school (different weekend) is in the db and e2e tests.
- **VII. Phone first**: teacher and family journeys (own week, group, pupil, child switcher) are
  one-handed on the phone layouts of 013; the office pages remain usable on a phone.
- **VIII. Simplicity**: reuses `office_sessions`, `family_week`, `governing`, `week_grid` and the
  native week tables. No new layer or dependency.
- **Data protection**: a pupil's week shows group, time, room and teacher names only; no contact
  data. Teachers see pupils' weeks only within their current groups.
- **Repo rules (AGENTS.md)**: demo data in `tools/seed/src/demo/` in the same change; Android and
  iPhone screens together; no new app-callable SQL function, so `APP_CALLABLE_FUNCTIONS` is
  unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/019-timetable-access/
├── spec.md
├── plan.md              # this file
├── research.md          # R1 to R10
├── data-model.md        # read models, access table
├── quickstart.md        # validation walkthrough
├── contracts/
│   └── timetable-views.md   # web routes and API changes
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
crates/domain/src/policy.rs                 # ViewGroupSchedule; teacher arm of ViewChildSchedule; matrix test
crates/db/src/timetable/reads.rs            # Reach::Teacher in family_week; CalendarViewer::Subject in week_calendar
crates/app/src/timetable.rs                 # shared draft projection (moved from web/office/timetable.rs)
crates/app/src/schedule.rs                  # week_grid: primary link + subject links per cell
crates/app/src/web/subject_week.rs          # NEW: one handler and view model for the four subject weeks
crates/app/src/web/office/{groups,staff,calendar,timetable}.rs   # header "الجدول" links; get(room_page) on rooms/{id}; projection call
crates/app/src/web/students/record.rs       # student record header link; …/students/{id}/timetable
crates/app/src/web/teacher/{groups,schedule}.rs   # group's full week; register link only for own sessions; roster links; guardian arm of /{role}/schedule
crates/app/src/web/family/schedule.rs       # child switcher
crates/app/src/nav.rs                       # guardian timetable item; active-item mapping for the new routes
crates/app/src/api/schedule.rs              # groups/{id}/sessions; teacher reach on students/{id}/sessions; calendar/week
crates/app/src/api/timetable.rs             # timetables/{id}/projection
crates/app/templates/schedule/subject_week.html   # NEW, on components/week_grid.html
crates/app/templates/components/week_grid.html    # subject links under each cell
locales/{ar,fr,en}.ftl                      # new keys
specs/003-staff-groups-timetable/contracts/openapi.yaml   # new and widened endpoints
ios/ManbitnaAPI/Sources/Scheduling003/openapi.yaml        # copy, regenerated client
android/app/src/main/java/com/manbitna/app/api/{SchedulingApi,SchedulingModels}.kt
android/app/src/main/java/com/manbitna/app/schedule/      # SubjectWeekScreen + ViewModel; child switcher
android/app/src/main/java/com/manbitna/app/{groups,staff,students,calendar}/   # entries
android/app/src/test/java/com/manbitna/app/api/FakeSchedulingApi.kt
ios/Manbitna/Pages/Staff/{GroupsViews,StaffViews,CalendarViews,LiveSchedulingService}.swift
ios/Manbitna/Pages/Student/StudentRecordPage.swift
ios/Manbitna/Pages/Family/FamilyWeekView.swift
ios/Manbitna/Pages/Schedule/SubjectWeekView.swift          # NEW
tools/seed/src/demo/timetable.rs            # open special period draft with a visible difference
tests/access/tests/timetable_subjects.rs    # NEW: role × subject × school matrix
tests/e2e/timetable/subject-weeks.spec.ts   # NEW
```

**Structure Decision**: Existing layout. One new web module and template for the four subject
weeks keeps the subject pages untouched apart from a header link. See
[data model](data-model.md), [routes and API](contracts/timetable-views.md) and
[validation](quickstart.md).

## Delivery slices

1. **Reads and access** (P1 base): policy, `Reach::Teacher`, subject calendar, uniform refusal;
   access tests. No visible change yet.
2. **Office subject weeks on the web** (US1): subject week page, header links, room page, subject
   links in cells.
3. **Teacher and family on the web** (US3, US4): teacher group page, pupil weeks, guardian
   navigation item and switcher.
4. **Draft switch** (US2): shared projection, `version` parameter, demo draft.
5. **API and native apps** (FR-015): contract, endpoints, Android and iPhone screens together,
   parity check.
6. **Polish**: Arabic review, e2e on phone and desktop widths, budget measurement.

Slices 1 to 4 ship on the web before 5, but the feature is not done until 5 passes the parity check.

## Risks

- **Builds on 018** (merged in 5520791c): same files (`office/staff.rs`, `office/groups.rs`, `nav.rs`, Android staff
  screens, `SchedulingApi.kt`). Rebase on `main` before opening the pull request.
- **`week_grid` signature change** touches three existing pages; their e2e tests must stay green.
- **Teacher group page behaviour change**: co-taught groups now show other teachers' sessions
  without register links; covered by an e2e case.
- **013 FR-043 Android week tables** are still pending; the subject week screen uses the current
  `SessionWeekTable`, so it inherits whatever 013 lands.

## Complexity Tracking

No constitution exceptions.
