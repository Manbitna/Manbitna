# Quickstart & validation: 001 School workspace, sign-in and role-based access

How to run feature 001 locally and prove it works. Data shapes are in
[data-model.md](data-model.md); interfaces are in [contracts/](contracts/).

## Prerequisites

- **Rust**: stable 1.97+ with the `wasm32-unknown-unknown` target, plus `worker-build`
  (`cargo install worker-build --version '^0.10' --locked`).
- **Wrangler**: the Cloudflare CLI, run via `npx wrangler`. Only Cloudflare's own tool;
  the web app has no JS build.
- **PostgreSQL 17** running locally, or a Neon branch.
- **Playwright**: for the web end-to-end tests.
- **Android**: JDK 17 and the Android SDK (Android Studio or command-line tools) for the app.
- **OpenTofu** ≥ 1.10, only to change or inspect infrastructure. Applies normally run in CI
  (research R15).
- **Fictional data only**: never point any of this at real school data.

## Setup

```bash
# 1. Database: create roles and schema, then load the two fictional fixture schools
export DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna
cargo run -p migrate -- up
cargo run -p seed -- fixtures     # مدرسة السدر (Algeria) and مدرسة النور (second school)

# 2. Secrets for local runs (never committed)
cp .dev.vars.example .dev.vars    # OTP_PEPPER, EMAIL_API_KEY=dev (dev mailer prints codes to the console)
```

## Infrastructure (staging and production)

```bash
# One-time bootstrap, from a laptop, after the accounts in infra/README.md exist
tofu -chdir=infra/bootstrap init && tofu -chdir=infra/bootstrap apply

# Normal flow: push to main → CI plans both environments and applies staging;
# production is applied by the manual "infra-production" workflow after reading its plan.
tofu -chdir=infra/envs/staging init && tofu -chdir=infra/envs/staging plan   # inspect locally
```

## Run

```bash
cargo run -p devserver                 # native router at http://localhost:8787 (fast loop, tests)
npx wrangler dev --config wrangler.dev.jsonc   # the real Worker build, local Hyperdrive → local Postgres
cargo test --workspace                 # unit tests + access matrix + tenant isolation
npx playwright test tests/e2e          # sign-in, homes, context switch, RTL screenshots
(cd android && ./gradlew test connectedCheck)
```

## Validation scenarios

| # | Scenario | Steps | Expected outcome | Spec |
|---|---|---|---|---|
| V1 | Runtime spike (T009) | Deploy the Worker with Hyperdrive to the staging environment created by OpenTofu; call a page that runs `begin_request` and one RLS-protected query | Correct rows for the fixture school and none from the other; Workers observability shows ≤ 5 ms CPU and ≤ 5 queries | research R1, R2 |
| V2 | Staff invitation | As the Sidr director, invite a teacher; open the link printed by the dev mailer on a phone viewport | Lands on the teacher home in Arabic RTL; header shows "مدرسة السدر · المعلّم" | US1, FR-006, FR-013 |
| V3 | Refused direct link | As that teacher, open `/s/sidr/director/admin/settings` | 403 Arabic page; no settings data in the HTML | US1-2, FR-012 |
| V4 | Expired or revoked invitation | Revoke an invitation, then open its link | 410 page "contact the school office" | US1-3, FR-007 |
| V5 | Email code sign-in | Request a code for a known and an unknown email; enter a wrong code 5 times | Identical response for both emails; after 5 wrong attempts the code is locked | FR-008, FR-009 |
| V6 | School settings differ | Compare the director home of Sidr and Nour | Sidr: palette سدر, Readex Pro, Western digits, Maghreb months (جانفي), Fri–Sat weekend. Nour: palette نور, Rubik, Arabic-Indic digits, Mashreq months. Each sees only its own palette, typeface and branding | US2, FR-003, SC-007 |
| V7 | Long school name | Set a 60-character Arabic school name with a logo | Header and invitation stay legible; no overlap with the logo | US2-2 |
| V8 | Teacher who is also a parent | Fixture person Amina is a Sidr teacher and a Sidr guardian; switch context | Teacher view: her groups only. Guardian view: her child only. Search results follow the active context | US4, FR-014 |
| V9 | Two schools, one person | Fixture person Yusuf is staff in both schools; switch school | No record, count or search result from the other school | US4-3, FR-001 |
| V10 | Revocation takes effect | With Amina signed in as teacher, end her teacher membership; reload | Teacher pages are refused on the next request; guardian context still works | US5, FR-018, SC-005 |
| V11 | Last manager guard | Try to end the only director's membership | Refused with an Arabic explanation; nothing changes | FR-019 |
| V12 | Sensitive grants | Grant `tuition` without `salary_visibility` to the administrator | Tuition area reachable; pay area refused; the director home hides salary amounts | US6, FR-017 |
| V13 | Audit trail | Review audit after V2–V12 | Every invitation, role end, grant and setting change listed with actor, time and reason | FR-020 |
| V14 | Support grant | As operator, open a Sidr record (refused); director grants 2 hours "help with import"; open again; wait for expiry | Refused, then allowed and audited per request, then refused after expiry | US7, FR-021, FR-022 |
| V15 | Tenant isolation suite | `cargo test -p access-tests` | Every cross-school case returns no rows or 403; the suite fails if any role reaches a forbidden resource | Constitution II, III |
| V16 | Speed budget | Playwright on a throttled "slow 4G" low-end Android profile | ≤ 30 KB compressed JS per page; usable within 2 s | Constitution v1.2.0 |
| V17 | Android sign-in | Install the debug APK; open an invitation link (App Link); switch context; kill and reopen the app | Opens in the app, RTL Arabic, correct home. Still signed in after reopening; home shows within 2 s | US1, US3, US4, R11 |
| V18 | Arabic review | Show every role home (web and Android) to an Arabic-speaking staff member of the pilot school | No direction, truncation or wording defects reported | SC-006 |
| V19 | Administration from Android | As the Sidr director in the Android app: invite a teacher; revoke and resend an invitation; end the only director's role; grant `tuition`; switch the palette and the typeface; change the logo via the photo picker; open the audit trail | Same outcomes as on the web (V2, V4, V11, V12, V6): the last-manager refusal shows the server's Arabic message; only catalog palettes and typefaces are offered. The palette, typeface, logo and settings appear on the web immediately. Every action is in the audit trail | FR-025, US1-5 |
| V20 | Infrastructure as code | Run `tofu plan` for both environments on `main`; then change an R2 bucket setting by hand in the Cloudflare console and run the weekly drift job | No changes planned after an apply; the state holds the imported `manbitna.com` zone and its registrar settings (auto-renew, transfer lock, privacy on). The drift job fails and names the changed resource. `wrangler.jsonc` in the deploy step is rendered from outputs, and no production config exists in the repository | Constitution v1.5.1 |

## Done when

All scenarios V1–V20 pass. The access-matrix and isolation suites are green in CI. The JS-budget
check passes. Constitution Check items are re-confirmed in `checklists/validation.md` (the project
pushes to `main` without pull requests).
