# Tasks: Mobile school hub navigation

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/layouts.md](contracts/layouts.md), [quickstart.md](quickstart.md)

**Tests**: required by the constitution (role negatives, tenant isolation, RTL). Each story lists its tests first.

**Paths**: `A/` = `android/app/src/main/java/com/manbitna/app/`, `AT/` = `android/app/src/test/java/com/manbitna/app/`, `AA/` = `android/app/src/androidTest/java/com/manbitna/app/`, `I/` = `ios/Manbitna/`, `IT/` = `ios/ManbitnaTests/`. Strings: Android `android/app/src/main/res/values{,-ar,-fr}/strings.xml`; iPhone and web `locales/{ar,en,fr}.ftl`.

**Order**: Android first (Phases 2–8), reviewed; the parity tool compares `SchoolPage` names between the apps, so no pull request opens before the iPhone side is on the same branch; then iPhone (Phase 9) mirrors it against the same fixture; Phase 10 closes. No server, SQL or API task exists (FR-014). `data-model.md` has no constrained stored fields, so no field citations apply.

**Stories**: US1 School tab (P1) · US2 role layouts (P1) · US3 search (P2) · US4 Messages hub (P1) · US5 favourites (P2) · US6 Home action cards (P2).

## Phase 1: Setup

- [ ] T001 Set the `033` row in `specs/README.md` to "In progress" when implementation starts, and mark 028 FR-002 and screen M01 as superseded by 033 in `specs/028-mobile-redesign/spec.md`.

## Phase 2: Foundation, Android (blocks every story)

**Goal**: the two tables of `contracts/layouts.md` as code, with the coverage test that keeps every page.

- [X] T002 [P] Add `AT/home/LayoutTableTest.kt` with one case per row of the layouts table (director, administrator, teacher, finance_officer, guardian, student, operator, unknown role) asserting bar, kind and favourites, written failing first.
- [X] T003 [P] Add `AT/home/SchoolSectionsTest.kt`: every page offered by today's `moreSections(access)` for director, administrator, teacher and finance_officer appears in exactly one section or in the documented exceptions list (research R3); an empty section is dropped; `allows` refusals are dropped (data-model validation rules).
- [X] T004 Create `A/home/RoleLayout.kt`: `LayoutKind { Hub, Simple }`, `roleLayout(role)` with unknown role → Simple, `barPages(access)`, `favourites(access)`; make T002 pass.
- [X] T005 Create `A/home/SchoolSections.kt` with the six sections and `schoolSections(access)` filtering by `SchoolAccess.allows`; make T003 pass.
- [X] T006 In `A/home/SchoolNavigation.kt` add `SchoolPage.School` (no new Messages page: the existing `Inbox` page is the Messages hub, research R5); `allows(School)` for Hub roles only, and add `School` to `shellPages` in `A/home/RoleShell.kt` so a teacher keeps the bar there; keep `More` until T014 and T015 land, T016 removes it. Extend `AT/home/SchoolNavigationTest.kt` for the new pages and for `save/restore` of them.
- [X] T007 [P] Add the strings of `contracts/layouts.md` § Strings to the three Android `strings.xml` files (Arabic first) and to `locales/{ar,en,fr}.ftl`.

## Phase 3: US2 · Role layouts (P1)

**Goal**: the bar follows the selected role. **Independent test**: sign in as each demo role and compare the bar with the layouts table; switch role in the demo and watch the bar change.

- [ ] T008 [P] [US2] Add `AT/home/RoleBarTest.kt`: the bar of every role, the scanner hidden without its grant, a grant change never changes the bar, a role switch changes the layout (FR-001, FR-005, FR-019).
- [X] T009 [US2] Build the office bar from `RoleLayout` in `officeTabs` in `A/home/OfficeNavigation.kt`; the last slot stays More until T015 wires the School screen, then switches to School in the same commit.
- [X] T010 [US2] Build the teacher and family bars from `RoleLayout` in `A/home/RoleShell.kt`; keep the extra Conversations and Suggestions tabs until T022 moves them into Messages (removal lands there).
- [ ] T011 [US2] Make sure the bar is replaced by the register controls inside a register and keeps `selected` semantics and 48 dp targets (`AT/home/HomeBlocksAccessibilityTest.kt`, 028 M01).

## Phase 4: US1 · School tab (P1)

**Goal**: any page in at most three taps. **Independent test**: as director reach fees, absences, groups and the calendar from Home in three taps.

- [ ] T012 [P] [US1] Add `AT/home/SchoolHubStateTest.kt`: sections collapse and expand, expanded keys and scroll survive a pushed page and Back, state is cleared on role, school or session change (FR-004, FR-010, research R7).
- [ ] T013 [P] [US1] Add `AA/home/SchoolHubWalkTest.kt`: director opens School, expands attendance, opens Outstanding, Back lands on the tab with the section still expanded.
- [X] T014 [US1] Create `A/home/SchoolHubScreen.kt`: header with school and account switch, expanding section list from `schoolSections`, account and switch-school rows at the foot; reuse `MbListCard`/`MbListRow` as `MoreScreen` does.
- [X] T015 [US1] Wire `SchoolPage.School` in `A/home/OfficeNavigation.kt` and `A/MainActivity.kt` as a root (`jump`), and keep `drawerOwner` mapping so records stay under their section.
- [X] T016 [US1] Remove `MoreScreen.kt`, `moreSections`, `officeDrawer` and the `SchoolPage.More` case with their tests. The `OfficeDrawerSheet` is the only navigation on wide screens (twoPane, 022 FR-014), so it stays but is built from `schoolSections` (same model, always expanded) plus Messages; `DRAWER_ROLES` stays (it also gates the office Home and printing); account, search and switch-school rows live on the School tab; fix `AT/home/OfficeNavigationTest.kt` and `OfficeShellTest.kt` for the new page.
- [ ] T017 [US1] Snapshot the School tab at 200% text and in RTL for director and teacher in `AT/` (existing snapshot setup under `app/src/test/snapshots/`).

## Phase 5: US4 · Messages hub (P1)

**Goal**: one destination for announcements, chat and suggestions. **Independent test**: as director, teacher and guardian open الرسائل, see only the allowed segments, and the tab count equals unread announcements plus unread unmuted rooms.

- [ ] T018 [P] [US4] Add `AT/home/MessagesHubTest.kt`: segments by role and school opt-in, one segment hides the segment row, badge = inbox unread + unread of unmuted rooms, suggestions never counted, other school never counted (FR-015–FR-018).
- [ ] T019 [P] [US4] Add a deep-link test in `AT/home/MessagesHubTest.kt` for notice, room, room detail and suggestion-box links: each opens the hub with its segment selected and Back returns to the hub (research R6).
- [X] T020 [US4] Create `A/home/MessagesSegments.kt`: a segment row from `SchoolAccess` shown on the `Inbox`, `Conversations` and `Suggestions` pages (the existing screens unchanged below it); switching segments uses `navigator.top` so the entry stays a root and the Messages tab stays selected; muted rooms add nothing to the count.
- [X] T021 [US4] Compute the combined badge in `A/home/RoleShell.kt` (replace the inbox-only `unread` state; same refresh on page change, errors leave it null).
- [ ] T022 [US4] Check the notification and deep links (`push(SchoolRoute(SchoolPage.Inbox, notice))` in `A/MainActivity.kt`) still land on Inbox with its segment row; `ConversationDetail` returns to the Conversations segment; remove the Conversations and Suggestions tabs from the teacher and family bars here.
- [X] T023 [US4] Remove the Conversations and Suggestions tabs left in `A/home/RoleShell.kt` by T010 (they live only in Messages) and make sure no School section lists them; update `AT/home/OfficeNavigationTest.kt`.

## Phase 6: US3 · Search from the School tab (P2)

**Goal**: one field for services, groups and students. **Independent test**: type part of a pupil, a group and a service name in Arabic with and without diacritics.

- [ ] T024 [P] [US3] Add `AT/home/SchoolSearchTest.kt`: Arabic folding via `foldArabic`, grouped results (services, groups, students), empty state with clear action, suggestions never in results, students from the active school only (FR-007, FR-018).
- [ ] T025 [US3] Add the search field to `A/home/SchoolHubScreen.kt`: service filter over `schoolSections` plus announcements and rooms the user may read, and a people row opening the existing `SchoolPage.Search` with the typed text; results update as typed (025). Measure first result under 1 s on the demo school (SC-004).

## Phase 7: US5 · Favourites (P2)

**Goal**: one-tap daily jobs. **Independent test**: per-role row matches `contracts/layouts.md`, never shows a refused page, has no edit control.

- [ ] T026 [P] [US5] Add `AT/home/FavouritesTest.kt`: row per role, refused favourites skipped without an empty slot, tuition only with its grant, no row when the role has none.
- [X] T027 [US5] Render the favourites row in `A/home/SchoolHubScreen.kt` from `RoleLayout.favourites`.

## Phase 8: US6 · Home action cards (P2)

**Goal**: what needs action comes first. **Independent test**: two overdue registers and one live session show the alert and now cards; clearing them removes both.

- [ ] T028 [P] [US6] Extend `AT/redesign/OfficeHomeScreensTest.kt`: alert card first with count and latest end time, now card second, neither when empty, a calm message instead; teacher and guardian homes unchanged (FR-009).
- [ ] T029 [US6] Order the blocks in `A/home/OfficeHome.kt` accordingly (the data already comes from `lateRegisters`); verify the guardian and student homes already carry their shortcuts (children, attendance, statement, profile) and add only what is missing.

## Phase 9: iPhone (after the Android review)

**Goal**: the same behaviour, the same tables, the same fixture.

- [X] T030 [P] Add `IT/Navigation/LayoutTableTests.swift` and `IT/Navigation/SchoolSectionsTests.swift` reading the same expectations as T002 and T003 (shared rows from `contracts/layouts.md`).
- [X] T031 Add `I/Navigation/RoleLayout.swift` and replace `NavSections.directory` with `SchoolSections` in `I/Navigation/NavSections.swift` (six sections, same order and keys); `sections(for:)` returns nothing for teachers today, so add the teacher case.
- [X] T032 Add `SchoolPage.Messages` and `SchoolPage.School` in `I/Navigation/SchoolNavigation.swift` (replace `.More`) and update `IT/Navigation/SchoolNavigationTests.swift`.
- [X] T033 Replace `I/Home/MoreView.swift` with `I/Home/SchoolHubView.swift`: search, favourites, expanding sections, foot rows; wire it in `I/Home/RoleShell.swift` `officeTabs` and `bottomBar` for every role per the table.
- [X] T034 Add `I/Home/MessagesHubView.swift` with the same segments and combined badge, remove the extra Conversations tab, route deep links through it; tests in `IT/Navigation/MessagesHubTests.swift` mirroring T018 and T019.
- [ ] T035 Mirror T024–T029 on iPhone: search, favourites, Home block order and Simple-layout shortcuts, with tests in `IT/Navigation/` and `IT/OfficeHome/`.
- [X] T036 Run `cargo run -p tokens -- parity` and fix every school page or component it reports; re-run `ios/ManbitnaAPI/sync-contracts.sh` only if it asks.

## Phase 10: Polish and close

- [ ] T037 Check the demo seed in `tools/seed/src/demo/` has a director, administrator, teacher, finance officer, guardian and student with school opt-ins on for chat and suggestions; add what is missing and bump the template version so `tests/access/tests/demo_template.rs` passes (FR-013).
- [ ] T038 Run the whole `quickstart.md` on the Android emulator and an iPhone simulator, in Arabic RTL and at 200% text and 320 dp width; check home opens in 2 s on a low-end device; have an Arabic-speaking school user review the new labels; record failures as tasks. SC-003 (10-person usability test) is a pilot activity, not a build task.
- [ ] T039 Add the negative tests of constitution III in `AT/home/RoleBarTest.kt` and `IT/Navigation/`: teacher without cover grant sees no cover desk, guardian has no School tab, expired role clears expanded state.
- [ ] T040 Update `specs/README.md` (033 status), `specs/028-mobile-redesign/screens.md` M01 and M06 pointers, and this file's checkboxes.

## Dependencies

Phase 2 blocks everything. US2 (Phase 3) before US1 (the bar must open the School page). US4 is independent of US1 once Phase 2 is done and can run in parallel with US1. US3 and US5 need the School screen (T014). US6 is independent. Phase 9 needs the Android review done. T016 and T023 remove old entries, so land them in the same slice as the code that replaces them.

## Parallel examples

- Phase 2: T002, T003, T007 together.
- After Phase 3: T012–T014 (US1) and T018–T020 (US4) by two people on different files.
- Phase 9: T030 with T031 only after T030 fails correctly; T034 and T035 are independent.

## Strategy

MVP = Phases 2, 3, 4 (layouts and School tab) on Android: that already removes the flat More list for the director. US4 follows as the second slice since it changes the most existing screens; US3, US5 and US6 are small. Ship Android in one pull request with slices S0 = Phase 2, S1 = US2, S2 = US1, S3 = US4, S4 = US3/US5/US6; iPhone follows the same slices in its own pull request.

## Phase 11: Foundation for 038–040 (2026-12-20)

Convergence pass for the 2026-12-20 amendment (FR-020, User Story 6 scenario 5). Starting point: the phone office home renders `summary.decisions` (Android `android/app/src/main/java/com/manbitna/app/home/OfficeHomeBlocks.kt` and `OfficeHome.kt`, iPhone `ios/Manbitna/Pages/OfficeHome/OfficeHomeView.swift`), parsed from `/home/summary` in `android/app/src/main/java/com/manbitna/app/api/OfficeApi.kt` and `ios/ManbitnaAPI/Sources/Home012/openapi.yaml`. The `attention` block comes from 027 T059. Unchecked tasks T028 and T029 (Home order) are untouched; the tasks below place the new block before what they order.

- [X] T041 Parse the `attention` block in `android/app/src/main/java/com/manbitna/app/api/OfficeApi.kt` and render it first on the director's and administrator's Home in `android/app/src/main/java/com/manbitna/app/home/OfficeHome.kt` and `OfficeHomeBlocks.kt`: one card shape, at most five with «عرض الكل (n)» expanding in place, hidden when empty, the action opening a bottom sheet or pushing its page with رجوع per FR-020, FR-010 (missing)
- [X] T042 Extend `android/app/src/test/java/com/manbitna/app/redesign/OfficeHomeScreensTest.kt`: the block comes first with an urgent card on top, then FR-009's cards; teacher and guardian homes unchanged per US6/AC5, FR-020 (missing)
- [X] T043 Regenerate the Home012 client and render the same block first in `ios/Manbitna/Pages/OfficeHome/OfficeHomeModels.swift` and `ios/Manbitna/Pages/OfficeHome/OfficeHomeView.swift`, with the same order, labels and actions as Android per FR-020, FR-012 (missing)
- [X] T044 Add the iPhone test for the block order and the expand action in `ios/ManbitnaTests/` per US6/AC5 (missing)
- [ ] T045 Run `cargo run -p tokens -- parity` and a side-by-side check of the block on both phones in the demo school per FR-012, SC-005 (missing)

## Phase 12: US7 · Phone web (2026-12-22)

One slice per pull request, in order: S5 = T046 to T050, S6 = T051 to T052, S7 = T053 to T054, S8 = T055 to T057.

- [x] T046 [US7] Add failing tests in `crates/app/src/nav.rs`: the phone bar of every role, the scanner only with entrance authority, the side navigation unchanged (FR-021, FR-027)
- [x] T047 [US7] Add failing tests in `crates/app/src/nav.rs`: every `DEFS` page of a role has exactly one place on the phone; a page the role may not open appears nowhere (teacher without cover grant, guardian, other school) (FR-023)
- [x] T048 [US7] Build the bar and section tables in `crates/app/src/nav.rs` per `contracts/layouts.md`, remove `MoreSheet` and its template in `crates/app/templates/layouts/_app_nav.html` (FR-021, FR-023, FR-024)
- [x] T049 [US7] Add the School page: route and handler `crates/app/src/web/school_hub.rs`, template `crates/app/templates/school/hub.html`, styles in `static/css/components/navigation.css`, strings in `locales/` in Arabic, French and English; sections work without JavaScript (FR-022)
- [x] T050 [US7] Add `tests/e2e/school-page.spec.ts`: per demo role at 390 points the bar labels, the School sections, every entry answers 200; at 1280 points the side navigation is unchanged (SC-008)
- [ ] T051 [US7] Add a failing test for segment visibility by role and school opt-in (FR-025)
- [ ] T052 [US7] Add the segment row in `crates/app/templates/components/messages.html` and include it in `inbox/list.html`, `conversations/workspace.html`, `suggestions/box.html`; the الرسائل badge sums inbox and chat unread only (FR-016, FR-025)
- [ ] T053 [US7] Add a failing test for the office home block order and the hidden late strip in `crates/app/src/homes.rs` (FR-026)
- [ ] T054 [US7] Add classes-now and day-summary blocks in `crates/app/src/homes.rs` and `crates/app/templates/homes/director.html`, order and hide by CSS under 600 points; align teacher, guardian and student block order in `homes/_sections.html` and `homes/guardian.html` (FR-026)
- [x] T055 [US7] Extend `tools/tokens/src/parity.rs` to compare the web bar and sections with `RoleLayout.kt` and `SchoolSections.kt`, with a test that a removed entry fails (FR-028)
- [ ] T056 [US7] Screenshot every demo role on phone web, Android and iPhone side by side; Arabic RTL, 200% text, 320 points; record in `checklists/validation.md` (SC-006, SC-008)
- [ ] T057 [US7] Measure Worker CPU and subrequests of the office home and School page; update `specs/README.md`
