# Implementation Plan: 039 Exceptional extra session

**Feature**: `039-exceptional-session` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)

Design reference: [mockups](../../design/mockups/039-exceptional-session/index.html) and their
[NOTES.md](../../design/mockups/039-exceptional-session/NOTES.md). Decisions: [research.md](research.md).
Model: [data-model.md](data-model.md). Contracts: [web routes](contracts/web-routes.md),
[OpenAPI](contracts/openapi.yaml), [MCP tools](contracts/mcp-tools.md). Run guide: [quickstart.md](quickstart.md).

## Summary

A teacher, or the direction, adds a one-off extra session that goes live at once. It is stored as a 003
dated session (source `one_off`, created through 003's `add` change and published in the same
transaction) plus one `extra_sessions` row for the type, note, reason, author and channel. One SQL check
function gives every channel the same availability result, redacted in Rust for teachers. The week
views get a real «حصة إضافية» mark. The direction reviews sessions in a new daily tab with per-member
"seen", and gets two card types in the shared «يحتاج انتباهك» list. Families get an automatic 005 notice,
updates and a cancel follow-up; staff and families get 037 pushes. All sending goes through the queue.

Most of the base already exists: `session_source = 'one_off'`, `change_kind = 'add'`, the office
`sessions/new` page that drafts an `add`, the publish step that inserts the session, and a «إضافية» chip
driven by `SessionView.extra`. 039 adds the teacher path, the type, the check, the review, the notices and
the parity work around them.

## Technical Context

**Language/Version**: Rust (workspace toolchain) compiled to WebAssembly for Cloudflare Workers; Kotlin with
Jetpack Compose (Android); Swift with SwiftUI (iPhone).

**Primary Dependencies**: existing only: `workers-rs`, Askama, htmx, `rust-postgres`, Fluent. No new
dependency.

**Storage**: PostgreSQL on Neon through Hyperdrive. Two migrations (R5: one for the enum value, one for
tables, functions, grants and backfill).

**Testing**: `cargo test` (domain and db natively), `tests/access` single binary, `crates/app/tests/demo_mailbox.rs`,
`tests/access/tests/demo_template.rs`, `cargo run -p tokens -- parity`, Android unit and Paparazzi snapshot
tests, iPhone XCTest and snapshot tests.

**Target Platform**: Cloudflare Workers (web, JSON API, MCP, queue consumer); Android low-to-mid phones;
iPhone (oldest supported model).

**Project Type**: web service with server-rendered pages, plus two native mobile apps.

**Performance Goals**: add, edit, cancel, check and seen each within 10 ms CPU, 50 subrequests, target 5
database round trips (check = 1 round trip, R4). Notice fan-out by queue in small idempotent chunks.

**Constraints**: Arabic first and RTL; school timezone; one school per request; insert-only history; no new
navigation item; founder UI rules (modal or bottom sheet, uniform rows, school tint for selected states).

**Scale/Scope**: pilot school of a few hundred pupils; a group of up to ~40 pupils and ~80 guardians per
notice; a handful of extra sessions a week.

## Constitution Check

*Gate before Phase 0, re-checked after Phase 1 design: passes.*

| Principle | How this plan meets it |
|---|---|
| I Arabic first | Every string, notice and push text in `locales/{ar,fr,en}.ftl`, Arabic as source. Notice text bidi-isolates names, rooms and times. Default type labels come from Fluent. Arabic copy review is a rollout gate. |
| II One school | RLS on the four new tables and the type table; check function is security invoker; isolation tests against a second fixture school (FR-044). |
| III Relationships | Teacher reach = `teacher_reaches_group` on the session date; teachers edit only sessions they added while still assigned; check results redacted (FR-013); guardians through the 002 link at send time and at read time. Negative tests listed in FR-037. |
| IV History | `extra_session_events` and `extra_session_seen` are insert-only; edits and cancels are published 003 changes; audit event in the same transaction. |
| V Money | Not touched; teacher pay out of scope. |
| VI Per school | Weekend days, terms, holidays, programmes, palette and session types are read per school; second fixture school with a different weekend. |
| VII Phone first | Teacher add in two short steps on phones; push assessment done in spec (FR-033, FR-034) and delivered through 037 FR-020 and FR-022; inbox stays the place of record for families. |
| VIII Simplicity | No new dependency or layer; reuses 003 publish, 005 notices, 037 push and the attendance projector pattern. |
| Data protection | New free text (reason, note) carries the no-health / no-pupil-names hint; reason never leaves the direction; retention per R11. |
| Technology | Rust domain and db crates, thin Worker adapter; JSON API in OpenAPI; parity on Android and iPhone; MCP parity. |

**Rollout gates (not verifiable locally)**: Arabic copy review by a school user; delivery on physical
Android and iPhone devices (037 FR-014 staging); CPU measured on staging Workers; Law 18-07 retention and
transfer question settled before real data (FR-035a).

## Dependencies and the foundation phase

039 builds no shared plumbing. A separate foundation phase, owned outside this feature and done before any
039 feature code, provides:

| Foundation piece | Spec | What 039 uses |
|---|---|---|
| Per-pupil audience for ordinary notices | 005 FR-029, FR-036 | Send the notice to the guardians of the group's pupils on the date; read the first notice's recipients |
| Push categories | 037 FR-020 (school notices for families), FR-022 («الحصص الإضافية» staff) | Two new push events and their category routing |
| «يحتاج انتباهك» office list | 027 FR-028 to FR-033, 033 FR-020 | Register two card types |

Tasks that need the foundation are marked **[F]** in [tasks.md](tasks.md). Everything else (DB, check,
teacher add, mark, list, MCP, types) can be built before the foundation lands.

## Shared files

Files outside 039-only paths that this feature touches. "Append" means new entries only, no existing line
changes; "modify" means existing code changes.

| File | Change | What |
|---|---|---|
| `migrations/0089_cancel_reason_teacher.sql` (new) | append | `ALTER TYPE cancel_reason ADD VALUE 'teacher'` and `outbox_kind` `extra_session.notify`. Numbers fixed 2026-12-20: foundation 0084–0085, 038 and 040 take 0086–0087, 039 takes 0088–0089 (T001). |
| `migrations/0090_extra_sessions.sql` (new) | append | Enums, 5 tables, check function, guard trigger, RLS, grants, type backfill, `session_changes.reason` check rewrite |
| `migrations/demo/DNNN_*.sql` | none planned | Demo data goes through the seed, not a demo migration |
| `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` | append | `extra-*` keys (form, check, list, modal, types, notices, push, errors) |
| `locales/ar.ftl` `ops-tab-*` block | modify | One new tab key next to the existing daily tabs |
| `tools/seed/src/demo/mod.rs` | modify | Bump `VERSION` (18 to the next free value), register the new module |
| `tools/seed/src/demo/extra_sessions.rs` (new) | append | Types plus one renamed type, three sessions, history, notices (FR-042) |
| `tools/seed/src/demo/timetable.rs` | none planned | Sessions are added by the new module through the same publish path |
| `tests/access/tests/main.rs` | append | `mod extra_sessions;` |
| `tests/access/tests/extra_sessions.rs` (new) | append | FR-037, FR-044 |
| `tests/access/src/lib.rs` `APP_CALLABLE_FUNCTIONS` | modify | Add `app.extra_session_check`; array length changes |
| `crates/db/src/lib.rs`, `crates/domain/src/lib.rs`, `crates/app/src/lib.rs` | append | `pub mod extra_sessions;` in each module list |
| `crates/db/src/sessions.rs` | modify | `CancelReason::Teacher` variant and its mapping |
| `crates/db/src/changes/{mod.rs,drafts.rs,publish.rs}` | modify | Optional reason for extra sessions; `session_date` in a `time` change for extra sessions; create the `extra_sessions` row on publish of an extra `add` |
| `crates/db/src/timetable/reads.rs` | modify | `SessionView.extra` from `extra_sessions`, plus type label and note |
| `crates/app/src/ui.rs` | modify | `SessionMark::Extra` with key and icon |
| `crates/app/src/schedule.rs` | modify | Build the mark in `session_marks()`; replace the old chip |
| `crates/app/src/web/mod.rs`, `crates/app/src/web/office/mod.rs` | modify | Merge 039 routers; one tab in `daily_ops_tabs()` |
| `crates/app/src/web/teacher/schedule.rs`, `crates/app/src/web/teacher/groups.rs` | modify | Header action and group-page button |
| `crates/app/src/web/office/sessions.rs` | modify | Extend `sessions/new`: type, note, optional reason, live check, teacher picker, apply now |
| `crates/app/src/web/family/schedule.rs`, `crates/app/src/web/subject_week.rs` | none planned | They render through the shared mark |
| `crates/app/templates/components/week_grid.html`, `crates/app/templates/office/_grid.html`, `crates/app/templates/schedule/{week.html,_session_row.html,teacher_group.html,subject_week.html}` | modify | Render the extra mark, type sub-line, note; action button |
| `crates/app/templates/office/{session_change_dialog.html,sessions.html,session_detail.html,today.html}` | modify | Type, note, check block; mark in lists and today; history on the dated session page |
| `static/css/components.css` | append | `.wg-slot[data-extra]`, `.chip[data-kind="extra"]` (from the mockup's PROPOSED block, accent tokens only). The list's filters use chips with a school-tint selected state; the shipped `.seg` ink fill is a product-wide fix outside 039 |
| `static/css/components/schedule.css` | modify | Lesson-row variant for the mark |
| `crates/app/src/api/mod.rs` | modify | Merge the 039 API router |
| `crates/app/src/api/schedule.rs` | modify | Session payloads carry `extra` type and note |
| `crates/app/src/mcp/catalog.rs`, `crates/app/src/mcp/dispatch.rs` | append | 13 tools with annotations |
| `crates/worker/src/events.rs` | modify | Route `extra_session.notify` to the 039 projector **[F]** |
| `crates/domain/src/notifications.rs` | none | Category added by the foundation (037 FR-022) |
| Foundation attention-list registry (path set by the foundation) | append | Two card types **[F]** |
| `specs/003-staff-groups-timetable/contracts/openapi.yaml` | modify | `Session` gains `extra` object; text points to 039 |
| `ios/ManbitnaAPI/sync-contracts.sh` | modify | Copy 039's `openapi.yaml` |
| `android/app/src/main/java/com/manbitna/app/api/{SchedulingApi.kt,SchedulingModels.kt}` | modify | 039 calls and models by hand |
| `android/.../ui/components/{WeekGrid,WeekTable,WeekTableLayout}.kt`, `schedule/{ScheduleScreens,WeekAgenda,WeekTimetable}.kt`, `groups/GroupsScreens.kt`, `home/family/FamilyWeek.kt`, `attendance/RegisterScreens.kt` | modify | Mark, «+» actions, group button, register header |
| `ios/Manbitna/UI/Components/{WeekGrid,WeekTable,WeekTableLayout}.swift`, `Pages/Schedule/{WeekAgendaView,DatedLessons,SubjectWeekView}.swift`, `Pages/Staff/{GroupsViews,LiveSchedulingService,SchedModels}.swift`, `Pages/Family/FamilyWeekView.swift`, `Pages/Register/RegisterView.swift` | modify | Same as Android |
| Android and iOS office home files (`home/OfficeHome*.kt`, `Pages/OfficeHome/*`) | none | Cards render through the foundation's list |
| `android/.../home/{OfficeNavigation,SchoolNavigation}.kt`, `android/.../inbox/InboxLink.kt` | modify | Register the 039 screens; route the staff pushes **[F]** |
| `ios/Manbitna/App/{LinkRouter,NotificationRouter}.swift` | modify | Same as Android **[F]** |
| `crates/app/src/web/admin/settings.rs` (and its router) | modify | Mount the session-types page beside school settings |
| `crates/app/src/demo/inbox_delivery.rs` | modify | Demo delivery of the 039 notices and staff pushes, if the foundation's demo sender does not already cover new event kinds **[F]** |
| `tools/tokens` parity inputs | modify if needed | New components (mark, type chip, check block) declared on both platforms |
| `crates/app/tests/demo_mailbox.rs` | modify | Assert the 039 notice, update, cancel and both staff pushes land in the demo mailbox |
| `specs/003-staff-groups-timetable/{spec.md,data-model.md,contracts/web-routes.md}` | modify | 2026-12-20 amendment (done; `time` change `session_date` added by this plan) |

039-only paths (new): `crates/{domain,db,app}/src/extra_sessions/`, `crates/app/src/web/{teacher,office}/extra_sessions.rs`,
`crates/app/src/api/extra_sessions.rs`, `crates/app/templates/extra_sessions/`, `crates/app/src/inbox/extra_sessions.rs`,
Android `extrasessions/`, iOS `Pages/ExtraSessions/`.

## Layers

Tasks are split so each layer can run in its own session once the DB layer is in:

1. **DB**: migrations, `crates/db/src/extra_sessions/`, 003 change and session tweaks, allowlist, access tests.
2. **Domain**: check rules and redaction, editability, type rules (`crates/domain/src/extra_sessions/`).
3. **Server and web**: teacher and office pages, mark, tab, types settings, queue projector, MCP.
4. **API**: JSON endpoints and the 003 session payload.
5. **Android** and 6. **iOS**: same screens, after the API contract is frozen.

## Project Structure

### Documentation (this feature)

```text
specs/039-exceptional-session/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── web-routes.md
│   ├── openapi.yaml
│   └── mcp-tools.md
├── checklists/requirements.md
└── tasks.md
```

### Source code

```text
crates/domain/src/extra_sessions/   mod.rs, check.rs (rules + redaction), edit.rs, types.rs
crates/db/src/extra_sessions/       mod.rs, add.rs, edit.rs, list.rs, seen.rs, types.rs, notices.rs, check.sql
crates/app/src/extra_sessions/      mod.rs (shared view models for web, API, MCP)
crates/app/src/web/teacher/extra_sessions.rs
crates/app/src/web/office/extra_sessions.rs
crates/app/src/api/extra_sessions.rs
crates/app/src/inbox/extra_sessions.rs   queue projector: notice, update, cancel, staff pushes
crates/app/templates/extra_sessions/     form, check block, list, modal/sheet, types
android/app/src/main/java/com/manbitna/app/extrasessions/
ios/Manbitna/Pages/ExtraSessions/
```

**Structure Decision**: one 039 module per crate, following 029 and 003; shared views are touched only to
render the mark.

## Complexity Tracking

No constitution violation. Two migrations instead of one is forced by Postgres (`ADD VALUE` cannot be
used in the same transaction).

## Local measurement (T073, 2026-12-20)

Wall time on a laptop, native debug build, local PostgreSQL 15, one teacher add for «الأولى أ» with a room
(`extra_sessions::timings_of_add_check_and_cancel`, ignored test): check 17 ms, add 163 ms, cancel 11 ms.
This is wall time including every database round trip, not Worker CPU. The add goes through 003's publish
path (validation, publication row, audience counts, settle) plus the 039 row, history, audit, staff alerts and
the outbox trigger: about 30 statements, above the plan's 5-round-trip target. The check is one round trip
as planned. CPU on staging Workers stays a rollout gate; if the add is over budget there, the first thing to
trim is 003's publication summary (`audience_counts`) for a single-session publish.
