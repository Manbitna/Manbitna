# Validation: school suggestion box

Run on 2026-12-16 with fictional data.

## Checked

- Domain, app library, suggestion HTTP tests (web and JSON API) and suggestion access tests pass.
- Request budget and context suites pass.
- Director pages checked by eye in the local demo: queue, filters and the participation dialog.
- `i18n-export --check`, `tokens verify`, `tokens budget` and `tokens parity` pass.
- iPhone unit tests pass (475). Android unit tests last ran before the final catalog changes.
- App test failures that remain also happen on the base commit `a9d3c9d5`.

## Still open

- Tasks T009, T013, T016 and T019: expired substitute, a payer without a child link, an id reused by
  another author, direct writes to events by an author, and a failed queue load are not tested.
- 320 px and keyboard checks, and `quickstart.md` as written.
- Android and iPhone screens have not been looked at on a device or simulator.
- wasm32 build (target not installed here; CI covers it).
- Without JavaScript the "who can send" button does nothing. The CSS rule that would open the
  dialog puts product CSS over its 25 KB budget, which it is already at.
- Arabic review, SC-001 to SC-004 with real users, CPU on staging.
