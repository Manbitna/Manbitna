---

description: "Task list for feature 012: School Styles Redesign (Waha and Daftar)"
---

# Tasks: School Styles Redesign (Waha and Daftar)

**Input**: Design documents from `/specs/012-school-styles-redesign/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: The constitution requires access, contrast, budget and RTL checks for every feature;
those test tasks are included. No other test-first work was requested.

**Organization**: by user story. Each task also names its **track**, which decides who builds it
and where (plan, "Delivery and parallel work"):

- **M0**: this branch, before the sessions start.
- **web**: the web session (own worktree from M0).
- **and**: the Android session (own worktree from M0).
- **M3**: the Daftar milestone, later.

## Format: `[ID] [P?] [Story] [track] Description`

---

## Phase 1: Setup

- [X] T001 [M0] Add the source fonts and licences to `design/fonts/` (`NotoKufiArabic[wght].ttf`, `IBMPlexSansArabic-Regular.ttf`, `IBMPlexSansArabic-SemiBold.ttf`, `OFL-NotoKufiArabic.txt`, `OFL-IBMPlexSansArabic.txt`); remove `ReadexPro-VF.ttf` and `Rubik-VF.ttf` once nothing references them (research R2)
- [X] T002 [M0] Rewrite `tools/fonts/subset.sh` for the new sources: instance Kufi to `wght 400:700`, subset all three with the existing Unicode ranges, write `static/fonts/noto-kufi-arabic.woff2`, `static/fonts/plex-arabic-400.woff2`, `static/fonts/plex-arabic-600.woff2` and the three `android/app/src/main/res/font/*.ttf`, keep the 100 KB / 700 KB gates (research R2; data-model.md `Typeface.files`)
- [X] T003 [P] [M0] Add the lattice tile `static/img/lattice.svg` (56×56, from `design/mockups/012-redesign/direction-a.html`) and its Android vector `android/app/src/main/res/drawable/lattice.xml` (research R3)

---

## Phase 2: Foundational

### 2a. Tokens and catalog (M0, this branch)

**⚠️ Blocks both sessions.** When 2a is done the branch is committed and the web and Android
sessions start from it.

- [X] T004 [M0] Extend `specs/009-design-system/contracts/tokens.schema.json` with `styles[]`, `default_style`, `typefaces[].files[]` per [contracts/catalog-styles.md](contracts/catalog-styles.md) (data-model.md `Style.*`, `Typeface.*`)
- [X] T005 [M0] Add the Waha style (light and dark neutrals, radius, shadow, density, fonts, lattice opacity; `daftar` as `preview` with placeholder values equal to Waha) and the two typefaces to `design/catalog.json`; set السدر `light.main` `#0F5A50`, `light.second` `#C4913A` (data-model.md `Style.status`, `Style.neutrals`, `Palette`; research R4)
- [X] T006 [M0] Model styles and multi-file typefaces in `tools/tokens/src/model.rs` and `tools/tokens/src/schema.rs`; derive each palette's `main_text` against every style's surfaces in `tools/tokens/src/derive.rs` (`roles_on`) and map the ink accent to sand in `resolve_ink` (research R1, R5)
- [X] T007 [M0] Emit `:root[data-style=…]` blocks (with dark and print variants that keep precedence), the new properties from contracts/catalog-styles.md and one `@font-face` per typeface file in `tools/tokens/src/gen_css.rs`; regenerate `static/css/tokens.css`
- [X] T008 [P] [M0] Emit `MbStyle`, per-style neutrals, radius, elevation, font families and lattice alpha in `tools/tokens/src/gen_kotlin.rs` (regenerates `Tokens.kt`), and the `Style` enum with `DEFAULT_STYLE` replacing `Typeface` in `tools/tokens/src/gen_rust.rs` (regenerates `crates/design/src/generated.rs`)
- [X] T009 [M0] Check every palette × style × mode (FR-010), every font file's coverage, style ids and `default_style` in `tools/tokens/src/check.rs`; record the deliberate removal of `readex_pro`/`rubik` for the `--previous` stability check; update `tools/tokens/tests/golden/*` and `fixtures/catalog_min.json`
- [X] T010 [M0] Budget: count each `static/fonts/*.woff2` against 100 KB and keep the 25 KB CSS gate in `tools/tokens/src/budget.rs`; run `cargo run -p tokens -- check`, `build`, `verify`, `budget`

### 2b. Retire the typeface choice (M0)

- [X] T011 [M0] Read `schools.typeface` as an opaque string and stop validating or updating it in `crates/db/src/settings.rs`, `crates/db/src/context.rs`, `crates/db/src/auth.rs`, `crates/domain/src/settings.rs` (research R13)
- [X] T012 [M0] Replace `Layout.typeface`/`font_url` with `Layout.style` (always `DEFAULT_STYLE` until M3) and render `data-style` in `crates/app/src/layout.rs`, `crates/app/src/page.rs`, `crates/app/src/school.rs`, `crates/app/templates/layouts/base.html` (preload Plex 400 only, research R2); update `crates/app/src/render.rs`, `crates/app/src/schedule.rs`, `crates/app/src/web/invitations.rs`
- [X] T013 [M0] Remove the typeface picker from school settings (web `crates/app/src/web/admin/settings.rs`, `crates/app/src/ui_forms.rs`, `crates/app/templates/components/branding.html`, `static/js/branding.js`; API `crates/app/src/api/admin/settings.rs` ignores an incoming typeface), keep `typeface` in API responses (`crates/app/src/api/context.rs`, `crates/app/src/api/auth.rs`) for installed apps
- [X] T014 [M0] Update the devserver, seed and brand tool references (`crates/devserver/src/main.rs`, `tools/seed/src/lib.rs`, `tools/brand/src/lib.rs`), locales (`setting-typeface`, `typeface-*`, `validation-typeface-not-offered` removed or kept only where the API still uses them) and the tests that name typefaces (`tests/access/tests/settings.rs`, `tests/e2e/design/*`)
- [X] T015 [M0] Minimal Android compile fix: `MbTheme(paletteId, style = MbStyle.default, …)` using the generated families in `android/app/src/main/java/com/manbitna/app/ui/theme/MbTheme.kt`; `MainActivity.kt`, `Branding.kt`, `SettingsScreens.kt`, `SettingsViewModel.kt`, debug `ShowcaseActivity.kt` stop using `MbTypefaceId`; `strings.xml` keys follow T014

### 2c. Reference page (M0) — the founder reviews this before the sessions start

- [X] T016 [M0] Restyle the foundation component sources for Waha (surfaces, radius, shadow, type families, buttons filled/outlined/tinted, chips with tint + icon + word, inputs, tables, cards) in `static/css/base.css` and `static/css/components/*.css`; add `.lattice` header band rules; regenerate `components.css`; `npx stylelint "static/css/**/*.css"`
- [X] T017 [M0] Add `nav::header_band`, `content::stat_row`, `attendance::register_row` / `attendance::progress` and `inputs::section` macros (contracts/ui-screens.md) in `crates/app/templates/components/`, and show them on `/design` (header band with lattice, stat row, table, form section, register rows in all four states) in `crates/app/templates/design/` and `crates/app/src/design.rs`; replace the typeface switch with a style switch (Waha only offered)
- [X] T018 [M0] Regenerate `/design` visual baselines (`tests/e2e/design/*-snapshots`, desktop + phone, light + dark) and run `cargo check --workspace --all-targets` with and without `--features demo`

**Checkpoint**: commit M0; start the web and Android sessions.

### 2d. Web foundation (web session, first)

- [X] T019 [web] Migration `migrations/0057_person_form_of_address.sql`: `persons.form_of_address` + UPDATE column grant, `form_of_address` on `app.actor` and `begin_request` (redefine from its `0014` version), optional `person.form_of_address` in `/m/{id}/context` and `specs/001-school-workspace-access/contracts/openapi.yaml` (data-model.md `Person.form_of_address`; research R18); access test in `tests/access/tests/` that a role that cannot edit a person cannot set it
- [X] T020 [web] Navigation sections: `section` on `Def` and grouped `NavView.side` in `crates/app/src/nav.rs`; remove guardian child entries and `Shell::with_children` (`crates/app/src/page.rs`); update `nav.rs` tests and `crates/app/tests/navigation_us1.rs` (research R6, FR-015, FR-017)
- [X] T021 [web] Shell: rail with school identity, search box and person foot; header band on every page; focused task layout `crates/app/templates/layouts/task.html` (FR-014, FR-018) in `crates/app/templates/layouts/` and `crates/app/templates/components/navigation.html`
- [X] T022 [P] [web] Gendered role titles: `role-*` messages with a `gender` argument in `locales/{ar,fr,en}.ftl`; `person_line` uses the person's `form_of_address` (students: `sex`) in `crates/app/src/page.rs` (research R11, FR-019)

---

## Phase 3: User Story 1 — The director sees her day at a glance (P1) 🎯 MVP

**Goal**: Director home as in the Waha reference. **Independent test**: spec US1.

- [X] T023 [P] [US1] [web] `registers::today_marks` (per-state counts + expected for today) in `crates/db/src/registers.rs` (research R7)
- [X] T024 [P] [US1] [web] `inbox::latest_notice_reach` in `crates/db/src/inbox/` guarded like `followup::recipient_status` (research R7)
- [X] T025 [P] [US1] [web] `staff::contracts_ending(120)` in `crates/db/src/staff/` (research R7)
- [X] T062 [P] [US1] [web] Access tests: `today_marks`, `latest_notice_reach` and `contracts_ending` never count another school's rows, and the notice reach is refused to roles that cannot see `followup::recipient_status`, in `tests/access/tests/`
- [X] T026 [US1] [web] Director, administrator and finance home view models (data-model.md `DirectorHome`) in `crates/app/src/web/home.rs` and `crates/app/src/homes.rs`, batching counts to stay ≤ 5 round trips; add the director-home case to `tests/access/tests/budget.rs`
- [X] T027 [US1] [web] Templates `home::decisions`, `home::today_marks`, `home::timeline`, `home::group_tiles` and the director home page in `crates/app/templates/homes/` (FR-021, FR-026); empty "nothing needs you now" state
- [X] T028 [US1] [web] Access test: finance officer and administrator homes show only permitted blocks (US1 scenario 4, FR-027) in `tests/access/tests/`
- [X] T029 [US1] [web] Demo data: palette `sidr`; anchor-week registers submitted before the visit moment; three outstanding earlier registers; latest notice to all families with ~80 % opened; one `ends_on` at anchor + 60 days; `form_of_address` for every demo adult from `names.rs` and `people.rs` specs; the copy rule that keeps only registers whose session ended before the copy (in `migrations/demo/D004_*.sql` if the template copy needs it); value assertions in `tests/access/tests/demo_template.rs`; `VERSION` bump in `tools/seed/src/demo/{school,names,attendance,inbox,people,mod}.rs` (research R16, FR-043)

---

## Phase 4: User Story 2 — A teacher takes the register in a few taps (P1)

**Goal**: Register as in the reference. **Independent test**: spec US2.

- [X] T030 [US2] [web] Order roster unmarked → absent → late → excused → present and compute progress (data-model.md `RegisterView`) in `crates/app/src/web/teacher/attendance/registers.rs`
- [X] T031 [US2] [web] Restyle `crates/app/templates/attendance/teacher/register.html` with `attendance::progress` and `attendance::register_row` inside the focused task layout, keeping radio names and `data-mb-register`, `data-student-row`, `data-mark-remaining`, `data-sync-indicator` (research R8, FR-028–FR-030)
- [X] T032 [US2] [web] Bump the cache name in `static/sw/register.js`; run `npx playwright test tests/e2e/attendance-offline.spec.ts`
- [X] T033 [P] [US2] [web] Teacher home: next session, registers due, unread notices (data-model.md `TeacherHome`, FR-022) in `crates/app/templates/homes/teacher.html` and `crates/app/src/web/home.rs`
- [X] T034 [P] [US2] [and] Make `MyRegistersScreen`/`RegisterScreen` reachable from the teacher home and restyle `MbAttendanceControl` as four labelled segments with a progress card and sticky send in `android/app/src/main/java/com/manbitna/app/attendance/` and `ui/components/` (research R17)

---

## Phase 5: User Story 3 — A parent knows at once whether their child is fine (P1)

**Goal**: Guardian home as in the reference. **Independent test**: spec US3.

- [X] T035 [US3] [web] Guardian home with `?child=` selection: today's mark and arrival, week strip, notices, next day sessions, call and message actions (data-model.md `GuardianHome`, FR-023) in `crates/app/src/web/family.rs` and `crates/app/templates/family/`
- [X] T061 [US3] [web] Access tests: `?child=` with a student the guardian is not related to (and an ex-guardian or other-school student) shows no child data, in `tests/access/tests/` (constitution II, III)
- [X] T036 [P] [US3] [web] `family::child_switcher` and `family::week_strip` macros in `crates/app/templates/components/` (contracts/ui-screens.md)
- [X] T037 [P] [US3] [web] Student and adult-learner homes follow the guardian layout for their own record (FR-024) in `crates/app/src/web/family.rs`
- [X] T038 [P] [US3] [and] Guardian home with `MbChildSwitcher`, today card, `MbWeekStrip`, notices and actions using `ManbitnaApi.children`, `AttendanceApi` and `SchedulingApi` in `android/app/src/main/java/com/manbitna/app/home/family/` (research R17)

---

## Phase 6: User Story 4 — Every screen speaks the same calm language (P1)

**Goal**: Waha on every screen. **Independent test**: spec US4.

- [X] T039 [US4] [web] Global search `GET /s/{slug}/{role}/search` composing the three guarded searches (research R10, FR-016) in `crates/app/src/web/search.rs` and the rail search box; access test that each result kind needs its permission
- [X] T063 [US4] [web] Access tests: search returns nothing from another school and matches phone numbers only for roles with `contact_visibility`, in `tests/access/tests/`
- [X] T040 [P] [US4] [web] Lists: migrate students, staff, groups and people to `content::table` with `content::stat_row` (research R9, FR-031) in `crates/app/templates/students/_rows.html`, `office/staff/_rows.html`, `office/groups.html`, `admin/people.html` and their handlers
  - *Web M1 note:* students, staff, groups and people are on `content::table` with their summary numbers; the phone list shows status chips. People keeps its per-person forms and dialogs in one card per person under the table (a table renders each row twice, so they cannot sit in it), and each name in the table links to its card. A dedicated person page is a possible follow-up; it is a new route, so it needs a spec change first.
- [X] T041 [P] [US4] [web] Forms: sections, two columns on desktop, sticky action footer (FR-033) in `crates/app/templates/students/new.html`, staff, group and people forms; staff and people forms gain the form-of-address field (data-model.md `Person.form_of_address`)
  - *Web M1 note:* enrol, staff, people and add-group forms done (the add-group disclosure is two columns from 768 px with a sticky add button). The two-field change form on a group's page stays a small inline edit.
- [X] T042 [P] [US4] [web] Demo strip: one row ≤ 48 px with a menu sheet (FR-020) in `crates/app/templates/demo/_bar.html`, `crates/app/src/demo/bar.rs`, `static/css/demo.css`; entrance in Waha
- [X] T043 [US4] [web] Walk every route from the 011 audit as each persona (desktop + phone, light + dark) and fix remaining 009-look screens (attendance office, inbox, timetables, calendar, settings, account, auth, errors) in `crates/app/templates/**`
  - *Web M1 note:* a script walked every demo persona through the routes its navigation offers plus a record of each list, account and an unknown address, at 1280, 1200, 1024 px and phone, light and dark (824 pages). It checked for sideways scroll, squeezed cells and console errors, and the screens were looked at as contact sheets. Fixes: the phone home band, the 1024 px home grid, register and decision time ranges, and a not-found page for unknown addresses. The sign-in pages were not part of that walk; the auth suites cover them.
- [X] T044 [US4] [web] Update Playwright and access tests that assert old classes, nav order or demo strip markup (`tests/e2e/auth/navigation.spec.ts`, `tests/e2e/demo/support.ts`, `crates/app/tests/design_components.rs`)
- [X] T064 [US4] [web] RTL and baselines: Playwright checks that the director home, register, guardian home and the audited routes render `dir=rtl` in Arabic and mirror in French/English with bidi-isolated times, IDs and phone numbers (FR-037), plus visual baselines for the three reference screens (SC-005) in `tests/e2e/redesign/`
  - *Web M1 note:* baselines made in the Playwright container (the arm64 image, as M0 did; CI runs amd64). The reference screens are the parts that do not move with the date or with other suites (director band and navigation column, the guardian's child row and bottom bar, with greetings, dates, counts and badges masked); the register's look is covered by the `/design` attendance baselines, because live rows change while the attendance suites run.

---

## Phase 7: User Story 5 — Each school still looks like itself (P2)

- [X] T045 [US5] [web] Settings palette picker previews header band + lattice, primary button and attendance chip for each palette (FR-008, FR-009) in `crates/app/templates/admin/settings*.html` and `crates/app/src/web/admin/settings.rs`
- [X] T046 [US5] [M0] Re-tune remaining palettes only where `tokens check` fails against Waha surfaces, as part of T009 (research R4) in `design/catalog.json`
- [X] T047 [P] [US5] [web] Second fixture school renders its own palette and mark colours (FR-012) in `tests/access/tests/` or `tests/e2e/`

---

## Phase 8: User Story 6 — The Android app matches (P2)

- [X] T048 [US6] [and] `MbTheme(style, palette, dark)` with style neutrals, radius, elevation and families; header band with tinted lattice (`MbHeaderBand`) in `android/app/src/main/java/com/manbitna/app/ui/theme/` and `ui/components/`
- [X] T049 [US6] [and] Mount `MbBottomBar` (≤ 5 entries) and route to teacher home, registers, family week and child attendance in `android/app/src/main/java/com/manbitna/app/MainActivity.kt` (research R17)
- [X] T050 [P] [US6] [and] Restyle `MbStatusChip`, `MbListRow`, `MbTable`, `MbEmptyState`, `MbTopBar`, buttons and inputs to Waha in `android/app/src/main/java/com/manbitna/app/ui/components/`
- [X] T051 [US6] [and] Paparazzi baselines renamed `<palette>_<style>` and re-recorded; `:app:testDemoDebugUnitTest`, `verifyPaparazziDebug`, `assembleDemo` in `android/app/src/test/`
- [X] T065 [US6] [and] Gendered role titles from context `person.form_of_address` (FR-019) in `android/app/src/main/res/values*/strings.xml` and the header composable
- [X] T066 [P] [US6] [and] Student and adult-learner homes follow the guardian layout for their own record (FR-024) in `android/app/src/main/java/com/manbitna/app/home/family/`

---

## Phase 9: User Story 7 — The director can switch to Daftar (P3)

- [ ] T052 [US7] [M3] Daftar values (neutrals, rail, radius, compact density, Plex only, lattice off) and `status: offered` in `design/catalog.json`; `tokens check`
- [ ] T053 [US7] [M3] Migration `0058`: `schools.style` + `app.actor`, `begin_request`, `invitation_preview`, settings grant and audit (data-model.md "School appearance") in `migrations/0058_school_style.sql`, `crates/db/src/{context,settings}.rs`
- [ ] T054 [US7] [M3] Style picker in settings (web + Android) and `style` in `/m/{id}/context` and 001 `openapi.yaml`
- [ ] T055 [US7] [M3] Daftar-only variants: dark rail and compact density in `static/css/components/navigation.css` and `content.css`; Compose equivalents
- [ ] T056 [US7] [M3] Structural comparison test Waha vs Daftar on audited screens (SC-006) in `tests/e2e/`

---

## Phase 10: Polish & cross-cutting

- [X] T057 [web] Arabic copy review of new strings; `cargo run -p i18n-export -- --check`; `cargo test -p i18n`
- [X] T058 [web] Budgets: `tokens budget`, `tests/e2e/budget.spec.ts`, JS budget on the register page; Worker CPU spot-check of the director home
  - *Web M1 note:* CSS 22.0/25 KB, register page JS 25.0/30 KB, budget spec passes; the Worker CPU spot-check needs the staging Worker and was not done (the home is one statement, 4 round trips).
- [X] T059 [and] APK download size under 15 MB with the new fonts (FR-041), measured on `assembleDemoRelease`
- [X] T060 Update `specs/README.md` status, `docs/SESSIONS.md` migration ranges (`0057`–`0059`, `D004` to 012), and SC-008 founder showing record in `specs/012-school-styles-redesign/checklists/`
- [ ] T067 After both sessions merge: add the new macro/composable pairs from contracts/ui-screens.md to the parity check and run `cargo run -p tokens -- parity` in `tools/tokens/src/parity.rs`

---

## Phase 11: Director home review (clarification 2026-12-10)

From the director-home critique (`.impeccable/critique/2026-12-10T11-41-14Z__crates-app-templates-homes-director-html.md`, findings F1–F30). Web first, phase by phase; the apps follow in the same branch (017 FR-003).

**Counts and states**

- [X] T068 [US1] [web] Outstanding registers count only due, unsubmitted registers of the past seven days (FR-044, F1) in `crates/db/src/homes.rs`; a test with a session later today in `crates/db/tests/`
- [X] T069 [US1] [web] Early-morning attendance: expected total with "no register sent yet" instead of a large zero (edge case, F27) in `crates/app/templates/components/home.html`
- [X] T070 [US1] [web] "+N others" on capped name lists, a cap on the done-groups line, an ellipsis on cut quotes (FR-049; F13, F20, F21) in `crates/app/src/homes.rs`
- [X] T071 [US1] [web] No capacity bar for a group without capacity (F22) in `crates/app/src/homes.rs`
- [X] T072 [US1] [web] Refresh the home's blocks every 5 minutes while visible and on return, inside the JS budget (FR-047, FR-039; F5) in `crates/app/src/web/home.rs`, `static/js/`

**One fact, one place**

- [X] T073 [US1] [web] Decision rows: zero rows hidden, ordered overdue then waiting, filled action on the first overdue row only, notice reach and contracts as one information line, calm state over the remaining rows (FR-045; F3, F4, F24) in `crates/app/src/homes.rs`, `components/home.html`
- [X] T074 [US1] [web] Remove repeats: notice card keeps the quote only, no contracts card when its line shows, band subtitle no longer repeats a row (FR-046; F2) in `crates/app/templates/homes/director.html`, `crates/app/src/homes.rs`
- [X] T075 [US1] [web] No link to an area the release does not offer (FR-050; F10) in `crates/app/templates/homes/director.html`
- [X] T076 [US1] [web] Group count and "see all (N)" only when tiles are cut (F8) in `components/home.html`

**Layout**

- [X] T077 [US1] [web] Grid without holes at 1280 and 1024; short cards keep their height (F11) in `static/css/components/home.css`
- [X] T078 [US1] [web] Phone: decision rows as whole-row links with one visible action; two columns of group tiles (F18, F19) in `static/css/components/home.css`

**Colour and contrast**

- [X] T079 [US1] [web] Sand button text readable in dark mode, date line at 4.5:1, rail search placeholder, an icon on each count tile; add the pairs to `tools/tokens` check for all eight palettes (FR-035, FR-036; F28, F12, F29, F24) in `design/tokens.json`, `static/css/components/`, `tools/tokens/src/check.rs`

**Words**

- [X] T080 [US1] [web] Link labels that name their destination, one "see all" pattern, whose unverified number, the earliest uncovered session, block title, midday greeting, one-line hints (FR-051; F6, F7, F14, F15, F16, F17, F25) in `locales/{ar,fr,en}.ftl`, `crates/app/src/homes.rs`
- [X] T081 [US1] [web] Count read with its heading by screen readers; no one-word last lines (F23, F30) in `components/home.html`, `home.css`

**Act from the home**

- [X] T082 [US1] [web] Remind the teacher of the oldest overdue register from its row, same action and audit as the outstanding-registers page, with a toast (FR-048; F26) in `crates/app/src/web/home.rs`, `components/home.html`; test in `tests/access/tests/attendance_outstanding.rs`

**Apps and close**

- [ ] T083 [US6] [and] Android director home follows FR-044 to FR-051 (built in [022](../022-phone-app-readiness/tasks.md) T006)
- [ ] T084 [ios] iPhone director home follows FR-044 to FR-051 (017 FR-003); `cargo run -p tokens -- parity`
- [ ] T085 [web] Demo data still fills every block at any hour (FR-043): `tests/access/tests/demo_template.rs`; budgets (FR-039, FR-040); re-run the critique on the director home
- [x] T087 [api] `GET /api/v1/m/{membershipId}/home/summary`: one builder shared with the web home (access, decisions, ordering, calm state), contract `contracts/openapi.yaml`, contract test, finance officer sees fees only (FR-052, FR-053) in `crates/app/src/homes.rs`, `crates/app/src/api/home.rs`
- [x] T088 [api] `GET /api/v1/m/{membershipId}/search`: the web rail search's three searches behind one function (FR-054) in `crates/app/src/search.rs`, `crates/app/src/api/search.rs`
- [x] T089 [ios] [and] Parity rows for the shell and every home block, and the `tokens parity` check of them (FR-055) in `specs/017-ios-app/contracts/parity.md`, `tools/tokens/src/parity.rs`
- [ ] T086 Group tiles in the school's level order: blocked on a specification that adds a level order to groups (clarification 2026-12-10, F9)

---

## Dependencies & execution order

- Phase 1 → 2a → 2b → 2c (M0, this branch) → commit.
- Then in parallel: **web session** (2d, then US1, US2 web, US3 web, US4, US5, polish web) and
  **Android session** (US2 and, US3 and, US6, T059).
- US1–US4 web tasks depend on 2d; inside 2d, T020/T021 before page work; T019 before T022 and T041.
- M3 (US7) after both sessions are merged.

## Parallel examples

- M0: T008 alongside T007; T003 any time.
- Web: T023, T024, T025 together; T036, T037 together; T040, T041, T042 together.
- Android: T034, T038, T050 on separate packages.

## Implementation strategy

MVP for the founder's showing: M0 + director home (US1) + register (US2 web) + guardian home
(US3 web) + shell (2d). Then US4 sweep, Android (US6), palettes (US5), Daftar (US7).

## Phase: homes open on today's work (FR-021 to FR-023, FR-025, FR-045, issue 168)

- [x] T090 [web] Teacher home: registers to take first, hidden when none, then the next session and unread announcements (FR-022)
- [x] T091 [web] [api] Decision block on the web office home, pupils to contact in the shared builder and as `absentToContact`, register state and cancelled lessons in today's table, no strip (FR-021, FR-045)
- [x] T092 [web] Child page lists the latest released marks and announcements; one selected child across Home, «الحضور» and «الأسبوع» (FR-023)
- [x] T093 [web] Guardian home order, answered invitations as one line (FR-023, 005 FR-033)
- [x] T094 [web] [api] Finance home: record a payment, three figures, `todayByMethod`, last five payments (FR-025)
- [x] T095 [web] One greeting hour (FR-021)
- [x] T096 [and] [ios] The same homes on Android and iPhone (FR-052, 017 FR-003)
