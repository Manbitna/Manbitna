# Implementation plan · 033 mobile school hub

**Branch**: `033-mobile-school-hub` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md) · [Research](research.md) · [Data model](data-model.md) · [Layout contract](contracts/layouts.md) · [Quickstart](quickstart.md)

## Summary

Replace the bottom bar's المزيد slot with المدرسة, merge the inbox, chat and suggestion box into one Messages hub, and pick the layout from the selected role. Client only: no server, SQL, API or infrastructure change (FR-014). One plan for both phones. Android is built first and reviewed; iPhone follows the same tables and fixtures.

## Technical Context

- **Android**: Kotlin, Jetpack Compose, existing `SchoolPage`/`SchoolRoute`/`SchoolAccess`/`SchoolNavigation` in `android/app/src/main/java/com/manbitna/app/home/`. JUnit unit tests (`app/src/test/.../home/`), Compose instrumented tests (`androidTest`), Paparazzi-style snapshots under `app/src/test/snapshots/`.
- **iPhone**: Swift, SwiftUI, `ios/Manbitna/{Navigation,Home}/`, XCTest in `ios/ManbitnaTests/Navigation/`.
- **Storage**: none new. UI state rides on `SchoolNavigation.save/restore`.
- **Dependencies**: none new (constitution VIII).
- **Performance**: home screen within 2 s on a low-end phone, app under 15 MB (constitution budgets). The badge adds one rooms read next to the existing inbox read; both are already fetched when their segment opens.
- **Scale**: about 25 pages, 6 sections, 4 roles with the Hub layout.
- **Unknowns**: none left. The page-to-section audit and the real role list are in [research.md](research.md) R2–R4.

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first, RTL | New labels are Fluent/Android string keys with Arabic first. Directional icons and focus order checked in the quickstart. Pass |
| II One school | No new data. Expanded state and search are cleared on school change (R7). Pass |
| III Access follows relationships | Every entry still goes through `SchoolAccess.allows`, rechecked on open; layouts decide presentation only. Negative tests listed in the quickstart. Pass |
| IV History | Not touched. Pass |
| VI Configured per school | Layout and section tables are fixed by design (spec assumption); school opt-ins (chat, suggestions) already gate the segments. Pass |
| VII Phone first | Two taps to any favourite, three to any page. Pass |
| VIII Simplicity | Reuses existing routing and screens; no new dependency or layer. Pass |
| Budgets | No server work; one extra read for the badge. Pass |

Re-checked after design: no violation.

## Project structure

```text
specs/033-mobile-school-hub/  spec.md plan.md research.md data-model.md quickstart.md contracts/layouts.md tasks.md
android/app/src/main/java/com/manbitna/app/home/
  RoleLayout.kt        NEW   role → layout table, bar, favourites (contracts/layouts.md)
  SchoolSections.kt    NEW   six sections and pages, filter by SchoolAccess
  SchoolHubScreen.kt   NEW   replaces MoreScreen: search, favourites, expanding sections
  MessagesSegments.kt  NEW   segment row on Inbox | Conversations | Suggestions, unread total
  OfficeNavigation.kt  EDIT  officeTabs/moreSections → use RoleLayout/SchoolSections
  RoleShell.kt         EDIT  teacher/family bars built from RoleLayout; drop extra tabs
  SchoolNavigation.kt  EDIT  SchoolPage.More → School; allows()
  OfficeHome.kt        EDIT  confirm alert and now cards come first (FR-009)
android/app/src/main/res/values{,-ar,-fr}/strings.xml  EDIT  new keys
ios/Manbitna/Navigation/NavSections.swift, Home/{RoleShell,MoreView}.swift   mirrored (phase 2)
tools/seed/src/demo/   EDIT if a demo role is missing (FR-013)
```

## Phases

**Phase A · Android** (built and reviewed first)
1. Tables and tests: `RoleLayout`, `SchoolSections`, `LayoutTableTest` and a coverage test that every page offered by today's `moreSections` is placed once or excepted (R3).
2. Segment row on `Inbox`, `Conversations` and `Suggestions`, badge total; remove the extra Conversations and Suggestions tabs. The wide-screen side sheet stays, built from the section table.
3. `SchoolHubScreen` replaces `MoreScreen`: search, favourites, expanding sections, saved state, account and switch-school rows at the foot.
4. Bars from `RoleLayout` for every role; Home order for the office; strings in ar, fr, en.
5. Tests: access negatives, role switch changes layout, RTL and large-text snapshot, back-stack walk (`SchoolBackWalkTest`), instrumented walk for director, teacher, guardian.

**Phase B · iPhone** (after Android review): mirror each Android step against `NavSections.swift`, `RoleShell.swift`, `MoreView.swift`, run the same fixture, then `cargo run -p tokens -- parity`.

**Phase C · Close**: spec 028 FR-002 and screen M01 marked superseded, `specs/README.md` status, demo roles checked (FR-013).

## Risks

- Deep links and notifications that open Inbox or Conversations directly must land inside the hub (R6); one test per link kind.
- iOS and Android differ today (suggestions reachable from different places); the shared fixture is what keeps them equal.
- Learning section is empty on phones until 029 reaches them; the empty-section rule hides it.
- Teacher bar gains a fifth item; check at 200% text and at 320 dp width.
