# Implementation plan — mobile progress design

## Design milestone
Create a self-contained offline HTML phone walkthrough under design/mockups/032-mobile-progress.
Reuse 029’s Waha assets, Arabic catalog, Warsh intervals and fictional sessions. Show both
phone sizes, role journeys, four local tabs below the pupil selector, controls and sheets.
Reuse the native role shell around progress. Verify independent global and local selection,
horizontal tab overflow, role changes and scroll restoration after leaving progress. Use existing browser
tests and a visual review. No shipped app, schema, external interface or dependency changes.

## Constitution check
Pass for design under constitution 1.9.0. Fictional data only, no network, new personal
fields or senders. Arabic-first RTL. All screens are paired. Demo role controls are excluded from
production. The browser exercise does not prove security, native accessibility or device budgets.

## Native implementation gate
Before implementing, write and review OpenAPI contracts for the operations in screens.md and
generate both clients. Reuse 029 Rust policy, period, map, grading, audit and print logic. Keep
the Waha tokens, Fluent catalog and native shell. Use Compose and SwiftUI, no embedded web UI.
Verify tenant isolation and access after relationship changes, including unrelated children, a
sibling with a different payer, a teacher who is also a parent, expired cover and a second school.
Test correction audits, read-time revocation, neutral retries, RTL, voice navigation, parity,
startup, download size and Worker budgets. Confirm school review before rollout.

## Complexity tracking
The single HTML file is an offline design artifact. It keeps reference data local for review
and carries the original source notices. Production business logic remains in Rust.
