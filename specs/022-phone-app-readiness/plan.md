# Implementation Plan: Phone app readiness

**Feature**: [spec.md](spec.md) | **Date**: 2026-12-12

## Summary

Android first, in `android/` only; the iPhone session follows `checklists/audit.md`. One header
component and one back handler for the whole signed-in navigation stack, an office drawer and search,
the Waha office home blocks fed by the shared-contract home JSON, finance screens on the 006 API,
and the small fixes of the audit. No server rule changes. The server pieces (home JSON, search,
inventory API, contrast tokens) come from the `shared-contract` session (branch
`claude/shared-home-api-and-search-d5c895`); until they land the home blocks read the existing home
payload and are data-driven so the new JSON slots in.

## Technical Context

Kotlin, Jetpack Compose, Material 3 (BOM 2024.12.01), hand-written Ktor clients in
`android/app/.../api`, `SchoolNavigation` (own back stack, saved as strings). No new runtime
dependency except `androidx.compose.material3:material3-window-size-class` (adaptivity, FR-014).

### Shell and back (FR-001, FR-002)

- Root cause of the dead system Back: `back` was passed as a local function reference to
  `BackHandler`; strong skipping memoised the reference, so the handler kept the first (single
  entry) back stack. The handler now reads the latest back stack through `rememberUpdatedState`
  (`SchoolBackHost`), and `android:enableOnBackInvokedCallback="true"` turns on predictive back.
- `MbTopBar` is the one header. `SchoolFrame` stops drawing the school/role bar on detail pages; it
  draws `MbTopBar(title = page title)`. Placeholders (loading, failure) render inside the same
  frame. Full-width "رجوع" buttons are removed.
- Predictive back: `PredictiveBackHandler` drives a scale and fade of the current page (Material
  guidance), commit pops one entry.
- Test: `SchoolBackWalkTest` (Robolectric Compose) hosts `SchoolBackHost`, pushes every
  `SchoolPage`, dispatches Back and asserts one entry is removed.

### Drawer and search (FR-003, FR-004)

- `OfficeDrawer` (`ModalNavigationDrawer`) wraps office pages; the entries come from
  `OfficeNavigation.sections(access)`, a pure function that mirrors `crates/app/src/nav.rs`
  (`DEFS`), unit-tested against `SchoolAccess`. `MbTopBar` shows a menu button through
  `LocalShellActions` on office pages; the home band shows the same button and a search field.
- Search screen `SearchScreen` on the shared contract `GET /m/{id}/search?q=`; result groups open
  student, guardian, staff or group pages.

### Home (FR-005, FR-006)

- `OfficeHomeScreen` = `MbHeaderBand` (logo, greeting, switcher, account) + blocks `MbDecisionList`,
  `MbTodayMarks`, `MbTimeline`, `MbGroupTiles`, notice card, contracts line, fees card, quick
  actions. `OfficeHomeModel` parses the home JSON (typed, unknown shapes counted as unreadable as in
  `HomeItems.kt`); `OfficeHomeViewModel` refreshes every 5 minutes while `RESUMED`.
- Each block is a pure composable over a small data class, so Paparazzi and Compose tests need no
  network.

### Finance (FR-007)

`TuitionApi` (Ktor, 006 openapi: summary, charges, payer account, payments, statement),
`FinanceViewModel`s, screens `FollowUpScreen`, `PayerAccountScreen`, `RecordPaymentScreen`,
`StatementScreen`, pages `Tuition`, `Payer`, `RecordPayment`, `Statement`. Amounts are integers in
the minor unit and formatted with the school's currency and digits.

### Web-only functions (FR-008 to FR-010)

Inventory screens on the shared-contract API; printable directories through an `ACTION_SEND`/print
of the web URL (`Intent.createChooser`, no WebView); notice read tracking uses the existing
`NoticeStatusScreen` and `remind` from the home block and the notice.

### Defects, adaptivity, quality (FR-011 to FR-017)

Small, local fixes with unit tests; `MbWindow` helper maps `WindowWidthSizeClass` to content width
and column count; accessibility pass with a Compose semantics test that fails any clickable node
under 48 dp in the showcase; performance numbers recorded in `checklists/performance.md`.

## Constitution Check

| Principle | Result |
|---|---|
| I Arabic first | Arabic strings first; French and English added; completeness lint. |
| II One tenant | No client-side cross-school work; every call carries the membership id. |
| III Access | Drawer and blocks follow `SchoolAccess`; the server re-checks every call. |
| IV History | No local rewrite; payments are new records through the API. |
| V Money | Integer minor units end to end; no float. Receipts deferred. |
| VII Phone-first | The finance desk becomes available on the phone. |
| Parity | Android here; iPhone in the same feature (`checklists/audit.md` has a column for each). |

## Risks

- The shared home JSON may differ from the shape assumed here; blocks are data-driven and the parser
  is the only place that changes.
- Strings and generated resources conflict with the sibling sessions at merge; rebase onto the
  shared-contract branch and regenerate with `cargo run -p i18n-export`.
