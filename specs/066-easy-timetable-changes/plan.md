# Implementation Plan: Easy timetable changes

**Branch**: `066-easy-timetable-changes` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/066-easy-timetable-changes/spec.md`

## Summary

The week becomes the place where the timetable is changed. The server places the lessons and says where one fits; a small
script handles the drag. A change made once uses the dated changes of 003. A change made every week gives the lesson's slot
an end date and adds a new slot from that date, inside the same published timetable, so there is no draft or version for a
small change. Each confirmed change is one record, which feeds the recent list, undo, the notices and the family card.

## Technical Context

**Language/Version**: Rust (Workers, Askama + htmx), one plain JavaScript island, Kotlin/Compose, Swift/SwiftUI

**Primary Dependencies**: none new

**Storage**: PostgreSQL, forward-only migrations from `0149` (the next free number when each one is written)

**Testing**: `cargo test -p domain`, access modules, `cargo test -p app`, Playwright, Android and iPhone test classes

**Target Platform**: Cloudflare Workers Free, evergreen browsers, the Android and iPhone apps

**Project Type**: web service with server-rendered pages and two native apps

**Performance Goals**: week page and options in at most 5 round trips; confirming in at most 15, in one transaction

**Constraints**: 10 ms of CPU and 50 subrequests for each request; page scripts at most 30 KB, island at most 3.8 KB; product
CSS at most 35 KB

**Scale/Scope**: about 150 lessons a week in the pilot school, 100 groups at most; a weekly change touches about 40 dated
lessons, a swap about 80

## Constitution Check

| Principle | How it is met |
|---|---|
| I Arabic first | Catalogue text, Arabic written first; right-to-left week; search uses the Arabic normalisation |
| II One tenant | `school_id` and tenant RLS on both new tables, composite keys, isolation tests; second fixture school |
| III Access | Writes for the director and the administrator, checked again on confirm. Family reads through a current verified link. Refusal tests of FR-049 |
| IV History | Old slot rows stay, each change and undo is a new record with an audit event, past and taught lessons keep their guards |
| V Money | Not touched. Teacher pay reads the teacher of record, as today |
| VI Per school | Hours come from the school's lessons; week, time zone and digits from the school |
| VII Phone-first | Both apps in the same change; push assessed in the spec (FR-033 to FR-033b) |
| VIII Simplicity | No new dependency and no new queue; feature alerts, `reconcile_window`, `diff_slots`, 038 and 039 are reused |

**Web only (parity rule)**: preparing a timetable. It needs the whole week and a review on a large screen (FR-046). The two
apps keep the draft editor they have.

Passes before and after design.

## Decisions that matter most

Details and alternatives are in [research.md](research.md).

1. Weekly changes are dated slot rows in the published timetable (R1, R2). This changes the rule that the slots of a published
   timetable never change: its rows still cannot be edited, but one can be ended from a date and followed by another.
2. A generated lesson is identified by its planned date, so it can move to another day (R4).
3. One domain module answers what fits for every surface (R6).
4. Notices are feature alerts that are ready five minutes later. An undone change has no audience (R8).
5. The family card is worked out when Home is read, and expires by itself (R10).

## Project Structure

### Documentation (this feature)

```text
specs/066-easy-timetable-changes/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/openapi.yaml, screens.md, mcp-tools.md
└── tasks.md             written by /speckit-tasks
```

### Source code

```text
migrations/0150…                             enum values; slot validity and guard; slot_date; changes; alerts; dismissals
crates/domain/src/timetable_change.rs        what fits, swaps, first date, undo, card window (new)
crates/domain/src/timetable.rs               validity in desired_sessions
crates/domain/src/notifications.rs           four guardian events
crates/domain/src/spotlight_values.rs        typed time
crates/db/src/timetable/                     slots valid on a date, reconcile for chosen slots, clone, preview, reads
crates/db/src/timetable_changes/             facts, preview, apply, undo, list, family cards (new)
crates/db/src/changes/publish.rs             writes the same record for published apps
crates/db/src/inbox/feature_scope.sql        audience of a change
crates/app/src/timetable_changes.rs          words and JSON shared by web, API and assistant (new)
crates/app/src/api/timetable_changes.rs      contracts/openapi.yaml (new)
crates/app/src/web/office/timetable_week.rs  the week, windows, confirmation (new); web/office/timetable.rs keeps the rest
crates/app/src/spotlight.rs, mcp/catalog.rs  two actions; seven tools
crates/app/templates/office/, homes/         week, windows, family card
crates/worker/src/push.js                    time-sensitive event
static/js/timetable-grid.js                  draw, move, length, Escape
android/app/…/timetable, home/family, api    week, sheets, card
ios/Manbitna/Pages/Staff, Family             the same
tools/seed/src/demo/timetable.rs             recent changes, busy day, draft
tests/access/tests/timetable_changes.rs      rules, access, races, notices, cards (new, with its `mod` line)
```

## Delivery slices

The slices are the order of work inside one pull request to `main` (founder, 2026-12-31). Each leaves the product complete.

| Slice | Contains | Stories |
|---|---|---|
| 1. Ground | Slot validity, `slot_date`, `timetable_changes`, domain rules, reconcile for chosen slots. No visible change | |
| 2. Change a lesson | Week page, windows, once and every week, swap, undo, recent changes, API, assistant, both apps, demo data. Notices to teachers and families, five minutes later | 1, 2, 6, 7 (notices) |
| 3. Family card | Home card and marks in the timetable, on web and apps. The message in «الرسائل» stops here | 7 (card) |
| 4. Add and Spotlight | Drawing a lesson, the new lesson window, the two Spotlight actions, both apps | 3, 4 |
| 5. Prepare | Starting from «الجدول», hours window, change bar, review. The old editor is removed | 5 |

Slice 2 is the smallest useful release. Its notices ship with it, because the window says who will be told and «تراجع» must
stop them.

Each slice amends the older specs it changes (FR-054).

## Risks

| Risk | What reduces it |
|---|---|
| A reader of slots forgets the validity dates and shows an old lesson | The readers are listed in the data model; `slots::list` requires a date; the comparison test generates validity ranges |
| `slot_date` breaks generation or registers | Slice 1 ships alone, with the reconcile, attendance and desired sessions modules run |
| A weekly change is slow for a full year | Measured on 200 slots in the budget module before slice 2 |
| The page scripts pass 30 KB | The budget test has the page; rules and words stay on the server |
| Published apps | Routes and fields are only added |
| Removing the teacher's assignment on undo | The assignment is recorded on the change; tested for a teacher who already had one |

## Complexity Tracking

No violation to justify.
