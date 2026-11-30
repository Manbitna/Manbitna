# Data Model: School Workspace, Sign-in and Role-Based Access

**Feature**: 001-school-workspace-access | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

## Conventions

- **Engine and keys**: PostgreSQL 17. Primary keys are UUIDv7 (`uuid`) generated in Rust.
- **Time**: timestamps are `timestamptz` in UTC; calendar dates are `date`.
- **Tenant tables**:
  - carry `school_id uuid NOT NULL`;
  - have `ENABLE` + `FORCE ROW LEVEL SECURITY` with the policy
    `school_id = app.current_school_id()`;
  - expose `UNIQUE (school_id, id)` so other tenant tables reference them with composite
    foreign keys `(school_id, x_id)`.
- **Global tables** are never granted to `manbitna_app`. They are reached only through the
  `SECURITY DEFINER` functions listed at the end.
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
| `client_kind` | `web`, `android` |
| `actor_kind` | `user`, `operator`, `system` |

The platform operator is not a school `role`. Operators are listed in `platform_operators`.

## Entities

### School (`schools`, tenant root)

| Field | Type | Rules |
|---|---|---|
| id | uuid | PK |
| slug | text | Unique; `^[a-z0-9-]{3,40}$`; used in URLs `/s/{slug}/…` |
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
| name_search | text | Generated: `arabic.normalise(name_ar) ‖ ' ' ‖ lower(name_latin)`; GIN `pg_trgm` index |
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
| created_by | uuid | Membership that created it |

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
| membership_id | uuid | The pending membership being offered |
| email | citext | Copied from the person at send time |
| token_hash | bytea | SHA-256 of the 32-byte token; unique |
| status | invitation_status | |
| expires_at | timestamptz | `created_at + 7 days` |
| queued_until | timestamptz? | Set when the daily email quota is used (research R5) |
| sent_at, accepted_at, revoked_at | timestamptz? | |
| created_by, revoked_by | uuid? | Memberships |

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
| scope | jsonb? | Reserved (e.g. `cover_announcements` for one group, feature 004) |
| granted_by | uuid | Must hold `manage_roles`. Exception: a `cover_announcements` grant scoped to one group with a required `ends_at` may be created by the cover desk (director, administrator or the current cover coordinator) through feature 004's cover decision, and is audited |
| granted_at | timestamptz | |
| ends_at | timestamptz? | Optional end |
| revoked_at, revoked_by, reason | | Reason is required on grant and on revocation |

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
| idle_timeout | interval | 30 days by default; 12 hours if any membership used holds `tuition` or `salary_visibility` |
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
- **Cleanup**: rows older than 24 h are removed by a daily job of the scheduled dispatcher (research R5). They are not personal
  history, only transient credentials.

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
| revoked_at, revoked_by | | |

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

Read only through operator functions; drives the 70% free-tier alert (research R14).

## Role defaults (input to `domain::policy`)

| Role | Home (FR-012) | Default reach | Never without a grant |
|---|---|---|---|
| Director | Today's groups, uncovered sessions, missing registers, notices, authorised balances | Whole school | Salary amounts |
| Administrator | Enrolment queue, timetable, cover desk | Operational records | Tuition, salaries, contact numbers |
| Teacher | Next class, room, roster, attendance action | Own current assignments | Contact numbers, finance |
| Student | Today's classes, class notices, own published attendance | Own record | Everything else |
| Guardian | Child chooser → attendance, notices, (payer) statement | Each linked child; each billing relationship | Siblings not linked; other payers |
| Finance officer | Due instalments, receipts, open pay records | Finance area shell | Tuition data (`tuition`), pay data (`salary_visibility`) |

## Database functions (the only doors to global tables)

| Function | Purpose |
|---|---|
| `app.current_school_id()` | Reads the transaction-local school setting; NULL when unset |
| `app.request_sign_in_code(email, ip_hash)` | Rate-limits and stores a code. Returns whether to send (always responds identically to the caller) |
| `app.verify_sign_in_code(email, code_hmac, client, device)` | Checks attempts and expiry, consumes the code, creates a session. Returns the token hash id and memberships |
| `app.accept_invitation(token_hash, client, device)` | Accepts the invitation, links or creates the account, activates the membership, creates a session |
| `app.begin_request(token_hash, membership_id)` | Validates session and membership, sets the transaction-local context, returns the actor (research R2) |
| `app.my_memberships(token_hash)` | Lists the caller's active memberships across schools (for the context switcher) |
| `app.begin_operator_request(token_hash, school_id)` | Operator session; sets the school context only under an active support grant; writes a `support.access` audit event |
| `app.revoke_sessions(account_id, reason)` | Sign out everywhere. Callable by the account itself, or by an administrator for persons in their school |
| `app.begin_job(school_id)` | For system work only (cron ticks and queue consumers): sets the transaction-local school context with `actor_kind = system`. Refuses a school that is not `active` or `suspended` |
| `app.active_school_ids()` | Lists the schools system jobs iterate over (`active` and `suspended`), without any school data |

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
