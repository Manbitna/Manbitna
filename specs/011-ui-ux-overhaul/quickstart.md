# Quickstart & Validation Guide: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Feature**: `011-ui-ux-overhaul` | **Date**: 2026-12-02

## Prerequisites

- Rust stable toolchain (`wasm32-unknown-unknown` installed)
- PostgreSQL 17 available via `DATABASE_URL_OWNER`
- Node 22 + Playwright (`chromium` / Chrome) and Stylelint

## 1. Build & Regenerate Design Tokens / CSS Bundle

After editing any file under `static/css/components/*.css`, regenerate `static/css/components.css` and verify all token, contrast, brand, i18n and stylelint checks:

```bash
cargo run -p tokens -- generate
cargo run -p tokens -- verify
cargo run -p tokens -- budget
cargo run -p i18n-export -- --check
npx stylelint "static/css/**/*.css"
```

Expected outcome:
- `components.css` is up to date (`tokens verify` passes).
- Product CSS gzip size is `<= 25.0 KB` and every page JS total is `<= 30.0 KB` (`tokens budget` passes).
- Stylelint reports 0 logical-property or colour-literal errors.

## 2. Static Hygiene Checks (SC-003, SC-008)

Verify zero legacy class names, zero undefined `--mb-*` variables, and zero `U+2014` em-dashes in UI templates/web view-models:

```bash
! rg -n 'btn-(ghost|secondary|primary|danger)|class="input"' crates/app/templates/
! rg -n '—' crates/app/templates/ crates/i18n/
```

## 3. Automated Rust & E2E Test Suites

Run workspace compilation (native + `wasm32-unknown-unknown`), app integration tests and Playwright suites:

```bash
cargo check --workspace --all-targets
cargo check --workspace --features app/demo
cargo build -p app -p design -p db -p domain -p arabic -p i18n -p worker@0.1.0 --target wasm32-unknown-unknown
DATABASE_URL_OWNER=postgres://postgres@127.0.0.1:5438/postgres?sslmode=disable cargo test -p app --features demo
```

## 4. Live Browser Verification Scenarios (SC-001 to SC-006)

Start the demo server:

```bash
MANBITNA_PORT=8799 MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1 \
  DATABASE_URL_OWNER="postgres://postgres@127.0.0.1:5438/postgres?sslmode=disable" \
  cargo run -p devserver --features demo
```

1. **V1 (Arabic-first & WebKit entry, US1)**: Request `GET /` with `Accept-Language: en-US,en;q=0.9` -> confirm `lang="ar"` and `dir="rtl"`, brand mark visible, all 7 persona chevrons aligned on one X coordinate and pointing left (`<`). Enter as Director in both WebKit/Browser Canvas and Chrome -> confirm 1-click entry to `/s/demo-.../director/` with zero redirect loops.
2. **V2 (Desktop shell & LTR names, US1)**: At `1280 x 900`, confirm `.school-header` sits in the `248 px` sidebar column above `.side-nav` and `.demo-strip` sits on a single compact row. Switch to French (`/?lang=fr` -> Director) -> confirm `Nabila Haddad` appears in `.school-header` and chevrons point right (`>`).
3. **V3 (Tabular directories & queues, US2)**: Visit `/students`, `/guardians`, `/office/staff`, `/office/groups`, `/office/groups/{id}`, `/office/today`, `/cover`, `/registers/outstanding`, `/admin/people` and `/admin/audit` at `1280 x 900` and `390 x 844` -> confirm `<table>` columns on desktop, single-list group roster, localized Arabic audit actions, and zero horizontal overflow on mobile.
4. **V4 (Attendance & Inbox convergence, US3)**: Visit `/inbox`, `/inbox/settings`, and `/teacher/sessions/{id}/register` at `1280 x 900` and `390 x 844` -> confirm `nav::tabs` on Inbox, styled fields on Inbox Settings, shape+word attendance segments, and `إرسال السجل` visible above `.bottom-bar` on mobile.
5. **V5 (Forms & Timetable overlap, US4 & US5)**: Visit `/students/new`, `/admin/settings` and `/office/timetables/{id}` -> confirm start-aligned checkboxes, collapsed Guardians 2 & 3, horizontal filter bars, and non-overlapping side-by-side concurrent classes (`08:00–09:00` `الأولى أ` and `الأولى ب`).
6. **V6 (Role homes, US6)**: Confirm Director Home shows non-zero missing registers matching `/registers/outstanding` and recent notices, Teacher Home links due registers directly to `/register`, and Student Home formats all dates consistently.
