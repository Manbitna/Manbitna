# Tasks: Install a school on Windows and Mac

Use [the spec](spec.md), [plan](plan.md), [research](research.md), [data model](data-model.md),
[contract](contracts/desktop.md) and [validation guide](quickstart.md). Paths below are
repository-relative. [P] marks separate files that can be worked on concurrently in their
phase once prerequisites pass. Keep access tests in the existing single binary.

## Phase 1 — Setup

- [X] T001 Create `specs/023-install-school-app/checklists/validation.md` from the quickstart matrix. Record baseline generic discovery, school-root redirects and the fictional two-school fixture setup (FR-003, FR-008).

## Phase 2 — Foundations

- [X] T002 [P] Add isolation cases in `crates/app/tests/us1.rs` with site_at for two school hosts, unknown and closed schools, forged host mismatches, non-school origins, credentialless reads and denied writes. Check no cookies or private fields (FR-008, FR-009).
- [X] T003 [P] Extend `tools/brand/tests/inventory.rs` and `tools/brand/src/lib.rs` for fallback art per catalog palette, run brand export and check, and include generated `static/brand/install/` PNGs. Guard generic assets against changes (FR-002).
- [X] T004 Implement the scoped layout predicate and exact read route allowlist in `crates/app/src/school_host.rs` and `crates/app/src/layout.rs` using [data-model.md](data-model.md#schoolinstall) `SchoolInstall.origin`. Reuse the public projection without changing protected request context (FR-008, FR-009).

**Checkpoint** The denial cases pass. Success cases for the new resources are expected
to fail until T006–T007. No installation is promoted yet.

## Phase 3 — US1 Open my school tomorrow (P1)

**Independent test** Install from one school, quit and relaunch with and without a valid
session. Reach the right home, chooser or sign-in without the address.

- [X] T005 [P] [US1] Cover JSON, HEAD, touch redirect, suitable and missing artwork, stable launch after a deep page, sign-out and expiry in `crates/app/tests/us1.rs`. Check role homes and account discovery links (FR-001, FR-002, FR-003, FR-008).
- [X] T006 [US1] Implement the public presentation and fallback selection in `crates/app/src/web/install.rs` per [data-model.md](data-model.md#schoolinstall) `SchoolInstall.name`, `SchoolInstall.palette` and `SchoolInstall.logo`. Add unit cases for malformed headers, wrong owner, missing storage and mixed-script names (FR-002, FR-009).
- [X] T007 [US1] Register GET/HEAD in `crates/app/src/web/mod.rs` and implement both responses in `crates/app/src/web/install.rs` using [data-model.md](data-model.md#schoolinstall) `SchoolInstall.origin`. Apply the contract's cache and header rules. Select exactly one manifest and touch link in `crates/app/templates/layouts/base.html` (FR-002, FR-003, FR-009).
- [X] T008 [P] [US1] Add translated install, later, menu help, launch and shared-desk sign-out messages in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`. Check catalog parity (FR-001, FR-004, FR-006).
- [X] T009 [US1] Add `crates/app/templates/components/install.html` to `crates/app/templates/homes/director.html`, `crates/app/templates/homes/teacher.html`, `crates/app/templates/homes/guardian.html` and `crates/app/templates/account/sessions.html`. Supply school identity from `crates/app/src/web/account.rs`. Gate to school members, isolate names, offer cancel and manual installation, hide on mobile, in standalone and in print via `static/css/components.css` (FR-001, FR-005, FR-006).
- [X] T010 [P] [US1] Exercise navigation in `crates/app/tests/navigation_us1.rs`. Ensure visible list return, home, role switch and sign-out using `crates/app/templates/layouts/app.html` and `crates/app/templates/components/navigation.html`. Preserve print and download actions (FR-003, FR-007).
- [ ] T011 [US1] Run the one-school quit and return scenario on Windows and Mac and record results in `specs/023-install-school-app/checklists/validation.md` including first sign-in and the role chooser (SC-002, SC-004).

## Phase 4 — US2 Get help installing or try later (P1)

T012 includes shipping the rendered fixture alongside the prebuilt test server in
`.github/workflows/ci.yml` so browser shards use the same markup without rebuilding Rust.
To build the fixture on Windows, guard the Unix socket match arm in
`tests/access/src/lib.rs` with the same platform condition as the driver.

**Independent test** Decline in Windows, reload, recover via account, then use Safari
menu guidance and simulate a blocked prompt without interrupting work.

- [X] T012 [P] [US2] Add `tests/e2e/school-install.spec.ts` with a rendered fixture of the actual partial from a test-only `render_school_install_fixture` test in `crates/app/tests/us1.rs`. Write it under `target/` and load it with Playwright on localhost using the real CSS and JS. Cover late, absent, cancelled and accepted events, denied storage, dismissal, retry, standalone, phone, keyboard and RTL (FR-004, FR-005, FR-006).
- [X] T013 [P] [US2] Add browser-specific menu instructions, blocked-install guidance and browser selection strings in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl` covering all five pairs (FR-004, FR-006).
- [X] T014 [US2] Implement prompt capture, user-triggered consumption, dismissal, manual retry and standalone suppression in `static/js/install.js` per [data-model.md](data-model.md#installvisit) `InstallVisit.prompt` and `InstallVisit.dismissed`. Keep manual help when the event is unavailable (FR-004, FR-005).
- [X] T015 [US2] Load the island early only on eligible homes and account via `crates/app/templates/layouts/app.html` and `crates/app/templates/account/sessions.html`. Wire translated choices, focus restoration and continued web use in `crates/app/templates/components/install.html` and `static/css/components.css` (FR-001, FR-004, FR-005, FR-006).
- [ ] T016 [US2] Run the cancellation, retry and blocked setup checks across the matrix and record outcomes in `specs/023-install-school-app/checklists/validation.md` (SC-002, SC-004).

## Phase 5 — US3 Keep two schools apart (P2)

**Independent test** Install Sidr and Nour together, alternate launches, change branding,
sign out locally, then revoke access. The other school remains independent throughout.

- [X] T017 [P] [US3] Extend `crates/app/tests/us1.rs` to alternate two host identities, verify local sign-out and access loss, closed and suspended states, wrong-school links, changed palette and removed logo without a changed launch target (FR-002, FR-008, FR-009).
- [X] T018 [P] [US3] Check cross-school and external links in `crates/app/src/page.rs` and `crates/app/templates/components/navigation.html`. Implement explicit destination labels and opener isolation where necessary without altering same-school role selection. Cover links in `crates/app/tests/navigation_us1.rs` (FR-007, FR-008).
- [ ] T019 [US3] Run the access suites and ten alternating launches per platform in the quickstart. Record unrelated child, other payer, expired cover, closed host and local sign-out evidence in `specs/023-install-school-app/checklists/validation.md` (FR-008, FR-009, SC-003).

## Phase 6 — Polish and release checks

- [X] T020 [P] Check full home and account script totals including htmx in `tests/e2e/budget.spec.ts` and generic manifest regression in `crates/app/tests/design.rs`. Run the quickstart suites (FR-001, FR-007).
- [ ] T021 Complete all physical install rows, print, save, offline register, push, desktop-only promotion, slow-mobile usability and Worker cost measurements in `specs/023-install-school-app/checklists/validation.md` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-007, FR-008, FR-009, SC-002, SC-003, SC-004).
- [ ] T022 Record Arabic staff review and the five-person next-day trial in `specs/023-install-school-app/checklists/validation.md`. Report anonymous counts and times against SC-001 and list any unverified gates (FR-006).

## Phase 7 — Onboarding amendment

- [X] T023 [US1] Test the translated invitation note, single action and older messages in `crates/app/src/mail.rs`. Update `crates/app/src/people.rs`, `crates/app/src/web/ops.rs`, `crates/app/tests/jobs.rs`, `crates/app/templates/email/invitation.html` and all three `locales/*.ftl` catalogs (FR-010).
- [X] T024 [US1] Test and implement the first visible desktop introduction, repeat visits, school separation and storage fallback in `tests/e2e/school-install.spec.ts`, `static/js/install.js` and `crates/app/templates/components/install.html` (FR-001, FR-005, FR-011).
- [X] T025 [US2] Test the sidebar entry and retry in `crates/app/tests/us1.rs` and `tests/e2e/school-install.spec.ts`. Add it above the user card via `crates/app/templates/layouts/app.html`, `crates/app/src/page.rs`, `static/js/ui.js` and `static/css/components/navigation.css`. Regenerate `static/css/components.css`. Verify focus, supported surfaces, both directions, budgets and update `specs/023-install-school-app/quickstart.md` (FR-004, FR-006, FR-011, SC-005).

## Phase 8 — US4 Native app discovery

- [X] T026 [US4] Add independent release gates in `crates/app/src/layout.rs`, translated availability in `crates/app/src/mail.rs`, `crates/app/templates/email/invitation.html` and `locales/*.ftl`. Test every listing combination and single-action mail (FR-010, FR-012, FR-013).
- [X] T027 [US4] Render gated phone offers with `crates/app/templates/components/install.html`, `crates/app/templates/homes/{director,teacher,guardian}.html`, `crates/app/templates/account/sessions.html`, `static/css/components/install.css`, `static/js/install.js` and the generated stylesheet. Extend `crates/app/tests/us1.rs` and `tests/e2e/school-install.spec.ts` with phone tests. Document activation in `specs/023-install-school-app/quickstart.md` and update `specs/README.md` (FR-012, FR-013, SC-006).

- [X] T028 [US4] Keep upcoming store controls visible and inactive, then reintroduce the published app in `crates/app/templates/components/install.html`, `locales/*.ftl` and `static/js/install.js`. Verify missing URLs and release transitions in `tests/e2e/school-install.spec.ts` (FR-012, SC-006).

- [X] T029 [US4] Add official localized badges to `static/store/` and document sources in `specs/023-install-school-app/research.md`. Update `crates/app/templates/components/install.html`, `locales/*.ftl`, `static/css/components/install.css` and the generated stylesheet. Test both stores, release states, languages, sizing and accessibility in `tests/e2e/school-install.spec.ts` (FR-012 to FR-014).

## Dependencies and execution order

T001 → T002–T004 → US1. Within US1 run T005 before the handlers, T006 before T007,
and T007–T008 before T009. T011 follows integration. US2 and US3 can proceed separately
after US1, coordinating edits to the shared test file. Run T012 before T014–T015 and
T017–T018 before T019. Complete both stories before final release checks.

## Parallel examples

- US1 pairs T005 with T008 and runs T010 alongside the handlers.
- US2 pairs T012 and T013 while keeping the test fixture separate from the translations.
- US3 pairs T017 and T018. Merge both before the two-school walkthrough.

## Implementation strategy

Demonstrate US1 as the first working slice. Complete US2 for self-service setup and US3
for coexistence before release. Never defer tenant isolation to the two-school walkthrough.
Keep unchecked tasks open when a device, approval or pilot result is unavailable.

- [X] T030 Restore the shared stylesheet gzip budget by generating a single components layer in source order. Verify the generated bundle and run the existing CSS budget test (FR-014, 011 FR-024).

## Phase 9 — One-click install and account page (mockup `design/mockups/049-account-page/`)

- [X] T031 [US2] Replace the guidance with one button and the Safari sentence in `crates/app/templates/components/install.html`, `static/js/install.js`, `static/css/components/install.css`, `locales/*.ftl`; update `tests/e2e/school-install.spec.ts` (FR-001, FR-004 to FR-006).
- [X] T032 Lay the account page out as cards, inside the school shell on a school host, in `crates/app/src/web/account.rs` and `crates/app/templates/account/`; cover it in `crates/app/tests/us1.rs` (001 FR-010b).

## Phase 10 — Store sentence in notification emails

- [X] T033 [US4] Test in `crates/app/src/mail.rs` that the sentence follows the published listings in all three languages and that the inbox email carries it in HTML and text without a second link (FR-015).
- [X] T034 [US4] Share the sentence between invitations and inbox alerts in `crates/app/src/mail.rs` and print it in `crates/app/templates/email/inbox.html` (FR-015).
