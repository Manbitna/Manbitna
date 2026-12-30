# Implementation Plan: Student behaviour notes

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-20 | **Design**: [mockups](../../design/mockups/040-behaviour-notes/index.html)

## Summary

Teachers write praise, concern or incident notes about a pupil from the register row, the student page or
the group page, for the direction, the guardians or both. Directors work a feed with acknowledge, reply,
forward, call and follow-up. Guardians read each note as a 005 child-specific item (Home card, child's
page, push that opens it), acknowledge and reply to the author. Corrections are versions and withdrawals
are events; nothing is edited in place.

The plan reuses three shared pieces that a separate **Foundation** phase builds first (research §1):

- **F-005**: 005 child-specific items and the per-pupil audience (005 FR-029 to FR-036).
- **F-037**: the «ملاحظات المعلّمين» category and the push that opens the item (037 FR-019, FR-021),
  including category filtering at send time.
- **F-027**: the «يحتاج انتباهك» card list (027 FR-028 to FR-033) and its phone Home placement (033 FR-020).

040 adds only its item type, its two card types, its push events and its own screens. Tasks that need a
Foundation piece are marked `[F-005]`, `[F-037]` or `[F-027]` in [tasks.md](tasks.md).

Milestones: **M1** DB, domain, web, API, MCP, demo (US1 to US6 on the web). **M2** Android and iPhone in
one change per story (017 FR-003). Both ship before the feature is called done (FR-036).

## Technical Context

- **Language**: Rust (workers-rs, Askama + htmx), SQL (Postgres on Neon), Kotlin/Compose, Swift/SwiftUI.
- **Dependencies**: none new. No new JavaScript island; the existing service-worker register queue
  (`static/sw/register.js`) carries offline notes.
- **Storage**: one migration, six tables ([data-model.md](data-model.md)).
- **Testing**: `cargo test` (domain, db, app), the single access test binary (`tests/access`, new module
  `behaviour_notes`), Paparazzi on Android, XCTest on iPhone, `cargo run -p tokens -- parity`.
- **Targets**: Cloudflare Workers Free (10 ms CPU, 50 subrequests), Android (low-end), iPhone (oldest
  supported).
- **Performance**: a send for N pupils is one transaction (two multi-row inserts and one outbox insert);
  fan-out in the `EVENTS_QUEUE` consumer in chunks (FR-043, research §7). Feed, timeline and term counts are
  one query each, paginated by 50.
- **Scale**: pilot school, ~40 teachers, groups up to ~35 pupils.

Decisions and alternatives: [research.md](research.md). Interfaces: [contracts/openapi.yaml](contracts/openapi.yaml),
[contracts/web-routes.md](contracts/web-routes.md), [contracts/mcp-tools.md](contracts/mcp-tools.md).
Validation: [quickstart.md](quickstart.md).

## Constitution Check (1.11.0)

| Principle | How this plan meets it |
|---|---|
| I Arabic first | All copy in `locales/{ar,fr,en}.ftl`, Arabic as source; gendered presets are Fluent `$gender` selectors resolved on the server (research §5); `dir="auto"` on free text; school digits and dates. **Arabic review pending** (rollout gate). |
| II One tenant | RLS on all six tables, composite FKs, `school_id` from 001's request context only; isolation test with a second school. |
| III Relationships | Teacher access = current teaching or cover assignment, re-checked at send, sync and every read; Director role only for the direction (FR-019); guardians only through 005's item check. Negative tests: ended assignment, expired cover, teacher-who-is-parent, sibling under another payer, ended link, unverified relative, administrator, other school. |
| IV History | SELECT and INSERT only; corrections are versions with a reason; withdrawal is an event; audit rows without text (FR-030). |
| V Money | Not touched. |
| VI Per school | Term dates, digits, branding from the school; second fixture school in tests. |
| VII Phone first | Register-row button, offline queue with the register, push assessed (FR-035, via F-037). |
| VIII Simplicity | No new dependency, service or layer; builds on Foundation instead of a parallel delivery. |
| Data protection | New personal-data fields justified in the spec's Key Entities; text ≤ 280 with the no-health hint; text kept out of search, previews, push, logs and non-director exports; director export audited. **Law 18-07 retention recorded before real data** (FR-034, rollout gate). |
| Parity | Web, Android, iPhone for every screen; the director export reaches the apps as a CSV handed to the share sheet; MCP per [contracts/mcp-tools.md](contracts/mcp-tools.md). |
| Free tier | FR-043 fan-out in the queue; no request does per-pupil delivery. |

Post-design re-check: no violation. Gates for rollout (not for merge): Arabic review, Law 18-07 retention.

## Project Structure

### Documentation

```text
specs/040-behaviour-notes/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/openapi.yaml, web-routes.md, mcp-tools.md
└── checklists/requirements.md
```

### New source files (040-only)

```text
migrations/NNNN_behaviour_notes.sql                     # next free number at merge (0084 today)
crates/domain/src/behaviour.rs                          # kinds, preset keys, text rules, windows, cards
crates/db/src/behaviour/{mod,send,read,direction,versions,export}.rs (+ .sql files)
crates/app/src/behaviour/{mod,delivery,cards}.rs        # item type, push events, card types
crates/app/src/web/behaviour.rs
crates/app/src/api/behaviour.rs
crates/app/templates/behaviour/*.html
static/css/behaviour.css
crates/app/tests/{behaviour_notes,behaviour_notes_api}.rs
tests/access/tests/behaviour_notes.rs
tools/seed/src/demo/behaviour.rs
android/app/src/main/java/com/manbitna/app/behaviour/   # compose, feed, detail, history, family renderer
android/app/src/main/java/com/manbitna/app/api/BehaviourNotesApi.kt
ios/Manbitna/Pages/BehaviourNotes/
ios/ManbitnaAPI/Sources/Behaviour040/openapi.yaml       # copied by sync-contracts.sh
```

## Shared files

Files outside 040-only paths that 040 touches. **Append-only** = adds entries next to others, changes no
existing line; **modify** = changes existing code. Foundation-owned files are touched only after
Foundation lands.

| File | Change | Why |
|---|---|---|
| `migrations/` | append-only: **1** new file `NNNN_behaviour_notes.sql`; no demo migration | tables, RLS, functions (FR-042) |
| `migrations/0028_attendance_and_cover.sql` | none; if the contact purpose enum needs a value, `ALTER TYPE … ADD VALUE` goes in 040's own migration | FR-022, research §10 |
| `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` | append-only: `behaviour-*` keys | FR-005 to FR-008, all copy |
| `android/app/src/main/res/values*/strings.xml`, `ios/Manbitna/Resources/Localizable.xcstrings` | modify (regenerated by `tools/i18n-export`) | mobile copy |
| `tools/seed/src/demo/mod.rs` | append-only: `mod behaviour;` and its call; **modify**: bump `VERSION` (18 → next) | FR-039 |
| `tests/access/tests/main.rs` | append-only: `mod behaviour_notes;` | FR-042 |
| `tests/access/src/lib.rs` | append-only: six tables in `TENANT_TABLES` and `PRIVATE_TABLES`; new functions in `APP_CALLABLE_FUNCTIONS` (array length changes) | FR-042 |
| `tests/access/tests/demo_template.rs` | none expected (every new table gets demo rows) | FR-039 |
| `crates/domain/src/lib.rs`, `crates/db/src/lib.rs`, `crates/app/src/lib.rs` | append-only: module lines | new modules |
| `crates/domain/src/policy.rs` | append-only: `WriteBehaviourNote`, `DirectBehaviourNotes` | FR-001, FR-019 |
| `crates/db/src/context.rs` | append-only: actor flags for the nav (writes notes, is direction) | FR-019, FR-024 |
| `crates/db/src/audit.rs` | append-only, if actions are enumerated: `behaviour_note.*` | FR-030, FR-031a |
| `crates/app/src/web/mod.rs`, `crates/app/src/api/mod.rs` | append-only: `.merge(behaviour::routes())` | routes |
| `crates/app/src/nav.rs` | append-only: two `Def` entries (Comms for directors, Community for teachers) and the unread badge source | FR-019, FR-024 |
| `crates/app/src/mcp/catalog.rs` | append-only: 15 tools | FR-038 |
| `crates/worker/src/events.rs`, `crates/devserver/src/main.rs` | append-only: the `behaviour_note` job kind in the queue dispatch | FR-043 |
| `crates/app/templates/components/attendance.html` | **modify**: `register_row` macro gets an optional note-button argument (default off, other callers unchanged) | FR-002 |
| `crates/app/templates/attendance/teacher/register.html`, `attendance/office/register_office.html` | modify: pass the note button and lesson count | FR-002 |
| `crates/app/src/web/teacher/attendance/registers.rs`, `crates/app/src/web/office/attendance/registers.rs` | modify: per-row note counts for the lesson (one query) | FR-002 |
| `crates/app/templates/students/record.html`, `_record_header.html`, `crates/app/src/web/students/record.rs` | modify: «السلوك» tab and header action | FR-004, FR-025 |
| `crates/app/templates/schedule/teacher_group.html`, `crates/app/src/web/teacher/groups.rs` | modify: row selection and the batch action | FR-004 |
| `static/sw/register.js` | modify: queue note posts with the register, same replay order | FR-003 |
| `static/css/components.css` | none: 040 styles live in `static/css/behaviour.css`; the `.seg` ink fix is out of scope | FR-037 |
| `static/icons.svg`, `design/tokens.json` | none: existing icons only | FR-005 |
| Foundation item-type registry (F-005): server `crates/db/src/inbox/child_items.rs` (closing rule list `CLOSES_ON_ACKNOWLEDGEMENT`); Android `inbox/ChildItemViews.kt`; iPhone `Pages/Inbox/ChildItems.swift` and `Home/RoleHomeView.swift` | append-only: `behaviour_note` renderer for the guardian Home card, child's-page entry and item page | FR-013 to FR-016 |
| Foundation card registry (F-027): `crates/app/src/homes.rs` (`AttentionProviders::default()`, `AttentionCard::icon`); Android `home/` attention block route registry; iPhone `OfficeHomeModels.swift` `AttentionBlock` routes | append-only: two card types | FR-044 |
| `crates/domain/src/notifications.rs` (F-037) | none if Foundation adds `TeacherNotes`; 040 only emits events in that category | FR-035 |
| `crates/app/src/demo/inbox_delivery.rs` | none: `DemoPush` already writes pushes to the demo mailbox | FR-040 |
| `crates/app/tests/demo_mailbox.rs`, `crates/app/tests/log_privacy.rs`, `crates/app/tests/mcp.rs`, `tests/access/tests/mcp.rs` | append-only: 040 cases | FR-031, FR-038, FR-040 |
| `tools/tokens/src/parity.rs` | append-only: 040 page rows | FR-036 |
| `ios/ManbitnaAPI/Package.swift`, `ios/ManbitnaAPI/sync-contracts.sh` | append-only: `Behaviour040` module and its copy pair | API client |
| `android/.../ui/components/Attendance.kt` (`MbRegisterRow`), `ios/Manbitna/UI/Components/Attendance.swift` (`MbRegisterRow`) | **modify**: optional note action and count (default absent) | FR-002 |
| `android/.../attendance/RegisterScreens.kt`, `ios/Manbitna/Pages/Register/RegisterView.swift` | modify: open the compose sheet from the row | FR-002 |
| `android/.../attendance/local/{RegisterDatabase,RegisterStorage,RegisterMigrations}.kt`, `android/.../attendance/sync/{SyncEngine,RegisterWorkers}.kt` | **modify**: a notes outbox table (Room migration) synced after marks | FR-003 |
| `ios/Manbitna/Offline/{RegisterStore,SyncEngine}.swift` | **modify**: notes outbox synced after marks | FR-003 |
| `android/.../students/StudentRecordScreen.kt`, `ios/Manbitna/Pages/Student/StudentRecordPage.swift` | modify: «السلوك» tab | FR-004, FR-025 |
| `android/.../groups/GroupsScreens.kt`, `ios/Manbitna/Pages/Staff/GroupsViews.swift` | modify: selection and batch action | FR-004 |
| `android/.../home/SchoolSections.kt`, `ios/Manbitna/Navigation/NavSections.swift` | append-only: «ملاحظات السلوك» (director), «ملاحظاتي» (teacher) | FR-019, FR-024 |
| `android/.../MainActivity.kt` (deep links), `ios/Manbitna/App/NotificationRouter.swift`, `ios/Manbitna/App/LinkRouter.swift` | append-only: route for the staff-side note link (guardian side is F-005/F-037) | FR-035 |
| Android/iOS family Home and child page (`home/family/*`, `family/ChildProfileScreen.kt`, `ios/Manbitna/Home/FamilyHomeView.swift`, `Pages/Family/FamilyProfileViews.swift`) | none by 040 directly; Foundation renders item types from its registry, 040 registers its renderer | FR-014, FR-015 |
| Android/iOS office home (`home/OfficeHome*.kt`, `Pages/OfficeHome/*`) | none by 040 directly; F-027 renders card types | FR-044 |

`<android>` above = `android/app/src/main/java/com/manbitna/app`.

## Parallel lanes

After the DB and domain tasks of Phase 2, the layers run in parallel: **server/web**, **API + MCP**,
**Android**, **iPhone**. Within a layer, stories follow priority. The register-row change (web macro,
`MbRegisterRow` on both platforms, offline queues) is the riskiest shared edit and goes first in each
lane so 038 can build on it.

## Amendment 2026-12-29: finished follow-ups, signatures and actions (FR-045 to FR-047)

Two migrations: `0132` adds the event kind `follow_up_done`; `0133` makes `app.behaviour_note_for_item`
return the author's role and the role of the person who withdrew the note, and reads the new event in the
notification center. `done` is an additive field of the follow-up request.

## What cannot be verified locally

- Arabic copy review by an Arabic-speaking school user.
- SC-001 timing and 200 % text on a physical low-end Android phone and the oldest supported iPhone.
- Real FCM and APNs delivery and lock-screen text.
- CPU time against the 10 ms Workers limit (staging only; the devserver does not enforce it).
- SC-007 needs a real pilot term.

## Complexity Tracking

None. No new dependency, service or layer.
