# Research: School Workspace, Sign-in and Role-Based Access

**Feature**: 001-school-workspace-access | **Date**: 2026-11-30 | **Plan**: [plan.md](plan.md)

All Technical Context unknowns are resolved below. Each item is in the format **Decision /
Rationale / Alternatives considered**.

---

## R1. Rust on Workers talking to Postgres (the spike)

**Decision**:
- Use `worker` 0.9 with features `http`, `axum`, `tokio-postgres` and `queue`.
- Per request, the Worker adapter calls `env.hyperdrive("DB")?.connect()`, which returns a
  socket. It opens a `tokio_postgres` client on it with `Config::connect_raw(socket, NoTls)`.
  TLS to Neon is terminated by Hyperdrive.
- The connection future runs with `wasm_bindgen_futures::spawn_local`.
- The client is handed to the axum router through a request extension, `Extension<Db>`. `Db` is
  a small type of `crates/app` that hands out a `&mut tokio_postgres::Client` for the length of
  one transaction (`db::context::begin_request` and `begin_job` take `&mut Client`, because
  `Client::transaction()` needs exclusive access). On the Worker it owns the per-request client
  opened above. On `devserver` it wraps a `deadpool_postgres` pool and checks one connection out
  per request. An `Extension<Arc<Client>>` cannot do this: `Arc` gives only `&Client`, which
  cannot open a transaction, and every request needs one (R2).

**Evidence (compile-level spike, 2026-11-30, in a scratch crate outside the repo)**:
- **Source check.** Downloaded `worker` 0.9.0 (published 2026-11-11) from crates.io and read
  its source:
  - `Env::hyperdrive()` exists, returning a `Hyperdrive` with `connect()` and
    `connection_string()`;
  - `tokio-postgres` 0.7 is an optional dependency with its `js` feature (WebAssembly);
  - `axum` 0.8 and `queue` features exist, plus a rate-limit binding.
- **Build check.** A crate with worker + axum + tokio-postgres (transaction,
  `query_typed`, a transaction-local setting) + Askama + Fluent (Arabic plural rules) + UUIDv7 +
  HMAC built for `wasm32-unknown-unknown` with no errors.
- **Size check.** The optimised binary is 1.50 MB raw and **469 KB gzip**, against the
  Workers Free limit of 3 MB compressed: about 85% headroom.
- **Portability check.** `tokio_postgres::Client` is `Send + Sync` on wasm32. An axum handler
  that only knows a shared `Arc<Client>` compiles without `#[worker::send]`. The spike did not
  open a transaction through it; the design therefore uses `Extension<Db>` (above), which can.
  Either way the `app` crate stays free of any Workers dependency (constitution v1.2.0).

**Still to prove at runtime**: the first implementation task, T001, needs a Cloudflare and a
Neon account. It must show:
- a transaction that calls `app.begin_request` and then an RLS-protected query works through
  Hyperdrive's transaction pooling, with the context table of R2 and the connection swapped
  between transactions;
- CPU time per request stays ≤ 5 ms in Workers observability;
- the query count per request matches R2.

**Fallback if T001 fails**: run the same `app` router from `devserver` on Google Cloud Run's
free tier, with a native connection pool to Neon. Nothing in `domain`, `db` or `app` changes.

**Alternatives considered**:
- **Cloudflare D1 (SQLite)**: native to Workers, but no row-level security, no exclusion
  constraints, and a weaker fit for the ledger. Rejected.
- **Neon's HTTP query endpoint**: avoids Hyperdrive's query cap, but ties us to Neon and an
  undocumented protocol for Rust. Rejected.

---

## R2. Per-request database context and query budget

**Decision**:
- **Single entry function.** Every authenticated request runs in one transaction that starts
  with a single call: `SELECT * FROM app.begin_request($token_hash, $membership_id)`. This
  `SECURITY DEFINER` function:
  - checks the session (exists, not revoked, not expired, idle timeout per R4) and that the
    membership is active and belongs to the session's account;
  - writes the request context (school, account, person, membership, role, permissions, actor
    kind) into `app.request_context`, an owner-only table keyed by the transaction id (see
    "Where the context lives" below), which is transaction-scoped and so safe under pooling;
  - touches `last_seen_at` at most once per 5 minutes;
  - returns the actor: account, membership, role, permissions and school settings.
- **Where the context lives (migration 0008).** The first version kept the context in
  transaction-local settings (`set_config('app.school_id', ..., true)`). That isolates schools
  against application bugs but not against SQL injection: any SQL running as `manbitna_app` can
  call `set_config` itself. No security decision may read a setting. Instead:
  - `app.request_context` is an `UNLOGGED` table owned by the owner role, keyed by
    `pg_current_xact_id()` (`xid8`). `manbitna_app` has no privilege on it; RLS is on with no
    policy. Only `begin_request`, `begin_job` and `begin_operator_request` write it, after their
    checks, and a second write in the same transaction raises, so injected SQL cannot switch the
    school of a running request.
  - `app.current_school_id()`, `current_account_id()`, `current_person_id()`,
    `current_membership_id()`, `current_actor_role()`, `current_permissions()`,
    `current_actor_kind()` and `can_manage_school()` are `SECURITY DEFINER`, `STABLE`, with
    `search_path = pg_catalog, pg_temp`. They read the row whose key is
    `pg_current_xact_id_if_assigned()` and return NULL when there is none (a transaction that
    never wrote a context has no id yet, so this does not even assign one). Policies call them as
    `(SELECT app.current_school_id())`, so PostgreSQL evaluates the call once per query. They are
    `PARALLEL UNSAFE` because that id function is.
  - `TEMPORARY` is revoked from `PUBLIC` and `manbitna_app` on the database, and `manbitna_app` has
    no `CREATE` on `app` or `public`, so it can neither create the table nor plant a same-named
    object where a name might resolve. The readers also schema-qualify the table and put
    `pg_catalog` first.
  - The sweep: every write deletes rows of transactions that are no longer in progress
    (`pg_xact_status`, with `FOR UPDATE SKIP LOCKED` so concurrent requests never wait on each
    other), so the table holds about one row per transaction in flight. A row that outlives its
    transaction is harmless: its key is never reused (`xid8` is 64-bit and epoch-extended).
  - **Why a table keyed by the transaction rather than a temporary table.** A temporary table with
    `ON COMMIT DELETE ROWS`, created by the definer function, was the alternative. It is bound to
    the *connection*: it exists only on connections that happened to create it, vanishes when a
    pooler resets the session (`DISCARD ALL`), and then has to be created again in each
    transaction, which writes to the catalog (`pg_class`, `pg_attribute`, `pg_type`) and bloats it
    under load. The readers would also need dynamic SQL to survive its absence. Keying by the
    transaction id needs no per-connection state at all. Its costs are one small insert per
    request (not WAL-logged, being `UNLOGGED`; the transaction gets an id, so its commit writes a
    commit record) and the sweep.
  - **Why it holds under Hyperdrive.** Hyperdrive pools in transaction mode: the server connection
    is lent for one transaction, and the next transaction of the same request, or of another
    request, may run on a different connection. The context row is written inside the transaction
    that uses it and is found by that transaction's own id, which is the same on whatever
    connection it runs and different from every other transaction's. Nothing is read from the
    connection (no session setting, no temporary object, no prepared statement), and a transaction
    that did not call an entry function has no row and sees nothing, even on a connection a
    privileged request used a moment ago. The access suite runs concurrent transactions on
    separate connections and swaps connections between transactions to check this.
  - **Residual risk (stated).** `begin_job` and the other entry functions stay executable by
    `manbitna_app`, because the Worker calls them. Injected SQL that can start its own transaction
    (`COMMIT; BEGIN; SELECT app.begin_job(...)`) could still enter a school as a system job. The
    one-write rule stops it from switching inside a request, not from beginning a new
    transaction. Closing that needs a separate login role for jobs or a shared secret checked by
    the function; parameterised queries (`query_typed` everywhere) remain the first line.
  - **`EXECUTE` is closed by default.** `ALTER DEFAULT PRIVILEGES IN SCHEMA app REVOKE EXECUTE ... FROM
    PUBLIC` in migration 0001 never worked, because a schema-level default cannot remove the
    built-in one. Until 0008 the private helpers (`app.start_session` among them) were
    executable by `manbitna_app`. Migration 0008 revokes them, and the access suite checks that
    `manbitna_app` executes exactly the functions in `APP_CALLABLE_FUNCTIONS`.
- **Operator console entry (migration 0014).** `begin_operator_request` needs a support grant for a
  school, so it cannot serve the console that lists schools and shows usage. A second, minimal entry,
  `app.begin_operator_console(token_hash)`, proves the session is an active platform operator and
  writes a context with **no school** (`actor_kind = operator`, `school_id` NULL). Every tenant policy
  compares `school_id` with the context's school, so that context sees no row of any tenant table by
  construction. What it can read is what two functions return: `app.operator_schools` (school metadata
  only) and `app.usage_summary` (usage). Both entries run in `READ ONLY` transactions
  (`db::operator`). A school's records are reached only through `begin_operator_request`, under a
  grant, with one `support.access` audit event per request.
- **Query budget.** Typical request: `BEGIN`, `begin_request`, 1–2 queries, `COMMIT` = 4–5
  queries. Unauthenticated pages skip the transaction.
- **Driver usage.** Use `query_typed` everywhere: unnamed statements with declared parameter
  types, so no separate Prepare round trip. Cloudflare recommends this for `rust-postgres` on
  Hyperdrive.
- **Hyperdrive query caching is disabled.** Cached reads could show revoked access, which
  breaks constitution III.

**Rationale**:
- Bundling the session check and the context setting into one function keeps us within
  ≤ 5 round trips. At ~5 queries per request, the 100k queries/day cap allows ~20k requests a
  day, far above one pilot school.
- A context keyed by the transaction can't leak to another tenant on a pooled connection, and
  `manbitna_app` can't write it.

**Alternatives considered**:
- **Transaction-local settings (`set_config(..., true)`)**: correct under pooling, but forgeable
  by any SQL running as `manbitna_app`. Used in the first version of 0007; replaced by 0008.
- **A per-connection temporary table**: see "Why a table keyed by the transaction" above.
- **Session-level `SET`**: leaks between tenants under transaction pooling. Rejected.
- **A CTE that sets the context and queries in one statement**: evaluation order isn't
  guaranteed for RLS. Rejected.
- **Sessions in Workers KV**: the free plan allows only 1k KV writes a day, and revocation
  would then live outside the transaction. Rejected.

---

## R3. Tenancy and row-level security

**Decision**:
- **Roles.**
  - `manbitna_owner` owns the schema and runs migrations.
  - `manbitna_app` (used by Hyperdrive) has no `BYPASSRLS`, isn't the table owner, and has
    only the grants it needs.
- **Tenant tables.** Every table carrying `school_id`:
  - has `ENABLE` + `FORCE ROW LEVEL SECURITY`;
  - uses the policy `USING (school_id = (SELECT app.current_school_id()))`, where the helper
    reads the transaction's row of `app.request_context` (R2) and returns NULL when there is
    none, so nothing is visible;
  - uses composite foreign keys `(school_id, id)`, so a row can't reference another school's
    row.
- **Global tables** (`accounts`, `auth_sessions`, `sign_in_codes`, `platform_operators`):
  - not readable by `manbitna_app` directly;
  - reached only through `SECURITY DEFINER` functions that return the caller's own rows
    (`app.request_sign_in_code`, `app.verify_sign_in_code`, `app.begin_request`,
    `app.my_memberships`).
- **`schools`** is readable only for the current school (`id = app.current_school_id()`),
  except through operator functions.
- **Operator access** goes through `app.begin_operator_request(...)`. It sets the school
  context only when an active support grant exists, and logs every request under it to the
  audit trail.

**Rationale**: isolation is enforced by the database, so a missing `WHERE` in application code
returns nothing instead of another school's data (constitution II).

**Alternatives considered**:
- **Schema per school**: migration fan-out and pooling complexity with no benefit at this
  scale.
- **Database per school**: impossible on the free tier.
- **Application-only filtering**: one bug away from a cross-school leak.

---

## R4. Sign-in, invitations and sessions

**Decision**:
- **Invitations.**
  - Created by authorised staff (feature 008 for a school's first director). Each carries
    school, person, role and initial permission grants.
  - Emailed as a link `https://manbitna.com/i/{token}`: 32 random bytes, base64url; only the
    SHA-256 hash is stored.
  - Single-use, expire after 7 days (school setting later), revocable.
  - Opening the link proves possession of the email: it creates or links the account and
    starts a session.
- **One-time sign-in codes.**
  - `POST` an email address → a 6-digit code, valid 10 minutes, at most 5 wrong attempts.
  - Stored as `HMAC-SHA256(pepper, email ‖ code)`, with the pepper held in Worker secrets.
  - At most 3 codes per email per 15 minutes, plus a per-IP limit via the Workers rate-limit
    binding.
  - The response is identical whether or not the email exists, so it reveals nothing. The email is
    sent after the response (`ctx.wait_until` on the Worker), so the response time does not tell
    the two apart either.
  - Verification answers the same way for an unknown address and for a wrong code: a generic
    `code_invalid`. Only an address that has a code (`app.sign_in_code_status`) is told the tries
    left, that the code is locked, or that it expired; an unknown address never is.
- **Sessions.**
  - 32 random bytes; only the SHA-256 hash is stored.
  - Web: an `HttpOnly; Secure; SameSite=Lax` cookie. Android: a bearer token in DataStore,
    encrypted with an Android Keystore key.
  - Lifetime: 30 days, extended by use, for families, teachers and students. Sessions whose
    membership holds tuition or salary permission end after 12 hours idle.
  - "Sign out of all devices" revokes every session of the account. An administrator can end
    all sessions of a person in their school.
- **Revocation.** Checked inside `app.begin_request` on every request, so removing a role or
  membership takes effect on the next request (SC-005).
- **Cost.** Hashing uses SHA-256/HMAC (microseconds), never password hashing, which keeps
  requests far below the 10 ms CPU limit.

**Rationale**: implements the 001 clarification (email first) with no stored passwords and no
account enumeration, within the free-tier CPU budget.

**Alternatives considered**:
- **Magic sign-in links**: they open in the wrong browser or app on Android. Codes are typed
  where the person is. Kept only for invitations.
- **Passwords**: rejected by the clarification, and Argon2 would exceed 10 ms of CPU.
- **WhatsApp reverse verification**: deferred until Meta's terms and cost are checked.

---

## R5. Sending email

**Decision**:
- **Provider.** Resend HTTP API, called with `fetch` from the Worker. Sender
  `no-reply@manbitna.com`, with SPF, DKIM and DMARC set up in Cloudflare DNS (declared in `infra/`, R15).
- **No inbound mail for now** (founder, 2026-12-01). manbitna.com has no MX for receiving and the emails
  carry no `Reply-To`. `contact@manbitna.com` is the address to use when receiving is wanted: Cloudflare
  Email Routing (free) forwards it, declared in `infra/`; its MX records sit on the apex and do not clash
  with Resend's records on `send.manbitna.com`. Cloudflare's own sending (Email Service) needs Workers
  Paid, so Resend stays the sender while the pilot is on the free plan.
- **Free-tier cap.** Resend allows 100 emails a day:
  - sign-in codes are sent immediately;
  - bulk invitations go through a Cloudflare Queue, released by a daily job of the scheduled
    dispatcher (below) within
    the remaining quota;
  - the office sees "queued — sends tomorrow" when over quota.
- **Quota rule (pilot default).** The mail layer (`crates/app/src/mail.rs`, `Quota`) counts the
  emails the queue consumer sent on the UTC day (`usage_daily.emails_sent`).
  - An invitation is sent only while that count is below the daily limit minus the reserve, that
    is 100 − 20 = 80. Over that, the invitation is held in the queue (redelivered, `queued_until`
    set to the start of the next UTC day) and goes out in the next day's quota. It is never
    dropped and never sent past the limit.
  - 20 emails a day are reserved for sign-in codes, which are sent at once and never queued, so a
    burst of invitations cannot stop people signing in.
  - Both numbers (`DAILY_LIMIT` 100, `CODE_RESERVE` 20) are pilot defaults tuned to Resend's free
    plan; they change with the plan or the provider, in one place.
- **Queue consumer settings** (OpenTofu, rendered into `wrangler.jsonc`): a small
  `max_batch_size` (5), `max_concurrency` 1 (the day's count is read and written without a lock),
  `max_retries` above the default 3 (20: a held invitation is redelivered about once per quota
  day), and a dead-letter queue (`cloudflare_queue.email_dlq`) so a message that runs out of retries
  can be found and sent again.
- **Content.** Emails are Arabic, branded with the school's name and logo (or the Manbitna icon in
  the school's palette), and contain no
  personal data beyond the recipient's name and the school.
- **Portability.** A `Mailer` port in `app` with a Resend adapter. Brevo (300/day) and
  Cloudflare Email Sending (paid plan) are drop-in adapters.

**Rationale**: free, simple HTTP. The queue keeps invitation bursts inside the cap.

**Alternatives considered**:
- **Cloudflare Email Sending**: requires Workers Paid. Becomes the default once on the paid
  plan.
- **Amazon SES**: needs an AWS account, and its free tier is time-limited.

---

## R6. URLs and context switching

**Decision**:
- **Web.** Context lives in the URL: `/s/{school_slug}/{role}/…`, for example
  `/s/sidr/teacher/` or `/s/sidr/guardian/child/{student_id}`.
  - `begin_request` checks that the session's account holds that membership.
  - The header shows the school name and role. The context switcher lists the account's
    memberships (FR-013, FR-014).
  - Several tabs can hold different contexts safely.
- **API.** Context is the membership id in the path: `/api/v1/m/{membership_id}/…`. The
  Android app keeps the active membership and switches explicitly.
- **Operator console.** `/ops/…`, with operator sign-in only; no school context unless a
  support grant is active.

**Rationale**: explicit, bookmarkable context, with no hidden "current school" state that could
leak between tabs.

**Alternatives considered**:
- **Subdomain per school**: originally deferred for the pilot. [014](../014-school-subdomains/spec.md)
  adds a production address per school without replacing the role paths or membership checks.
- **Context stored in the session**: breaks with several tabs and makes leaks between contexts
  likelier.

---

## R7. Authorisation model

**Decision**:
- **Policy crate.** A pure `domain::policy` with `can(actor, action, resource) -> Decision`.
- **Role defaults.** A role → default-capabilities table:

  | Role | Default scope |
  |---|---|
  | Director | Everything except salary visibility |
  | Administrator | Operational records |
  | Teacher | Own assignments |
  | Guardian | Linked children |
  | Student | Own record |
  | Finance officer | Finance area only; tuition and salary data still need their grants |

- **Sensitive permissions** are rows in `permission_grants`: `tuition`, `salary_visibility`,
  `contact_visibility` (guardians' and staff's phone numbers), `cover_announcements`, `manage_roles`.
- **Last manager guard.** A deferred constraint trigger refuses any change leaving a school
  with no active membership holding `manage_roles`. Directors hold it by default (FR-019).
- **Defence in depth.** RLS isolates schools; the policy crate decides within a school; both
  are tested.
- **Access-matrix test.** Generated from a table of roles × actions × relationship cases,
  including:
  - teacher-who-is-a-parent;
  - sibling under another payer (with feature 002 data);
  - revoked role;
  - expired support grant;
  - other school.

**Rationale**: one testable place for decisions; grants are explicit, as constitution III
requires.

**Alternatives considered**:
- **OpenFGA / SpiceDB**: an extra service and over budget (constitution VIII).
- **Permissions only in Postgres policies**: hard to unit-test and to explain in Arabic
  errors.

---

## R8. Audit trail

**Decision**:
- **Table.** `audit_events` is append-only:
  - `manbitna_app` has `INSERT` and `SELECT` (RLS-scoped) only;
  - a trigger rejects `UPDATE` and `DELETE`.
- **Writes.** Rows are written in the same transaction as the change, by the `db` crate's
  `audit()` helper.
- **Fields.** Actor kind (user / operator / system), account, membership, action, entity,
  reason, a JSON diff of changed fields, and a request id.
- **Who sees it.** Readable by school administrators and directors (FR-020). Operator access
  under a support grant is logged per request (FR-022).

**Rationale**: constitution IV; corrections and access stay explainable months later.

**Alternatives considered**:
- **Logs only (Workers observability)**: not durable, not queryable by the school, and may
  contain personal data.
- **Generic triggers on every table**: noisy, and they lack the "reason" and actor context.

---

## R9. Web pages: speed, RTL and security

**Decision**:
- **Rendering.** Askama templates compiled into the Worker.
  - One base layout per audience: staff, family, operator.
  - `<html lang="ar" dir="rtl">` by default; `lang`/`dir` follow the person's language when
    French or English is added.
- **JavaScript.** htmx 2, vendored under `static/` (no CDN), ~15 KB gzip. Forms work without
  JS; htmx adds partial updates.
- **CSS.** One file using logical properties only (`margin-inline-start`, `inset-inline-end`).
  - The school's palette and typeface come from the catalog of feature 009 as CSS variables.
    Catalog palettes are contrast-checked once when the catalog is built, so nothing is
    checked on save.
  - Fonts: Readex Pro and Rubik (OFL), self-hosted as woff2 with Arabic and Latin subsets. A
    page loads only its school's typeface; screens outside a school use Readex Pro.
- **Bidirectional text.** Emails, IDs, numbers and Latin names are wrapped in `<bdi>` with
  `unicode-bidi: isolate`.
- **Navigation speed.** A `<script type="speculationrules">` block prefetches same-origin
  links on hover or touch; view transitions between pages.
- **Static files.** Served by Workers Static Assets: free, and they don't invoke the Worker.
- **Security.**
  - Cookies are `SameSite=Lax`, and every unsafe method checks that `Origin` (or
    `Sec-Fetch-Site`) is same-origin.
  - A strict CSP (`script-src 'self'` plus a nonce for the speculation rules).
  - `X-Frame-Options: DENY`.
  - No secrets or personal data in URLs, apart from opaque ids.

**Rationale**: meets the 30 KB JS budget and the RTL principle, with minimal attack surface and
no JS build step.

**Alternatives considered**:
- **Single-page app (Svelte, React)**: more round trips and a JS bundle before the first
  screen.
- **Leptos with hydration**: larger WebAssembly in the browser.
- **Tailwind**: needs a build step; one hand-written stylesheet is small enough.

---

## R10. Translations, digits, dates

**Decision**:
- **Messages.** `locales/ar.ftl` (Fluent) is the source of truth; `fr.ftl` and `en.ftl` are
  optional.
  - Arabic plurals (zero/one/two/few/many/other) use Fluent's CLDR plural rules, confirmed
    in the spike.
  - Gendered wording uses Fluent selectors on a `$gender` argument, fed by the student's sex
    recorded in feature 002.
- **Digits.** A school setting (`arab` ١٢٣ / `latn` 123), applied by a small `arabic::digits`
  formatter on every rendered number.
- **Month names.** A school setting:
  - Maghreb: جانفي … ديسمبر (Algeria);
  - Mashreq: كانون الثاني …;
  - Egyptian/Gulf: يناير ….
- **Calendar.** Gregorian, Hijri, or both. Hijri uses the Umm al-Qura table, for display
  only; local moon-sighting dates can differ by a day.
- **Time zones.** `chrono-tz` built with only the zones schools use
  (`CHRONO_TZ_TIMEZONE_FILTER`), to keep the WebAssembly small.
- **Android.** `tools/i18n-export` converts the Fluent catalog to `values-ar/strings.xml`,
  with `<plurals>` for numeric selectors and suffixed keys for gender. A CI lint rejects
  Fluent constructs the exporter can't map.

**Rationale**: one catalog for web and Android. Month naming differs across the Arab world and
must be a setting (constitution VI).

**Alternatives considered**:
- **ICU4X with full CLDR data**: too large for the Worker bundle.
- **Separate Android translations**: they would drift from the web wording.

---

## R11. Android app scope and stack for 001

**Decision**:
- **Scope: full parity with the web** (FR-025, constitution v1.3.0). The app covers:
  - sign-in by email code;
  - invitation App Links (`https://manbitna.com/i/*`, verified via
    `/.well-known/assetlinks.json`);
  - the membership list and context switcher;
  - the home screens of all six school roles;
  - **school administration**: settings, logo, campuses, people search and creation,
    invitations (create, revoke, resend), ending roles and sessions, permission grants, the
    audit trail and support grants.

  Only the platform operator console stays web-only.
- **Admin screens designed for phones**:
  - searchable lists with one action per row;
  - bottom sheets for create/edit;
  - confirmation dialogs that require a reason when ending, revoking or correcting (FR-018,
    FR-020);
  - the logo picked with the Android Photo Picker, so no storage permission is needed.
- **Thin client**:
  - every rule (last-manager guard, catalog-only palette and typeface, rate limits, permission
    checks) runs on
    the server;
  - the app shows the server's localised problem `title` and per-field `errors`;
  - no rule is re-implemented in Kotlin.
- **Stack**:
  - Kotlin 2.x, Jetpack Compose with Material 3, `minSdk 26`, latest `targetSdk`;
  - Ktor client + kotlinx.serialization, generated from `contracts/openapi.yaml` with
    OpenAPI Generator (`kotlin`, `jvm-ktor`);
  - DataStore + Android Keystore for the session token;
  - Arabic is the default app locale (per-app language API); `supportsRtl="true"`; bundled Readex Pro and Rubik (OFL); the
    school's palette and typeface apply once a context is chosen.
- **Distribution**: Google Play internal testing track ($25 one-off), with an APK built by
  GitHub Actions.
- **Push**: not in 001 (feature 005 adds FCM).

**Rationale**: the founder wants directors and administrators to run the school from their
phone. Keeping every rule on the server makes the second UI a presentation layer only, so
parity costs screens, not logic.

**Alternatives considered**:
- **Web-only administration**: the first version of this plan; rejected by the founder on
  2026-11-30.
- **Showing the web admin pages inside the app (WebView)**: cheaper, but not native, which
  goes against the founder's native-Android decision.
- **Retrofit**: fine, but Ktor client + kotlinx.serialization has better OpenAPI-generator
  support for Kotlin multiplatform later.

---

## R12. Platform operator console

**Decision**:
- **Accounts.** Operator accounts live in `platform_operators`. They sign in with the same
  email codes and must also confirm on each new device. Their sessions are separate from
  school sessions.
- **Console.** `/ops` lists schools with setup status and support requests. No school records.
- **Support grants.**
  - Created by a school director or an administrator with `manage_roles`.
  - Fields: purpose, operator, start, end (maximum 7 days).
  - Revocable, and they expire automatically.
  - While a grant is active, the operator opens that school read-only through
    `begin_operator_request`; every request is audited (FR-021, FR-022).

- **Console entry and sign-in.** The console uses `app.begin_operator_console` (R2), not a school
  context. An operator signs in at `/sign-in` with the usual email code (a new device is a new
  session, so a new code); a signed-in person with no school who is an operator is sent from `/choose`
  to `/ops/`. The schools list is metadata (status, support access in force); support requests arrive with feature 008, which owns that
  data. Schools are not billed (constitution 1.8.0), so there is no subscription status.
- **Choosing the operator.** A school's administrators choose the operator of a grant from
  `app.support_operators()` (active operators' addresses; only for those who manage the school).
- **Support grant rules.** Purpose required, at most 7 days, active operator, audited creation and
  revocation (the revocation reason is in the audit event). The operator's people view shows names and
  roles only, no contact data.

**Rationale**: support is possible without standing access to children's data.

**Alternatives considered**:
- **A superuser database role for support**: unauditable, and violates constitution II.

---

## R13. Migrations, IDs and time

**Decision**:
- **Migrations.** Numbered plain-SQL files in `migrations/`, applied by `tools/migrate` (a small
  custom forward-only Rust runner over a direct Neon connection, not Hyperdrive) as
  `manbitna_owner`.
  - The runner replaces `refinery`, which this decision first named. `refinery` accepts only
    file names of the form `V1__name.sql` (and `U`/`R` variants), while the tasks fix the names
    as `0001_roles_and_helpers.sql` and so on. Renaming files to suit the tool would break the
    numbering every task and document refers to, and the runner is small: each file in its own
    transaction together with its row in `schema_migrations`, a checksum per applied file, an
    advisory lock against concurrent runs, and a refusal when an applied file changed or went
    missing, or a new file is older than one already applied. It also serves `seed` and the
    access-test harness (`tools/migrate/src/lib.rs`).
  - Migrations are forward-only.
  - Neon branches are used for preview and testing.
- **IDs.** UUIDv7, generated in Rust (time-ordered, index-friendly). Schools also get a
  human-readable `slug` for URLs.
- **Time.** Stored as `timestamptz` in UTC and displayed in the school timezone. Dates without
  times use `date`.

**Rationale**: plain SQL keeps RLS, exclusion constraints and functions first-class.

**Alternatives considered**:
- **`refinery`** (the first choice): file-name convention incompatible with the numbering, see
  above.
- **sqlx migrations**: sqlx doesn't run on WebAssembly, and two drivers would be confusing.
- **dbmate**: an extra Go binary.

---

## R14. Testing, fixtures and the free-tier budget

**Decision**:
- **Fixtures.** `tools/seed` creates two fictional schools:
  - **مدرسة السدر**: palette `sidr`, Readex Pro, Africa/Algiers, DZD, Fri–Sat weekend, Western digits, Maghreb months,
    Gregorian + Hijri.
  - **مدرسة النور**: palette `nour`, Rubik, Europe/Paris, EUR, Sat–Sun weekend, Arabic-Indic digits, Mashreq months.
- **Rust tests.**
  - `tests/access` runs the access matrix and tenant isolation through `devserver` against
    PostgreSQL 17 with the real migrations and RLS.
  - `cargo test` covers pure crates.
- **Web tests.** Playwright: sign-in, invitation, role homes, context switch, revocation,
  plus RTL screenshots of every role home in both fixture schools. A JS-budget check fails
  the build above 30 KB gzip.
- **Android tests.** JUnit for view-models; Compose UI tests for the sign-in and
  context-switch screens in RTL.
- **Budget monitoring.**
  - Requests, queries and email counts per day go to a small `usage_daily` table, updated by
    a Cron Trigger from Cloudflare analytics and the email provider. The table has no grant to
    `manbitna_app`: the job writes with `app.record_usage` and the operator console reads with
    `app.usage_summary`, both refused outside an operator or system transaction (migration 0008).
  - An alert fires in the operator console at 70% of any free limit, which is the trigger
    for the recorded upgrade decision.

**Rationale**: constitution II, III and VI tests are mandatory, and the free-tier limits are
part of the design.

**Alternatives considered**:
- **Testing only through `wrangler dev`**: too slow for the matrix.
- **Mocking the database**: would not exercise RLS, the very thing being tested.

---

## R16. Scheduled work: one cron trigger per Worker

**Amended 2027-01-01 (Neon cost)**: the schedule now differs by environment, because every tick wakes
the database and Neon bills the time it stays awake. Three databases woken every 10 minutes cost about
2 € a day with almost no traffic.
- Staging and demo: one tick a day, `0 2 * * *`. It runs every job.
- Production: every 10 minutes from 06:00 to 17:59 UTC (07:00 to 18:59 in Algeria), hourly the rest of
  the day. This takes two triggers, `0 * * * *` and `10,20,30,40,50 6-17 * * *`, which never fire
  together. The 02:00 UTC tick is one of the hourly ones.
- The account uses 4 of its 5 free triggers. Features still register jobs in the table and never add a
  trigger. The schedules are in `infra/modules/cloudflare/variables.tf` and `infra/envs/production/main.tf`.
- The "every tick" jobs are backstops for work the queues already do. Outside the school day a lost
  message can wait up to an hour. On staging and demo it can wait a day.
- Every Neon compute scales between 0.25 and 0.5 CU (`infra/modules/neon/main.tf`), so one database
  awake all day costs at most 12 CU-hours.
- Neon stays on its paid plan, which the founder took on 2026-12-31 after production passed the free
  compute allowance. Going back to the free plan is decided on measured use.

The original decision follows.

**Decision**: each Worker has exactly one cron trigger, `*/10 * * * *`. The scheduled handler
(`crates/worker/src/schedule.rs`) holds a dispatch table:
- every-tick jobs run on each tick (for example 004's outbox sweep);
- daily jobs run in the tick at 02:00 UTC (email quota release, sign-in code cleanup,
  `usage_daily`, and the daily jobs of later features). They only enqueue work or do small
  chunked steps, so each tick stays within the Worker CPU limit.

Features register jobs in the table; they never add cron triggers. System jobs enter the database
through `app.begin_job(school_id)` and iterate over `app.active_school_ids()`. The daily sign-in
code cleanup is `app.purge_sign_in_codes()` (no school needed). `usage_daily` is written with
`app.record_usage` inside a `begin_job` transaction.

**Rationale**: Cloudflare Workers Free allows 5 cron triggers per account, and staging and
production share the account. One trigger per Worker leaves room for both environments and
future needs.

**Alternatives considered**: one trigger per job (6 already for two environments, over the
limit); Queues with delayed messages as a timer (works, but needs a seed message and is harder to
see).

## R15. Infrastructure as code (constitution v1.5.0)

**Decision**:
- **Tool.** OpenTofu ≥ 1.10 (MPL 2.0), using the same configuration language and providers as
  Terraform. The version is pinned in `infra/.opentofu-version` and in CI;
  `.terraform.lock.hcl` is committed.
- **Providers** (checked against each provider's own docs on 2026-11-30, while writing the code):
  - `cloudflare/cloudflare`, held at `~> 5.27.0`. Version 5.28.0 removed
    `cloudflare_registrar_domain` with no replacement. When a later fix is needed, the registrar
    settings move to their own root pinned at 5.27 (or to a runbook) and the rest upgrades.
  - `kislerdm/neon` 0.18.0, pinned exactly. This is the community provider Neon's official one
    grew from. The official `neondatabase/neon` beta returns role passwords and connection URIs
    only as ephemeral values, which OpenTofu passes only to write-only arguments. Hyperdrive's
    `origin.password` is not one, so the app role's password could not reach Hyperdrive. Revisit
    when either provider closes that gap; the official provider documents an in-place state
    migration.
  - `integrations/github` `~> 6.13.0` and `hashicorp/random` `~> 3.8.1`.
- **Layout.** Reusable modules (`cloudflare`, `neon`, `github`) are instantiated by
  `envs/staging` and `envs/production`, each with its own state.
- **What each layer owns.**

  | Layer | Owns |
  |---|---|
  | `infra/` (OpenTofu) | The domain's registrar settings (`cloudflare_registrar_domain`: auto-renew, transfer lock, privacy; `manbitna.com` is registered with Cloudflare), the existing zone (imported), zone DNS (including the email provider's SPF, DKIM and DMARC records), R2 buckets (logos, exports), queues, the Hyperdrive config, one Neon project per environment (a project can belong to only one state; Neon Free allows 100 projects with 100 CU-hours each), the database, the `manbitna_owner` and `manbitna_app` login roles, GitHub repository settings, Actions variables and secrets. The zone, registrar, DNS and repository settings belong to the production state only |
  | Migrations | Everything inside the database: grants, RLS, functions, tables |
  | Rendered deploy config | Per-script settings that `wrangler` applies at deploy time (bindings, cron triggers, compatibility date, and the route on the Worker hostname with `custom_domain: true`). They are declared as OpenTofu outputs and rendered into `wrangler.jsonc`, so `infra/` stays the only source. The custom domain is created by `wrangler deploy` because it needs the script to exist; the drift check does not see it, and each deploy re-applies it |

- **State.** An S3-compatible backend on the R2 bucket `manbitna-tofu-state`, one key per
  environment, encrypted on the client with OpenTofu state and plan encryption.
  - The committed `encryption` block declares the `aes_gcm` method with `enforced = true` for
    state and plans. Its `pbkdf2` key provider comes from the `TF_ENCRYPTION` environment
    variable, built from the CI secret `TOFU_STATE_PASSPHRASE`, because encryption and backend
    blocks cannot read variables. The R2 endpoint likewise comes from `AWS_ENDPOINT_URL_S3`.
  - `.terraform.lock.hcl` files are generated and committed on the first run with access to the
    provider registry.
  - Locking uses `use_lockfile = true`: R2 enforces the S3 conditional writes it needs (checked by
    `infra/bootstrap/check-conditional-writes.sh` in the first bootstrap run, 2026-12-01: PASS). The
    GitHub Actions `concurrency` groups stay as a second guard.
- **Bootstrap.** `infra/bootstrap` is applied once, from the `infra-bootstrap` workflow (or a laptop). It creates the state bucket and
  the scoped CI API token. Its tiny state (no database secrets) is kept encrypted in the
  repository.
- **Environments.**

  | Environment | Neon | Worker | Applied |
  |---|---|---|---|
  | `staging` | Its own project, root branch `staging` | `manbitna-staging`, on a staging subdomain | Automatically on every push to `main` that touches `infra/` |
  | `production` | Its own project, root branch `main` | On `manbitna.com` | By a manual `workflow_dispatch` run after reviewing the plan |

  Both fit the free tiers.
- **Database roles.** Roles created through the Neon API are members of `neon_superuser`, which
  has `BYPASSRLS`. Role attributes are not inherited, but a member can `SET ROLE` to it. The first
  migration therefore removes `manbitna_app` from `neon_superuser` (if Neon refuses, the role is
  created in SQL instead), and the isolation suite checks that the app role can neither bypass
  row-level security nor switch to a role that can.
- **Deploy step** (separate CI job, after `infra apply`):
  - build with `worker-build`;
  - render `wrangler.jsonc` from `tofu output -json`;
  - `wrangler deploy` (code and static assets);
  - push Worker secrets with `wrangler secret bulk` from sensitive outputs. `OTP_PEPPER` is
    generated by OpenTofu `random_password`; the email API key is passed through from a CI
    secret;
  - run `tools/migrate` against the owner-role connection from the outputs.
- **Checks.**
  - On every push: `tofu fmt -check`, `validate` and `plan` for both environments.
  - Weekly: `tofu plan -detailed-exitcode` fails the job on drift, catching any console change.
- **Exceptions**, listed in `infra/README.md`, each with a runbook:
  - creating the Cloudflare, Neon, GitHub, Resend and Google Play accounts;
  - the bootstrap secrets in GitHub (Cloudflare and Neon API tokens, a fine-grained GitHub token
    for the provider, the state passphrase);
  - Resend domain verification and API key (no provider exists; its DNS records are in
    OpenTofu);
  - the Google Play Console listing (store metadata can later move to code with fastlane
    `supply`).

**Rationale**:
- Every environment can be rebuilt from the repository, and every change is reviewed as a diff.
- OpenTofu's built-in state encryption matters here because state holds database passwords and
  connection strings.
- Keeping code deploys separate means an app release can never change infrastructure by
  accident.

**Alternatives considered**:
- **Terraform**: the same configuration language and providers, but a business-source licence,
  and no client-side state encryption (only backend-side). The configuration stays compatible
  if the project ever switches.
- **Pulumi**: needs a state service or self-managed backend plus a language runtime.
- **Alchemy**: TypeScript, Cloudflare-focused and young.
- **Wrangler-only**: can't manage DNS, Neon or GitHub, and creates resources imperatively.
- **HCP Terraform for state**: an extra account with resource limits; R2 is already free and
  inside our stack.

