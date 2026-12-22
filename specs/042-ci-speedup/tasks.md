# Tasks: Fast, Trustworthy CI

## Step 1: green main and gate (US1)

- [x] T001 Fix `tenant_isolation::every_table_is_tenant_scoped_or_unreachable`, `entry_functions::sessions_expire_are_revoked_and_time_out_when_idle`, `demo_copy::dates_move_by_exactly_the_week_shift_and_times_do_not` (FR-003)
- [x] T002 [P] Fix `only_db_groups_writes_the_table_in_the_application` and the two `nav::tests` (FR-003)
- [ ] T003 Fix the Playwright failures common to all branches (`shell.spec.ts` 031 FR-005, `rtl.spec.ts` reference screens) and whatever else fails on the latest `main` run (FR-003) — behaviour tests pass; screenshot baselines still to regenerate on Linux
- [x] T004 [P] Fix the Paparazzi failures on `main` (FR-003)
- [ ] T005 Add the `ci-ok` job in `.github/workflows/ci.yml` and require it in `infra/` (FR-001)
- [x] T006 Gate `.github/workflows/infra.yml` on a successful `ci` run (FR-002)

## Step 2: cache (US2)

- [ ] T007 Save caches only from `main`, share one key per build kind, clear stale entries (FR-004, SC-005)

## Step 3: compile once (US2)

- [ ] T008 Merge `crates/app/tests` into one test binary (FR-005)
- [ ] T009 `rust-build` with nextest archives and devserver binaries; test and Playwright jobs consume them; one wasm job (FR-005)
- [ ] T010 Fix the `crates/app` database tests that fail once they run (FR-003, FR-005)

## Step 4: selection (US3)

- [ ] T011 Extend `.github/scripts/ci_changes.py` and its tests; move compose, iOS demo and size jobs to main and nightly; drop the duplicate parity and Android test steps (FR-006, FR-007, SC-002)

## Step 5: one macOS job (US3)

- [ ] T012 Merge `ios-unit` and `ios-contract` (FR-007)

## Step 6: flakes (US1)

- [ ] T013 Count retried Playwright tests over two weeks; give each worker its own devserver and database if confirmed (FR-008)
