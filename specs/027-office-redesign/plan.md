# Implementation Plan: Office redesign and student card attendance

**Branch**: `claude/hopeful-germain-3b9b21` (spec drafted on `codex/026-office-redesign`, renumbered 027) | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md) · [screens.md](screens.md) · [mockup](../../design/mockups/027-office-redesign/index.html)

## Summary

Two pieces of work share one spec and are planned apart so they can ship apart:

- **A. Office redesign (FR-001–013, 024–026).** Restyle and re-organise the existing web office pages to the eleven reference views. Almost all data already exists (sessions, registers, outstanding list, timetables, groups, inbox, calendar). New work is the shell (rail, header, return context), one canonical dated-session page, the multi-lesson overlap picker, the overdue count definition shared by Home and Today, and the late-register reminder review. No new tables.
- **B. Card scanning (FR-014–023).** Extend 020. Add an **entrance** mode that resolves the pupil's eligible register from the card alone, a scoped **session** mode that already exists on Android/iPhone, and a **web camera** scanner. Needs a `card_scanning` permission, an `entrance` scan context, new outcomes, a resolver query, and recent-entrance reads. Android and iPhone get the entrance screen and the redesigned register/scanner; the web gets its first camera scanner.

The approach reuses `db::check_in`, `check_in_attempts`, the signed card code (`crate::check_in`), the outbox arrival event, and the htmx + Askama page pattern. No new service, queue or table is added (one table gains columns).

## Technical Context

**Language/Version**: Rust (edition of workspace) on Cloudflare Workers; Askama + htmx; Kotlin/Compose; Swift/SwiftUI
**Primary Dependencies**: existing only on the server. Web scanner: browser `BarcodeDetector` with a lazily loaded vendored decoder fallback (see research R3, Complexity Tracking). Android: existing Play services code scanner is **not** enough for a framed in-page preview with continuous scanning, so research R5 selects CameraX + ML Kit bundled scanning. iPhone: existing `AVCaptureMetadataOutput`.
**Storage**: PostgreSQL (Neon), RLS per school. One migration: permission value, outcome values, `check_in_attempts.context`, resolver function.
**Testing**: `cargo test` (domain, db, app), `tests/access` module `entrance_scan` (one binary, add `mod` line), Playwright e2e under `tests/e2e/redesign`, Android/iOS unit tests, `cargo run -p tokens -- parity`
**Target Platform**: web (desktop first, phone usable), Android, iPhone
**Project Type**: web + native mobile + JSON API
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
| Tech constraints | Pass | Rust crates own rules; no JS build step; OpenAPI contract written first; parity rule met by shipping Android and iPhone entrance screens in the same milestone |

**Post-design re-check**: unchanged. Only new dependency is the web decoder fallback and Android CameraX/ML Kit bundle. No new infra, so `infra/` is untouched.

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
migrations/0072_card_scanning.sql            # permission value; 0073 uses it
migrations/0073_entrance_scans.sql           # context column, outcomes, resolver fn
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

**Structure decision**: keep the current web + API + native layout. Redesign is edits to existing pages, not a parallel set of pages, so existing authorised destinations stay reachable (FR-002).

## Delivery milestones

Each milestone is demonstrable alone and independent enough for its own session. M4 can start immediately; M1 and M4 touch different files.

| # | Milestone | Covers | Depends on |
|---|---|---|---|
| M1 | Shell, Home, Today, Late registers, Session search | FR-001–005, 007 (nav part) | none |
| M2 | Canonical dated session page and register restyle, overlap picker, weekly overview, group week, room/cover/cancel | FR-006–013 | M1 (shell, return context) |
| M3 | Groups, Messages, Calendar | FR-024–026 | M1 |
| M4 | Scanning backend: grant, entrance resolver, outcomes, API, web scanner, recent entrances | FR-014–023 (server + web) | none |
| M5 | Android entrance + scoped scanner + redesigned register | FR-014–023, 017 parity | M4 contract |
| M6 | iPhone entrance + scoped scanner + redesigned register | same | M4 contract; `tokens parity` with M5 |
| M7 | Demo data, demo mailbox coverage, RTL/a11y review, trial prep | FR-027, SC-001–005 | all |

M5 and M6 must land together or the parity check fails (AGENTS.md), so they are one change or two PRs merged back to back.

## Complexity Tracking

| Item | Why needed | Simpler alternative rejected because |
|---|---|---|
| Web QR decoder fallback (vendored, lazy, scanner page only) | FR-014 requires camera scanning on web. `BarcodeDetector` is missing on Safari and desktop Firefox | Native API alone leaves iPhone web and desktop staff without scanning. The decoder is loaded only after camera permission so no other page grows; scanner page keeps its own measured budget |
| Android CameraX + bundled ML Kit scanner | An in-page framed preview with continuous scanning and a result line under it (screens.md 11) | The Play services scanner opens a system screen that cannot show results below the frame or resume automatically (FR-021) |
| New `card_scanning` permission | FR-015 forbids deriving the grant from a job title | Reusing `contact_visibility` or a role would leak authority across sensitive areas |
