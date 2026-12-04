# Validation record: 013 UI ergonomics

## Baseline before any 013 change (commit 35cb821, 2026-12-04)

Toolchain: rustup `1.98.1-aarch64-apple-darwin`; PostgreSQL 17 in Docker.

- `cargo test --workspace --exclude access-tests`: all green except one pre-existing failure,
  `crates/app/tests/us4_us5.rs::the_audit_trail_lists_who_when_and_why_and_filters_on_web_and_api`
  (assertion at line 591, `by_action.body.contains("انتهاء العقد")`), deterministic on the untouched
  branch. Not caused by 013.
- On a brand-new PostgreSQL server the first parallel run can fail to prepare test databases
  (concurrent role creation); a second run is clean.
