# Implementation Plan: Guardian Presence Request

**Feature**: 038-guardian-presence-request | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/038-guardian-presence-request/spec.md`

## Summary

The office (director, administrators) asks a pupil's guardians to come to school: urgent, with one of
three preset reasons, or non-urgent, with proposed slots. A cancellation in the 004 cover flow can ask
the guardians of a whole group at once. Guardians answer from a reason-free push, their Home card or
the child's page; the office tracks answers, is escalated to a call after a school-set delay, and
records the hand-over.

Technically, 038 is a thin layer on a shared foundation built first by another session: the 005
child-specific item and per-pupil audience (005 FR-029–FR-036), the 037 push categories
(FR-015–FR-022) and the office «يحتاج انتباهك» list (027 FR-028–FR-033, 033 FR-020). 038 adds the
`presence_request` item type, its tables and SQL functions (two migrations), three card types, four
push events, a delayed-queue escalation check, web pages, JSON endpoints, MCP tools, Android and iPhone
screens, demo seed and access tests.

## Technical Context

**Language/Version**: Rust (stable, workspace toolchain) compiled to WASM for Workers; Kotlin with
Jetpack Compose (Android); Swift with SwiftUI (iPhone)
**Primary Dependencies**: existing only: workers-rs, axum, Askama, htmx, rust-postgres via Hyperdrive,
Fluent; FCM and APNs through the 037 adapter. No new dependency.
**Storage**: PostgreSQL on Neon; two migrations: `migrations/0084_contact_purpose_presence.sql` (enum
value only) and `migrations/0085_presence_requests.sql` (numbers taken at merge time, after the
foundation's)
**Testing**: `cargo test` (domain, db, app), the single access test binary
(`cargo test -p access-tests --test access -- presence::`), `crates/app/tests/demo_mailbox.rs`,
`crates/app/tests/log_privacy.rs`, `crates/app/tests/mcp.rs`, Android unit + Paparazzi snapshots, iOS
XCTest, `cargo run -p tokens -- parity`
**Target Platform**: Cloudflare Workers (free), Android 8+ (quick replies on 12+), iPhone (017 minimum)
**Project Type**: web service + server-rendered web + two native mobile apps
**Performance Goals**: send in under 30 s from the pupil page (SC-001); answer in two taps (SC-004);
escalation alert within one minute of the delay (SC-003)
**Constraints**: every request ≤ 10 ms CPU and ≤ 50 subrequests; group confirm is one DB round trip;
push fan-out and escalation through the existing events queue (delayed message) with the `*/10` tick as backstop (FR-045); 30 KB JS budget (no new JS island)
**Scale/Scope**: pilot school ~300 pupils; a group request up to ~40 pupils and ~80 guardians; a few
urgent requests a day

## Constitution Check

*GATE: passed before Phase 0; re-checked after Phase 1 (below).*

- **I Arabic first, RTL**: every string in `locales/{ar,fr,en}.ftl`; gendered answer strings via the
  existing `role-guardian-gendered` pattern; Arabic review is gate G1 (FR-042).
- **II One school**: new tables use `app.enable_tenant_rls`; the queue consumer and the backstop job enter each school's context;
  isolation tests school A/B (SC-006).
- **III Access follows relationships**: one predicate `is_request_handler` (director, administrator);
  guardians reach only requests of children they are currently linked to, re-checked at read and at
  answer; calling needs `contact_visibility`; negative tests: teacher, finance officer, unrelated
  guardian, ended link, other school, non-office follow-up owner (FR-005, FR-033, SC-006).
- **IV History**: answers, hand-overs and events are insert-only; cancellation is a new event with a
  reason; `state` is a cached status of the event log (data-model.md). The only rewrite is the
  retention job of R4, recorded as an event.
- **V Money**: not touched.
- **VI Configured per school**: escalation delay is a school setting (5–30, default 10); second fixture
  school test with a different delay (SC-008).
- **VII Phone-first, push inventory**: guardian and office journeys on both apps; push events listed in
  spec FR-028 and 037's inventory; the request stays on Home and the child's page whatever the push
  outcome; office can always call.
- **VIII Simplicity**: no new service or dependency; reuses 005, 037, 027 and 004 contact events, the
  existing events queue and the existing tick.
- **Data protection**: new personal-data fields justified in spec FR-035; health label justified in
  FR-003 (this spec is the separate spec 002 requires); never in push, logs, print, export or MCP;
  retention gate G2.
- **Engineering rules (AGENTS.md)**: SQL functions revoked from `PUBLIC`, app-callable ones granted to
  `manbitna_app` and added to `APP_CALLABLE_FUNCTIONS` (FR-043); access suite is one module of the
  single test binary (FR-044); demo seed and demo-mailbox sender in the same change (FR-040, FR-041);
  Android and iPhone screens in the same change (FR-037); OpenAPI before code.

Result: pass. No violation needs justification.

## Phase 0: Research

[research.md](research.md) R1–R13 settles storage, reasons, retention proposal, escalation, group
confirm, exclusions, calls, quick replies, print, visibility and clients. Gates not settled locally:
G1 Arabic review, G2 Law 18-07 retention and the medical-label period, G3 physical devices, G4 staging
CPU, subrequests and queue operations.

## Phase 1: Design

- [data-model.md](data-model.md): tables, constraints, state transitions, projections.
- [contracts/openapi.yaml](contracts/openapi.yaml): JSON API for both apps (and MCP).
- [contracts/web-routes.md](contracts/web-routes.md): web pages, office and guardian.
- [contracts/push-and-cards.md](contracts/push-and-cards.md): push events, deep links, card types.
- [quickstart.md](quickstart.md): demo walkthrough and checks.

### Work by layer

1. **DB** (`migrations/`, `crates/db/src/presence/`): enum-value migration, then the migration with tables, enums, RLS, the contact
   purpose `presence_request`, the school setting, SQL functions (send, group confirm with exclusions,
   answer, remind, record call link, hand-over, cancel, close, escalation check and backstop, retention), grants;
   Rust module with typed reads and projections (handler, guardian, MCP, print).
2. **Domain** (`crates/domain/src/presence.rs`): reasons, answer kinds, ETA values, state machine,
   `is_request_handler`, escalation target resolution, adult exclusion rule.
3. **Server and web** (`crates/app/src/presence/`, `crates/app/src/web/presence/`, templates): compose
   modal from the pupil page, cover-cancel option, tracking page, group tracking, print page, Today strip
   and rail badge, pupil-page banner, guardian web detail and child-page list; item-type, card-type and
   push-event registration with the foundation; the `presence.escalate_check` queue message and the backstop tick job in the worker.
4. **API and MCP** (`crates/app/src/api/presence.rs`, `crates/app/src/mcp/catalog.rs`): endpoints in
   the OpenAPI contract; MCP tools with read-only, state-changing and destructive annotations; urgent
   reason omitted.
5. **Android** (`android/app/src/main/java/com/manbitna/app/presence/`): guardian detail, answer
   sheets, someone-else form, child-page list section, office tracking, compose for office roles,
   quick-reply actions on the 037 channel, deep link.
6. **iOS** (`ios/Manbitna/Pages/Presence/`): the same screens and order; notification category with
   authentication-required actions; LinkRoute case.
7. **Seed and tests**: demo story in `tools/seed/src/demo/presence.rs`; access suite
   `tests/access/tests/presence.rs`; demo mailbox, log privacy, MCP and parity checks.

### Dependencies on the foundation (built first, elsewhere)

| Foundation piece | 038 uses | Blocks |
|---|---|---|
| 005 child-specific item + per-pupil audience (FR-029–FR-036) | item type registration, recipients, snapshot, tracking, reminders, private reply, Home card, child-page list | DB send, guardian screens, tracking |
| 037 categories (FR-015–FR-022) | «طلبات الحضور العاجلة» category, Android channel, iOS time-sensitive, wording | push events, quick replies |
| 027/033 «يحتاج انتباهك» (FR-028–FR-033, FR-020) | card-type registration | office home cards |

Tasks that need a foundation piece are marked `[F]` in [tasks.md](tasks.md).

## Shared files

Every file outside 038-only paths that 038 touches. **Append** = adds lines or entries without changing
existing ones; **Modify** = changes existing code or text.

| File | Change | Why |
|---|---|---|
| `migrations/0084_contact_purpose_presence.sql` (new; number fixed at merge) | Append (new file) | `ALTER TYPE contact_purpose ADD VALUE 'presence_request'` alone |
| `migrations/0085_presence_requests.sql` (new; number fixed at merge) | Append (new file) | All other 038 schema, functions, grants, the school setting column, the contact link column |
| `migrations/demo/` | None expected | Seed goes through `tools/seed` |
| `tests/access/src/lib.rs` | Append | `APP_CALLABLE_FUNCTIONS` (+ count in the array type), `TENANT_TABLES`, `PRIVATE_TABLES` if needed, `DEMO_*` lists |
| `tests/access/tests/main.rs` | Append | `mod presence;` |
| `tests/access/tests/demo_template.rs` | Modify (only if a home-block assertion lists card kinds) | Presence cards in the template homes |
| `tools/seed/src/demo/mod.rs` | Append + Modify | `mod presence;`, call in `build()` (last), bump `pub const VERSION` 18 → next |
| `tools/seed/src/demo/presence.rs` | New (038-only) | Demo story |
| `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` | Append | `presence-*` strings |
| `android/app/src/main/res/values{,-ar,-fr}/strings.xml` | Append | Only if the app's string export needs them (Fluent export tool otherwise) |
| `crates/domain/src/lib.rs` | Append | `pub mod presence;` |
| `crates/db/src/lib.rs` | Append | `pub mod presence;` |
| `crates/db/src/contact.rs` | Modify | Accept purpose `presence_request` in the `matches!` at :295 and carry the request link |
| `crates/db/src/inbox/settings.rs` | Modify (read only use, if the escalation target needs a new accessor) | Urgent owner/backup lookup |
| `crates/app/src/lib.rs` | Append | `mod presence;` and router merge |
| `crates/app/src/web/mod.rs` | Append | presence routes |
| `crates/app/src/web/office/mod.rs` | Append | office routes |
| `crates/app/src/web/family.rs` | Modify | child-page list section and guardian detail route |
| `crates/app/src/web/office/attendance/cover.rs` | Modify | cancel confirmation option, preview, confirm call (FR-009–FR-011) |
| `crates/app/templates/attendance/office/cover_cancel_confirm.html` | Modify | the option block |
| `crates/app/src/web/office/today.rs`, `crates/app/templates/office/today.html` | Modify | urgent strip, rail badge, «ردود الأولياء» link on cancelled rows (FR-022, FR-023) |
| `crates/app/src/web/students/record.rs`, `crates/app/templates/students/_tab_guardians.html`, `_guardian_rows.html` | Modify | band action, per-row «اطلب الحضور», running-request banner |
| `crates/app/templates/family/child.html` (and `students/_child_profile.html` if the list sits there) | Modify | «طلبات المدرسة» section (if not rendered by the foundation's list) |
| `crates/app/src/api/mod.rs` | Append | presence API routes |
| `crates/app/src/api/cover.rs` | Modify | cancel body gains the optional presence request |
| `crates/app/src/mcp/catalog.rs`, `crates/app/src/mcp/body_types.rs` | Append | presence tools and body types |
| `crates/worker/src/events.rs` | Modify | delayed send for `presence.escalate_check` and its consumer arm |
| `crates/app/src/jobs.rs` | Append | `EventsJobs::send_delayed` and the `PresenceEscalateCheck` message next to `EventsMessage` (:462) |
| `crates/worker/src/schedule.rs` | Append | `EveryTick` backstop job `presence.escalate_backstop`, `JOB_COUNT` + 1; Daily job `presence.retention` |
| `crates/devserver/src/main.rs` | Modify (only if the local queue ignores `delay_seconds`) | honour the delay locally |
| `static/css/components.css` | Append (only if a new component is unavoidable; target none) | Reuse existing components |
| `crates/app/tests/log_privacy.rs` | Append | marker test for pupil name, note, reason |
| `crates/app/tests/demo_mailbox.rs` | Append | presence pushes land in the demo mailbox |
| `crates/app/tests/mcp.rs` | Append | presence tools, annotations, no urgent reason |
| `android/app/src/main/java/com/manbitna/app/cover/CoverScreens.kt`, `CoverViewModels.kt` | Modify | cancel confirmation option |
| `android/app/src/test/snapshots/` | Append | RTL snapshots of presence screens |
| `android/.../home/SchoolNavigation.kt` | Append | `SchoolPage` entries for presence pages |
| `android/.../home/RoleShell.kt` or nav graph | Append | routes |
| `android/.../family/ChildProfileScreen.kt` | Modify | «طلبات المدرسة» section if not provided by the foundation |
| `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt` | Modify | quick-reply actions on presence pushes |
| `android/.../inbox/InboxLink.kt`, `AndroidManifest.xml` | Append | presence deep link |
| `ios/Manbitna/Navigation/SchoolNavigation.swift`, `Home/SchoolPageRouter.swift` | Append | `SchoolPage` cases |
| `ios/Manbitna/App/LinkRouter.swift`, `App/NotificationRouter.swift` | Append / Modify | presence route; notification category and actions |
| `ios/Manbitna/Pages/Family/FamilyProfileViews.swift` | Modify | «طلبات المدرسة» section if not provided by the foundation |
| `ios/ManbitnaAPI/Sources/Presence038/` | New (038-only) | generated client from `contracts/openapi.yaml` |
| `ios/ManbitnaAPI/Package.swift`, `ios/ManbitnaAPI/sync-contracts.sh` | Append | module `Presence038` and its contract pair |
| `ios/Manbitna/Pages/AbsenceCover/CoverPageViews.swift`, `AbsenceCoverModels.swift`, `AbsenceCoverService.swift` | Modify | cancel confirmation option |
| `ios/Manbitna.xcodeproj/project.pbxproj` | None expected | `Manbitna/` is a synchronized folder, so new files under `Pages/Presence/` need no project edit; tests folders to be checked |
| `tools/tokens/src/parity.rs` (`ANDROID_PAGES`, `IOS_PAGES`) | Append | new pages |
| `specs/017-ios-app/contracts/parity.md` | Append | presence block rows |

038-only paths (no coordination needed): `specs/038-guardian-presence-request/**`,
`crates/domain/src/presence.rs`, `crates/db/src/presence/**`, `crates/app/src/presence/**`,
`crates/app/src/web/presence/**`, `crates/app/src/api/presence.rs`, `crates/app/templates/presence/**`,
`android/.../presence/**`, `ios/Manbitna/Pages/Presence/**`, `tools/seed/src/demo/presence.rs`,
`tests/access/tests/presence.rs`, `crates/app/tests/presence_*.rs`.

## Amendment 2026-12-22: cancel a session from anywhere

**Scope**: stories 7 to 9, FR-047 to FR-064. Decisions in [research.md](research.md) R14 to R19.

**Approach**: one server-side function cancels a session, whatever screen asked. It wraps what exists:
`db::sessions::cancel` and `reinstate` (003), `db::cover::decide` when an undecided confirmed absence
covers the session (004), and `db::presence::group_send` (038). Around it: one confirmation page, one JSON
preview and confirm, one Spotlight target and one MCP tool. No new service or dependency.

| Layer | Work | Main files |
|---|---|---|
| DB | One migration: `session_cancellations` (insert-only), presence reason `session_cancelled`, outbox kind for the families' notice | `migrations/` (number at merge), `crates/db/src/sessions.rs`, new `crates/db/src/session_cancel.rs` |
| Domain | Who may cancel, what is offered to families, the 60-minute rule; pure functions with tests | new `crates/domain/src/session_cancel.rs`, `policy.rs` |
| Web | Confirmation page shared by both roles, "call the guardians" after a cancellation, entry points of FR-052 | new `crates/app/src/web/session_cancel.rs`, `schedule.rs`, `web/office/{today,sessions,timetable}.rs`, `web/teacher/schedule.rs`, `web/office/attendance/{cover,registers}.rs` |
| Notices | Queue consumer that creates the 005 notice, on the pattern of `crates/app/src/inbox/extra_sessions.rs` | new `crates/app/src/inbox/session_cancel.rs` |
| Spotlight | `cancel-lesson` for teachers, on groups and staff, opening the confirmation | `crates/app/src/spotlight.rs` |
| API, MCP | Preview, cancel, restore, call the guardians | new `crates/app/src/api/session_cancel.rs`, `crates/app/src/mcp/catalog.rs` |
| Phones | The confirmation as a sheet, entry points | `android/.../sessioncancel/`, `ios/Manbitna/Pages/SessionCancel/` |

**Constitution**: history is insert-only (IV); access is decided in one place and re-checked at confirm
(III); new pushes are in 037's inventory (VII); the 60-minute rule is fixed in v1, so a school setting is
not added until a school asks for one (VI, VIII).

**Budgets**: the confirm writes in one transaction and leaves notices to the queue (10 ms CPU, 50
subrequests). The page must work with **no new JavaScript**: the timetable editor page is already over its
30 KB script budget in CI, and product CSS is at 26.8 of 27.0 KB. Block and slot menus use `<details>`, as
the overlap block does today, and existing component styles.

**Compatibility**: installed apps keep working. The 004 cover endpoint and the 003 draft-then-publish
endpoints keep their behaviour, and the 003 `cancel` change kind stays accepted by the API.

**Order**: DB and domain, then web, notices, Spotlight and API/MCP, then both phones in the same change.

## Amendment 2026-12-29: calls, hand-overs and unreachable guardians (FR-065)

A pupil without a recipient gets its own row state, `noGuardian`; the group preview counts them
(`withoutRecipient`). Group rows link to the 004 call sheet and to the hand-over dialog with `back=group`.
A reminder answers `{reminded, unreachable}`; it still alerts every waiting guardian through 037 and 050, and
only the two counts are new. No migration.

## What cannot be verified locally

- **G1 Arabic copy**: new terms and the three reasons need an Arabic-speaking school user (FR-042).
- **G2 Retention**: Law 18-07 period and the medical-label limit (proposed 90 days after close, R4),
  before any real data.
- **G3 Physical devices**: Android channel importance, lock-screen actions and unlock requirement;
  iPhone time-sensitive delivery and authentication-required actions (signed build, real APNs).
- **G4 Staging budget**: CPU and subrequests of the group confirm (40 pupils), the escalation consumer
  and queue operations per day, measured on staging Workers; local devserver timing is not
  representative.
- Foundation behaviour is verified by its own session; 038 tests assume its contracts.

## Complexity Tracking

None. Escalation reuses the existing events queue (delayed messages) and the existing `*/10` tick; no
new trigger, service or dependency.

## Post-design Constitution Check

Pass. The design keeps all writes in revoked SQL functions under RLS, keeps history append-only,
routes every push through the 037 outbox and demo mailbox, and keeps the health label out of every
channel except the request handlers' and guardians' screens. Conditional on gates G1–G4.
