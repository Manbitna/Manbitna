# Data Model: Demo School (010)

The demo adds one product table and its functions (`0027_school_maintenance.sql`). Everything else
lives in the demo migration (`migrations/demo/D001_demo.sql`), which only demo databases receive
(research R1). The demo template and its copies are ordinary schools: every product table holds
their data as it holds a real school's.

## Product migration 0027: the school maintenance mark (research R4)

### School maintenance (`app.school_maintenance`, UNLOGGED, platform)

| Field | Type | Rules |
|---|---|---|
| xid | xid8 | The transaction that opened the window; `PRIMARY KEY (xid, school_id)` |
| school_id | uuid | The school being copied or erased |

- Written only by `app.begin_school_maintenance(school_id)`. This function is `SECURITY DEFINER`,
  revoked from every role, and called only by other owner-level definer functions:
  - `app.demo_new_copy` and `app.demo_erase_copy`, here;
  - 008's deletion after the export window, later.
- `app.in_maintenance(school_id) boolean` is `STABLE`, revoked from PUBLIC and used inside the
  trigger functions. It is true only within the transaction that opened the window, for that school.
- Rows of finished transactions are ignored, because the xid no longer matches the current one.
  `app.begin_school_maintenance` sweeps them (rows of transactions no longer in progress) each time it
  opens a window, exactly as `app.set_request_context` does for 001's request context, so the table
  holds about one row per window in flight. (001 has no daily job for its context; none is needed here.)
- `app.in_maintenance` is also granted to `manbitna_app`, because the guard triggers run as the
  invoker and call it; it is in `APP_CALLABLE_FUNCTIONS`. It answers only for the caller's own
  transaction, and the caller cannot write the mark.
- **Trigger changes:** each guard and append-only trigger function starts with
  `IF app.in_maintenance(<row>.school_id) THEN RETURN <row>; END IF;`. That covers `audit_events`,
  `student_status_changes`, `calendar_exceptions`, `groups`, `teaching_assignments`, `timetables`,
  `timetable_slots`, `sessions`, `session_changes` and `staff`. Outside a window their behaviour is
  unchanged, as the existing tests prove.

## Demo migration D001

### Demo template (`demo_template`, platform)

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | PK; FK `schools`; the one template school |
| version | integer | Bumped by the seed when the content changes (R9) |
| anchor_week | date | First teaching day of the template's anchor week (2026-11-29, a Sunday; R3) |
| written_at | timestamptz | |

- At most one row (`CHECK` on a constant key column).
- The template school's `status` stays `provisioning`, so jobs skip it.

### Demo copy (`demo_copies`, platform)

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | PK; FK `schools` |
| template_version | integer | The template version it was made from |
| week_shift | integer | Weeks added to every date of the template (R3) |
| salt | bytea | 16 random bytes; the input of `app.demo_map` for this copy |
| created_at | timestamptz | |

- **Last use** is not stored. It is the newest `auth_sessions.last_seen_at` among the copy's
  accounts, or `created_at` when no session exists (R5).
- **Expiry:** a copy whose last use is more than 7 days old is erased by `demo.erase_expired` (FR-010).

### Demo persona (`demo_personas`, tenant)

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | The template, then each copy (copied with the school) |
| key | text | `director`, `administrator`, `finance_officer`, `teacher`, `guardian`, `student`, `adult_learner`; `PRIMARY KEY (school_id, key)` |
| membership_id | uuid | FK `(school_id, membership_id)` → `memberships`; the persona's membership |
| sort | smallint | Order on the entrance page |

- RLS like every tenant table. It is read only through `demo_enter` and the entrance's persona list,
  which reads the template's personas.

### Demo visit (`demo_visits`, platform)

| Field | Type | Rules |
|---|---|---|
| token_hash | bytea | PK; SHA-256 of the 32-byte `mb_demo` cookie |
| school_id | uuid | FK `demo_copies`; the visitor's copy |
| created_at | timestamptz | |

- Holds no personal data.
- Deleted with the copy.

### Demo mailbox message (`demo_mailbox`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| kind | text | `invitation`, `sign_in_code`, and the kinds later features add (`absence_alert`, `notice`, `receipt`) |
| recipient | text | As typed in the copy; never used to send anything |
| subject | text | Rendered in the recipient's language |
| body | text | Plain text as the recipient would read it |
| created_at | timestamptz | Listed newest first |

- RLS like every tenant table.
- Written only by `app.demo_store_message`, which is called by `DemoMailer` (R6).
- Read by the mailbox page and `GET /demo/mailbox`. In a copy, every persona may read the mailbox:
  it is a demo tool, not a product record.

### Entry counts (`demo_entry_counts`, platform) and salt (`demo_salt`, platform)

| Field | Type | Rules |
|---|---|---|
| address_hash | bytea | SHA-256(daily salt ‖ network address): a salted hash, equal in effect to the HMAC of research R8 (the salt is secret and the hash is never an authenticator), without needing `pgcrypto` |
| hour | timestamptz | Truncated to the hour; `PRIMARY KEY (address_hash, hour)` |
| copies | integer | New copies in that hour; the limit is 10 by default (R8) and a deployment may change it |

- `demo_salt (day date PK, salt bytea)`: one random salt per day.
- Rows older than 24 hours, of both tables, are deleted by the cleanup (FR-016).

### Daily counts (`demo_daily`, platform)

| Field | Type | Rules |
|---|---|---|
| day | date | PK |
| created, erased, busy, limited | integer | Copies created, erased, refused as busy, refused by the per-address limit |

- Anonymous counts only; shown on the operator console of the demo deployment.

## Functions (demo migration)

| Function | Kind | Who calls it | Does |
|---|---|---|---|
| `app.demo_map(salt bytea, id uuid) uuid` | `IMMUTABLE`, internal | the copy | A deterministic UUID (version 8) from SHA-256(salt ‖ id) |
| `app.demo_new_copy(visit_hash bytea, address bytea, today date, max_copies int = 150, per_hour int = 10)` | `SECURITY DEFINER`; `manbitna_app` | entrance | Applies the per-address limit and the capacity (erasing the least recently used idle copy, or answering `busy`). Opens the maintenance window, copies the template (R2) with the week shift (R3), records the visit, and returns `(status, school_id)`: the refusals `busy` and `rate_limited` are answers and not errors, so that their counts are kept. The capacity and the limit are parameters because the deployment chooses them (`DEMO_MAX_COPIES`, `DEMO_COPIES_PER_HOUR`) |
| `app.demo_enter(visit_hash bytea, persona text, session_hash bytea, client client_kind, device_label text = NULL)` | `SECURITY DEFINER`; `manbitna_app` | entrance, role change | Creates an `auth_sessions` row for the persona's account in the visit's copy and revokes every earlier session of the copy's accounts ("demo role change"). Returns `(status, membership_id, school_id, school_slug, role)`; `status` is `ok`, `copy_ended` (the copy is gone) or `unknown_persona` |
| `app.demo_erase_copy(school_id uuid)` | `SECURITY DEFINER`; internal | start over, cleanup, capacity | Opens the window and deletes the copy's rows in reverse foreign-key order. Then deletes its accounts, sessions, visits and the school row |
| `app.demo_start_over(visit_hash bytea, address bytea, today date, per_hour int = 10)` | `SECURITY DEFINER`; `manbitna_app` | start over | Checks the address limit first (a refused start over keeps the copy), then erases the visit's copy and makes a new one for the same visit. Returns `(status, school_id)` with `ok`, `rate_limited` or `copy_ended` |
| `app.demo_store_message(kind, recipient, subject, body)` | `SECURITY DEFINER`; `manbitna_app` | `DemoMailer` | Inserts into the current request's school mailbox (`app.current_school_id()`) |
| `app.demo_erase_expired(max integer)` | `SECURITY DEFINER`; `manbitna_app` | cron tick | Erases up to `max` copies idle for 7 days (one call, one transaction), prunes counts and salts older than a day, and returns the number erased |
| `app.demo_personas(visit_hash bytea = NULL)` | `STABLE SECURITY DEFINER`; `manbitna_app` | entrance | The template's personas: key, sort, display name and role, for the entrance page, and whether the visit's copy is still there (`has_copy`) |
| `app.demo_counts(from date, to date)` | `SECURITY DEFINER`; `manbitna_app`, but it requires the operator console's context | operator console | `demo_daily` rows and the number of live copies |
| `app.demo_check_database()` | `STABLE SECURITY DEFINER`; `manbitna_app` | startup | True only when every school is the template or a copy (R1, startup guard) |

- **Private helpers** (no grant to any role): `app.demo_make_copy` (the copy without the limits),
  `app.demo_erase_school` (any school: a copy or the template), `app.demo_copy_plan(erase)` (the tables with
  a `school_id` in foreign-key order, and the columns a cycle is broken at), `app.demo_copy_excluded()`
  (import batches and rows, support grants and the demo platform tables), `app.demo_week_start`,
  `app.demo_last_use`, `app.demo_day_salt`, `app.demo_count`, `app.demo_map` and `app.demo_map_json`.
- **Deferred checks run inside the copy.** A constraint trigger written as an invoker function
  (`check_self_link`) would run at commit as the caller, read the copy's rows under row-level security with
  no request context, and find nothing. `app.demo_make_copy` ends with `SET CONSTRAINTS ALL IMMEDIATE`, so
  every deferred check runs as the definer, while the copy is complete.
- **Allowlist:** every function granted to `manbitna_app` above is listed in
  `DEMO_APP_CALLABLE_FUNCTIONS` (an access-suite allowlist test). `APP_CALLABLE_FUNCTIONS` (product)
  is unchanged.

## Copy rules (research R2, R3)

- **Tables:** every table with a `school_id` column, in foreign-key order from `pg_constraint`, is
  copied with `school_id` replaced, and so is `accounts` for the template's memberships (and the actors
  of its audit events). The copy's own school id is `app.demo_map(salt, template id)`, so a uuid that
  names the school (an audit event's entity) maps like every other uuid. One CHECK orders two uuids
  (`duplicate_candidates`: `student_a_id < student_b_id`), so that pair is put back in order after
  mapping; a later table with such a rule fails the copy test until it is special-cased the same way. Never
  copied: `auth_sessions`, sign-in codes, usage, the request context, the maintenance table, the
  demo platform tables, import batches and rows, and outbox or queue tables.
- **Values:**
  - **`uuid`:** every value except `school_id` → `app.demo_map(copy.salt, value)`. A test fails
    when a copied uuid points outside the copy.
  - **`date`, `timestamptz`, `daterange`, `tstzrange`:** `+ week_shift * 7 days`. `time` and
    `timerange` are unchanged.
  - **`accounts.email`:** `persona.<n>.<copy-short-id>@demo.manbitna.invalid`.
  - **`schools.slug`:** `demo-<copy-short-id>` (8 lowercase hex characters of the copy's id), so each copy has its own addresses.
  - **Labels:** `academic_years.label` is recomputed from the moved dates (`2028/2029`).
- **Week shift:** `week_shift = (school_week_start(today) - anchor_week) / 7`, where
  `school_week_start` is the school's first teaching day on or before today. Friday and Saturday
  map to the week just ended; the homes then show the next teaching day.
- **Cycles:** foreign-key cycles are inserted with the cyclic column NULL and then updated, inside
  the window.

## Template content (research R7, FR-014)

| Area | Content (all fictional) |
|---|---|
| School | «مدرسة النور النموذجية» / "École Nour (démo)", a catalog palette and typeface, Africa/Algiers, DZ, weekend Friday–Saturday, Western digits |
| Calendar | 2026/2027, three terms, and 2025/2026 with its three terms so reports step back (029); programmes full-time, Arabic and Qur'an; 6 rooms; a winter and a spring break (no Hijri-fixed holidays, R3) |
| Staff | 12: director, administrator, finance officer, 8 teachers (one external, one occasional), each with availability and a number; one with `contact_visibility` |
| Families | About 60 families and 100 students: siblings, single-guardian families, a guardian with a pending link change, an adult learner, a withdrawn student, 3 applicants, unverified numbers |
| Groups | 8 groups across the three programmes, each with a teacher; one at capacity; memberships from the start of the term |
| Timetable | A published regular timetable; the term's sessions materialised |
| Later features | Attendance history up to yesterday, cover, notices and messages, tuition and payments, pay records, each added by its feature |
| Personas | Director, administrator, finance officer, a teacher with three groups, a guardian of two children, a student, an adult learner |

- **Coverage check:** every table in `TENANT_TABLES` has at least one template row, except the
  allow-list: import batches and rows, and the demo platform tables. The check runs in the access
  suite after `seed demo-template`.
