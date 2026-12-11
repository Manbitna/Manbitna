# Quickstart: Demo School (010)

Runnable checks that prove the demo works end to end. The contracts are in
[contracts/web-routes.md](contracts/web-routes.md) and [contracts/openapi.yaml](contracts/openapi.yaml),
and the rules in [data-model.md](data-model.md).

## Prerequisites

- **Local demo:** Docker with Compose v2. Nothing else.
- **Development checks:** the repository's usual toolchain (README "Run it locally") and a
  throwaway PostgreSQL 17 server (`DATABASE_URL_OWNER`).

## Run the local demo

```sh
docker compose up --build        # first time ≈ 8 minutes; later ≈ 1 minute
# open http://localhost:8787 and pick a role
docker compose down              # every start is fresh (no volume)
```

To run it from source without Docker:

```sh
DATABASE_URL_OWNER=postgres://postgres@localhost:5432/postgres MANBITNA_FRESH_DATABASE=1 \
MANBITNA_DEMO=1 cargo run -p devserver --features demo
```

`MANBITNA_DEMO=1` makes the fresh database a demo one: `migrate up --demo` and `seed demo-template`
instead of the test fixtures.

## Validation scenarios

| # | Scenario | Steps | Expected | Covers |
|---|---|---|---|---|
| V1 | Entrance | Open `/` in the demo | The description, the warning about real data, seven personas with a line each, and the ar/fr/en switch | FR-004 |
| V2 | First pick | Pick "the director" | The director's home of a new copy within 10 s, with the demo bar on the page | US1-1, FR-005, FR-006, SC-001 |
| V3 | Role change | As director, enrol a student; then "change role" → teacher | The teacher's home of the same copy, without a sign-in; the teacher sees only her groups | US1-2 |
| V4 | No extra rights | As the guardian, open a director's page address | 403, as in the product | US1-3, FR-005 |
| V5 | Not in the product | Build without `demo`; request `/demo/enter`, `/demo/mailbox`, `/demo/role` and `/demo/start-over` | 404 for each; `/` redirects to `/sign-in` | US1-4, FR-001, SC-008 |
| V6 | Two visitors | Two browsers each pick the director, each enrol «سارة» and withdraw a different student | Each sees only its own changes; the template is unchanged | US2-1, FR-008, SC-003 |
| V7 | Coming back | Close the browser, reopen the demo the next day (clock moved) | The entrance offers to continue; the copy opens as left | US2-2, FR-009 |
| V8 | Start over | "Start over", then confirm | A fresh copy as the same persona; the earlier changes are gone and the old copy no longer exists | US2-3, FR-009 |
| V9 | Expiry | Move a copy's last use 8 days back, run `demo.erase_expired` | 0 rows of that copy in any table, its accounts and visits gone | US2-4, FR-010, SC-006 |
| V10 | Mailbox | As director, invite a teacher at `someone@example.com` | The invitation is listed in the demo mailbox; nothing is sent; the invitation page says accepting is unavailable in the demo | US4, FR-012, SC-005 |
| V11 | Today is a teaching week | Create copies with the clock on a Sunday, a Friday and a date in August | Each copy's term contains the date; the teacher's home shows the current or next teaching day's sessions | US5, FR-011 |
| V12 | Budget | Create a copy on staging-sized hardware (the demo environment or a local Neon-like 0.25 CU) | One call under 2 s; Worker CPU under 5 ms; ≤ 4 subrequests | FR-018 |
| V13 | Limits | Make 11 copies from one address within an hour; fill the demo to `DEMO_MAX_COPIES` | The 11th is refused with the limit message; at capacity an idle copy is erased or "busy" is shown | FR-007 |
| V14 | Local demo | On a computer with Docker only, run `docker compose up --build`, then stop it, cut the network and start it again | Ready within 10 minutes the first time and 2 after; works offline | US3, FR-003, SC-004 |
| V15 | Template coverage | `cargo test -p access-tests --test access -- demo_template::` after `seed demo-template` | Every tenant table except the allow-list has template rows | FR-014 |
| V16 | Imports | In a copy, upload any spreadsheet to the import | Refused; the sample rosters are offered and import | FR-013 |
| V17 | Things to try | As each persona, follow every suggestion | Each opens a page that answers 200 | US6 |
