# Tasks: Gradual feature rollout

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/flags.md](contracts/flags.md), [quickstart.md](quickstart.md)

Tests are included: the constitution requires negative tests, and fail-closed behaviour needs proof.

## Phase 1: Setup

- [X] T001 Add `open-feature = "0.3"` to `crates/app/Cargo.toml` and `crates/worker/Cargo.toml`, and `js-sys` to the worker; check `cargo check --target wasm32-unknown-unknown -p worker` and record the compressed Worker size before any other change (quickstart step 6)
- [X] T002 [P] No provider bump: 5.28 removes `cloudflare_registrar_domain`, so flags use string variations on 5.27 (`research.md` "String variations")

## Phase 2: Foundational (blocks all stories)

- [X] T003 Create `crates/app/src/release.rs`: build the OpenFeature client once from an injected `FeatureProvider`; `school(school_id)` and `lesson(school_id, host_membership_id)` return `On`, `Off` or `Unknown` per `data-model.md` Release decision, evaluated as `contracts/flags.md` says; with the `demo` feature always `On` without calling the provider (FR-012); use the details call so an error or missing flag is `Unknown`; include a static provider. Unit tests in the same file cover all three values for each flag and that only the two UUIDs are sent (FR-009)
- [X] T004 In `crates/app/src/lib.rs` add the provider to `Config` (default: everything off) and keep `voice_live` meaning "voice provider configured"
- [X] T005 Create `crates/worker/src/flagship.rs`: `FeatureProvider` over the `env.FLAGS` binding (`getBooleanDetails`) with `wasm-bindgen` and `worker::send` wrappers; map `errorCode`, a thrown error and a non-boolean type to errors; other types unsupported
- [X] T006 In `crates/worker/src/runtime.rs` choose the provider per `research.md` "Local, tests, demo": demo needs no provider (T003 answers); `ENVIRONMENT=dev` with `RELEASE_OVERRIDES` static (FR-013); otherwise the binding, `Unknown` when it is missing. Document `RELEASE_OVERRIDES` in `wrangler.dev.jsonc`

**Checkpoint**: decisions can be asked natively and on wasm; behaviour unchanged.

## Phase 3: User Story 1 - Open a feature to chosen schools (P1) 🎯 MVP

**Independent test**: two fictional schools, release one, check both, withdraw, check again.

- [X] T007 [P] [US1] Write `crates/app/tests/release.rs`: for an unreleased school, no home card, group action, director setting or notification category, and direct voice routes are refused; `Unknown` refuses offer and start but keeps a live lesson's card and join; with `--features demo` a provider that panics is never called and voice is offered (FR-005, FR-006, FR-007, FR-012)
- [X] T008 [P] [US1] Write `tests/access/tests/releases.rs` (add `mod releases;` to `tests/access/tests/main.rs`): withdrawing closes only that school's open lessons with reason `withdrawn` and writes the audit event
- [X] T009 [US1] Add `migrations/0119_voice_withdrawn.sql` allowing `withdrawn` in `voice_lessons.close_reason` (`data-model.md` Migration)
- [X] T010 [US1] Add `withdraw` to `crates/db/src/voice_lessons.rs`, and a read of the school's open lessons with their `host_membership_id`
- [X] T011 [US1] Ask `release` in `crates/app/src/web/voice_lessons.rs` (setup, start, join, admission, cards, teacher links, policy page), `web/home.rs`, `web/family.rs` and `web/teacher/groups.rs`
- [X] T012 [P] [US1] Ask the school release in `crates/app/src/web/admin/settings.rs`, `web/inbox/preferences.rs` and `api/inbox.rs` (FR-003)
- [X] T013 [US1] In `crates/worker/src/voice_lessons.rs` and `crates/worker/src/lib.rs`, have the sweep withdraw lessons that are explicitly `Off`, then close their rooms; `Unknown` closes nothing; drop the environment `enabled` argument
- [X] T014 [US1] Skip lesson alerts that are explicitly `Off` in `crates/app/src/voice_alerts.rs` and the `voice_lessons` branch of `crates/app/src/inbox/delivery.rs` (finish as `ineligible`), passing the provider to the consumer, with a case in `crates/app/tests/release.rs` for a queued alert withdrawn before delivery (FR-006, FR-007)
- [X] T015 [US1] Remove `VOICE_LIVE_ENABLED` from `crates/worker/src/runtime.rs` and `.github/workflows/deploy.yml` (FR-008)
- [X] T016 [P] [US1] Create `infra/modules/flagship` (app, `voice-lessons` default off, `voice-lessons-teachers` default on, both disabled with no rules, `ignore_changes = [enabled, rules]`, per `contracts/flags.md`), use it in staging and production, and output the app id (FR-010, FR-011)
- [X] T017 [US1] Render the `FLAGS` binding in `tools/deploy/render-wrangler.sh` when the app id output is present, with a case in `tools/deploy/test-render-wrangler.py`; confirm the pinned wrangler in `deploy.yml` accepts the `flagship` key and bump it if not
- [X] T018 [P] [US1] Add "Flagship Write" to `account_permissions` in `infra/bootstrap/main.tf`; the owner runs `.github/workflows/infra-bootstrap.yml` before this branch merges
- [X] T019 [P] [US1] In `infra/README.md`: dashboard targeting exception, release runbook from `contracts/flags.md`, the bootstrap re-apply, and removal of the `VOICE_LIVE_ENABLED` text

**Checkpoint**: school-level release works end to end.

## Phase 4: User Story 2 - Try with some teachers first (P2)

**Independent test**: one released school, two teachers, one included.

- [X] T020 [US2] Extend `crates/app/tests/release.rs`: excluded teacher gets no entry; included teacher's invited pupil and guardian join; a substitute is decided on their own membership; the school setting stays visible (FR-002, FR-003, FR-004)
- [X] T021 [US2] Extend `tests/access/tests/releases.rs`: excluding the host closes that teacher's lesson and no other
- [X] T022 [US2] Fix any call site those tests show evaluating the viewer in place of the host, in `crates/app/src/web/voice_lessons.rs`
- [X] T023 [US2] Show each member's membership id on the operator school access page (`crates/app/src/web/ops_access.rs` and its template), so it can be pasted into a rule; strings through `locales/*.ftl`

## Phase 5: Polish

- [X] T024 Update `specs/052-online-course/quickstart.md` and `specs/README.md` status for the new switch
- [X] T025 Run the tests named in `quickstart.md` plus `cargo test -p i18n`; compare Worker size and CPU with T001
- [ ] T026 Owner: confirm Flagship price, free-tier availability and data handling before production (FR-014, `research.md` "Open before release")
- [ ] T027 Owner: deploy staging, run the `quickstart.md` staging walkthrough (step 4 verifies rollout fall-through), then release the intended production schools right after the deploy

## Implementation notes (2026-12-27)

- T007: the demo case (a panicking provider is never called) is a unit test in `release.rs`, not in `tests/release.rs`, which skips demo builds.
- T005: the binding is read with `getStringDetails` (research.md "String variations").
- T006: `RELEASE_OVERRIDES` is documented in `.dev.vars.example`; the devserver reads it too.
- T014: `voice_alerts.rs` only runs in demo builds, where voice is always on, so it has no check.
- T022: no call site needed a change.
- T025: release Worker +13 KB gzip before bundling; CPU time not measured.

## Dependencies and order

- Phase 1, then Phase 2, then US1, then US2, then Polish. US2 reuses US1's call sites.
- T009 before T010 before T013. T003 and T004 before T011 to T014. T002 before T016. T016 before T017.
- The bootstrap run in T018 happens before T016 merges.
- T026 blocks the production part of T027, and the production deploy of T016.

**Parallel**: T007, T008, T016, T018, T019 after Phase 2; T012 beside T011.

**MVP**: Phases 1 to 3. It replaces the environment switch with a per-school release.

**Shipping note**: T015 turns live voice off until a school is released. Deploy it only together with T016 and T017.
