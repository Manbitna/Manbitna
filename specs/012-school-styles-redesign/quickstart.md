# Quickstart: validating 012

## Prerequisites

Rust stable with `wasm32-unknown-unknown`, Node 22, PostgreSQL 17 (or Docker), Android SDK for
M2, fontTools (`pip install fonttools brotli`) only when regenerating fonts.

## M0 foundations

```bash
cargo run -p tokens -- check          # 8 palettes × styles × modes pass FR-010; font coverage
cargo run -p tokens -- build && cargo run -p tokens -- verify
cargo run -p tokens -- budget         # CSS ≤ 25 KB gzip, each woff2 ≤ 100 KB
bash tools/fonts/subset.sh            # Android TTFs ≤ 700 KB
cargo check --workspace --all-targets && cargo check --workspace --all-targets --features demo
cargo run -p devserver                # then open /design
```

Expected on `/design` (Waha): warm paper ground, header band in the palette main colour with the
lattice in its accent, Kufi headings, Plex UI text, a table, a form section, a register row with
four labelled states, light and dark. Switching palettes changes main and accent only.

## M1 web

```bash
MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1 DATABASE_URL_OWNER=postgres://postgres@localhost:5432/postgres \
  cargo run -p devserver --features demo
```

Walk the three reference screens against `design/mockups/012-redesign/direction-a.html`:

1. Director (1280×800): greeting, decision block with counts, today's marks, timeline, group tiles
   (US1 scenarios 1–4).
2. Teacher (390×844): register progress card, four labelled states per row, "the rest are
   present", sticky send; count taps (SC-002).
3. Guardian (390×844): child switcher, today's status above the fold, week strip, call and message
   actions (US3).

Then: every audited route as each persona, light and dark, desktop and phone (US4); `/design`
baselines updated; `npx playwright test tests/e2e/design tests/e2e/attendance-offline.spec.ts`;
`cargo test -p access-tests` normal and demo; `tests/access/tests/budget.rs` director home ≤ 5 round
trips.

## M2 Android

```bash
cd android && ./gradlew :app:testDemoDebugUnitTest :app:verifyPaparazziDebug :app:assembleDemo
```

Install the demo build; as teacher, open today's register from the home and mark it; as guardian,
switch children and read today's status. Compare with the web phone layout (US6).

## M3 Daftar

`tokens check` passes for `daftar`; switching a fixture school's style changes no route, link,
action or text on audited screens (SC-006).
