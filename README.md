![Manbitna · منبتنا](brand/export/social-preview.png)

# منبتنا · Manbitna

Manbitna is an Arabic-first school operations and communication platform for independent Islamic schools. The founding pilot is a full-time school in Algeria. Product domain: `manbitna.com`.

## Specifications (Spec Kit)

Work in this repository follows [GitHub Spec Kit](https://github.com/github/spec-kit). Start with
[AGENTS.md](AGENTS.md).

- [Feature specs and build order](specs/README.md): eight features from sign-in to school onboarding
- [Constitution](.specify/memory/constitution.md): the project-wide rules every feature follows
- [Technical direction](docs/Technical-Brainstorm.md): chosen stack, free-tier budget and main risks

## Try the demo

The demo school is a fictional Algerian school anyone can try: pick a role (the director, the
administrator, a teacher, a guardian, a student...) and work in it. Every visitor has their own
copy, which nobody else sees and which is erased after 7 days without use. Nothing is ever sent: the
messages the school would send (an invitation, for example) appear in the demo mailbox. It needs only
Docker with Compose v2, no Rust and no PostgreSQL:

```bash
docker compose up --build     # first time about 8 minutes, then about a minute
# open http://localhost:8787 and pick a role
docker compose down           # every start is fresh: the demo keeps nothing
```

- **Another port:** `MANBITNA_PORT=8788 docker compose up` (the same port is used inside and
  outside, so the links in the demo mailbox work). If `8787` is taken, Docker says so; use another.
- **Stop and start:** Ctrl+C stops it; `docker compose up` again gives a fresh school. Nothing is kept
  in a volume.
- **Offline:** once the images are built, fonts, htmx and icons are served from the repository, so the
  demo works with no network. Build the images once while online.
- **From source, without Docker:** `MANBITNA_DEMO=1 MANBITNA_FRESH_DATABASE=1
  DATABASE_URL_OWNER=postgres://postgres@localhost:5432/postgres cargo run -p devserver --features demo`.
- **Imports** in the demo accept only the sample rosters it offers; any other file is refused.

**Windows, with the app built on the host:** If Docker does not have enough memory to build the app,
install Rust and start Docker Desktop, then run this from the repository root in PowerShell:

```powershell
.\tools\demo\run-host.ps1
```

Only the disposable PostgreSQL database runs in Docker. Cargo builds and runs the demo app on
Windows; open http://localhost:8787 when it is ready. Ctrl+C stops the app and removes the demo
database. The database is bound to `127.0.0.1:55432`; use `-DatabasePort 55433` or `-Port 8788`
if a port is already in use. The first host build still needs resources and downloads Rust crates.

The details are in [specs/010-demo-school](specs/010-demo-school/spec.md).

## Run it locally

Rust (stable, with the `wasm32-unknown-unknown` target), Node 22 and a PostgreSQL 17 server are
needed. Everything uses fictional data; no secret is in the repository.

**1. Devserver (native, quickest).** `cargo run -p devserver` serves the app and `static/` on
`http://localhost:8787` (`MANBITNA_PORT` moves it). Without a database only `/design` works. With a
throwaway PostgreSQL server it makes a fresh, seeded database for each run and prints the invitation
links; emails and sign-in codes print to the console and are listed at `/dev/outbox`:

```bash
DATABASE_URL_OWNER=postgres://postgres@localhost:5432/postgres MANBITNA_FRESH_DATABASE=1 \
  cargo run -p devserver
```

Sign-in codes are limited per client address in memory (`MANBITNA_CODE_LIMIT`, default 10 a minute,
`0` for none).

**2. Migrations and seed, on a database you keep.** Create a database, run the migrations as its
owner, load the fixture schools (two schools, their people, the 002 families), then point the app
role at it:

```bash
export DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna
cargo run -p migrate -- up        # `migrate status` lists what is applied
cargo run -p seed -- fixtures --with-attendance   # fictional schools, staff, students, timetable and 004 attendance
DATABASE_URL_APP=postgres://manbitna_app@localhost/manbitna cargo run -p devserver
```

**3. As a Worker.** Copy `.dev.vars.example` to `.dev.vars`, then run
`npx wrangler dev --config wrangler.dev.jsonc`; it builds the Worker (`worker-build --dev`) and uses
Hyperdrive against the local database named in that file (`manbitna_dev`, role `manbitna_app`; create it with the two steps above) and the rate-limit binding `CODE_LIMITER`. The CI crates must
also compile for Workers: `cargo build -p app -p design -p db -p domain -p arabic -p i18n -p worker@0.1.0 --target wasm32-unknown-unknown`.

**Checks.** `MANBITNA_REQUIRE_DB=1 DATABASE_URL_OWNER=… cargo test --workspace`; `cargo clippy
--workspace --all-targets`; `cargo run -p tokens -- verify`;
`cargo run -p brand -- check`; `cargo run -p i18n-export -- --check`; `npx stylelint "static/css/**/*.css"`;
targeted 002 suites (`cargo test -p access-tests --test access -- students_`, `cargo test -p app --test 'students_*'`,
`cargo test -p arch-tests`, `npx playwright test tests/e2e/students tests/e2e/family`), targeted 004
suites (`cargo test -p access-tests --test access -- attendance_`,
`npx playwright test tests/e2e/attendance-*.spec.ts tests/e2e/budget.spec.ts --project desktop --project phone`,
and the offline Safari/iPhone project `npx playwright test tests/e2e/attendance-offline.spec.ts --project phone --project webkit`); and the full
end-to-end suite `npm ci && npx playwright install chromium && npx playwright test --trace off` (it
starts the devserver; with `DATABASE_URL_OWNER` set the signed-in suites run too, `MANBITNA_PORT`
picks the port). Sample rosters for import testing live under `tools/seed/fixtures/roster-sample*`
(fictional data only).

To check the compressed budget against the deployment assets, use:

```bash
web_build="$(mktemp -d)"
tools/deploy/build-static.sh "$web_build"
cargo run -p tokens -- budget --root "$web_build"
```

**Infrastructure** (Neon, Cloudflare, GitHub settings, deploys) is code in `infra/` and is applied
from CI; the flow and the runbooks are in [infra/README.md](infra/README.md). Never change a
provider's console by hand.

## Product brief (background)

- [Editable product specification](docs/Manbitna-Product-Spec.md)
- [Product specification for review (PDF)](docs/Manbitna-Product-Spec.pdf)
- [Arabic director’s brief (PDF)](docs/Manbitna-Director-Brief-AR.pdf)

## School-day walkthrough

Open [the standalone walkthrough](demo/Manbitna-Walkthrough.html) locally in a browser and select **جولة العرض**. It uses fictional records. Cover assignments, attendance, parent messages and tuition payments carry across screens in the same browser. Select **إعادة ضبط العرض** to start again.

The [editable screen source](demo/source/) includes the Arabic fonts and brand assets. For a local preview, run `python3 -m http.server 8000 --directory demo/source` from the repository root and open `http://localhost:8000`.

## Brand

The colour choice is open for review with the director.

- [Master icon and lockup sources](brand/source/): `mark.svg`, `lockup-ar.svg`, `lockup-lat.svg`. The wordmarks are live Readex Pro text marked `draft` until the typeface decision (FR-011).
- [Generated asset set](brand/export/): icons, lockups, favicons, app icons, store graphics and email headers. Regenerate with `cargo run -p brand -- export`; CI runs `cargo run -p brand -- check`.
- Previous identity, kept for reference: [palette comparison](brand/archive/Manbitna-Colour-Studies.png), [brand guide](brand/archive/Manbitna-Brand-Guide.pdf) and [preview](brand/archive/Brand-Preview.png), [downloadable kit](brand/archive/Manbitna-Brand-Kit.zip), [GitHub images](brand/archive/github/).
