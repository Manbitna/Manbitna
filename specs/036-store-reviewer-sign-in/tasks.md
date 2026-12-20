# Tasks: Store reviewer sign-in

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md)

## Phase 1: Reviewer sign-in (US1, P1)

- [x] T001 [US1] `ReviewSignIn` in `crates/app/src/code.rs`: parse `email:code` (last `:`), off when malformed; `code_for(email)`; unit tests (FR-001)
- [x] T002 [US1] `crates/app/src/api/auth.rs` code request: with `Option<Extension<ReviewSignIn>>` matching the email, store the fixed code and send no email (FR-002, FR-004, FR-007)
- [x] T003 [US1] `crates/app/src/web/auth.rs`: refuse the reviewer email on code request and verify while the extension is present (FR-003)
- [x] T004 [US1] `crates/app/tests/us1.rs` (two tests): fixed code signs in through the API with no mail; other emails unchanged; web refuses the reviewer email; no extension means unchanged; five wrong tries lock (SC-002, SC-003)
- [x] T005 [US1] Layer `ReviewSignIn` from `REVIEW_SIGN_IN` in `crates/worker/src/runtime.rs` (or the router builder) and `crates/devserver/src/main.rs`, only when it parses

## Phase 2: Reviewer school (US1)

- [x] T006 [US1] `tools/seed/src/demo/personas.rs`: skip `demo_personas` when the table does not exist
- [x] T007 [US1] `tools/seed/src/demo/mod.rs` (`reviewer_school`) + `main.rs`: `seed reviewer-school --email <address>`: write the template rows, slug `review`, status `active`, director account to the address; idempotent; refuse on a demo database (FR-005, FR-008)

## Phase 3: Turning it on and off (US2, P2)

- [x] T008 [US2] `infra/modules/cloudflare`: variable `store_review_email` (default `""`), `store_review_code` (from the repository variable `STORE_REVIEW_CODE`), output `review_sign_in`; envs production and staging add `REVIEW_SIGN_IN` to `worker_secrets` and output `store_review_email` (FR-006)
- [x] T009 [US2] `.github/workflows/deploy.yml`: after Migrations, run `seed reviewer-school` when `store_review_email` is set
- [x] T010 [US2] `infra/README.md` runbook and `.dev.vars.example` (FR-009)

## Phase 4: Polish

- [x] T011 `cargo fmt`, `cargo clippy`, `cargo test -p app`, `cargo test -p seed`, `tofu fmt`/`validate`
