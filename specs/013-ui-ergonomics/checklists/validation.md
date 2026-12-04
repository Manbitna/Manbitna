# Validation record: 013 UI ergonomics

## Baseline before any 013 change (commit 35cb821, 2026-12-04)

Toolchain: rustup `1.98.1-aarch64-apple-darwin`; PostgreSQL 17 in Docker.

- `cargo test --workspace --exclude access-tests`: all green except one pre-existing failure,
  `crates/app/tests/us4_us5.rs::the_audit_trail_lists_who_when_and_why_and_filters_on_web_and_api`
  (assertion at line 591, `by_action.body.contains("انتهاء العقد")`), deterministic on the untouched
  branch. Not caused by 013.
- On a brand-new PostgreSQL server the first parallel run can fail to prepare test databases
  (concurrent role creation); a second run is clean.

## Integrated branch (streams A, B, C and D merged, 2026-12-04)

- `cargo run -q -p tokens -- verify` and `budget`: pass (product CSS about 23 KB of 25 KB gzip).
- `npx stylelint@18.1.0 "static/css/**/*.css"` (public registry): pass.
- `cargo test --workspace --exclude access-tests`: pass except the pre-existing `us4_us5` audit-trail
  assertion above.
- `MANBITNA_REQUIRE_DB=1 cargo test -p access-tests`, normal and `MANBITNA_TEST_DEMO=1`: pass after
  `demo_dates.rs` was updated for the Saturday session of FR-009 (it still forbids Friday sessions).
- `cargo test -p app --features demo --lib --test demo --test demo_mailbox`: pass (152 + 15 + 6).
- Per stream, before the merge: A 723 Rust / 32 access / 35 Playwright; B 718 Rust / 413 access /
  230 Playwright; C 716 Rust / 416 access / 336 Playwright; D demo entrance suite 23 (the rail test
  fails without the fix: rail bottom at 948 px in a 900 px window).

Not measured here: Worker CPU on staging (native runs cannot certify the 10 ms limit), the SC-006
hallway test, Arabic copy review by a school user.
- Playwright, integrated branch: product `desktop` 360 passed / 4 skipped, `phone` 361 passed /
  4 skipped; demo `demo` 33 passed, `demo-phone` 32 passed / 1 skipped (desktop-only rail test).
  Fixes were in specs only: selectors for forms now in sheets (FR-016, FR-017), registers chosen
  among started sessions (the run fell on a Friday, a rest day), and a settings test that restored
  the wrong attendance mode.
