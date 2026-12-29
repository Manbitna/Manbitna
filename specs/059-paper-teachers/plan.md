# Implementation Plan: Teachers on paper, stage 1

**Branch**: `059-paper-teachers` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Scope**: User Stories 1 to 7 and 9, FR-001 to FR-049, SC-001 to SC-009, SC-011 and SC-012. Stage 2 (User Story 8, FR-050 to FR-058,
SC-010: reading a sheet from a photo) is **not planned here**. Only the corner marks (FR-012) and the layout
version in the code (FR-013) prepare it.

## Summary

The office prints sheets, checks them in when they come back, and enters them in the teacher's name. A new `paper_sheets` table freezes what each
sheet shows, so the screen matches the paper. Entering reuses the register and progress code already there,
through set-based versions and a `sheet_id` that says which teacher and which paper a record comes from. A pupil
without a learning unit stops getting one silently.

## Technical Context

**Language/Version**: Rust (Cloudflare Workers, Askama, htmx), Kotlin (Compose), Swift (SwiftUI)

**Primary Dependencies**: none new. `qrcodegen` and Browser Run are already used (020, 045)

**Storage**: Postgres on Neon; one migration ([data-model.md](data-model.md))

**Testing**: `domain`, `access-tests`, `app` tests, Android and iPhone test classes, `tokens -- parity`

**Target Platform**: web, Android, iPhone, director MCP server

**Performance Goals**: SC-002 and SC-003

**Constraints**: 10 ms CPU and 50 subrequests per request; 30 KB of compressed JavaScript per page; Browser Run
one request every 10 seconds on the free plan

**Scale/Scope**: a few paper teachers per school, groups up to 35, about 30 sheets a week

## Constitution Check

| Principle | How | Result |
|---|---|---|
| I Arabic first | copy in `locales/*.ftl`, RTL mockups approved, school review of the sheets before done | pass |
| II One tenant | row-level security on the four tables; the sheet code is signed per school; tests with a second school | pass |
| III Verified access | the teacher's relationship is checked at the date of the work, on each save (R10); scanning grants nothing | pass |
| IV History | insert-only tables; corrections stay new records; the true actor is always the office member (R1) | pass |
| V Money | not touched; entering in a teacher's name creates no pay | n/a |
| VI Per school | weekend, attendance mode, digits, letterhead and choices per school; the marks of the three words are fixed (FR-024) | pass |
| VII Phone first | both apps in the same change. Notifications: families as if the teacher had recorded it; none for the office, which has a home card (FR-041) | pass |
| VIII Simplicity | no dependency or service; one new script under 2 KB | pass |
| Workers limits | 30-page batches, set-based saves (R4, R9) | to prove in slices 2 and 4 |
| Privacy | sheets hold names only, are not stored, and prints are audited; real data waits for the Law 18-07 gate | pass |

Re-checked after design: unchanged.

Required negative tests: another school's sheet, number and code; a teacher, finance officer and guardian on every
route; an administrator on a behaviour slip; a teacher not assigned, or whose assignment ended, on the date; a
substitute on a progress sheet; a pupil who left the group; a register already sent; a column not marked as
taken; a forged or altered code; a slip's code opened by an administrator; a code opened signed out.

## Project Structure

```text
specs/059-paper-teachers/   plan.md research.md data-model.md quickstart.md contracts/

migrations/0121_paper_sheets.sql             tables, columns, register guard, push function, note policy
crates/domain/src/paper.rs                   new: sheet states, due rules, words, note composition
crates/domain/src/progress/                  `plan` moved from the map page, optional unit, start
crates/domain/src/policy.rs                  ManagePaper, EnterForTeacher
crates/db/src/paper.rs                       new: sheets, events, work marks, choices
crates/db/src/progress/                      set-based writes, `preference` returns an option
crates/db/src/registers.rs                   sheet and quiet on submission and release
crates/app/src/paper/                        new: building sheets, codes, entry; shared by web, API and MCP
crates/app/src/web/paper.rs, api/paper.rs    new: routes, `/p/{payload}` and check-in
crates/app/src/{school_host,invalid_log}.rs, web/well_known.rs   the `/p/` path
crates/app/src/{places,homes}.rs, web/office/{scan,staff}.rs, web/behaviour.rs, mcp/catalog.rs
crates/app/templates/paper/                  new: list, print, enter, one entry page per kind
crates/app/templates/print/sheet*.html, sheet.css   new: the sheets, from the mockup's sheets.py
static/js/paper-entry.js, static/css/paper.css      new
locales/{ar,fr,en}.ftl
android/app/src/main/java/com/manbitna/app/paper/   new, plus checkin/, staff/ and the manifest's App Links
ios/Manbitna/Pages/Paper/                    new, plus CheckIn/, Staff/ and sync-contracts.sh
tools/seed/src/demo/paper.rs                 new, and explicit units in progress.rs
tests/access/tests/paper.rs (+ mod line), crates/app/tests/paper.rs
```

**Structure Decision**: existing layout. `crates/app/src/paper/` holds what the web, the API and MCP share, so the
three cannot differ.

## Slices

Each is usable alone. A slice with screens ships on the web, Android and iPhone together (017 FR-003).

1. **Learning unit "not set"** (story 4, without the sheet): optional unit, start, group action, the state on
   progress pages, for every teacher. Independent of paper, and what later sheets rely on.
2. **Attendance end to end** (stories 1 and 2): migration, way of working, sheets, codes, list, printing with the
   programme, attendance entry, late rule, home card, no reminders. The code is the link from the first printed sheet,
   and opens it at the right column from the app or any camera.
3. **Check-in, slips and requests** (stories 9 and 6): «استلام الأوراق», `written_by`, the request form with its
   teacher code, «إدخال ورقة».
4. **Recitation and the start sheet** (stories 3 and 4): set-based saves, three words, the push function.
5. **Exercises, end of term, availability** (story 5): the choices and their settings page.
6. **Assistant tools, demo states, Arabic review**, and the checks of [quickstart.md](quickstart.md).

Story 7 (phones) is part of each slice. Slices 1 and 2 are separate pull requests; slice 2 alone already covers
the daily need.

## Where each requirement is built

| Slice | Requirements |
|---|---|
| 1 | FR-031, FR-032, FR-033, FR-034 |
| 2 | FR-001 to FR-006, FR-008 to FR-021, FR-035 to FR-041, FR-044, FR-045, FR-047, FR-048 |
| 3 | FR-007, FR-046, FR-049, and FR-018, FR-035 and FR-036 for behaviour notes |
| 4 | FR-022 to FR-027, FR-030, and the recitation and start sheets of FR-008 and FR-012 |
| 5 | FR-028, FR-029, and the exercise, end-of-term and availability sheets |
| 6 | FR-042, FR-043 |

Each slice adds the demo data of the tables it creates, since the template coverage test fails otherwise; slice 6
completes the states.

## Screens to draw first

Not in the approved mockups, and needed before their slice (`DESIGN.md`: build the approved mockup):

| Slice | Screen |
|---|---|
| 1 | "Unit not set" on the pupil's and the group's progress, web and phones |
| 4 | Start sheet on phones |
| 5 | Exercises and end of term on phones; the page that edits the ready-made choices |

## Risks

- **Slice 1 is visible to everyone.** Pupils without a chosen unit lose their suggested passage the day it ships.
  The group action ships with it, and the school is told before.
- **CPU of a 30-page print** is unproven (R4). The page limit is the lever.
- **A printed layout is a contract.** Once sheets are on paper, moving a circle needs a new layout version. A test
  fixes the positions per version.
- **The link is printed too.** `/p/` and the payload's layout can never change meaning; a new form needs a new type or
  version byte. The first pull request that prints must already carry it.
- **Three marks only** make averages of paper pupils coarser than those of app pupils. Accepted by the founder; the
  school confirms 20, 16 and 10.
- **The register guard and the push function are shared** by attendance and progress. Their access tests run with
  this feature's.

## Complexity Tracking

None.
