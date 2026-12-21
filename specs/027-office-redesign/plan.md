# Implementation Plan: Office redesign and student card attendance

**Branch**: `claude/hopeful-germain-3b9b21` (spec drafted on `codex/026-office-redesign`, renumbered 027) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md) · [screens.md](screens.md) · [mockup](../../design/mockups/027-office-redesign/index.html)

## Summary

Two pieces of work share one spec and are planned apart so they can ship apart:

- **A. Office redesign (FR-001–013, 024–026).** Restyle and re-organise the existing web office pages to the eleven reference views. Almost all data already exists (sessions, registers, outstanding list, timetables, groups, inbox, calendar). New work is the shell (rail, header, return context), one canonical dated-session page, the multi-lesson overlap picker, the overdue count definition shared by Home and Today, and the late-register reminder review. No new tables.
- **B. Card scanning (FR-014–023).** Extend 020. Add an **entrance** mode that resolves the pupil's eligible register from the card alone, a scoped **session** mode that already exists on Android/iPhone, and a **web camera** scanner. Needs a `card_scanning` permission, an `entrance` scan context, new outcomes, a resolver query, and recent-entrance reads. The web gets its first camera scanner. Android and iPhone screens are deferred to a later spec; this feature ships the API they need.

The approach reuses `db::check_in`, `check_in_attempts`, the signed card code (`crate::check_in`), the outbox arrival event, and the htmx + Askama page pattern. No new service, queue or table is added (one table gains columns).

## Technical Context

**Language/Version**: Rust (edition of workspace) on Cloudflare Workers; Askama + htmx; Kotlin/Compose; Swift/SwiftUI
**Primary Dependencies**: existing only on the server. Web scanner: browser `BarcodeDetector` with a lazily loaded vendored decoder fallback (see research R3, Complexity Tracking). Native camera libraries are out of scope (deferred, research R5).
**Storage**: PostgreSQL (Neon), RLS per school. One migration: permission value, outcome values, `check_in_attempts.context`, resolver function.
**Testing**: `cargo test` (domain, db, app), `tests/access` module `entrance_scan` (one binary, add `mod` line), Playwright e2e under `tests/e2e/redesign`
**Target Platform**: web (desktop first, phone usable). Android and iPhone deferred to a later spec
**Project Type**: web + JSON API (native clients follow in a later spec)
**Performance Goals**: entrance scan result within 2 s of recognition (SC-003); ≤ 10 ms CPU and ≤ 50 subrequests per request; target ≤ 5 DB round trips per scan
**Constraints**: ≤ 30 KB gzip JS per page; scanner decoder fallback loaded only on the scanner page after camera permission; scans are online only (FR-018)
**Scale/Scope**: 11 web views, 2 scanner contexts on 3 platforms, ~33 sessions/week and ~16 groups in the reference school

## Constitution Check

*Gate before research; re-checked after design (below).*

| Principle | Status | How |
|---|---|---|
| I Arabic first / RTL | Pass | All copy in the Fluent catalog; bidi isolation for names; RTL e2e on all 11 views (SC-005) |
| II One school, one tenant | Pass | Resolver runs under RLS in one transaction; second-school negatives for every new route and the resolver |
| III Access follows relationships | Pass, new grant | `card_scanning` is a school-scoped, expiring grant. Role alone never grants entrance scanning. Re-checked on every request. Negative tests listed in research R9 |
| IV History preserved | Pass | Scans append to `check_in_attempts`; marks keep `check_in_card` source; corrections stay attributed under 004 |
| V Money | n/a | Fees appear on Home only for authorised readers; no ledger change |
| VI Configured per school | Pass | Uses school scan switch, lead minutes, mode, digits, style; second fixture school in tests |
| VII Phone first | Pass | Register and scanner journeys on phone; phone stacked layouts per screens.md |
| VIII Pilot simplicity | Pass with 1 justified item | Decoder fallback for web (Complexity Tracking) |
| Tech constraints | Pass | Rust crates own rules; no JS build step; OpenAPI contract written first. **Parity exception**: the constitution allows a web-only function only if the plan records why. Scanning and the redesigned pages are web-only in 027 because the native apps are specified and built in a separate later spec; this spec ships the JSON contract they need, and the parity obligation (017 FR-003) moves to that spec. Neither phone app changes in 027, so `tokens parity` stays green |

**Post-design re-check**: unchanged. Only new dependency is the web decoder fallback. No new infra, so `infra/` is untouched.

## Project Structure

### Documentation (this feature)

```text
specs/027-office-redesign/
├── spec.md · screens.md · checklists/requirements.md   # from the design handoff
├── plan.md            # this file
├── research.md        # decisions R1–R12
├── data-model.md      # schema and resolver changes
├── quickstart.md      # validation scenarios
├── contracts/
│   ├── entrance-scan.md   # JSON API (OpenAPI amendment) for Android/iPhone
│   └── web-routes.md      # web pages, fragments, return context
└── tasks.md           # created by /speckit-tasks
```

### Source Code (existing layout, files touched)

```text
migrations/0073_card_scanning.sql            # permission value; 0074 uses it
migrations/0074_entrance_scans.sql           # context column, outcomes, resolver fn
crates/domain/src/roles.rs                   # Permission::CardScanning
crates/domain/src/attendance/check_in.rs     # Outcome::{NoSession, Choose, StaleChoice, NotAuthorised}; eligibility pure fn
crates/db/src/check_in.rs                    # entrance(), recent_entrances()
crates/app/src/api/check_in.rs               # POST /check-ins/entrance, GET /check-ins/recent
crates/app/src/web/office/                   # today, sessions, timetable, groups, calendar restyle; scan.rs (new)
crates/app/src/web/inbox.rs                  # folders and review step
crates/app/src/nav.rs                        # rail order, sections, parent-stays-selected
crates/app/templates/{layouts,office,attendance/office,inbox}/   # page templates
static/css/{tokens,components}.css, static/js/scan.js (new), static/js/vendor/qr-decode.js (new, lazy)
locales/                                     # Arabic first, fr/en
tools/seed/src/demo/                         # entrance demo data, demo mailbox sender stays local
android/app/src/main/java/com/manbitna/app/{checkin,schedule,...}   # entrance screen, redesigned register
ios/Manbitna/Pages/CheckIn/                  # entrance screen, redesigned register
tests/access/tests/entrance_scan.rs (+ mod line in main.rs); tests/e2e/redesign/
```

**Structure decision**: keep the current web + API layout; no native code changes. Redesign is edits to existing pages, not a parallel set of pages, so existing authorised destinations stay reachable (FR-002).

## Delivery milestones

Each milestone is demonstrable alone and independent enough for its own session. M4 can start immediately; M1 and M4 touch different files.

| # | Milestone | Covers | Depends on |
|---|---|---|---|
| M1 | Shell, Home, Today, Late registers, Session search | FR-001–005, 007 (nav part) | none |
| M2 | Canonical dated session page and register restyle, overlap picker, weekly overview, group week, room/cover/cancel | FR-006–013 | M1 (shell, return context) |
| M3 | Groups, Messages, Calendar | FR-024–026 | M1 |
| M4 | Scanning backend: grant, entrance resolver, outcomes, API, web scanner, recent entrances | FR-014–023 (server + web) | none |
| M5–M6 | Android and iPhone scanner and register | Deferred to a later spec; uses `contracts/entrance-scan.md` | M4 contract |
| M7 | Demo data, demo mailbox coverage, RTL/a11y review, trial prep | FR-027, SC-001–005 | all |

M5 and M6 are not built here. When the native spec is written they must land together (AGENTS.md parity rule).

## Complexity Tracking

| Item | Why needed | Simpler alternative rejected because |
|---|---|---|
| Web QR decoder fallback (vendored, lazy, scanner page only) | FR-014 requires camera scanning on web. `BarcodeDetector` is missing on Safari and desktop Firefox | Native API alone leaves iPhone web and desktop staff without scanning. The decoder is loaded only after camera permission so no other page grows; scanner page keeps its own measured budget |
| New `card_scanning` permission | FR-015 forbids deriving the grant from a job title | Reusing `contact_visibility` or a role would leak authority across sensitive areas |

## Foundation for 038–040 (2026-12-20)

The amendment (FR-028 to FR-033) adds the «يحتاج انتباهك» block on the office home, built beside the existing decision rows in `crates/app/src/homes.rs` and served to phones through `/home/summary`. Features add card providers; no feature adds its own home widget. Tasks: Phase 8 of `tasks.md` (T056 to T063).

### Shared files

These files are touched by more than one foundation task, in 005, 037, 027 and 033, and later by 038, 039 and 040. One writer at a time; merge in the order given.

- **Migrations**: the last migration is `0083_notification_preferences.sql`. The foundation takes `0084_inbox_child_items.sql` (005 T063) and `0085_notification_categories_038_040.sql` (037 T040). 027 and 033 add none. 038, 039 and 040 take the next free numbers when they merge, never reusing one.
- **Strings**: `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` (005 T071, 037 T042, 027 T060).
- **Demo seed**: `tools/seed/src/demo/` and `VERSION` in `tools/seed/src/demo/mod.rs` (now 18): bump once per merged change that adds seed rows (005 T074), and keep `tests/access/tests/demo_template.rs` passing.
- **Access tests**: `tests/access/tests/main.rs` gets one `mod` line per new suite (005 T073 adds `inbox_child_items`; `notifications` exists).
- **Allowlist**: `APP_CALLABLE_FUNCTIONS` in `tests/access/src/lib.rs`, for any new SQL function the app calls (005 T063).
- **Routes**: `crates/app/src/api/inbox.rs` and `crates/app/src/api/home.rs`, merged in `crates/app/src/api/mod.rs` (005 T070, 037 T046, 027 T059).
- **OpenAPI**: `specs/005-school-inbox/contracts/openapi.yaml`, `specs/037-mobile-push-notifications/contracts/openapi.yaml`, `specs/012-school-styles-redesign/contracts/openapi.yaml`, and the client copies `ios/ManbitnaAPI/Sources/Inbox005/openapi.yaml` and `ios/ManbitnaAPI/Sources/Home012/openapi.yaml`; Android `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt` and `android/app/src/main/java/com/manbitna/app/api/OfficeApi.kt`.
- **Web styles**: `static/css/components.css` (005 T071, 027 T058).
- **Android home and inbox**: `android/app/src/main/java/com/manbitna/app/home/OfficeHome.kt`, `home/OfficeHomeBlocks.kt`, `home/family/FamilyHomeScreen.kt`, `family/ChildProfileScreen.kt`, `inbox/NotificationPreferencesScreen.kt`, `inbox/InboxLinkGate.kt`, and `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt`.
- **iPhone home and inbox**: `ios/Manbitna/Pages/OfficeHome/OfficeHomeView.swift`, `OfficeHomeModels.swift`, `ios/Manbitna/Home/FamilyHomeView.swift`, `FamilyHomeModel.swift`, `ios/Manbitna/Pages/Family/FamilyProfileViews.swift`, `ios/Manbitna/Pages/Inbox/InboxSettingsViews.swift`, `InboxLinkGate.swift`, `ios/Manbitna/App/NotificationRouter.swift` and `ios/Manbitna/Manbitna.entitlements`.
- **Push delivery**: `crates/app/src/inbox/delivery.rs`, `crates/db/src/inbox/dispatch.rs`, `crates/worker/src/push.rs`, `crates/worker/src/push.js`, `crates/app/src/demo/inbox_delivery.rs` (005 T069, 037 T042 to T048).

Files with recent edits from another session, read before writing: `migrations/0083_notification_preferences.sql`, `android/api/src/main/kotlin/com/manbitna/api/inbox/InboxApi.kt`, `android/app/src/main/java/com/manbitna/app/inbox/NotificationPreferencesScreen.kt` and `.specify/memory/constitution.md`.
