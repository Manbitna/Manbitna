# Implementation Plan: Store reviewer sign-in

**Branch**: `036-store-reviewer-sign-in` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/036-store-reviewer-sign-in/spec.md`

## Summary

The app's code request (`POST` sign-in code in `crates/app/src/api/auth.rs`) issues a fixed code for one
reviewer email when the optional Worker secret `REVIEW_SIGN_IN` (`email:code`) is set, and sends no
email for it. Verification, expiry, attempts, rate limits and the sign-in record are untouched because
the fixed code is stored like any other code. Web sign-in (`crates/app/src/web/auth.rs`) is not changed.
The founder sets the code as a GitHub repository variable; OpenTofu pushes it as a Worker secret; `off:store-review` means off. The production deploy
runs a new `seed reviewer-school` step after migrations, only when the reviewer email is set, which
writes one fictional school from the demo modules with the reviewer email as director (idempotent).

## Technical Context

**Language/Version**: Rust (workspace toolchain), OpenTofu

**Primary Dependencies**: axum (Worker and devserver), existing `code.rs` helpers; no new dependency

**Storage**: none new; codes stay in the 001 sign-in code table by HMAC

**Testing**: `cargo test -p app` (two tests in `crates/app/tests/us1.rs`), unit tests in `code.rs`

**Target Platform**: Cloudflare Workers (production, staging); devserver locally

**Project Type**: web service + mobile apps (apps unchanged)

**Performance Goals**: no extra subrequest; one string comparison per code request

**Constraints**: 10 ms CPU and 50 subrequests per request (unchanged)

**Scale/Scope**: one email, one code, one fictional school

## Constitution Check

| Principle | Status |
|---|---|
| II One school, one tenant | Pass: the reviewer is an ordinary member of one fictional school; no cross-school read. |
| III Access follows verified relationships | Pass: the reviewer's access comes from a normal invitation (008) and grants; only proof of email is replaced. |
| IV History preserved | Pass: the code is stored and consumed like any other, so the sign-in record is unchanged. |
| Data protection, fictional data only | Pass: reviewer school holds fictional data; the code is never in the repo, logs or email. |
| No secrets in repo; infra as code | Pass: the founder sets the code as the repository variable `STORE_REVIEW_CODE`; the email is a tf variable, empty by default; pushed by the existing `worker_secrets` deploy step. |
| VIII Pilot-first simplicity | Pass: one optional extension value, one branch in one handler, no schema change. |
| Demo data in `tools/seed/src/demo/` | Pass: the reviewer school reuses those modules; no new kind of school data. |

No violation; Complexity Tracking not needed. Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/036-store-reviewer-sign-in/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
└── contracts/README.md
```

### Source Code (repository root)

```text
crates/app/src/code.rs            # ReviewSignIn: parse "email:code", code_for(email)
crates/app/src/api/auth.rs        # code_request: Option<Extension<ReviewSignIn>>; fixed code, no email
crates/app/tests/us1.rs           # two reviewer sign-in tests
crates/worker/src/runtime.rs      # read REVIEW_SIGN_IN (optional), layer the extension when valid
crates/devserver/src/main.rs      # same, from env, for local checks
infra/modules/cloudflare/         # variables store_review_email and store_review_code, output
infra/envs/{production,staging}/  # pass the variable; REVIEW_SIGN_IN in worker_secrets ("" when off)
tools/seed/src/demo/mod.rs        # reviewer_school: the template's rows as school `review`
tools/seed/src/main.rs            # the new subcommand
.github/workflows/deploy.yml      # production: run it after Migrations when store_review_email is set
infra/README.md                   # runbook: reviewer school, Play App access form, turning off
```

**Structure Decision**: The setting reaches the handler as its own optional axum `Extension`, not a new
`Settings` field. Absent means off, so the 48 files that build `Settings` in tests do not change, and
no build except the one that layers it can turn it on.
