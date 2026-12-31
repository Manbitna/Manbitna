# Tasks: Public website (`manbitna.com`)

**Input**: Design documents from `/specs/064-public-website/`
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/web-routes.md`, `quickstart.md`
**Tests**: Automated integration, i18n, JS budget and multi-viewport browser verification tests are included per `spec.md` (`SC-001`..`SC-005`) and `AGENTS.md`.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks)
- **[Story]**: User story label (`[US1]`, `[US2]`, `[US3]`) on user-story phase tasks only

---

## Phase 1: Setup (Static Showcase Assets)

**Purpose**: Stage the approved Waha 2 static image assets under `static/vitrine/` so both `devserver` and Cloudflare Workers Static Assets serve them without increasing the Worker WASM binary.

- [X] T001 Copy the 58 approved `-light.webp` and `-dark.webp` fictional-school captures (verifying zero `.demo-strip`) plus `sheet.png` and `scan.png` from `design/mockups/064-waha-v2/` into `static/vitrine/screens/`, `static/vitrine/sheet.png` and `static/vitrine/scan.png` (FR-005, FR-007)

---

## Phase 2: Foundational (Translations & Base Stylesheet)

**Purpose**: Add all localized copy to the Fluent catalog and prepare the CSP-compliant Waha 2 production stylesheet before route and template assembly.

- [X] T002 Add symmetric `vitrine-*` translation keys for Arabic, French and English (SEO titles/descriptions, navigation, hero, day/progress/comms/mobile tabs and captions, paper onboarding steps, 8 palette names, commitments ledger, 3 FAQ items, closing banner, footer guidance and control `aria-label`s) in `locales/ar.ftl`, `locales/fr.ftl` and `locales/en.ftl`, then run `cargo run -p i18n-export` and `cargo test -p i18n` (FR-003, FR-005)
- [X] T003 [P] Create `static/css/vitrine.css` from the approved `design/mockups/064-waha-v2/vitrine.css` and `design/mockups/064-waha-v2/waha.css` Waha 2 rules, excluding `.review`, `.label`, `#panes`, `.compare` and `document` rules, restoring normal document `body` scrolling, and replacing inline `style` usages with static CSS classes/attributes for palette swatches and `.preview-layout` `--capture` URLs (FR-005, FR-006, FR-007, FR-011, FR-012)

**Checkpoint**: Translations compile cleanly in `i18n` and Waha 2 production styles are ready.

---

## Phase 3: User Story 1 - Understand Manbitna and try the demo school (Priority: P1) 🎯 MVP

**Goal**: Serve `/`, `/fr` and `/en` on `manbitna.com` with full SEO head metadata, approved Waha 2 hero showcase, direct demo link (`https://demo.manbitna.com`), `mailto:contact@manbitna.com` link and Cloudflare Email Routing IaC, while preserving `014` school-subdomain and `010` demo root routing.

**Independent Test**: Run `cargo test -p app --test vitrine --test http` and `cargo test -p app --features demo --test demo_absent` to verify `200 OK` on `/`, `/fr` and `/en`, `308` on `/fr/` and `/en/`, `404` for `/fr` and `/en` on school subdomains, `303` root redirect on school subdomains, and untouched demo entrance.

### Tests for User Story 1

- [X] T004 [P] [US1] Write route, host-scoping, SEO metadata (`canonical`, `hreflang`, Open Graph, `SoftwareApplication` JSON-LD with CSP nonce), no-review-controls and direct CTA (`https://demo.manbitna.com`, `mailto:contact@manbitna.com`) integration tests in `crates/app/tests/vitrine.rs` and update apex `GET /` assertion in `crates/app/tests/http.rs` (FR-001, FR-002, FR-004, FR-006, SC-001, SC-005)

### Implementation for User Story 1

- [X] T005 [US1] Implement `crates/app/src/web/vitrine.rs` with `/`, `/fr`, `/en`, `/fr/` and `/en/` handlers, `SchoolHost` root delegation (`303` to `/choose` or `/sign-in`), and `VitrinePage` top-level metadata fields (`data-model.md`: `VitrinePage.lang`, `data-model.md`: `VitrinePage.dir`, `data-model.md`: `VitrinePage.nonce`, `data-model.md`: `VitrinePage.canonical_url`, `data-model.md`: `VitrinePage.alt_ar_url`, `data-model.md`: `VitrinePage.alt_fr_url`, `data-model.md`: `VitrinePage.alt_en_url`, `data-model.md`: `VitrinePage.demo_url`, `data-model.md`: `VitrinePage.privacy_href`), then wire `vitrine::routes()` in `crates/app/src/web/mod.rs` and remove duplicate `/` registration from `crates/app/src/web/auth.rs` (FR-001, FR-002, FR-004)
- [X] T006 [US1] Build the document head, SEO/JSON-LD block, top header, Waha 2 hero showcase (Sidr-highlighted heading, direct demo CTA, `mailto:contact@manbitna.com` CTA, `nour.manbitna.com` director dashboard overlapped by parent iPhone 30-Juz map, phone-only hero adaptation at `<= 600px`, no checkmark strip) and closing/footer shells in `crates/app/templates/pages/vitrine.html` (FR-004, FR-005, FR-006, FR-012)
- [X] T007 [P] [US1] Declare `cloudflare_email_routing_rule.contact` for `contact@manbitna.com` (with optional `contact_forward_to` falling back to `privacy_forward_to`) in `infra/modules/cloudflare/email_routing.tf`, `infra/modules/cloudflare/variables.tf`, `infra/envs/production/variables.tf`, `infra/envs/production/main.tf`, `.github/workflows/infra.yml` and `infra/README.md` (FR-013)

**Checkpoint**: User Story 1 routes, SEO metadata, hero showcase, host isolation and `contact@manbitna.com` IaC are complete and independently testable.

---

## Phase 4: User Story 2 - Inspect real school workflows across desktop, phone and paper (Priority: P1)

**Goal**: Deliver all interactive workflow sections from Waha 2: «يوم في منبتنا» (4 tabs with single-row Today and Fees `.preview-layout` filter bars), Qur'an progress (4 tabs, desktop-only stage), Conversations (4 tabs with single-row 4-tab filter bar), «منبتنا على هاتفك» (5 roles + single-device `iPhone`/`Android` switcher), paper-friendly onboarding (`sheet.png` + `scan.png`), 8 school colour palettes, keyboard roving `tabindex`, and `<dialog id="zoom">` enlargement.

**Independent Test**: Verify in `crates/app/tests/vitrine.rs` and live browser that every tab, role, platform, palette, `.preview-layout` filter overlay and `<dialog id="zoom">` modal renders and switches cleanly by pointer and keyboard (`ArrowLeft`/`ArrowRight`/`Home`/`End`, `Escape`) with focus retained on the active control.

### Tests for User Story 2

- [X] T008 [P] [US2] Extend `crates/app/tests/vitrine.rs` with assertions covering all 4 Day tabs, 4 Progress tabs, 4 Comms tabs, `.preview-layout` Today/Fees/Conversations single-row filter markup (including blank `من`/`إلى` date chips and Print), 5 Mobile roles across `iPhone` and `Android`, 3-step paper onboarding section, all 8 palettes, and `<dialog id="zoom">` markup across `ar`, `fr` and `en` (FR-005, FR-007, FR-008, FR-009, SC-003)

### Implementation for User Story 2

- [X] T009 [US2] Populate the workflow view-model collections in `crates/app/src/web/vitrine.rs` (`data-model.md`: `VitrinePage.day_tabs`, `data-model.md`: `VitrinePage.progress_tabs`, `data-model.md`: `VitrinePage.comms_tabs`, `data-model.md`: `VitrinePage.mobile_roles`, `data-model.md`: `VitrinePage.palettes`, `data-model.md`: `DesktopPreviewTab.id`, `data-model.md`: `DesktopPreviewTab.label`, `data-model.md`: `DesktopPreviewTab.screen`, `data-model.md`: `DesktopPreviewTab.url`, `data-model.md`: `DesktopPreviewTab.caption`, `data-model.md`: `DesktopPreviewTab.overlay`, `data-model.md`: `DesktopPreviewTab.selected`, `data-model.md`: `PhoneRolePreview.id`, `data-model.md`: `PhoneRolePreview.label`, `data-model.md`: `PhoneRolePreview.ios_screen`, `data-model.md`: `PhoneRolePreview.ios_tone`, `data-model.md`: `PhoneRolePreview.ios_caption`, `data-model.md`: `PhoneRolePreview.android_screen`, `data-model.md`: `PhoneRolePreview.android_tone`, `data-model.md`: `PhoneRolePreview.android_caption`, `data-model.md`: `PhoneRolePreview.selected`, `data-model.md`: `PalettePreview.id`, `data-model.md`: `PalettePreview.name`, `data-model.md`: `PalettePreview.example_url`, `data-model.md`: `PalettePreview.screen`, `data-model.md`: `PalettePreview.selected`) (FR-003, FR-005, FR-007)
- [X] T010 [US2] Render the Day, Qur'an Progress, Conversations, Single-Phone Role + Platform, Paper Onboarding (`#start`) and 8-Palette School Identity sections plus `.preview-layout` filter overlays and `<dialog id="zoom">` in `crates/app/templates/pages/vitrine.html` (FR-005, FR-007, FR-009, FR-012)
- [X] T011 [US2] Implement tab switching, RTL/LTR `ArrowLeft`/`ArrowRight`/`Home`/`End` roving `tabindex` with focus and scroll preservation, `iPhone`/`Android` platform toggle, 8-palette switcher, and `<dialog id="zoom">` open/backdrop-close/`Escape` handling (preserving `.preview-layout` when enlarged) in `static/js/vitrine.js` (FR-007, FR-008, FR-009, FR-012)

**Checkpoint**: All interactive product previews, single-row filter overlays, phone hardware frames, paper onboarding visuals and zoom modal work end to end.

---

## Phase 5: User Story 3 - Read plain answers, switch theme or language, and find member guidance (Priority: P2)

**Goal**: Deliver the «لماذا منبتنا؟» anonymous charitable story and 4-commitments ledger, the 3 collapsed-by-default FAQ items, existing-member sign-in guidance, localized `/privacy` link, persistent light/dark theme toggle (swapping `-light.webp`/`-dark.webp` captures and dark filter bars), and responsive `☰` mobile navigation menu.

**Independent Test**: Verify in `crates/app/tests/vitrine.rs` and live browser across `320px`..`1440px` that all 3 FAQ items render collapsed by default, «لماذا منبتنا؟» has anonymous funding copy, `/privacy` links carry the active language, mobile `☰` toggles navigation at `<= 1100px`, and light/dark switching updates all images and persists across `/`, `/fr` and `/en`.

### Tests for User Story 3

- [X] T012 [P] [US3] Extend `crates/app/tests/vitrine.rs` with assertions for the 4 commitments, anonymous charitable funding copy, 3 initially collapsed FAQ `<details>` items, existing-member subdomain sign-in guidance, localized `/privacy` link, zero inline `style=` or `on*=` attributes, and zero missing `vitrine-*` keys (FR-003, FR-005, FR-010, FR-012)

### Implementation for User Story 3

- [X] T013 [US3] Populate the commitments ledger and 3-item FAQ view-model fields in `crates/app/src/web/vitrine.rs` (`data-model.md`: `VitrinePage.commitments`, `data-model.md`: `VitrinePage.faqs`, `data-model.md`: `CommitmentItem.num`, `data-model.md`: `CommitmentItem.title`, `data-model.md`: `CommitmentItem.body`, `data-model.md`: `FaqItem.question`, `data-model.md`: `FaqItem.answer`) and render «لماذا منبتنا؟», «أسئلة شائعة» and footer guidance in `crates/app/templates/pages/vitrine.html` (FR-003, FR-005)
- [X] T014 [US3] Implement light/dark theme persistence (`localStorage["mb_vitrine_theme"]`) with `-light.webp`/`-dark.webp` image and `.preview-layout` `data-theme` updates plus responsive `☰` mobile menu disclosure (`aria-expanded`, link-click and `Escape` close) in `static/js/vitrine.js` (FR-010, FR-011, FR-012)

**Checkpoint**: All three user stories are complete and independently testable.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Verify bundle budgets, infrastructure validity, multi-viewport visual fidelity against `design/mockups/064-waha-v2/index.html`, and update `specs/README.md` status.

- [X] T015 [P] Add public website `static/js/vitrine.js` (`<= 5 KB` gzipped) budget assertion to `tests/e2e/budget.spec.ts` and verify minified gzip size via `tools/deploy/build-static.sh` (FR-012, SC-004)
- [X] T016 Run targeted Rust and i18n test suites (`cargo test -p i18n`, `cargo test -p app --test vitrine --test http`, `cargo test -p app --features demo --test demo_absent`) and OpenTofu format check (`tofu fmt -check infra/`) per `specs/064-public-website/quickstart.md` (SC-001, SC-005)
- [X] T017 Start local `devserver` and verify `/`, `/fr` and `/en` in a live browser against `design/mockups/064-waha-v2/index.html` across `320px`, `390px`, `768px`, `1024px` and `1440px` in light and dark themes (keyboard focus, tabs, zoom modal, Today/Fees/Conversations single-row preview overlays, `0px` horizontal overflow, `0` CSP/console errors), then update `064` status in `specs/README.md` (FR-005, FR-007, FR-011, SC-002, SC-003)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup: T001)**: Starts immediately.
- **Phase 2 (Foundational: T002, T003)**: Can run in parallel with T001; blocks Phase 3+.
- **Phase 3 (US1: T004..T007)**: Depends on Phase 2; delivers the MVP public website routes, hero, SEO head and `contact@manbitna.com` IaC.
- **Phase 4 (US2: T008..T011)**: Depends on Phase 3 template/module shell; delivers all interactive workflow stages, `.preview-layout` overlays, single-phone switcher, paper onboarding, 8 palettes and zoom dialog.
- **Phase 5 (US3: T012..T014)**: Depends on Phase 3/4 template & script; delivers «لماذا منبتنا؟», 3-item FAQ, theme persistence and mobile menu.
- **Phase 6 (Polish: T015..T017)**: Depends on Phases 3..5; validates JS budget, targeted test suites and live multi-viewport fidelity.

### Parallel Opportunities

- `T001`, `T002`, `T003` and `T007` touch completely disjoint directories (`static/vitrine/`, `locales/`, `static/css/vitrine.css`, `infra/`) and can execute in parallel.
- Within test phases, `T015` (`tests/e2e/budget.spec.ts`) runs independently of `T016` (`cargo test`).

## Parallel Example: Foundational + Infrastructure

```bash
# Run in parallel across separate files:
Task T001: Stage approved images in static/vitrine/
Task T002: Add vitrine-* strings in locales/{ar,fr,en}.ftl
Task T003: Build CSP-clean stylesheet in static/css/vitrine.css
Task T007: Add contact@manbitna.com Cloudflare Email Routing rule in infra/
```

## Implementation Strategy

1. **MVP First (Phases 1..3)**: Stage assets, Fluent keys and CSS, then wire `/`, `/fr` and `/en` with host scoping, SEO metadata, hero showcase and `contact@manbitna.com` IaC.
2. **Incremental Workflow Completion (Phases 4..5)**: Complete all Waha 2 interactive previews, `.preview-layout` single-row filter bars, phone/palette switchers, commitments ledger, FAQ, theme persistence and mobile menu.
3. **Verification Gate (Phase 6)**: Prove `0` test failures, `<= 5 KB` compressed JS, `0` CSP violations, and pixel-faithful multi-viewport rendering at `320`, `390`, `768`, `1024` and `1440 px`.
