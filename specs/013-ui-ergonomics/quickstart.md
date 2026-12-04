# Quickstart: validating 013

## Prerequisites

Rust stable with `wasm32-unknown-unknown`, Node 22 (`npm ci`), a PostgreSQL 17 server (for example
`docker run -d --rm --name pg17 -p 5432:5432 -e POSTGRES_HOST_AUTH_METHOD=trust postgres:17`).

```bash
export DATABASE_URL_OWNER=postgres://postgres@localhost:5432/postgres
```

## Automated checks

```bash
cargo test --workspace --exclude access-tests
MANBITNA_REQUIRE_DB=1 cargo test -p access-tests
MANBITNA_REQUIRE_DB=1 MANBITNA_TEST_DEMO=1 cargo test -p access-tests
cargo test -p app --features demo --lib --test demo --test demo_mailbox
cargo run -q -p tokens -- verify && cargo run -q -p tokens -- budget
npx --yes stylelint@18.1.0 "static/css/**/*.css"
npx playwright test                                   # product suites
MANBITNA_E2E_DEMO=1 MANBITNA_PORT=8857 npx playwright test --project demo --project demo-phone
```

## Walk the demo against the mockups

```bash
MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1 cargo run -p devserver --features demo
```

Compare with `design/mockups/013-ui-ergonomics/` (serve `static/` at `/` and the mockups folder at
`/mockups/`):

1. **Teacher** (Amina), 1440×900 and 390×844: "جدولي" is a seven-day table with Friday shaded and the
   Saturday Arabic session; arrows change week; on the phone the switcher shows full day names and
   Saturday opens the Saturday session (US1).
2. **Guardian** of the enrolled child: the child's timetable shows the Saturday session (FR-009).
3. **Director**: office published timetable shows seven columns; "الجداول الأسبوعية" shows the card
   in force with its preview, a one-line empty draft state and folded history (US5).
4. **Director**: open a sent register and a not-started register from "اليوم"; names and states share
   rows; the banner names who sent it and when (US2).
5. **Director** at 1440×900: rail without scrollbar, person card visible; at 1440×640 the navigation
   scrolls and the person card stays (US6).
6. **Director**: group "الأولى أ" → "إضافة طالب" at the band's end edge opens the side panel; add a
   pupil; with JavaScript disabled the same link opens the same form (US3).
7. **Director**: "الأشخاص" is one table; filter "بلا بريد إلكتروني"; edit a person without account:
   set email and form of address, one save; edit a person with an account: the note says sign-in
   stays on the account's address (US4).
