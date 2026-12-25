# Implementation Plan: Simpler navigation

**Branch**: `049-simpler-navigation` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md) · [Research](research.md) · [Data model](data-model.md) · [Navigation contract](contracts/navigation.md) · [Counts API](contracts/openapi.yaml) · [Quickstart](quickstart.md) · [Mockups](../../design/mockups/049-simpler-navigation/)

## Summary

Replace the five tables that place pages today with one table of entries, tabs and pages, and draw the web menu, the tab rows, «إدارة المدرسة», the phone bars, the School list and the search pages from it. Pages keep their addresses, checks and content. Two lists become one («اليوم» and the session search), two pages share a tab (absences and cover), one page of links is new (`admin`), and one light request fills the counts after the page has loaded.

The web on computers ships first. The phone web, Android and iPhone follow together, because the parity check ties them to each other (R11).

## Technical Context

**Language/Version**: Rust (Worker crates), Kotlin, Swift, at the repository's current versions

**Primary Dependencies**: Askama and htmx, Jetpack Compose, SwiftUI. None new

**Storage**: PostgreSQL, read only. No migration. One dismissed flag on each device

**Testing**: `cargo test` (unit, `navigation_us1`, access suite), Playwright, JUnit, XCTest, `tokens parity` and `tokens budget`

**Target Platform**: Cloudflare Workers; modern browsers; Android; iPhone

**Project Type**: web application with two native apps

**Performance Goals**: pages no slower than today; counts within 2 s; `menu/counts` at most 5 ms of CPU and 5 round trips

**Constraints**: 10 ms of CPU and 50 subrequests per request; 30 KB of compressed JavaScript per page; works without JavaScript

**Scale/Scope**: 6 roles, 12 entries, about 45 pages placed, 1 new page, 2 new read endpoints, no new screen on the phones except the administration list

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first, RTL | New words go to the Fluent catalog in ar, fr and en, Arabic first. An Arabic-speaking school user checks the names before each release that shows them (T041, T060). Pass |
| II One school | Counts are read in the request's school through the existing policies. A test uses a second school. Pass |
| III Access follows relationships | No permission changes. The table names the action each page already checks, and each page checks again when it opens. Negative tests are in the quickstart. Pass |
| IV History | Nothing is written. Pass |
| V Money | The fee pages move; no amount is read or shown by the menu. Pass |
| VI Per school | Entries are the same for every school. Opt-ins (chat, suggestions, scanner) are read as today. Checked with the second fixture school. Pass |
| VII Phone first, notifications | A teacher reaches a register in one tap from Home. The feature sends nothing. Pass |
| VIII Simplicity | Fewer tables, no dependency, no migration. Pass |
| Budgets | One extra light request per page view on computers (R6). Pass, measured on staging |
| Parity | Android and iPhone change together. Six pages stay web only, with the reason (R10). Pass |

Checked again after the design: no violation, so no complexity to justify.

## Project Structure

### Documentation (this feature)

```text
specs/049-simpler-navigation/
├── spec.md  plan.md  research.md  data-model.md  quickstart.md
├── contracts/navigation.md  contracts/openapi.yaml
├── checklists/requirements.md
└── tasks.md            (from /speckit-tasks)
```

### Source Code (repository root)

```text
crates/app/src/
  nav.rs                    REWRITE  one ENTRIES table; menu, tabs, bar, School list, admin rows
  page.rs                   EDIT     Shell: tabs(), within(), counts hook; drops message_tabs and admin hrefs
  spotlight.rs              EDIT     page rows from the table, with old names as aliases
  web/menu_counts.rs        NEW      HTML badges; replaces web/messages_badge.rs
  api/menu_counts.rs        NEW      JSON twin
  web/admin/home.rs         NEW      GET …/admin
  web/admin/nav.rs          DELETE   with settings.rs::admin_tabs
  web/office/mod.rs         EDIT     drops daily_ops_tabs
  web/office/{today,sessions}.rs         MERGE  one list handler, two addresses
  web/office/{calendar,changes,timetable,groups}.rs, web/school_hub.rs, web/home.rs  EDIT
crates/db/src/menu.rs       NEW      one statement for the day's figures
crates/app/templates/
  layouts/_place_tabs.html  NEW
  components/navigation.html  EDIT   side_nav without headings or fold; count placeholders
  admin/home.html           NEW
  school/hub.html, homes/director.html, and the pages that printed their own tabs   EDIT
static/css/components/navigation.css, static/js/ui.js    EDIT  (static/js/school.js deleted with the filter)
locales/{ar,fr,en}.ftl      EDIT
android/app/src/main/java/com/manbitna/app/home/
  RoleLayout.kt, SchoolSections.kt, SchoolHubScreen.kt, RoleShell.kt, OfficeNavigation.kt, OfficeHome.kt   EDIT
  PlaceTabs.kt, AdminScreen.kt    NEW
ios/Manbitna/{Navigation,Home}/   the same, mirrored
tools/tokens/src/parity.rs  EDIT     compares entries, tabs, bars and rows; lists the six exceptions
crates/app/tests/navigation_us1.rs, tests/access/tests/menu_counts.rs (+ `mod` line in main.rs), tests/e2e/**   EDIT/NEW
```

**Structure Decision**: the existing layout. The rule about places stays in `nav.rs`, reads stay in `crates/db`, and each phone keeps its own copy of the table, held equal by `tokens parity`.

## Milestones

Each is a pull request that can go to production on its own.

1. **Places and tabs (web)**. The new table beside the old one, `_place_tabs.html`, «اليوم» merged with the session search, absences and cover in one tab, closures split from the calendar, versions moved beside the drafts, group tabs, no second tab row. The old menu stays. *Shows*: every page has its tab, and late registers finally have one.
2. **«إدارة المدرسة»** (US2). The new page, back links, the end of both admin tab rows. The old menu gets an entry for it until milestone 3, so nothing is out of reach.
3. **The new web menu** (US1, US4 on computers, US5). Menu for all six roles, counts, search names, the note, updated guidance texts. *Shows*: the complaint is answered on computers.
4. **Phones** (US3, US4). Phone web, Android and iPhone in one change: bars, School list, tab rows, administration list, bell, day choice on «اليوم», note, parity. Deletes the old tables.
5. **Close**. Staging measurements, the moderated test (SC-004), `DESIGN.md` navigation section, and notes in the specs this one amends.

## Risks

| Risk | Answer |
|---|---|
| A page loses its way in during the move | The one-place test and the "old addresses" test exist from milestone 1, before anything is removed |
| Computers and phones differ between milestones 3 and 4 | Page and tab names are already the same. Keep the gap short; hold milestone 3 if 4 slips |
| People look for «البحث في الحصص» or «الأشخاص» | Old names in search (FR-023) and the note on Home |
| «الجرد» or «الأنشطة» turns out to be used every week | Ask the founding school before milestone 3. Moving one back is one line of the table |
| An older app opens the wrong page from search | Page ids never change or move (R8), with a test |
| Extra requests on the free tier | Measured on staging; the shortcut comment names the limit and the next step |
| Other branches edit `nav.rs` or the office pages at the same time | Milestone 1 is small and lands first |
