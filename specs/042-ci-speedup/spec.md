# Feature Specification: Fast, Trustworthy CI

**Feature Branch**: `042-ci-speedup`

**Created**: 2026-12-22

**Status**: Approved (plan approved in review, 2026-12-22)

**Input**: "Audit the CI structure: flaky, slow, too much runs for every change, recompiles everything at each step. Make it fast, run only the useful things, reuse compilation." Audit and approved approach: [docs/plans/ci-speedup.md](../../docs/plans/ci-speedup.md).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A red check means something (Priority: P1)

A contributor sees a failing check only when their change broke something, and a failing change cannot reach `main` or a deployed environment.

**Independent Test**: open a pull request with a deliberately failing test; it cannot be merged.

**Acceptance Scenarios**:

1. **Given** `main`, **When** `ci` runs on it, **Then** every job passes.
2. **Given** a pull request with a failed or cancelled job, **When** someone tries to merge, **Then** the merge is refused.
3. **Given** a failed `ci` run on `main`, **When** it finishes, **Then** nothing is deployed from that commit.

### User Story 2 - Fast feedback (Priority: P2)

A contributor gets the result quickly because work already done is not repeated.

**Independent Test**: push a one-line server change and time the run.

**Acceptance Scenarios**:

1. **Given** a warm cache, **When** server code changes, **Then** the server code is compiled by one job and the tests reuse that build.
2. **Given** any run on `main`, **When** it starts, **Then** it finds the cache saved by the previous one.

### User Story 3 - Only what can break runs (Priority: P3)

**Independent Test**: a documentation-only pull request finishes in under a minute.

**Acceptance Scenarios**:

1. **Given** a documentation-only change, **When** the pull request opens, **Then** no build or test job runs and the required check passes.
2. **Given** a change to a path the selection does not know, **When** the pull request opens, **Then** the server jobs run.

### Edge Cases

- A push to `main` with several commits, or whose previous commit cannot be compared, runs every job.
- A job skipped by path selection counts as passed; a cancelled one does not.
- A server change that breaks the iPhone client is found on `main`, not on the pull request (accepted in plan review).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: One check, `ci-ok`, MUST report success only when no other `ci` job failed or was cancelled, and MUST be required to merge into `main`. The requirement is set as code in `infra/`.
- **FR-002**: Staging and demo MUST be deployed from a push to `main` only after `ci` succeeded for that commit.
- **FR-003**: Every test that fails on `main` today MUST be fixed by correcting the code or the expectation, never by deleting or weakening the test.
- **FR-004**: Only runs on `main` MUST save build caches; total cache use stays under the provider's limit.
- **FR-005**: Server code MUST be compiled for the host by one job per run, and every database test, including those of `crates/app`, MUST run with a database.
- **FR-006**: Path selection MUST follow the table in the plan (step 4), keep running the server jobs for unknown paths, and be covered by its own tests.
- **FR-007**: A pull request MUST use at most one macOS job; the demo build and size check run on `main` and nightly.
- **FR-008**: Tests that pass only on retry MUST be counted, and their shared-state cause removed.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 10 consecutive `ci` runs on `main` pass.
- **SC-002**: A documentation-only pull request finishes in under 1 minute.
- **SC-003**: A server-only pull request finishes in 10 minutes or less (22 to 36 today).
- **SC-004**: An Android-only pull request finishes in about 5 minutes, an iPhone-only one in about 15.
- **SC-005**: No job on `main` starts without a cache for lack of space.

## Assumptions

- The repository stays public, so hosted runner minutes are free; the goal is waiting time, not cost.
- No product behaviour changes. A failing test that reveals a real product defect is fixed against the requirement it covers.
