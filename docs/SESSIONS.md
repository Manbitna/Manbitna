# Working in sessions

How to run a Claude Code session (or a person) on this repository so that parallel work stays safe.
`AGENTS.md` and the constitution still bind everything; this file adds the working rules.

## One job per session

A session gets one job: "plan feature 006", "build 004 user stories 1–2", "polish 002". It works
through Spec Kit (`/speckit-plan`, `/speckit-tasks`, `/speckit-analyze`, `/speckit-implement`).

- Planning sessions (documents only) can run in parallel.
- Build sessions run one at a time, or on clearly separate areas: they share translations, migrations,
  the navigation, CI and the demo template.
- Each build session is given a range of migration numbers so that parallel work never collides.
  Taken so far: up to `0056`; `0057`–`0059` and `migrations/demo/D004` belong to 012 (`D001`–`D003`
  are taken); `0060` and `migrations/demo/D005` belong to 008; `0061`–`0062` belong to 017 (no demo migration).
- Within a session: at most 2 sub-agents at a time, each in its own git worktree with its own target
  directory and `MANBITNA_PORT`. Use `CARGO_BUILD_JOBS=4`. Never run `cargo fmt --all`.

## A database for tests

Once per session:

```sh
mkdir -p /tmp/pg && chown postgres /tmp/pg
runuser -u postgres -- /usr/lib/postgresql/17/bin/initdb -D /tmp/pg/data -A trust -U postgres
runuser -u postgres -- /usr/lib/postgresql/17/bin/pg_ctl -D /tmp/pg/data -l /tmp/pg/log -o "-p 54329 -k /tmp" start
export DATABASE_URL_OWNER=postgres://postgres@localhost:54329/postgres MANBITNA_REQUIRE_DB=1
```

## Checks before pushing: only what the change can affect

CI runs everything on every push to `main`: all Rust tests, the access suites, the full browser suite,
the demo build and tests, and the Docker demo. Before pushing, run only the checks the change can affect,
then let CI do the full pass and fix forward at once if it goes red.

| What changed | Check before pushing |
|---|---|
| Specs and docs only | nothing |
| One Rust crate | `cargo test -p <crate>` and `cargo clippy -p <crate> --all-targets -- -D warnings`; also the crates that use it if its public code changed |
| SQL migrations | `cargo test -p access-tests` on a normal and on a demo database (`MANBITNA_TEST_DEMO=1`); `migrate up` twice on a fresh database |
| Pages, CSS, scripts | the Playwright folders of those pages; `cargo run -p tokens -- verify`, `-- budget`; `npx stylelint "static/css/**/*.css"` |
| Translations | `cargo test -p i18n`; `cargo run -p i18n-export -- --check` |
| Infrastructure (`infra/`) | nothing locally: CI formats, validates and plans; staging applies on push; production only after its plan is read |
| Shared wiring (router, startup, merge conflicts there) | `cargo check --workspace --all-targets` and with `--features demo`; the affected Playwright folders |
| The demo (`--features demo`) | `cargo test -p app --features demo --lib --test demo`; the demo Playwright projects |

Then `git pull --rebase origin main`, re-run what the rebase touched, and push to `main`.

## After merging

- Update `tools/progress/status.json` and run `python3 tools/progress/progress.py out.html`; publish it to
  the progress page (https://claude.ai/artifact/VyQXY64zSzFXKXdy7jjD91, read it first).
- Production deploys only from the `infra` workflow (environment `production`, apply on) after someone has
  read its plan. Staging applies and deploys by itself when `infra/` changes.

## The jobs, in order (as of 2026-12-01)

| Job | Notes |
|---|---|
| Plan 005 (inbox), 006 (tuition) | planning, in parallel |
| Plan 007 (teacher pay) | after 006's plan is merged |
| Build 004 user stories 1–2 (absence, cover) | foundation is on main; migrations from `0029` |
| Build 004 user story 3 (attendance on a phone), then 4–7 | one after another |
| Polish 002 and 003 | their last phase, except steps that wait on staging measurements or people |
| Plan 008 (second school, exit) | anytime |
| Demo environment on the web (010 T049) | `infra/envs/demo`, like staging |
