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

## Foundation for 038–040 (2026-12-20)

The amendment (FR-020) renders the `attention` block of `/home/summary` (027 T059) first on the director's and administrator's Home, on Android then iPhone, in the same change. Tasks: Phase 11 of `tasks.md` (T041 to T045).

### Shared files

These files are touched by more than one foundation task, in 005, 037, 027 and 033, and later by 038, 039 and 040. One writer at a time; merge in the order given.

- **Migrations**: the last migration is `0083_notification_preferences.sql`. The foundation takes `0085_inbox_child_items.sql` (005 T063) and `0086_notification_categories_038_040.sql` (037 T040). 027 adds none, and 033 adds only `0094_chat_enabled.sql` for phone web (below). 038, 039 and 040 take the next free numbers when they merge, never reusing one.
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

## Phase C · Phone web (amendment of 2026-12-22, FR-021 to FR-028)

**Evidence** (demo school, 2026-12-22, phone web 390 points, Android emulator, iPhone simulator):

| What | Phone web today | Apps |
|---|---|---|
| Director bar | Home, Today, Sessions, Timetables, More | Home, Week, Scan, Messages, School |
| Teacher bar | Home, Messages, My week, My groups, More | Home, Registers, Scan, Messages, School |
| Guardian and student bar | Home, Messages or profile, Week, Chat | Home, Attendance, Week, Messages |
| Finance bar | Home, Messages, Students, Chat, Fees | Home, Messages, School |
| Menu | flat sheet, up to 17 links | searches, favourites, sections |
| Messaging | three pages | one, with segments |
| Office home | attention, whole day as a table, quick tasks, fees | attention, classes now, day summary, buttons |

**Approach**: server-rendered only. No API, dependency, demo data or infrastructure change. One migration, `0094_chat_enabled.sql`: the chat segment needs the school's opt-in on every page, so `app.chat_enabled` answers it inside the request context query. A second statement broke the statement budgets of other endpoints.
FR-014 of the first scope ("no server change") applied to the app change; this phase changes web pages only.

1. **Tables** in `crates/app/src/nav.rs`: a phone bar and School sections built from the role, next to
   `DEFS`, filtered by the same `domain::can` actions. `view()` uses them for `bar`; the side
   navigation keeps `DEFS` as it is. `MoreSheet` goes.
2. **School page**: `GET /s/{slug}/{role}/school`, one Askama template. Sections are `<details>`, so no
   script is needed. The service filter and people search reuse `search.rs`.
3. **Messages**: one segment row component included by the inbox, conversations and suggestion pages,
   shown under 600 points.
4. **Office home**: add the classes-now and day-summary blocks from the data `homes::office_view` and
   the today page already read; CSS orders the blocks and hides the day table under 600 points.
5. **Parity**: `tools/tokens/src/parity.rs` reads the Kotlin tables and `nav.rs` and compares bar and
   sections.

**Budgets**: the School page reads no school data beyond the badge counts the shell already reads. The
office home must stay within 10 ms CPU and 50 subrequests; measure before merging.

**Risks**: tests and links that expect `#nav-more`; a page losing its only way in (covered by the
coverage test); keeping the School page's open sections on Back relies on the browser's page cache.

**Constitution check**: I labels are Fluent keys, Arabic first. II and III no new reads, each entry uses
its page's access action, negative tests in T047. VII and VIII phone first, no new layer.

**Related defect, separate change**: the Android finance home never draws the fee figures and recent
payments (`MbFeesBlock` in `OfficeHomeBlocks.kt` has no caller); iPhone does. 012 FR-053 covers it.
