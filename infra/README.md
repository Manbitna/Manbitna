# Infrastructure

Everything Manbitna runs on is defined here as code with [OpenTofu](https://opentofu.org) and applied
from CI (constitution, "Infrastructure as code"; research R15). Nothing is created or changed by hand
in a provider's console. A manual fix is followed at once by the matching code change, or reverted.

This file lists what no provider can manage, each with a runbook, and explains the choices that are not
obvious from the code.

## Create a school

An active platform operator signs in on the platform host, opens `/ops/`, and chooses **Create a
school** (008 FR-001 to FR-006). Enter the school’s Arabic name, an available address identifier,
time zone and currency, then the first director’s Arabic name and email. Latin names are optional.
The app sets the currency precision and other school defaults.

Creating the school opens its console page. It stays in preparation until the director accepts
the invitation. The page shows whether the invitation is queued, sent, expired, accepted or revoked;
queued mail may wait for the next daily quota. If queueing fails, the school is still saved and the
page explains how to retry.

While the school is in preparation, **Send a new link** replaces the previous link. Enter a corrected
email address if needed, or leave the field blank to keep the current address. After acceptance,
the director can sign in to the school’s host and finish its settings.

For existing records, the director uses **Students → Import** (feature 002, FR-010), previews the
roster and resolves its validation errors before applying it. This setup flow does not import
financial balances; opening balances belong to feature 006 when it ships. Creating a school gives
the operator no access to its records. To help with an import, open an operator access to the school
from the same console (053): the school is told, sees every access and can end it.

## Layout

| Path | What it is |
|---|---|
| `bootstrap/` | Applied once from a laptop: the R2 bucket `manbitna-tofu-state` and the scoped CI API token. Local state, encrypted, committed. |
| `modules/neon/` | Neon project (EU), root branch named after the environment, database `manbitna`, roles `manbitna_owner` and `manbitna_app`. |
| `modules/cloudflare/` | Zone and registrar settings and DNS (production only), R2 buckets, the email, timetable and events queues (each with a dead-letter queue), Hyperdrive (query caching off), the generated Worker secrets `OTP_PEPPER` and `CHECK_IN_SECRET` (student attendance cards, feature 020), and the deploy outputs. |
| `modules/sentry/` | Sentry team `manbitna`, the app projects `manbitna-android` and `manbitna-ios`, one client key each, the DSN outputs and, optionally, the CI upload token (feature 032). Production only. |
| `modules/github/` | Repository settings (production only), the GitHub Actions environment, its variables and secrets. |
| `envs/staging/`, `envs/demo/`, `envs/production/` | One root per environment, each with its own state key, encryption and the same modules (`envs/demo/` omits the email queue and email secret, 010 R11). |
| `.opentofu-version` | The OpenTofu version CI installs. |

Related files outside `infra/`: `tools/deploy/render-wrangler.sh`, `.github/workflows/infra.yml`,
`infra-drift.yml`, `deploy.yml`, `wrangler.dev.jsonc`.

## How a change flows

1. Every push to `main` whose `ci` run passed (`ci.yml` calls `infra.yml`), including code-only changes: `fmt -check` and `validate` (no secrets), then `plan` for all
   environments (`staging`, `demo`, `production`), then `apply` and deploy for **staging** and **demo**.
   No manual trigger is needed once `INFRA_READY=true`; production is only planned, not released.
2. Production: Actions, "infra", "Run workflow", environment `production`, `apply` off. Read the plan in
   the job summary. Run it again with `apply` on. It applies exactly the plan you read (saved, encrypted
   plan file) and then deploys.
3. Weekly (`infra-drift.yml`): `plan -detailed-exitcode` on both environments. Exit code 2 fails the job:
   someone changed something in a console, or code was never applied. Fix the code or revert the change.
4. Each environment has one `concurrency` group (`infra-staging`, `infra-production`) shared by plan,
   apply and drift jobs, so runs never overlap.

Local inspection (read-only plan) needs the same variables as CI:

```bash
export CLOUDFLARE_API_TOKEN=... NEON_API_KEY=... GITHUB_TOKEN=...
export AWS_ACCESS_KEY_ID=... AWS_SECRET_ACCESS_KEY=... AWS_REGION=auto
export AWS_ENDPOINT_URL_S3="https://<account id>.r2.cloudflarestorage.com"
export TF_ENCRYPTION='key_provider "pbkdf2" "main" { passphrase = "<TOFU_STATE_PASSPHRASE>" }'
export TF_VAR_cloudflare_account_id=... TF_VAR_github_owner=... TF_VAR_github_repository=... TF_VAR_email_api_key=...
tofu -chdir=infra/envs/staging init && tofu -chdir=infra/envs/staging plan
```

## Choices worth knowing

### Neon: one project per environment, and the provider

- **One project per environment**, not one project with two branches. Each OpenTofu state must own what it
  manages, and a project can belong to only one state. The project's root branch is named after the
  environment (`staging`, `main`), which keeps "one branch per environment".
- **Provider `kislerdm/neon` 0.18.0, exact pin.** The official `neondatabase/neon` (0.19.0-beta.4) is the
  continuation of this provider, but it removed the role password and connection URI from state: they are
  only available through ephemeral resources, and OpenTofu lets an ephemeral value flow only into
  write-only arguments. `cloudflare_hyperdrive_config` has no write-only password argument, so the app
  role's password could not reach Hyperdrive. With 0.18.0 the password sits in the state, which is why the
  state is encrypted client-side. Move to the official provider (its migration guide upgrades the state in
  place) once Hyperdrive accepts a write-only password.
- **The app role is created by SQL, never through the Neon API.** A role the Neon API creates is a
  member of `neon_superuser` and holds `BYPASSRLS`, `CREATEROLE`, `CREATEDB` and `REPLICATION` (checked on
  staging with the `infra-diagnose` workflow, 2026-12-01), and only Neon's internal admin can take them
  away: row-level security would not apply to the Worker. So `modules/neon` creates `manbitna_app` with the
  `cyrilgdn/postgresql` provider, connected as the owner: the role has none of those powers and the owner
  holds the ADMIN option on it. Migration 0001 fails if the role could still bypass RLS, and the deploy job
  checks it again after every migration. The owner role itself comes from the Neon API (it is the admin).
- **First apply of a new environment.** The PostgreSQL provider is configured from the new project's
  outputs. If a first `plan` fails because the project does not exist yet, apply with
  `-target=module.neon.neon_project.this` once, then run the full apply.

### Cloudflare: the zone, the registrar, and what staging shares

- The zone `manbitna.com` and the registrar settings exist once, so **production owns them** (`manage_zone`).
  The zone is imported on the first production apply, using `CLOUDFLARE_ZONE_ID`. Staging only uses a
  hostname (`staging.manbitna.com`) inside that zone.
- **Provider `cloudflare/cloudflare` `~> 5.27.0`.** `cloudflare_registrar_domain` was removed in 5.28.0,
  with no replacement, so the pin stays on 5.27.x until the registrar settings have another home.
- **Registrar settings: off for now.** The first bootstrap (2026-12-01) showed that no account-token
  permission group is named "Registrar Domains Write", so the CI token has no registrar permission and
  `manage_registrar` is `false` in production. Cloudflare Registrar's defaults are the wanted values
  (auto-renew on, transfer lock on, privacy on); check them once in the dashboard (Domain Registration,
  Manage Domains). The bootstrap's summary lists the permission names that might fit
  (`registrar_permission_candidates`); once one is chosen, add it to `account_permissions`, re-run
  `infra-bootstrap` (the token is updated in place) and set `manage_registrar = true`.
- **Registrar settings, when managed.** The resource does not support import. Its first apply updates the existing
  registration to auto-renew on, transfer lock on, privacy on. Read the production plan first: it must show
  one `cloudflare_registrar_domain` being created with those three values and nothing else about the
  domain. If it looks wrong, set `manage_registrar = false` in `envs/production`, apply the rest, and set the
  three options once in the dashboard (then say so in the commit: this is the one allowed manual setting).

- **Queues.** The email, timetable and events queues, and each one's dead-letter queue, are managed by OpenTofu
  (`modules/cloudflare`) and never created by hand; `tools/deploy/render-wrangler.sh` renders them into the
  Worker's bindings, and the deploy job stops when the rendered `wrangler.jsonc` lacks `EVENTS_QUEUE`
  (feature 004). The events queue has a producer binding only until feature 005 adds its consumer, and no
  cron trigger is added for it: its sweep is a row of the Worker's dispatch table.
- **Demo environment (`envs/demo/`).** Runs the Worker `manbitna-demo` on `demo.manbitna.com` with its
  own Neon project, Hyperdrive, R2 buckets, `TIMETABLE_QUEUE` and `EVENTS_QUEUE` (consumer enabled for
  demo inbox delivery), and **no** `EMAIL_QUEUE` or `EMAIL_API_KEY` (`enable_email_queue = false`,
  feature 010 FR-012 / research R11). Deployed by the dedicated `demo` job in `.github/workflows/deploy.yml`
  (gated on `INFRA_READY`), which builds with `--features demo`, runs `migrate up --demo` and seeds
  `seed demo-template`.

### Worker domain ordering

A Workers custom domain can only be attached to a script that exists, and the script is deployed by
`wrangler`, not by OpenTofu. So that the first `apply` does not fail, **OpenTofu does not own the custom
domain**. It exposes the hostname as the `worker_hostname` deploy output, and
`tools/deploy/render-wrangler.sh` renders it into `wrangler.jsonc` as a route with `custom_domain: true`.
`wrangler deploy` then creates the domain and its DNS record after uploading the script, on every deploy,
so it is still declared by code and never set by hand. Because the record is made by the custom domain,
`dns_records` must not contain the Worker hostname. The drift job does not see this domain; the deploy job
re-applies it.

### Worker traces

Worker traces, logs and invocation logs are enabled for staging, production and demo (001 FR-026).
The shared Cloudflare module's `observability` default flows through its deploy output into the
rendered `wrangler.jsonc`. Cloudflare supplies automatic instrumentation with default 100% trace
sampling and seven-day retention; no SDK or external exporter is wired.

Apply the infrastructure change through CI, then deploy each environment. A code-only deploy reads
the saved state outputs and will keep traces disabled until that environment's infra apply updates
them. Staging and demo apply and deploy automatically after the change reaches `main`; production
uses the plan-review and manual apply flow above. No dashboard change or paid upgrade is needed.
The free observability allowance is shared across logs and traces: 0.5 GB/day, after which ingestion
stops until 00:00 UTC ([Cloudflare pricing](https://developers.cloudflare.com/observability/pricing/)).

Production also exports logs and traces to Grafana Cloud (032 FR-041, `envs/production/grafana.tf`). The
export is unfiltered: refused-request entries with children's and guardians' details and invitation URLs
are included. To turn it on: give the `CLOUDFLARE_API_TOKEN` secret "Workers Observability Write", set the
GitHub secrets `GRAFANA_OTLP_ENDPOINT` (the OTLP URL ending in `/otlp`) and `GRAFANA_OTLP_AUTHORIZATION`
(`Basic ...`, both from Grafana's OpenTelemetry connection page), apply production, then deploy. To turn it
off: delete the secrets, apply, deploy, then delete the two destinations with the Observability API.

Every Worker log line is one JSON object with fixed keys, listed in
[`specs/032-observability/contracts/log-fields.md`](../specs/032-observability/contracts/log-fields.md).
Workers Logs indexes each key, so filter on a field, not on text.

- One request: filter `req` equal to the response's `X-Request-ID` (also shown on timeout error pages). It returns
  the `request` summary line and any `error`, `db_wait`, `job` or `send` line of that request.
- From an app report: the apps send their own `X-Client-Request-ID`; filter `creq` equal to it, then read `req`
  from the line to follow the request.
- A refusal: the `request` line carries `outcome`, `code`, and for a policy refusal `check` and `deny`.
- A Cloudflare ray ID (from the dashboard, or from a user): `CLOUDFLARE_ACCOUNT_ID=<account> tools/obs/request.sh <ray-id>`
  with `cf` signed in. It finds the request ID, then prints the summary, `db_wait` and `error` lines of that
  request. `tools/obs/request.sh <request-id> [hours]` does the same from an `X-Request-ID`.
- A database failure: the `db_wait` line gives the operation outstanding at the deadline (or the one whose
  connection failed) and its wall time, with a fingerprint of the statement template (hexadecimal FNV-1a, up to
  the 16 KiB protocol capture limit). Compare it against a candidate query from the deployed revision. The line
  holds no SQL text, bind values or results. `operation=none` means the timer fired with no database operation
  outstanding. The same line and the request summary also carry the database's own answer (032 FR-025):

  | `fault` | `sqlstate` | Meaning |
  |---|---|---|
  | `server_error` | the code | Postgres answered with an error. `08xxx` connection exception, `57P01` the server is shutting down, `58xxx` system error, anything else is a statement failing; look the code up in the [PostgreSQL error codes](https://www.postgresql.org/docs/current/errcodes-appendix.html). |
  | `peer_closed` | none | The database side closed the connection while an operation was outstanding (Hyperdrive or Neon dropped it). |
  | `socket_read`, `socket_write` | none | The connection broke while reading or writing. |
  | `connection_lost` | none | The connection task ended with an error. |
  | `connect` | none | The connection could not be opened. |

  Only the code is logged, never the message, which can quote a value. A request that ended at its deadline has
  `outcome=timed_out` and no `fault` unless the connection had already broken.
- Queue and scheduled jobs log `ev=job` with `job`, `attempt` and `outcome`.

#### Monitor failed web requests (032 FR-034 to FR-036)

In **Workers & Pages → manbitna-production → Observability**, set the time range and run
this filter in Query Builder. The production Worker handles both web pages and API calls.

```text
ev = "request" AND status >= 400
```

Use the events view to see individual failures. Use a Count visualization grouped by
`status`, `route` and `code` to see which failures recur. Add `AND status >= 500` for server
errors, or filter by `code`, `check` and `deny` to investigate refusals. To investigate a
specific report, ask for the request reference or the approximate time with time zone and
the action the person took. For an in-page request, its browser Network entry has the
`X-Request-ID` response header. Copy only the reference from that entry.

The CLI lists retained failures as JSON lines, including failed fetch invocations with no
application summary. Use an account with Workers Logs read access and `cf auth login`.

```bash
export CLOUDFLARE_ACCOUNT_ID=<account-id>
tools/obs/failures.sh production 24
tools/obs/failures.sh staging 1 | jq -c 'select(.status == 503)'
tools/obs/request.sh <request-id-or-cf-ray>
```

HTTP rows include the UTC time, status, route template, request ID, revision and any available
problem or policy reason. Runtime rows show the Worker outcome and correlation IDs when
available. Use `ray_id` with `request.sh`, or filter by `$metadata.requestId` in the dashboard
using `invocation_id`. To view the runtime failures in Query Builder, use
`$metadata.type = "cf-worker-event" AND $workers.eventType = "fetch" AND $workers.outcome != "ok"`.
A runtime row can refer to the same invocation as an HTTP row. Count the HTTP query alone
when calculating HTTP failure totals.

This view can query up to seven days of retained logs. New entries typically take 15–60
seconds to arrive. Requests rejected before the Worker runs, assets served directly without
a Worker invocation, and browser-only JavaScript errors are outside this view.
[Cloudflare Query Builder](https://developers.cloudflare.com/workers/observability/query-builder/)

**Email alerts.** Cloudflare documents configuring SQL-based Monitors in the dashboard.
Under **Observability → Alerts → Monitors**, create a Threshold monitor if the account
exposes the Workers Logs dataset and the necessary fields in its query builder:

1. Select the Workers Logs dataset and Count. Scope to `manbitna-staging` and count fetch
   invocation records whose HTTP response status is 400 or above or whose runtime outcome
   indicates a failure. Use the dataset's field labels and the query preview to verify the
   filters before saving. Keep the query aggregate-only.
2. Set the threshold to above zero per evaluation window and select the owner's email.
   Confirm the count rises after a staging request to a missing page. Verify delivery before
   enabling the equivalent monitor for `manbitna-production`.
3. Use the time window in the email to open the failure list. If the dataset or fields
   are unavailable on the account, use the Query Builder or CLI list.

[Cloudflare Monitors](https://developers.cloudflare.com/notifications/monitors/)

Levels are `error`, `warn`, `info` and `debug`. `info` is the default and the only level the pilot needs. To turn
`debug` on for one environment, set `log_level = "debug"` on the Cloudflare module call in
`infra/envs/<env>/`, apply through CI and deploy (the value flows through the deploy output into
`wrangler.jsonc` as `LOG_LEVEL`, the same path as the observability flag above). Set it back to `info` after
the investigation; no code change is involved. Lines never hold names, addresses, SQL or request bodies.

### Push notification monitoring (Grafana Cloud LogQL and alerts)

Push delivery logs follow `specs/032-observability/contracts/log-fields.md` (FR-045, FR-046):
`ev=send` carries `channel`, `category`, `event`, `role`, `dispatch_id`, `outcome`, `class`, `provider_ms` and `lag_ms`;
`ev=push_skip` carries `reason`; and `ev=push_open` carries `resolve_outcome`, `first_open` and `time_to_open_ms`.
Count-only aggregates and live device reachability are available both in-app at `/ops/push` and in Grafana Cloud
on the managed dashboard `infra/modules/grafana/dashboards/06-push-notifications.json` (`manbitna-push`), backed by
the hourly gauges in `app.business_metrics_hourly()` (`push_opened_24h`, `push_expired_24h`, `push_stuck`,
`push_reachable_members`, `push_active_members`) and the `manbitna-push-alerts` rule group in `infra/modules/grafana/main.tf`.

```logql
# Sends by exact event and channel (last 1h)
sum by (event, channel) (count_over_time({service_name=~"manbitna-production|manbitna"} | json | ev="send" | channel=~"fcm|apns|web_push" | outcome="sent" [1h]))

# Delivery lag p95 in ms (time from due_at to claim)
quantile_over_time(0.95, {service_name=~"manbitna-production|manbitna"} | json | ev="send" | channel=~"fcm|apns|web_push" | unwrap lag_ms [15m]) by (category)

# Click-through opens by event (first open only)
sum by (event, channel) (count_over_time({service_name=~"manbitna-production|manbitna"} | json | ev="push_open" | resolve_outcome="ok" | first_open="true" [24h]))

# Broken deeplinks after deploy
sum(count_over_time({service_name=~"manbitna-production|manbitna"} | json | ev="push_open" | resolve_outcome!="ok" [15m]))
```

Managed Grafana Cloud alert rules (`grafana_rule_group.push_monitoring`):
1. Provider auth/cert failure: `ev="send" | class="provider_refused"` > 5 in 5m (`critical`).
2. Urgent presence lag: `ev="send" | category="urgent_presence_requests" | unwrap lag_ms` max > 120000 ms in 5m (`critical`).
3. Broken deeplinks: `ev="push_open" | resolve_outcome!="ok"` > 3 in 15m (`warning`).
4. Stuck push dispatches: `sum(manbitna_push_stuck) > 0` for 15m (`critical`).
5. Token rot spike: `ev="send" | class="destination_expired"` > 20 in 1h (`warning`).

At `debug`, each request also logs `ev=step` lines before its summary, with the same `req`: one `step=access` per
distinct policy check (`check`, `decision`, `deny`, `n`) and one `step=write` per verb and table the request changed
(`op`, `table`, `stmts`, `rows`). They show what the request did without any of the data it touched. Read them with
`tools/obs/request.sh <ray-id>`. The free allowance is 0.5 GB of logs a day: watch the day's volume after turning
`debug` on, and set `info` again if it climbs.

### Production school hosts (014 FR-001, FR-005)

`enable_school_hosts = true` in the production root provisions a proxied wildcard `A` record,
`*.manbitna.com`, pointing to the documentation-only address `192.0.2.1` (no origin server).
Wrangler attaches `*.manbitna.com/*` as a **zone route** with `zone_id`, never a wildcard custom domain.
It preserves the school hostname rather than redirecting to the apex.

Production OpenTofu owns exact **no-script** zone routes for `demo`, `staging`, `send`, `rsend` and
`www`, each ending in `/*`. These take precedence over the wildcard, preserving independent Custom
Domains and DNS origins for all paths, queries and both HTTP schemes. Exact DNS records alone would
not protect Custom Domains from a wildcard route
([Cloudflare route precedence](https://developers.cloudflare.com/workers/configuration/routing/routes/#matching-behavior)).
The wildcard DNS record depends on these exclusions; the deploy output references that record.
Wrangler uploads the script before attaching its route, and does not own the DNS or exclusions.

The apex retains its exact custom domain. Staging and demo retain only their respective exact custom
domains and receive no wildcard. All environments keep their existing `ENVIRONMENT` and `APP_ORIGIN`
values; production still uses `production` and `https://manbitna.com`. Only a validated production
wildcard causes the renderer to emit `SCHOOL_HOSTS_ENABLED="true"`. Disabled or older outputs omit it,
so the Worker rejects school hosts and generates apex links until routing is ready.

**Rollout:** the existing manual production CI apply is the human gate. The product deploy runs
`migrate up` and the app-role safety check before `wrangler deploy` can enable wildcard traffic,
including when a Worker exists but the migrator manifest is missing (then it fails). A conflicting
slug fails migration, never gets renamed. Demo migration ordering is unchanged. Check school/apex,
demo/staging and reserved-host behavior during the separately approved live rollout.

**Rollback:** set `enable_school_hosts = false` in code and use production CI. The apply removes
wildcard DNS; the following deploy removes its route and omits the flag. No-script exclusions remain,
protecting independent hosts even if deployment fails or DNS is cached. Existing apex and mail records
stay intact.

**Free TLS:** this full-setup zone's [Universal SSL](https://developers.cloudflare.com/ssl/edge-certificates/universal-ssl/limitations/#hostname-coverage)
covers the apex and proxied first-level school hosts without a paid wildcard feature. DNS/routes may
match deeper names, but free TLS does not cover them; the application must reject them.

**Offline checks** (one fictional routing/flag/pipeline fixture check, also run by both deploy jobs):

```bash
python3 tools/deploy/test-render-wrangler.py
bash -n tools/deploy/render-wrangler.sh
shellcheck tools/deploy/render-wrangler.sh
actionlint .github/workflows/deploy.yml
tofu fmt -check -recursive infra
```

These checks do not inspect deployed infrastructure, TLS issuance or DNS propagation.

### Secrets and state

- State is on the R2 bucket `manbitna-tofu-state` (key per environment), encrypted client-side. State and
  plan encryption use the `aes_gcm` method with a `pbkdf2` key from the passphrase `TOFU_STATE_PASSPHRASE`,
  and both are `enforced = true`. OpenTofu cannot read variables in `backend` or `encryption` blocks, so the
  key provider comes from the `TF_ENCRYPTION` environment variable and the R2 endpoint from
  `AWS_ENDPOINT_URL_S3`. CI sets both. `validate` uses a dummy passphrase.
- **Use a generated passphrase without quotes** (`openssl rand -hex 32`). Losing it loses the state: keep a
  copy in the founder's password manager.
- **Locking.** `use_lockfile` stays commented out in `envs/*/versions.tf`: whether R2 enforces the S3
  conditional writes it needs is unverified. Run `bootstrap/check-conditional-writes.sh` after the
  bootstrap (T002), record the result in `specs/001-school-workspace-access/research.md` R15, and enable
  it only if it prints PASS. Until then the `concurrency` groups serialise runs, which is enough for one
  operator. Never run `apply` from a laptop against staging or production while a CI run is in progress.
- Sensitive outputs (`worker_secrets`, `owner_database_url`, the Neon URLs) are marked `sensitive = true`.
  The deploy job masks them in logs.
- **Lock files.** `.terraform.lock.hcl` is committed per directory. It is generated with
  `tofu init` followed by `tofu providers lock -platform=linux_amd64 -platform=darwin_arm64
  -platform=darwin_amd64` in `bootstrap` and both `envs`. `plan` and `apply` jobs fail without it.

## Things no provider can manage (runbooks)

Do these once, in order. Anything the first four steps create is then recorded in the GitHub secrets below.

### 1. Create the accounts

1. **Cloudflare**: sign up at cloudflare.com with the founder's email and 2FA. The domain `manbitna.com` is
   registered with Cloudflare Registrar from the dashboard (Domain Registration, Register Domains); this
   creates the zone. Note the **account id** (dashboard, right column of the account home) and the **zone
   id** (Overview page of the domain). Enable R2 (it needs a payment method on file even on the free tier;
   it stays inside the free allowance) and Queues, Workers and Hyperdrive on the free plan.
2. **Neon**: sign up at neon.com (free plan). Region choice happens in code (`aws-eu-central-1`). Create an
   API key under Account settings, API keys (an organisation key if you use an organisation).
3. **GitHub**: the repository exists. Create a **fine-grained personal access token** (Settings, Developer
   settings) for this repository only, permissions: Administration (read and write), Environments (read and
   write), Secrets (read and write), Variables (read and write), Metadata (read). That is the token OpenTofu's
   GitHub provider uses.
4. **Resend**: sign up at resend.com (free plan: 100 emails a day, research R5). Do not add the domain yet
   (step 4).
5. **Google Play Console**: see "Google Play Console listing" below. It is not needed before the Android app.
6. **Apple Developer Program**: see "Apple developer account" below. It is not needed before the iPhone
   app is tested on a real device (feature 017).

### 2. Bootstrap tokens and the bootstrap apply (once)

**From the Actions tab (no tool needed).** Set the secrets `CLOUDFLARE_BOOTSTRAP_TOKEN` (the temporary
token of step 1 below), `TOFU_STATE_PASSPHRASE` and `TOFU_GITHUB_TOKEN`, and the variable
`CLOUDFLARE_ACCOUNT_ID`. Then run the `infra-bootstrap` workflow, typing `bootstrap` when asked. It does
steps 3 to 6 and 8 below: it stores the CI token and the R2 keys as repository secrets and commits the
encrypted state and the lock files to main. Then delete the temporary token and its secret (step 7).

**From a laptop** (the same steps by hand):

1. In Cloudflare, create a **temporary account API token** (Manage Account, Account API Tokens) with
   `Account API Tokens Write`, `Workers R2 Storage Write` and `Account Settings Read` on the account. It
   exists only to run the bootstrap; delete it afterwards.
2. Pick the state passphrase: `openssl rand -hex 32`. Save it in the password manager.
3. Apply:

   ```bash
   cd infra/bootstrap
   export CLOUDFLARE_API_TOKEN=<temporary token>
   export TF_ENCRYPTION='key_provider "pbkdf2" "main" { passphrase = "<passphrase>" }'
   export TF_VAR_cloudflare_account_id=<account id>
   tofu init && tofu apply
   ```

4. Read the outputs: `tofu output -raw ci_api_token`, `tofu output -raw r2_access_key_id`,
   `tofu output -raw r2_secret_access_key`.
5. Commit the encrypted `terraform.tfstate` and `.terraform.lock.hcl` of `infra/bootstrap`. The state holds
   no database secret and is encrypted. The CI token value is in it, encrypted.
6. Run `bootstrap/check-conditional-writes.sh` (needs the AWS CLI) and record the outcome in research R15.
7. Delete the temporary Cloudflare token.
8. Generate the lock files for `envs/staging` and `envs/production` (see "Lock files") and commit them.

The CI token's permission names (account: Workers Scripts Write, Workers R2 Storage Write, Queues Write,
Hyperdrive Write, Account Settings Read; zone: Zone Read, Zone Write, Zone Settings
Write, DNS Write, Workers Routes Write) are looked up by name at plan time. If Cloudflare renamed one, the
bootstrap plan fails naming it: adjust `account_permissions` or `zone_permissions` in `bootstrap/main.tf`.

### 3. GitHub secrets and variables for CI

Repository secrets (Settings, Secrets and variables, Actions). GitHub does not allow names starting with
`GITHUB_`, hence `TOFU_GITHUB_TOKEN`.

| Secret | Value |
|---|---|
| `CLOUDFLARE_API_TOKEN` | `ci_api_token` bootstrap output |
| `R2_ACCESS_KEY_ID` | `r2_access_key_id` bootstrap output |
| `R2_SECRET_ACCESS_KEY` | `r2_secret_access_key` bootstrap output |
| `NEON_API_KEY` | the Neon API key |
| `TOFU_GITHUB_TOKEN` | the fine-grained token from step 1.3 |
| `TOFU_STATE_PASSPHRASE` | the state passphrase |
| `EMAIL_API_KEY` | the Resend API key (step 4). Until then use a placeholder such as `unset`. |
| `TOFU_SENTRY_TOKEN` | the Sentry token of the provider (step 6). The `infra` and `infra-drift` workflows pass it as `TF_VAR_sentry_token`. |

Repository variables (not secret): `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_ZONE_ID` (used by production), and
`INFRA_READY=true` last. Until `INFRA_READY` is set, the `plan`, `apply` and weekly drift jobs are skipped, so
CI stays green while the accounts do not exist; `fmt` and `validate` always run.
The `github` module later creates the `staging` and `production` environments with their own copies of
the account id and the Worker settings.

After this, push to `main`: staging is created. Then run the `infra` workflow for production (plan, read,
apply).

### 4. Resend: domain verification and API key

No provider exists for Resend; its DNS records are declared in OpenTofu.

**Done (2026-12-01).** The domain `manbitna.com` was added in Resend (EU) and its records were written by
Resend's "Auto configure" into the zone: DKIM (`resend._domainkey`, TXT), the sending records (`send` and
`rsend`, CNAMEs) and a DMARC policy (`_dmarc`, `p=reject`, already present). Receiving is off (001 R5). The
records are declared in `infra/envs/production/email.auto.tfvars` and adopted by the `import` blocks in
`infra/envs/production/main.tf`, with ids listed by the `infra-diagnose` workflow. The first production
apply imports them; nothing is created twice.

**Changing them later.** Edit `email.auto.tfvars`, never the dashboard or Resend's "Auto configure". If
Resend asks for new records, add them there and apply production.

**API key.** In Resend, API Keys, create a key with "Sending access" restricted to `manbitna.com`. Store it
as the repository secret `EMAIL_API_KEY` (until then it is `unset` and no email leaves). Then run the `infra`
workflow for staging and for production, so each Worker receives it.

**Inbound forwarding (`privacy@` and `contact@`, features 035 and 064).** Cloudflare Email Routing forwards
`privacy@manbitna.com` and `contact@manbitna.com` in production (`infra/modules/cloudflare/email_routing.tf`).
Set the repository secret `PRIVACY_FORWARD_TO` to the founder's mailbox and click Cloudflare's one-time
verification link when it arrives. By default `contact@manbitna.com` forwards to that same address; set the
optional repository secret `CONTACT_FORWARD_TO` to route onboarding enquiries to a separate mailbox.

### 5. Google Play Console listing

Not manageable by a provider (store metadata can later move to code with fastlane `supply`).

1. Create a Google Play developer account (play.google.com/console, one-time fee) with the founder's
   Google account. Complete identity verification.
2. Create the app: name, default language Arabic, free, app or game. Package name `com.manbitna.app`.
3. Complete the App content forms (privacy policy URL, data safety, target audience, content rating).
   Data safety: crash logs, email address and user IDs are collected, linked to the person, for app
   functionality, and processed by a service provider (032 FR-042). Give the App Store's privacy
   labels the same three answers.
4. Create an internal testing track and add testers by email. Upload the first signed bundle (feature
   work, not infrastructure). Enrol in Play App Signing.
5. Record the listing state in `specs/001-school-workspace-access/` notes when the Android task begins.

#### Release bundle and listing (feature 034)

**Upload key (once). It lives only in GitHub secrets.** Only the release job signs; no machine keeps the key.
GitHub secrets are write-only, so there is no other copy: if the secrets are lost, ask Google for an upload key
reset (see Play App Signing below). The founder runs, from the repository folder, in a temporary folder:

```bash
d=$(mktemp -d) && cd "$d"
keytool -genkeypair -keystore upload.jks -storetype PKCS12 -alias upload -keyalg RSA -keysize 4096 -validity 10000
base64 -i upload.jks | gh secret set ANDROID_UPLOAD_KEYSTORE_B64 --env production --repo <owner>/<repo>
gh secret set ANDROID_UPLOAD_STORE_PASSWORD --env production --repo <owner>/<repo>   # paste the password
gh secret set ANDROID_UPLOAD_KEY_PASSWORD --env production --repo <owner>/<repo>     # same password (PKCS12)
gh secret set ANDROID_UPLOAD_KEY_ALIAS --env production --repo <owner>/<repo>        # upload
rm -P upload.jks && cd - && rmdir "$d"
gh secret list --env production --repo <owner>/<repo>
```

Use a long generated password, paste it only at the prompts, and forget it once the secrets are set. This is an
exception to "everything through OpenTofu": through `infra/modules/github` the keystore would be copied into the
state and plan logs. The `production` environment has no required reviewer (decided 2026-12-19): one would also gate every production deploy. Anyone with write access can start the release job, which only builds; publishing still needs the Play Console. Upload key created 2026-12-19, certificate SHA-256 `97:EB:B6:55:09:75:F7:06:A2:59:B9:BC:AC:EE:DD:17:31:D8:1C:35:F7:8E:01:4F:FB:A5:76:5E:74:3B:7E:42`.

**Local builds stay unsigned.** `./gradlew :app:bundleRelease` without the `manbitnaUpload*` values builds an
unsigned bundle (`signed=no`) to check R8 and the release edition; with only some values it stops and names the
missing ones. It never signs a release with the debug key.

The `production` variables `ANDROID_FIREBASE_APP_ID`, `ANDROID_FIREBASE_API_KEY`,
`ANDROID_FIREBASE_PROJECT_ID`, `ANDROID_FIREBASE_SENDER_ID` carry the public Firebase client values. OpenTofu
writes them (see "Firebase production bootstrap"); the release job fails without them (037 FR-026).
`SENTRY_DSN_ANDROID` is already written by the Sentry module.

**Release job.** Actions, **Android release**, Run workflow on `main`, choose the bump (see "Versions of the
phone apps" below). The job uses version code `1000 + run number`, checks the bundle is signed, keeps
`manbitna-<version>-<code>.aab` for 30 days, then creates the tag `android-v<version>` and its release page.
It does not upload to Google Play: download it and upload it to the internal testing track by hand.

**Play App Signing.** Accept it on the first upload. Google then holds the app signing key; the upload key
only proves the bundle comes from us. If the upload key is lost or leaked, ask for an upload key reset in
Play Console (Setup, App signing): create a new key with the commands above, give Google its certificate
(`keytool -exportcert -rfc -keystore upload.jks -alias upload -file upload.pem` before deleting it) and wait
for Google to accept it, usually a few days. After the first upload, copy the **app
signing** certificate SHA-256 from that page into `ANDROID_APP_CERT_SHA256`, or App Links stop working.

**Listing.** Text and images are in `android/fastlane/metadata/android/{ar,fr-FR,en-US}/` (Arabic is the
default language). To regenerate the screenshots after a screen changes:
`./gradlew :app:recordPaparazziDebug --tests 'com.manbitna.app.store.StoreShotsTest'` then
`./gradlew :app:syncStoreListing`. `StoreListingTest` fails when the folder is stale or over Google Play's
limits.

**Before production.** Check Google Play's target API level rule (raise `targetSdk` in its own change if it
has moved past 36). Still outside 034: a public privacy policy page, a way to delete an account (in the app
and on the web), and the App content forms (data safety, content rating, target audience, app access with a
fictional reviewer account: see "Store reviewer access" below).

**Store reviewer access (feature 036).** Google Play (and later App Store) reviewers sign in to the
production app with one address and a fixed six-digit code, with no email. Off by default; turn it on only
while a review is pending.

1. Pick six digits and save them as the GitHub **repository variable** `STORE_REVIEW_CODE` (Settings,
   Secrets and variables, Actions, Variables). It stays readable there; that is the only copy you need.
2. Set `store_review_email` in `infra/envs/production/review.auto.tfvars` (currently
   `store-reviewer@manbitna.com`), merge and let CI apply. The deploy pushes `REVIEW_SIGN_IN` and runs
   `seed reviewer-school`, which writes the fictional school `review` with that address as its director.
3. Play Console, App content, App access (and App Store Connect, App Review Information): the address,
   the code and "Enter the email, tap Send code, then type this code."
4. New code: change the variable and re-run the infra workflow. After the review: delete
   `review.auto.tfvars` and merge; the deploy pushes `REVIEW_SIGN_IN=off:store-review`, which turns the
   exception off. The fictional school stays; nobody can sign in to it.

Only the app sign-in API accepts the code; the web sign-in refuses the address while access is on. The
code obeys the 001 rules (10 minutes, single use, five tries, rate limits); the remaining risk is guessing
within the rate window (036 research R7), hence the short window.

### 6. Apple developer account (feature 017)

Not manageable by a provider. The yearly membership is an accepted cost (constitution 1.7.0). Store
listing and TestFlight are a later spec; this covers development and push. Versions and archives: feature 043, below.

1. Enrol in the Apple Developer Program (developer.apple.com/programs) with the founder's Apple ID, 2FA
   on. Note the **Team ID** (Membership details).
2. Certificates, Identifiers & Profiles, Identifiers: register the App IDs `com.manbitna.app` and
   `com.manbitna.app.demo`, each with the capabilities **Push Notifications** and **Associated
   Domains**.
3. Keys: create one key with **Apple Push Notifications service (APNs)**, environment "Sandbox &
   Production". Download the `.p8` once (it cannot be downloaded again) into the password manager. Note
   its **Key ID**.
4. Devices: register the development iPhones (fictional data only). Xcode's automatic signing creates
   the development profiles with the team selected in Xcode (never commit the team or profiles).
5. Store the `.p8` content as the repository secret `INBOX_APNS_PRIVATE_KEY`. The Team ID, Key ID, topics
   and hosts are not secret: they are declared per environment in OpenTofu (feature 017 T049) and reach
   the Worker through the GitHub environment, like the other inbox settings below. `IOS_APP_IDS` is
   `<TeamID>.com.manbitna.app,<TeamID>.com.manbitna.app.demo`.
6. Rotation: create a new APNs key, update the secret and the Key ID, apply staging then production,
   then revoke the old key. Apple allows two APNs keys at a time.

### Versions of the phone apps (feature 043)

Android and iPhone each have their own `MAJOR.MINOR.PATCH`. The version is the app's highest tag
(`android-v*`, `ios-v*`); no file holds it, and the `0.1.0` in the build files is only for local builds.

| Bump | When |
|---|---|
| patch | Fixes and wording only |
| minor | A new function or screen |
| major | People must relearn something, or lose something they use |

- **Android**: run **Android release** (section 5).
- **iPhone**: run **iPhone release** on `main` and choose the bump. It creates the tag and its release page.
  Then, on the Mac with the Apple team signed in to Xcode:

  ```bash
  git fetch --tags && git checkout ios-v<version>
  ios/scripts/archive.sh <TEAM_ID>
  ```

  Open the printed `.xcarchive` and choose Distribute App in the Organizer. For readable crash reports, run
  `ios/scripts/upload-symbols.sh` on the same archive.
- Never move or reuse a tag. If a store refuses a build, fix it and release a new patch.

## Drift: fixing a console change

If the weekly job fails, open its log: the plan shows what differs. Either change the code to match what
is wanted and apply, or apply the existing code to undo the console change. Do not leave the console
change in place without a code change.

## Rotating things

- **CI token**: change `ci_token_expires_on` or taint `cloudflare_account_token.ci` in `bootstrap`, apply,
  update the three Cloudflare secrets.
- **State passphrase**: OpenTofu supports a `fallback` method during a key change; follow the OpenTofu
  state encryption migration guide, then update `TOFU_STATE_PASSPHRASE`.
- **A leaked secret**: rotate it at the provider first, then update the GitHub secret.

### School inbox delivery

The Events producer and dead-letter queue already belong to OpenTofu. The renderer emits a
single-message consumer with one concurrent invocation when the environment's
`events_consumer_enabled` is set. Keep it disabled until the attendance projector can handle every
legacy event. Apply the pending 004 migrations before the 005 migration range on shared databases.
Run the projector cutover and recovery exercises in the 005 quickstart before enabling the
consumer. Failed inbox dispatches remain in the database with lease and retry state. The scheduled
outbox sweep recovers work when a publish could commit but the queue was unavailable.

The deploy job reads the following optional GitHub environment values. Use separate staging and
production credentials. Only the deploy job passes these values into the Worker.

| GitHub setting | Value |
|---|---|
| Variable `INBOX_FCM_PROJECT` | Firebase project identifier |
| Secret `INBOX_FCM_CLIENT_EMAIL` | Dedicated Firebase messaging sender account |
| Secret `INBOX_FCM_PRIVATE_KEY` | Its PEM PKCS#8 key |
| Secret `INBOX_VAPID_JWK` | VAPID signing key as a P-256 JWK including `d` |
| Variable `INBOX_VAPID_PUBLIC_KEY` | Matching raw uncompressed P-256 public key, base64url without padding |
| Variable `INBOX_VAPID_SUBJECT` | Operational HTTPS or mailto contact for VAPID |
| Variable `INBOX_APNS_TEAM_ID` | Apple Team ID (runbook 6) |
| Variable `INBOX_APNS_KEY_ID` | APNs authentication key ID (runbook 6) |
| Secret `INBOX_APNS_PRIVATE_KEY` | The APNs `.p8` key, PEM PKCS#8 |
| Variable `INBOX_APNS_TOPIC` | The app's bundle id, `com.manbitna.app` |
| Variable `INBOX_APNS_HOST` | `api.sandbox.push.apple.com` (staging) or `api.push.apple.com` (production) |
| Variable `IOS_APP_IDS` | Comma-separated `<TeamID>.<bundle id>` for universal links (`/.well-known/apple-app-site-association`) |

A demo build uses its mailbox for both channels and requires none of these values or a Resend
credential. The demo devserver consumes inbox jobs in process. Register only fictional staging
devices (staging or production) while the platform data-handling decision is pending. The 005 rollout review must cover
Firebase setup, who can issue and rotate credentials, and provider regions. The data-handling
decision must cover sign-in identity, FCM registration tokens, Web Push subscriptions, fallback
email destinations, retention, deletion and international transfer before any pilot data is used.
Record any provider exception here when the deployment owner approves it.

Android product builds take public Firebase client configuration from Gradle properties
`manbitnaFirebaseAppId`, `manbitnaFirebaseApiKey`, `manbitnaFirebaseProjectId` and
`manbitnaFirebaseSenderId`. Set them only for the target Firebase project. Keep the sender
service account credentials in the Worker deployment environment above. The app enrolls a token
after permission and a school-role opt-in. The `demo` APK excludes Firebase and enrolls a
simulated device against a demo server. CI generates the inbox contract models, compiles the
device tests and assembles the demo APK.

Set `ANDROID_APP_CERT_SHA256` for the signing certificate associated with each environment's
App Links. Before rollout, verify both `/i/` and `/inbox/open/` on a signed Android build.
For the iOS app, set `IOS_APP_IDS` (comma-separated `TEAMID.bundleid`) for universal links, and the
APNs sender: `INBOX_APNS_TEAM_ID`, `INBOX_APNS_KEY_ID`, `INBOX_APNS_TOPIC` and `INBOX_APNS_HOST`
(`api.sandbox.push.apple.com` on staging, `api.push.apple.com` in production) as environment
variables, and the `.p8` key as the `INBOX_APNS_PRIVATE_KEY` secret (`TF_VAR_inbox_apns_private_key`
in `infra.yml`). The demo environment gets none of them.
Use staging and fictional data to verify delivery and recovery before adding the first school
or enabling the Events consumer. Keep attendance events generated before cutover outside the
alert window and validate late-event recovery with the 005 quickstart.

### 6. Sentry (feature 032)

The Android, iPhone and web projects live in the existing US Sentry organization. CI applies
`modules/sentry` from `envs/production`. Worker request logs remain in Cloudflare Workers Logs.

**Provider token (bootstrap secret `TOFU_SENTRY_TOKEN`).** In Sentry, Settings, Developer Settings, create an
internal integration named `manbitna-opentofu` with Admin on Project, Team and Alerts, Read on Organization.
Store its token as the repository secret `TOFU_SENTRY_TOKEN`. Locally, export it as `TF_VAR_sentry_token`.

**Adopted, not created.** The team `manbitna` and the projects `manbitna-android` and `manbitna-ios` were
made with the Sentry CLI on 2026-12-17. `envs/production/main.tf` imports them, so the first apply only
updates their settings. By hand the same is
`tofu import module.sentry.sentry_team.this dogganidhal/manbitna` and
`tofu import 'module.sentry.sentry_project.this["manbitna-android"]' dogganidhal/manbitna-android` (and
`-ios`). The projects' first client key ("Default") stays unmanaged: after the apps use the key from this
module, delete it in the Sentry UI. Keep each project's default alert: it is the new-issue email (FR-019).

**`manbitna-server`.** Not managed. Delete it once, as it has no error source (R11):
in Sentry, Settings, Projects, manbitna-server, Remove Project.

**What is written to GitHub.** The apply sets the production-environment secrets `SENTRY_DSN_ANDROID` and
`SENTRY_DSN_IOS`. They are read only by release jobs; debug and demo builds never get them (FR-017).

**Web reporting.** The production infrastructure apply creates `manbitna-web` and includes its client
key in the masked `worker_secrets` output as `SENTRY_DSN_WEB`. Deploy the production Worker after that
apply so the deploy pushes the binding. The production browser receives the public ingest endpoint
and sends compact events from an isolated frame. Demo, staging and development do not load this reporter.

Open Sentry **Issues** and select `manbitna-web`. The `kind` tag distinguishes `visible_error`,
`javascript` and `network`. Use `code` and `screen` to identify what failed. When an event has
`request_id`, paste it into `tools/obs/request.sh` to see the corresponding Worker request.

After deploying, visit a fictional missing URL on the public production host and verify a
`visible_error` event with code `not_found`. Compare its `request_id` to the response header.
Confirm the payload contains no raw URL, school hostname, message text, request data, or IP address.

**Upload token (`SENTRY_AUTH_TOKEN`).** Sentry refuses to create organisation tokens (403) for an
internal-integration token, so the module creates it only when `sentry_create_ci_token = true`, with a
provider token that is an OAuth token holding `org:read`, `org:write`, `org:ci` and `org:tokens`
(`sentry auth login --scope org:read,org:write,org:ci,org:tokens`, then `sentry auth token`). Until then,
create a token by hand (Settings, Developer Settings, Organization Tokens) and store it as the repository
secret `SENTRY_AUTH_TOKEN`. The value is kept in the encrypted state when the module creates it.

**Not in code.** Alerts are not declared. `sentry_issue_alert` got a 404 from Sentry on the first production
apply (the resource is deprecated), so the new-issue email is each project's default alert, and the
crash-free-sessions drop alert is not declared either. Create it in the Sentry UI (Alerts, Metric Alert, Crash Free Session Rate below 98 percent, email the owner) and
list it here when it exists. The same applies to the Law 18-07 review of the US region (research R10).

**Lock file.** After the first `tofu init`, run `tofu providers lock -platform=linux_amd64
-platform=darwin_arm64 -platform=darwin_amd64` in `envs/production` and commit `.terraform.lock.hcl`
(`plan` fails without the Sentry entry).

### 7. Grafana Cloud business monitoring (feature 062)

Production exports two telemetry feeds to Grafana Cloud: real-time `ev=biz` domain events through the
existing Workers Logs OTLP pipe to Loki, and hourly/daily aggregate SQL snapshots pushed to
`${GRAFANA_OTLP_ENDPOINT}/v1/metrics` in Mimir. Staging, dev, and demo never export metrics.

**Provider token (`TOFU_GRAFANA_TOKEN`).** In Grafana Cloud, open Administration, Users and access,
Service accounts, and create `manbitna-opentofu` with the Admin role (or write permissions for folders,
dashboards, and alerting). Generate a token and save it as the repository secret `TOFU_GRAFANA_TOKEN`.

**Stack URL and alert email.** Set these in GitHub repository settings:

- Variable `GRAFANA_STACK_URL`: your Grafana Cloud stack base URL, e.g. `https://manbitna.grafana.net`.
- Secret `GRAFANA_ALERT_EMAIL`: the founder email address that receives Grafana alerts.

The module reuses the existing `GRAFANA_OTLP_ENDPOINT` and `GRAFANA_OTLP_AUTHORIZATION` secrets for the
Worker metrics push. When production deploys, `worker_secrets` includes both values automatically.
Staging and demo never receive them.

**Datasource UIDs.** By default, dashboards and alerts reference `grafanacloud-prom` and
`grafanacloud-logs`. If your stack uses different UIDs, check Connections, Data sources in Grafana and
pass `grafana_prometheus_uid` and `grafana_loki_uid` in `infra/envs/production/grafana.tf`.

**First apply and verification.**

1. Apply `infra/envs/production` through CI after setting the three GitHub values above.
2. Confirm the folder `Manbitna - Business Monitoring` contains five dashboards: Executive Overview,
   School-Day Operations, Family & Community, Learning & Finance, and Reliability & Capacity.
3. Open Alerting, Contact points, and send a test email from `manbitna-owner-email`.
4. After the next top-of-hour UTC tick, run `manbitna_school_info` in Grafana Explore (Prometheus) to
   verify the first snapshot arrived, and verify `{service_name=~"manbitna-production|manbitna"} | json | ev="biz"`
   in Loki.

### Firebase staging bootstrap (037)

The 037 Firebase module is enabled in the staging root via `firebase_project_id`. It declares a
separate no-billing Google project, Firebase, the FCM API, the Android app, a sender with only
`cloudmessaging.messages.create`, and a separate CI identity scoped to that project. Android client
configuration and the sender address are published to the staging GitHub environment by OpenTofu.
The staging app and Worker must use the same project. Do not configure Firebase for the demo.
The project leaves Google's default-network setting unchanged: asking the Google provider to delete
the default network activates the Compute Engine API and triggers a billing requirement. No virtual
machines or other Compute resources are provisioned by this module.

This setup has a one-time bootstrap: a personal Google account without an organisation is the
project creator, so the new project's CI identity cannot exist before the first apply. The owner
signs in with `gcloud auth login` and provides a **short-lived** access token as the staging
`GOOGLE_BOOTSTRAP_ACCESS_TOKEN` CI secret. The token can be piped directly to `gh secret set`;
never print it, commit it, or put it in a plan or state. Bootstrap credentials and key issuance are
exceptions because the CI identity cannot create itself and OpenTofu-managed private keys would put
key material in state. CI runs `infra/scripts/bootstrap-firebase-keys.sh` after apply to create and
store a distinct CI credential and sender private key as GitHub environment secrets. The script
is idempotent and removes temporary key files and uninstalled keys on failure.

1. Review and merge the infrastructure change with its globally unique staging project ID and
   a fresh `GOOGLE_BOOTSTRAP_ACCESS_TOKEN` secret. The existing CI workflow plans and applies the
   project, registers the app, creates the two initial credentials and publishes the nonsecret
   Android configuration. No local `tofu apply`, billing account or paid service is needed.
2. The bootstrap token expires. Later CI runs prefer `GOOGLE_CI_CREDENTIALS`, scoped to the new
   project, and the sender uses the separate `INBOX_FCM_PRIVATE_KEY`. After a successful subsequent
   CI plan using the dedicated identity, remove `GOOGLE_BOOTSTRAP_ACCESS_TOKEN` from staging.
   Keep keys out of logs, artifacts and source; rotate or revoke on departure or suspected exposure.
3. The staging application deploy applies migrations before attaching the 005 events consumer.
   Confirm the consumer cutover and recovery checks, and build a staging Android app with the
   environment's `ANDROID_FIREBASE_*` values. Verify registration, generic push, preference
   suppression and authorised tap using fictional data. Record device and queue results in 037's
   validation checklist. Do not use real school data until the data-handling and international-
   transfer gates above have been resolved.

Keep the bootstrap and CI credentials separate from the FCM sender credential. Google account
reauthentication or a project quota/permission failure is a setup blocker, not evidence that a
notification was delivered. Production has its own separate project and credentials (below).

### Firebase production bootstrap (037 FR-024)

`envs/production` declares its own project (`firebase.auto.tfvars`) with the same module. The owner approved the
project and the production events consumer on 2026-12-22. The data-handling and international-transfer decision
is still open: no real school data until it is recorded.

Until a Google credential exists in the `production` environment, the plan that runs on a push leaves Firebase
out and warns. A manual production run does not: it fails without a credential.

1. Merge, and wait for the `ci` run on `main` to finish.
2. Just before applying, store a short-lived token of the Google account that will own the project (it expires
   after about one hour):

   ```bash
   gcloud auth login
   gcloud auth print-access-token | gh secret set GOOGLE_BOOTSTRAP_ACCESS_TOKEN --env production --repo <owner>/<repo>
   ```

3. Actions, **infra**, Run workflow on `main`, environment `production`, `apply` = true. Read the plan summary.
   The apply creates the project, app and sender, stores `GOOGLE_CI_CREDENTIALS` and `INBOX_FCM_PRIVATE_KEY`,
   publishes `INBOX_FCM_*` and `ANDROID_FIREBASE_*`, and deploys the Worker with the events consumer.
4. Remove the token, then run **infra** again for `production` with `apply` = false to check that the dedicated
   identity can plan:

   ```bash
   gh secret delete GOOGLE_BOOTSTRAP_ACCESS_TOKEN --env production --repo <owner>/<repo>
   ```

5. Release an Android patch (runbook 5), install it, allow notifications for a school role, and have another
   fictional account publish a notice to that role. A generic notification arrives and opens the notice.

If the apply fails part way, set a fresh token and run it again.


## RealtimeKit for web voice lessons (052)

The owner manages RealtimeKit spending for each environment. Use a separate RealtimeKit app
for staging, with fictional accounts. Before enabling production, record the school’s
approved processing locations, retention and transfer decision.

Store the scoped RealtimeKit API token as the GitHub environment secret
`REALTIMEKIT_API_TOKEN`. Set `REALTIMEKIT_APP_ID`, `REALTIMEKIT_HOST_PRESET_ID`,
`REALTIMEKIT_LISTENER_PRESET_ID` and `REALTIMEKIT_SPEAKER_PRESET_ID` as environment variables.
Declare the app and presets through the approved infrastructure workflow. Where the
provider has no managed resource, record their configuration and apply it through CI.
Use Audio meeting type for each preset. Enable audio publishing only for host and speaker.
Disable video, screen share, chat and recording. The server validates media presets at admission.

Once the owner approves staging usage, release the fictional school (below) and have its director
enable voice in the school's settings. Complete the staging walkthrough before releasing a school in
production. Withdrawing the release stops new joins at once and ends live rooms on the cleanup tick
(hourly outside the school day, daily on staging; 001 research R16).
Retain the provider credentials until cleanup is confirmed. No release enables media in the
separately built demo Worker.

## Release flags (055)

OpenTofu declares one Flagship application per environment (`manbitna-staging`,
`manbitna-production`) and its flags (`infra/modules/flagship`). **Exception to "nothing by hand"**
(constitution, Infrastructure as code): who a flag targets is changed in the Cloudflare dashboard,
and OpenTofu ignores `rules` and `enabled`. Keys, variations and defaults change only in code.

Before the first apply, the CI token needs "Flagship Write": run **infra-bootstrap** again after
`account_permissions` changes, before the change reaches `main`.

In the dashboard, open Flagship, the environment's application, then the flag. A flag serves its
default until it is enabled. The school id is in the URL of `/ops/schools/{id}`; a teacher's id is
the membership id shown in that page's member list.

| To | Flag | Rules, in order |
|---|---|---|
| Release a school | `voice-lessons` | `schoolId equals <id>` serves `on` |
| Release a share of schools | `voice-lessons` | rollout on `targetingKey` serves `on` |
| Limit a school to some teachers | `voice-lessons-teachers` | `schoolId equals <id>` and `teacherId in [...]` serves `on`; then `schoolId equals <id>` serves `off` |
| Limit a school to a share of teachers | `voice-lessons-teachers` | `schoolId equals <id>` with a rollout on `targetingKey` serves `on`; then `schoolId equals <id>` serves `off` |

To withdraw, remove the rule. To stop everything, disable `voice-lessons`.
