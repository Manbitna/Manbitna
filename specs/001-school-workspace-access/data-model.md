# Data Model: School Workspace, Sign-in and Role-Based Access

**Feature**: 001-school-workspace-access | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

## Conventions

- **Engine and keys**: PostgreSQL 17. Primary keys are UUIDv7 (`uuid`) generated in Rust.
- **Time**: timestamps are `timestamptz` in UTC; calendar dates are `date`.
- **Tenant tables**:
  - carry `school_id uuid NOT NULL`;
  - have `ENABLE` + `FORCE ROW LEVEL SECURITY` with the policy
    `school_id = (SELECT app.current_school_id())` (the sub-select makes PostgreSQL evaluate the
    function once per query), created by `app.enable_tenant_rls`;
  - expose `UNIQUE (school_id, id)` so other tenant tables reference them with composite
    foreign keys `(school_id, x_id)`.
- **Global tables** are never granted to `manbitna_app`. They are reached only through the
  `SECURITY DEFINER` functions listed at the end.
- **Request context**: which school, role and permissions a transaction acts for is stored in an
  owner-only table that `manbitna_app` cannot write, not in settings (see "Request context"
  below). No security decision reads a setting.
- **Extensions**, all created in migration 0001: `citext` (email addresses), `pg_trgm` (Arabic
  person-name search) and `btree_gist` (range exclusion constraints of features 002–004).
- **Date ranges** are half-open everywhere, `[starts_on, ends_on)`: `ends_on` is the first day not
  covered, and `NULL` means open-ended. Range exclusion constraints use the `btree_gist` extension,
  created in the first migration for every feature.
- **History**: nothing a person did is hard-deleted. Records end (`ends_on`, `revoked_at`,
  `status`) with an actor and a reason, and the change is written to `audit_events` in the
  same transaction.

## Enumerations

| Type | Values |
|---|---|
| `role` | `director`, `administrator`, `teacher`, `student`, `guardian`, `finance_officer` |
| `permission` | `manage_roles`, `tuition`, `salary_visibility`, `contact_visibility` (guardians' and staff's phone numbers, 003 FR-005), `cover_announcements` |
| `school_status` | `provisioning`, `active`, `suspended`, `closed` |
| `membership_status` | `invited`, `active`, `ended` |
| `invitation_status` | `pending`, `accepted`, `expired`, `revoked` |
| `digit_system` | `arab` (٠١٢٣), `latn` (0123) |
| `month_names` | `maghreb` (جانفي…), `mashreq` (كانون الثاني…), `egyptian` (يناير…) |
| `calendar_display` | `gregorian`, `hijri`, `both` |
| `attendance_mode` | `daily`, `per_session` |
| `client_kind` | `web`, `android`, `ios` |
| `actor_kind` | `user`, `operator`, `system` |

The platform operator is not a school `role`. Operators are listed in `platform_operators`.

## Entities

### School (`schools`, tenant root)

| Field | Type | Rules |
|---|---|---|
| id | uuid | PK |
| slug | text | Unique; used in `/s/{slug}/…` and production school hostnames. [014](../014-school-subdomains/data-model.md) adds hostname-safe ends and reserved names to the original 3–40 character rule. |
| name_ar | text | Required; shown as entered; must fit the header beside the logo (UI truncation never cuts mid-word) |
| name_latin | text? | Optional |
| status | school_status | Default `provisioning` |
| timezone | text | IANA zone from the supported list (e.g. `Africa/Algiers`) |
| currency | char(3) | ISO 4217 (e.g. `DZD`); `currency_minor_units` smallint (DZD: 2, displayed without decimals by default) |
| weekend_days | smallint[] | ISO weekdays 1–7, 0–3 entries (Algeria: `{5,6}` = Fri, Sat) |
| digit_system | digit_system | Default `latn` for `ar-DZ` |
| month_names | month_names | Default `maghreb` |
| calendar_display | calendar_display | Default `gregorian` |
| default_language | text | `ar` (pilot) |
| enabled_languages | text[] | Subset of `{ar, fr, en}`; must contain `default_language` |
| attendance_mode | attendance_mode | Used by feature 004 |
| phone_region | char(2) | ISO 3166 region for parsing local phone numbers (feature 002 research R3); default `DZ` |
| palette_id | text | Id of a palette in Manbitna's curated catalog (feature 009), e.g. `sidr`; free colours are impossible. A new choice must be an `offered` palette; a school keeps a palette that was retired after it chose it (009 FR-010) |
| typeface | text | `readex_pro` or `rubik` (catalog of feature 009) |
| logo_object_key | text? | R2 key; PNG/SVG/WebP ≤ 512 KB |
| contact_phone, contact_email, contact_address | text? | Shown on school-facing documents |
| created_at, updated_at | timestamptz | |

- **RLS**: `manbitna_app` sees only `id = app.current_school_id()`. Updates require
  the director role, or an administrator holding `manage_roles` (policy crate; same rule as
  `contracts/web-routes.md`), and are audited.
- **State**:

  ```text
  provisioning ──(director accepts invitation, 008)──▶ active
  active ⇄ suspended
  suspended ──(exit, 008)──▶ closed
  ```

### Campus (`campuses`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| name | text | Unique per school among non-archived |
| archived_at | timestamptz? | |

### Person (`persons`, tenant)

A human known to one school. Staff, students and guardians are all persons. Features 002 and 003
extend persons with student, guardian and staff details.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| name_ar | text | Required unless `name_latin` is given; stored exactly as entered |
| name_latin | text? | |
| name_search | text | Stored column, not a generated one: `arabic::normalise(name_ar) ‖ ' ' ‖ lower(name_latin)` is computed in Rust (`crates/arabic`), which PostgreSQL cannot call, and written by `db::persons` on every insert and name change. GIN `pg_trgm` index. Search only; names are stored as entered |
| email | citext? | Invitation and sign-in address; one person per email per school |
| archived_at | timestamptz? | |

### Account (`accounts`, global)

The sign-in identity of a human across schools.

| Field | Type | Rules |
|---|---|---|
| id | uuid | |
| email | citext | Unique |
| preferred_language | text? | Overrides the school default for this person |
| appearance | text | `system` (default), `light` or `dark`; added by feature 009 (research R7) |
| created_at | timestamptz | |
| disabled_at | timestamptz? | Platform-level block (abuse) |

### Membership (`memberships`, tenant)

Links an account (once accepted) and a person to one school with one role.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| person_id | uuid | FK `(school_id, person_id)` |
| account_id | uuid? | Set on invitation acceptance |
| role | role | |
| status | membership_status | |
| starts_on | date | |
| ends_on | date? | Set when ended; the first day without the role (half-open) |
| ended_reason | text? | Required when ended |
| created_by | uuid? | Membership that created it. NULL for the first director of a school, whom the platform provisions (feature 008); the audit trail names that actor |

- **Uniqueness**: at most one non-ended membership per `(school_id, person_id, role)`. A person
  can hold several roles (teacher + guardian = two memberships, FR-014).
- **State**:

  ```text
  invited ──(invitation accepted)──▶ active ──(ended: date + reason)──▶ ended
     └──(invitation revoked/expired, no other invitation)──▶ ended
  ```

- **Guard (FR-019)**: a deferred constraint trigger refuses any commit that leaves an
  `active` school with no active membership holding `manage_roles`. Directors hold it by
  default.

### Invitation (`invitations`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| membership_id | uuid | The pending membership being offered. Its `starts_on` and `ends_on` are the membership window the inviter chose (default: starts on acceptance, open-ended); feature 004 uses a window for external substitutes |
| email | citext | Copied from the person at send time |
| token_hash | bytea | SHA-256 of the 32-byte token; unique |
| status | invitation_status | |
| created_at | timestamptz | When the invitation was made |
| expires_at | timestamptz | `created_at + 7 days`, set by the caller from the domain rule |
| queued_until | timestamptz? | Set when the daily email quota is used (research R5) |
| sent_at, accepted_at, revoked_at | timestamptz? | |
| created_by, revoked_by | uuid? | Memberships. `created_by` is NULL when the platform sends a school's first director's invitation |

- **State**:

  ```text
  pending ──(link opened before expiry)──▶ accepted
  pending ──(expiry)──▶ expired
  pending ──(office revokes)──▶ revoked
  ```

- **Rules**: single use. Opening an accepted, expired or revoked link shows an Arabic "contact
  the office" page.

### Permission grant (`permission_grants`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| membership_id | uuid | The holder |
| permission | permission | |
| scope | jsonb? | Only for `cover_announcements`, to one group: `{"group_id": "<uuid>"}` (check constraint, migration 0014). `app.begin_request` returns the **unscoped** grants only as the request's permissions: a scoped grant never becomes a school-wide permission, and the feature that owns the scope (004) reads its scoped grants itself |
| granted_by | uuid? | Must hold `manage_roles`. NULL only for the role defaults given when the platform provisions a school's first director, who has no granter yet. Exception: a `cover_announcements` grant scoped to one group with a required `ends_at` may be created by the cover desk (director, administrator or the current cover coordinator) through feature 004's cover decision, and is audited |
| granted_at | timestamptz | |
| ends_at | timestamptz? | Optional end |
| reason | text | Why the grant was made. Required |
| revoked_at, revoked_by | timestamptz?, uuid? | |
| revoked_reason | text? | Why it was revoked. Required once revoked. A separate column, so revoking never overwrites the reason the grant was made |

**Rules of creation** (`db::grants`, `app::grants`): a reason of at least 3 characters; the holder's membership is not ended; the permission applies to the holder's role (`Permission::applies_to`: tuition and salary for director, administrator and finance officer; contact numbers not for students and guardians; cover announcements for teachers; manage roles for director and administrator); the end, if any, is in the future; no identical grant (same permission and scope) is already in force. Revoking needs a reason, a grant in force, and is refused when it would leave the school without a manager (FR-019). Each writes `grant.created` or `grant.revoked` (actor, reason, `route`: `manage_roles` or `cover_desk`).

**Defaults on invitation**: the director role receives `manage_roles`, `tuition` and
`contact_visibility`. Salary visibility is never a default (spec, director row).

### Session (`auth_sessions`, global)

The table is named `auth_sessions` because `sessions` is feature 003's dated class meetings.

| Field | Type | Rules |
|---|---|---|
| id | uuid | |
| account_id | uuid | |
| token_hash | bytea | SHA-256; unique |
| client | client_kind | |
| device_label | text? | e.g. "Android — Samsung A15" |
| created_at, last_seen_at | timestamptz | `last_seen_at` refreshed at most every 5 minutes |
| expires_at | timestamptz | Absolute limit: 30 days, extended by use |
| idle_timeout | interval | 30 days by default; 12 hours if any membership used holds `tuition` or `salary_visibility`. Once lowered it stays lowered for the life of the session: `app.begin_request` stores the shorter value (`least(idle_timeout, 12 hours)`), and nothing raises it again |
| revoked_at, revoked_reason | | "sign out", "sign out all", "role removed", "admin ended sessions" |

### One-time sign-in code (`sign_in_codes`, global)

| Field | Type | Rules |
|---|---|---|
| id | uuid | |
| email | citext | |
| code_hmac | bytea | HMAC-SHA256(pepper, email ‖ code) |
| created_at, expires_at | timestamptz | 10 minutes |
| attempts | smallint | ≤ 5; at 5 the code is locked |
| consumed_at | timestamptz? | Single use |

- **Rate limit**: at most 3 codes per email per 15 minutes, enforced inside
  `app.request_sign_in_code`.
- **Cleanup**: rows older than 24 h are removed by the daily job of the scheduled dispatcher
  (research R16), which calls `app.purge_sign_in_codes()`. They are not personal history, only
  transient credentials.

### Platform operator (`platform_operators`, global)

| Field | Type | Rules |
|---|---|---|
| account_id | uuid | PK |
| added_at, removed_at | timestamptz | |

### Support grant (`support_grants`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| operator_account_id | uuid | Must be an active platform operator |
| purpose | text | Required, shown to the school |
| granted_by | uuid | Membership holding `manage_roles` |
| starts_at, ends_at | timestamptz | `ends_at − starts_at ≤ 7 days` |
| revoked_at, revoked_by | | The reason of the revocation is in its `support_grant.revoked` audit event |

`operator_account_id` is chosen from `app.support_operators()`. Creating and revoking are audited (`support_grant.created`, with the purpose as reason and the operator's address redacted; `support_grant.revoked`). The school sees, per grant, how many requests were made under it (`support.access` events).

**State**: `active (now within [starts_at, ends_at) and not revoked)` → `expired` or `revoked`.

### Audit event (`audit_events`, tenant, append-only)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| occurred_at | timestamptz | |
| actor_kind | actor_kind | |
| actor_account_id, actor_membership_id | uuid? | |
| action | text | e.g. `membership.ended`, `grant.created`, `settings.updated`, `support.access` |
| entity_type, entity_id | text, uuid | |
| reason | text? | Required for ends, revocations and corrections |
| changes | jsonb | `{field: [old, new]}`; never contains tokens or codes |
| request_id | uuid | |

**Privileges**: `INSERT` and `SELECT` (RLS-scoped) for `manbitna_app`. A trigger rejects
`UPDATE` and `DELETE`.

### Daily usage (`usage_daily`, platform)

| Field | Type | Rules |
|---|---|---|
| day | date | |
| metric | text | `worker_requests`, `hyperdrive_queries`, `emails_sent`, `queue_ops` |
| value | bigint | |

No grant to `manbitna_app`. Written and read only through `app.record_usage` and `app.usage_summary`, which work only in an operator or system transaction; drives the 70% free-tier alert (research R14).

## Role defaults (input to `domain::policy`)

| Role | Home (FR-012) | Default reach | Never without a grant |
|---|---|---|---|
| Director | Today's groups, uncovered sessions, missing registers, notices, authorised balances | Whole school | Salary amounts |
| Administrator | Enrolment queue, timetable, cover desk | Operational records | Tuition, salaries, contact numbers |
| Teacher | Next class, room, roster, attendance action | Own current assignments | Contact numbers, finance |
| Student | Today's classes, class notices, own published attendance | Own record | Everything else |
| Guardian | Child chooser → attendance, notices, (payer) statement | Each linked child; each billing relationship | Siblings not linked; other payers |
| Finance officer | Due instalments, receipts, open pay records | Finance area shell | Tuition data (`tuition`), pay data (`salary_visibility`) |

## Request context (unforgeable)

The context of a transaction (school, account, person, membership, role, permissions, actor kind)
lives in `app.request_context`, an `UNLOGGED` table owned by the owner role, with no grant to
`manbitna_app`, RLS enabled and no policy. It is keyed by the transaction's own id
(`xid8`, `pg_current_xact_id()`).

- **Writers**: only `app.begin_request`, `app.begin_job` and `app.begin_operator_request`, through
  the private `app.set_request_context`. They write after every check has passed, so a refused call
  leaves no context. A second call in the same transaction raises (SQLSTATE 55000): injected SQL
  cannot switch a request to another school. The same call sweeps rows of finished transactions, so
  the table holds about one row per transaction in flight.
- **Readers**: `app.current_school_id()`, `current_account_id()`, `current_person_id()`,
  `current_membership_id()`, `current_actor_role()` (a role, or `operator` or `system`),
  `current_permissions()`, `current_actor_kind()` (`user`, `operator`, `system`) and
  `app.can_manage_school()`. All are `SECURITY DEFINER`, `STABLE`, with
  `search_path = pg_catalog, pg_temp`, and return NULL (false for `can_manage_school`) when the
  current transaction has no row. Policies call them as `(SELECT app.current_school_id())`.
  Later features read the context only through these functions (for example 002's
  `app.reveal_contact_number` uses `current_person_id()` and `current_actor_role()`).
- **Settings**: no `app.*` setting is set or read. Anything `manbitna_app` sets with `set_config`
  is inert.
- **`manbitna_app` cannot** create the table or a shadow of it (no `CREATE` on `app` or `public`, and
  no `TEMPORARY` on the database, revoked in migration 0008), write or read it, or execute the
  private helpers. Execution of functions of schema `app` is limited to the list in
  `access_tests::APP_CALLABLE_FUNCTIONS`, which the access suite checks.
- **Pooling**: the key is the transaction, not the connection, so it is correct whichever server
  connection Hyperdrive's transaction pooling gives the next transaction (research R2).

## Token convention

Session tokens and invitation tokens follow one rule, implemented by `app::auth::Token`:

- A token is **32 random bytes** from the platform's secure generator, written on the wire as
  **base64url without padding** (43 characters): in the invitation link `https://manbitna.com/i/{token}`,
  the session cookie and the bearer token.
- The stored hash (`auth_sessions.token_hash`, `invitations.token_hash`) is the **SHA-256 of the 32
  raw bytes**, not of the 43-character text. The database never sees the token.
- Anything that is not 43 base64url characters decoding to exactly 32 bytes is refused before the
  database is touched.
- Fixtures follow the same rule (`tools/seed`): the fictional invitation tokens are 43-character
  strings, so `Token::parse` accepts them and the printed link works in quickstart V2.

## Database functions (the only doors to global tables)

Every function is `SECURITY DEFINER` with an explicit `search_path` (`pg_temp` last, or absent),
and `manbitna_app` alone holds `EXECUTE`. Tokens and HMACs are `bytea`; the caller hashes (the pepper
never reaches the database).

| Function | Purpose |
|---|---|
| `app.current_school_id()` and the other readers | See "Request context". NULL when the transaction has no context |
| `app.request_sign_in_code(email citext, code_hmac bytea, ip_hash bytea DEFAULT NULL)` → boolean | Rate-limits (3 per email per 15 minutes) and stores a code. Returns whether to send an email; false for unknown or disabled addresses and rate-limited requests, so the caller answers identically. `ip_hash` is accepted and not stored (the per-IP limit is the Workers binding, research R4) |
| `app.verify_sign_in_code(email citext, code_hmac bytea, session_token_hash bytea, client client_kind, device_label text DEFAULT NULL)` → rows of `app.membership_choice` | Checks attempts and expiry, consumes the code, starts a session whose token hash the caller supplies. No rows when the code is wrong, expired, locked or used; a wrong code counts an attempt against every outstanding code of the address |
| `app.accept_invitation(token_hash bytea, session_token_hash bytea, client client_kind, device_label text DEFAULT NULL)` → rows of `app.membership_choice` | Accepts the invitation, links or creates the account, activates the membership, starts a session, writes the `invitation.accepted` audit event. No rows when the link is unknown, used, expired or revoked |
| `app.invitation_preview(token_hash bytea)` → one row or none | School slug, name, palette, typeface, language and digits, role and invited name of a link that can still be accepted (pending, not expired, membership invited, school not closed); no row otherwise. The invitation landing page reads it before any session exists. Never returns the address or the token |
| `app.sign_in_code_status(email citext)` → attempts, expired, consumed | State of the address's latest code, so a failed verification can say wrong, locked or expired. No row when the address has no code (an unknown address looks like a wrong code) |
| `app.sign_out_all(session_token_hash bytea)` → integer | Ends every live session of the token's account (`revoked_reason` "sign out all"); for a session with no usable membership, which has no school for `app.revoke_sessions` to audit in |
| `app.begin_request(token_hash bytea, membership_id uuid)` → `app.actor` | Validates session and membership (research R2), writes the request context, returns the actor. No row, and no context, when anything fails |
| `app.my_memberships(token_hash bytea)` → rows of `app.membership_choice` | Lists the caller's active memberships across schools (for the context switcher) |
| `app.my_account(token_hash bytea)` → one row or none | The account of a live session: id, email, `preferred_language`, `appearance` and the languages its schools enable (every supported one with no active membership). Needs no school context, so `GET /me` and the account page work for a person on the chooser or with no usable membership (migration 0013) |
| `app.my_sessions(token_hash bytea)` → rows | The live sessions of the caller's account (client, device label, created, last seen, which one is this request's), this one first. Never returns a token or its hash |
| `app.update_account_preferences(token_hash bytea, set_language boolean, language text, set_appearance boolean, appearance text)` → one row or none | Changes only what is flagged, for the caller's own account: a language must be enabled by a school of the person's active memberships (`NULL` returns to the school default), an appearance is `system`, `light` or `dark`; otherwise SQLSTATE 22023. Serves `POST /account/preferences` and `PATCH /me` |
| `app.begin_operator_request(token_hash bytea, school_id uuid)` → `app.operator_access` | Operator session; writes the school context (`actor_kind = operator`) only under an active support grant; writes a `support.access` audit event, once per call, so once per request (a second call in the same transaction raises 55000 before any second event). The web runs it in a `READ ONLY` transaction. Nothing is written when it refuses |
| `app.begin_operator_console(token_hash bytea)` → rows `(account_id, email)` | The platform-level operator entry (migration 0014). A live session of an active platform operator; writes a context with **no school** (`actor_kind = operator`, `school_id` NULL), so every tenant policy matches nothing. No row, and no context, otherwise. Writes no audit event (no school record is touched). The web console runs it in a `READ ONLY` transaction |
| `app.operator_schools(school_id uuid DEFAULT NULL)` → rows | School metadata for the console: id, slug, names, status, `created_at`, and when the calling operator's support grant for it ends (NULL when none is in force). No count of people, no person. Works only in the console context (SQLSTATE 42501 otherwise, including under `begin_operator_request`) |
| `app.support_operators()` → rows `(account_id, email, active)` | The platform operators, for the director or an administrator holding `manage_roles` choosing the operator of a support grant (`platform_operators` and `accounts` are not readable by `manbitna_app`). Anyone else: 42501 |
| `app.revoke_sessions(account_id uuid, reason text)` → integer | Sign out everywhere. Callable by the account itself, or by a director or administrator for an account with a membership in their school (read from the request context); audited in the school |
| `app.sign_out(session_token_hash bytea)` → boolean | Ends the one session with that token hash, `revoked_reason` "sign out" (FR-010 single sign-out; `/auth/sign-out`). Needs no context: the token is the proof. False if no live session matched |
| `app.begin_job(school_id uuid)` → void | For system work only (cron ticks and queue consumers): writes the school context with `actor_kind = system`. Refuses a school that is not `active` or `suspended` |
| `app.active_school_ids()` → setof uuid | Lists the schools system jobs iterate over (`active` and `suspended`), without any school data |
| `app.purge_sign_in_codes()` → bigint | The daily job: deletes sign-in codes older than 24 hours; returns how many |
| `app.record_usage(day date, metric text, value bigint)` → void | Stores the day's absolute figure for a metric (a repeat replaces it). Only when the context's `actor_kind` is `operator` or `system`; otherwise SQLSTATE 42501 (research R14) |
| `app.usage_summary(from date, to date)` → rows `(day, metric, value)` | The figures of the half-open range `[from, to)`, oldest first. Same restriction |

`app.actor` (the row `begin_request` returns) carries the session, account, membership, person and
school ids, the role, the active permissions, the person's names, the account's email, language and
appearance, and the school's identity and settings. `app.membership_choice` has one row per usable
membership (a single row with only the session and account ids when there is none).

## Relationships

```text
School 1─* Campus
School 1─* Person 1─* Membership *─1 Account 1─* Session (auth_sessions)
Membership 1─* PermissionGrant
Membership 1─* Invitation
School 1─* SupportGrant *─1 PlatformOperator(Account)
School 1─* AuditEvent
```

Feature 002 adds `students` and `guardian_links` (child chooser, sibling rules), 003 adds `staff`
and `teaching_assignments`, and 004 adds `cover_assignments` (teacher reach). They plug into
`domain::policy` without changing this model.
