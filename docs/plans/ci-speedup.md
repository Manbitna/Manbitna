# CI speed-up plan

Audit date: 2026-12-22. Numbers come from the last 40 `ci` runs (23 of them finished), the Actions cache API and the workflow files.

## What is wrong

**Main is red, and that looks like flakiness.** The same tests fail across 6 to 8 branches:

| Test | Runs failed |
|---|---|
| `tenant_isolation::every_table_is_tenant_scoped_or_unreachable` | 14 |
| `entry_functions::sessions_expire_are_revoked_and_time_out_when_idle` | 13 |
| `demo_copy::dates_move_by_exactly_the_week_shift_and_times_do_not` | 10 |
| `only_db_groups_writes_the_table_in_the_application` | 13 |
| Playwright `shell.spec.ts` 031 FR-005, `rtl.spec.ts` reference screens | 13, 14 |

The latest main run also fails two `nav::tests` assertions. Paparazzi has a set of screens that failed together on 4 branches. The `Main` ruleset requires no status check, so red PRs merge, and `infra.yml` deploys staging and demo on every push to main whether `ci` passed or not.

**The cache is over its limit.** It holds 10.5 GB against GitHub's 10 GB, so entries get evicted. In the latest main run, four Rust jobs logged `No cache found`. Each PR saves its own Xcode caches of 400 to 600 MB each.

**The same code is compiled about 11 times.** `rust-unit`, `rust-access`, `demo-access`, `demo-app`, `rust-wasm`, `demo-wasm`, `demo-compose`, two devserver builds and two iOS devserver builds each compile the workspace, mostly with a separate cache per job. The iOS app is built 5 times in 5 macOS jobs.

**Too much runs for too little.** Any path outside `android/`, `ios/` and `docs/` counts as backend, including Markdown, `specs/`, `infra/` and `.claude/`. Any change under `crates/` starts both iOS contract jobs, the slowest ones (median 19 to 21 minutes, worst 41).

**Some tests never run.** `rust-unit` runs `cargo test --workspace` with `DATABASE_URL_OWNER` empty, so database tests in `crates/app/tests` skip. `rust-access` only runs `-p access-tests`. `demo-app` only runs `demo` and `demo_mailbox`. The rest of the app's database tests have no job that gives them a database.

**Small waste.** `tokens parity` runs twice. The "Android unit tests of feature 004" step repeats tests that `verifyPaparazziDebug` already runs. `deploy.yml` compiles `worker-build` from source on every deploy and has no Rust cache.

A typical run takes 22 to 36 minutes.

## Plan

One PR per step, in this order.

### 1. Make main green and keep it green

- Fix the deterministic failures listed above. For each, decide whether the test or the code is wrong.
- Add a `ci-ok` job that needs every other job and fails on `failure` or `cancelled`. Make it the one required check in the ruleset (change in `infra/`, not in the console).
- Run `infra.yml` on main only after `ci` succeeds (`workflow_run`, `conclusion == 'success'`).

Done when: 10 main runs in a row are green.

### 2. Fix the cache

- Save caches only from main; PRs restore only (`save-if` on `Swatinem/rust-cache`). Check what `irgaly/xcode-cache` offers for the same thing, otherwise replace it with `actions/cache/restore` and `actions/cache/save`.
- One `shared-key` per kind of build (host, wasm, iOS devserver), not per job.
- Delete the stale caches once.

Done when: usage stays under 8 GB and main runs no longer log `No cache found`.

### 3. Compile once

- Merge the 48 files of `crates/app/tests` into one test binary, as `tests/access` already does. This removes dozens of link steps.
- New `rust-build` job: `cargo nextest archive` for product and for demo, plus both devserver binaries. Upload them.
- `rust-test` jobs (product, demo) download the archive, start Postgres and run it without compiling. This also runs the app's database tests for the first time. Expect some to fail.
- Playwright jobs take the devserver from `rust-build`.
- Merge `rust-wasm` and `demo-wasm` into one job.

New dependency: `cargo-nextest`, in CI only. It runs each test in its own process, so check the template-database locking in `tests/access/src/lib.rs`.

Done when: host Rust is compiled in one job.

### 4. Run only what a change can break

Extend `.github/scripts/ci_changes.py` and its self-tests.

| Change | Runs on the PR |
|---|---|
| Markdown, `docs/`, `specs/` outside `contracts/`, `demo/`, `.claude/`, `.specify/` | `ci-ok` only |
| `infra/` | `infra` validate |
| `crates/`, `migrations/`, `tools/` | Rust, wasm, Playwright |
| `static/`, templates | Rust, Playwright, stylelint |
| `android/`, `design/`, `locales/`, `brand/` | Paparazzi, and Rust token checks |
| `ios/`, `contracts/` | iOS |
| `Dockerfile`, `compose.yaml`, `tools/demo/` | `demo-compose` |

Unknown paths still run the backend jobs. `tools/seed` changes keep running everything that reads seeded data.

Move `demo-compose`, the iOS demo build and the iOS size check to main and nightly.

### 5. One macOS job

Merge `ios-unit` and both `ios-contract` jobs: one Xcode build, one devserver build, both devservers on their two ports, three test runs.

A server-only change would no longer run the iOS contract tests on the PR. They would run on main. The risk: a server change that breaks the iPhone client is found after merge. The alternative is to also trigger them when the API modules under `crates/app/src` change.

### 6. Real flakes

After step 1, count the tests Playwright reports as `flaky` over two weeks. The likely cause is that all workers share one seeded database, with directory locks (`tests/e2e/locks.ts`) covering only some specs. If the count confirms it, give each worker its own devserver and database. Then try 2 shards with 4 workers instead of 4 shards with 2.

## Expected times

Estimates, to be checked after each step.

| Change | Today | Target |
|---|---|---|
| Docs only | 20+ min | under 1 min |
| Server Rust | 22 to 36 min | 8 to 10 min |
| Android | 4 to 30 min | 5 min |
| iOS | 20 to 40 min | 15 min |

## Not doing

- `sccache`: it cannot cache linking or proc-macro crates, and step 3 removes most repeat compiles.
- Paid or self-hosted runners: the repository is public, so hosted minutes are free.
- Splitting the workspace into more crates: measure after step 3.

## Not checked

- Why each failing test fails.
- Whether the app's database tests pass today.
- How often Playwright tests pass on retry.
- Step timings inside `deploy.yml`.
