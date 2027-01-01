# Research: Demo School (010)

Decisions taken to plan feature 010. Each entry: decision, rationale, alternatives considered. The
stack and conventions are those of [001's research](../001-school-workspace-access/research.md); only
what the demo adds is described.

## R1. The demo exists only in demo builds and demo databases

**Decision**:
- Everything demo is behind a Cargo feature `demo` on `app`, `worker` and `devserver`: the entrance,
  the role picker, the demo bar's actions, the mailbox page and the demo jobs.
- Builds without the feature (staging, production, CI's ordinary build) contain no demo route.
- The demo's tables and SQL functions live in a separate migration folder, `migrations/demo/`
  (`D001_…`). The `migrate` tool applies it only with `migrate up --demo`, so a production database
  never has them.
- Three guards keep the demo out of the real product:
  1. A test built without the feature asks for every demo address and expects 404.
  2. A CI step checks that the staging and production deploy jobs never pass `--features demo` or
     `--demo`.
  3. At startup, a demo build refuses a database that holds a school that is neither the demo
     template nor a demo copy.

**Rationale**: FR-001 and FR-002 ask that the entrance "never exist" in the real product. Code that is
not compiled and functions that are not created cannot be reached by a wrong setting. The startup
guard protects against the opposite mistake: a demo build pointed at a real database.

**Alternatives considered**:
- A runtime setting (`DEMO=1`): one wrong variable would open a no-password entrance into real
  schools. Rejected.
- A separate application: it would duplicate the product and drift from it. Rejected.

## R2. A copy is a new school made by one SQL function from the template

**Decision**:
- The template is an ordinary school whose data the seed writes (R7). It is never entered and never
  active: its status is `provisioning`, so `app.active_school_ids()` and every job skip it.
- `app.demo_new_copy(…)` (demo migration, `SECURITY DEFINER`, owned by `manbitna_owner`) creates the
  copy in one transaction:
  - It inserts a new `schools` row.
  - For each table that has a `school_id`, it runs one `INSERT … SELECT` from the template's rows.
    It visits the tables in foreign-key order, read from the catalog (`pg_constraint`), with no
    hand-kept list.
  - In each copied row:
    - **`school_id`** becomes the new school's id.
    - **Every other `uuid` value** goes through `app.demo_map(copy_salt, old_id)`, a deterministic
      UUID (version 8, from SHA-256 of the salt and the old id). References between copied rows stay
      consistent without a mapping table.
    - **Every `date`, `timestamptz`, `daterange` and `tstzrange` value** moves by the copy's week
      shift (R3). `time` and `timerange` values do not move.
  - Global rows tied to the template's people (`accounts`) are copied with the same mapping. Each
    email is rewritten to `persona.<n>.<copy>@demo.manbitna.invalid`, which keeps it unique.
    `auth_sessions`, sign-in codes, usage, queues and the demo tables themselves are never copied.
  - Text that names dates (the academic year's label) is recomputed from the moved dates.
- **Cycles of foreign keys** (for example a timetable and its publication) are filled in two steps:
  insert with the cyclic column NULL, then update it. A test that copies the full template proves
  the order.

**Rationale**: One statement from the Worker keeps the request within 10 ms of CPU and a handful of
subrequests (FR-018); the database does the work (about 5,000 rows for the full school). A
catalog-driven copy follows every table that later features add, so the template grows with no
change to the copy function (FR-014).

**Alternatives considered**:
- `CREATE DATABASE … TEMPLATE` or a Neon branch per visitor: Neon Free allows few branches and
  databases, and creating one takes seconds. It also breaks the one-database tenant model the
  product relies on. Rejected.
- Copying in Rust row by row: thousands of round trips and far over the subrequest budget.
  Rejected.
- A hand-kept table list: it is forgotten when a feature adds a table. Rejected; the catalog is the
  list.

## R3. Dates move by whole weeks, so today is always a teaching week

**Decision**:
- The template is written around a fixed **anchor week**: the week of 2026-11-29, a Sunday, which
  is week 13 of term 1 in the template's calendar.
- A copy made on date D moves every date by N whole weeks. N is the number of weeks from the anchor
  week's first day (Sunday, the school's first teaching day) to the first day of D's school week, in
  the school's timezone.
- The visitor's "today" therefore always falls in the anchor week:
  - the term contains it;
  - the timetable runs that week;
  - the weeks before hold attendance, payments and history (as features add them);
  - the weeks after hold the remaining term, a holiday and the next term.
- When D is a Friday or Saturday (the weekend), the copy's homes show the next teaching day,
  as in the product.
- The template avoids holidays whose real date is fixed in the Hijri calendar (Eid, Mawlid),
  because a whole-week shift would put them on the wrong day. It uses school breaks named for the
  season ("عطلة الشتاء", "عطلة الربيع") instead.

**Rationale**: Whole weeks keep weekdays. The timetable's weekly slots, the sessions, and the
weekend rules stay valid with no recomputation. A visitor on any date sees a living school (FR-011,
US5).

**Alternatives considered**:
- Shifting by days: weekdays would move and break every slot and session. Rejected.
- Generating the school fresh for each date: the template could not be tested once, and creation
  would cost far more. Rejected.

## R4. Erasing a school, in a maintenance window the guards honour

**Decision**:
- A product migration (`0027_school_maintenance.sql`) adds a per-transaction **maintenance mark**,
  built like 001's request context:
  - the UNLOGGED table `app.school_maintenance (xid, school_id)`;
  - `app.in_maintenance(school_id) boolean`;
  - `app.begin_school_maintenance(school_id)`, revoked from every role and callable only by
    owner-level definer functions.
- The append-only and guard triggers (`audit_events`, `student_status_changes`, `timetable_slots`,
  `timetables`, `sessions`, `session_changes`, `calendar_exceptions`, `groups`, `staff`,
  `teaching_assignments`) start with one line: inside a maintenance window for that row's school,
  they let the change through. Outside it, nothing changes.
- `app.demo_erase_copy(school_id)` (demo migration) opens the window and deletes the copy's rows in
  reverse foreign-key order. It then deletes its accounts and their sessions, its demo rows and the
  school row.
- `app.demo_new_copy` uses the same window, because the guards also refuse inserts such as slots
  into a published timetable.
- Feature 008's deletion of a school after its 90-day export window will use the same mark.

**Rationale**: Erasing a whole school is not rewriting history. The school's records leave together,
as the constitution's data-protection section and 008 FR-013 require. The mark cannot be forged by
the app role, and it is limited to one school and one transaction.

**Alternatives considered**:
- `ALTER TABLE … DISABLE TRIGGER`: DDL that locks every table for all visitors, and it persists if
  re-enabling is forgotten. Rejected.
- `session_replication_role = replica`: needs a superuser, which Neon does not give. Rejected.
- Soft-deleting copies: FR-010 asks for erasure. Rejected.

## R5. Entering: a visit cookie, persona accounts and ordinary sessions

**Decision**:
- **The visit.** A first role pick sets the cookie `mb_demo`: 32 random bytes, `HttpOnly`,
  `Secure`, `SameSite=Lax`, kept 30 days. `demo_visits (token_hash, school_id, created_at)` links
  it to the copy.
- **The session.** `app.demo_enter(visit_hash, persona_key, session_token_hash, client)` creates an
  ordinary `auth_sessions` row for the persona's account in that copy and returns the membership to
  open. From there the product runs unchanged: `app.begin_request`, the policy and RLS see a normal
  signed-in person, so the demo grants nothing a role would not have (FR-005).
- **Changing role** is a new `demo_enter` for another persona of the same copy; the previous
  session is revoked with the reason "demo role change".
- **Last use.** A copy's last use is the newest `last_seen_at` of its accounts' sessions, which
  `begin_request` already refreshes every 5 minutes. No extra write per request.
- **Personas** are rows of `demo_personas (school_id, key, membership_id, sort)` in the template,
  copied with the school. The personas are: director, administrator, finance officer, teacher (with
  groups), guardian (two children), student and adult learner.
- **Sign-in, invitations and personal accounts.** In a demo build:
  - `/sign-in` redirects to the entrance.
  - An invitation can be read in the demo mailbox but not accepted.
  - No account is ever created from an address a visitor typed. This keeps one copy's people out of
    another copy: accounts are global, and an accepted invitation could otherwise link two copies
    through a shared email.

**Rationale**: Reusing 001's sessions keeps one access path for the demo and the product, so every
access test of the product also covers the demo.

**Alternatives considered**:
- A demo-only "impersonation" header: a second access path to secure and test. Rejected.
- Real invitation acceptance with rewritten emails: it is easy to get wrong, and it is the one
  place where copies could meet. Rejected for now. The role picker covers every role.

## R6. Nothing leaves: the demo mailbox replaces delivery

**Decision**:
- In demo builds the `Mailer` port (`crates/app/src/mail.rs`) is `DemoMailer`. It stores each
  message in `demo_mailbox` (tenant table: school, recipient as typed, kind, subject, body, time)
  through `app.demo_store_message` and sends nothing.
- The email queue binding and the email provider secret are absent from the demo deployment.
- Later features' senders (005's push and notices, 004's absence alerts) also go through ports that
  the demo build replaces in the same way. A test checks that the demo build has no outbound sender
  wired.
- `GET /demo/mailbox` lists the copy's messages, newest first. It is the 009 list row (#22), and a
  message opens in a sheet.

**Rationale**: FR-012 and SC-005. Without a provider secret the demo cannot send even by mistake.

## R7. The template is generated by `seed demo-template`, deterministic and fictional

**Decision**:
- A new seed command, `cargo run -p seed -- demo-template`, writes the template school through the
  owner connection.
- It is idempotent: the template school has a fixed id. A changed template version erases and
  rewrites it, and existing copies are left alone (R9).
- The data comes from lists of fictional Algerian given and family names and a small built-in
  deterministic generator (xorshift, fixed seed), so the same template is generated every time.
- Contents per FR-014:
  - the school: name «مدرسة النور النموذجية», palette and typeface from the catalog,
    Africa/Algiers, region DZ, Friday–Saturday weekend, Western digits;
  - the calendar: 2026/2027 with three terms, programmes (full-time, Arabic, Qur'an), 6 rooms;
  - 12 staff with availability and numbers;
  - about 100 students in about 60 families: siblings, single-guardian families, an adult learner,
    a withdrawn student, 3 applicants, some unverified numbers;
  - 8 groups with teachers and enrolments, one of them full;
  - a published timetable with the term's sessions materialised;
  - each later feature adds its module under `tools/seed/src/demo/`.
- **FR-014 check:** after the template is written, a test asserts that every tenant table in the
  seed's `TENANT_TABLES` has at least one template row, except a short, commented allow-list (import
  batches, demo tables). A feature that adds a table without demo data fails CI. AGENTS.md gains the
  rule.

**Rationale**: It is deterministic, so it can be reviewed and tested; it is fictional by
construction (constitution); and the check makes "each feature adds its demo data" automatic
(FR-014).

## R8. Limits, capacity and cleanup within the free tier

**Decision**:
- **Per address:** at most 10 new copies per hour per network address. The count is kept in
  `demo_entry_counts (address_hash, hour)`. The hash is HMAC-SHA-256 with a salt held in the
  database and rotated daily, and rows are deleted after 24 hours (FR-016).
- **Capacity:** at most `DEMO_MAX_COPIES` live copies, 150 by default; a copy is about 2 MB.
  - When full, `demo_new_copy` erases the least recently used copy idle for more than 24 hours, in
    the same call.
  - If no copy is that idle, it answers `demo_busy` and the entrance says so.
- **Cleanup:** the cron dispatch table gains `demo.erase_expired`, run every tick in demo builds
  only. *Amended 2027-01-01*: the demo ticks once a day (001 research R16), so one run erases copies
  idle for 7 days in calls of 5, one transaction each, until none is left or 150 are erased (the
  default capacity).
- **Counts:** `demo_daily (day, created, erased, busy)` feeds the operator console (FR-016).

**Rationale**: SC-007 asks for at least 100 copies within the free tier. At about 2 MB each, 150
copies fit Neon Free's storage with room for the template and indexes. The cleanup's subrequests
stay far under 50 per tick.

## R9. Template versions and releases

**Decision**:
- `demo_template (school_id, version, anchor)` records the template version, an integer the seed
  bumps when the content changes.
- Each copy records the version it came from.
- Migrations apply to copies like any school, so old copies keep working after a release.
- When a release cannot keep old copies (a migration marked `-- demo: erase copies` in
  `migrations/`), the deploy job runs `seed demo-template --erase-copies`. Visitors whose copy is
  gone see "this demo copy has ended" on the entrance (FR-017).

## R10. The local demo: `docker compose up`

**Decision**:
- A root `compose.yaml` and a multi-stage `Dockerfile`.
  - **Build stage:** pinned `rust:1-bookworm`, release build of `devserver --features demo`,
    `migrate` and `seed`, with BuildKit cache mounts for the registry and the target.
  - **Runtime stage:** pinned `debian:bookworm-slim` with the binaries, `static/`, `migrations/`
    and `locales/`.
  - **Database:** pinned `postgres:17` with no volume, so every start is fresh (US3-3).
- The entrypoint waits for the database, then runs `migrate up --demo` and `seed demo-template`,
  then starts the devserver on `0.0.0.0:8787`.
- The demo is at `http://localhost:8787`. `MANBITNA_PORT` changes the published port.
- Nothing needs the internet once the images are built: fonts, icons and htmx are vendored.
- The devserver's in-process queue consumers (003) and the demo cleanup tick run inside the
  container.

**Rationale**: One command on any computer with Docker (FR-003, SC-004), with no Rust or PostgreSQL
installed. A fresh database per start removes "it worked yesterday" problems.

**Alternatives considered**:
- A published image on GHCR: the repository is private, so testers would need registry
  credentials. Building locally is slower the first time (about 8 minutes) but needs nothing.
  Revisit if the repository becomes public.

## R11. The web demo: its own environment in `infra/`

**Decision**:
- `infra/envs/demo` uses the same modules as staging and production:
  - its own Neon project;
  - Worker `manbitna-demo` at `demo.manbitna.com`;
  - Hyperdrive and the timetable queue;
  - no email queue and no email secret.
- The deploy workflow gains a `demo` job. It builds the Worker with `--features demo`, runs
  `migrate up --demo`, then `seed demo-template`.
- The job is gated like the others on `INFRA_READY`, so it waits for the founder's accounts.
- The Worker sends `X-Robots-Tag: noindex` and the layout adds `<meta name="robots" content="noindex">`
  (FR-015).

## R12. The demo bar and "things to try"

**Decision**:
- In demo builds, the signed-in layout (`layouts/app.html`) includes the demo bar on every page:
  "demo school", the warning, change role (a select of the personas), demo mailbox and start over
  (a confirmation dialog, 009 #35).
- In a demo deployment every signed-in account is a persona, so the bar needs no query. The
  personas come from one cached query per visit.
- "Things to try" is a static table in `crates/app/src/demo/try_list.rs`: persona, Fluent message,
  and a route built from the persona's slug and role.
- A test signs in as each persona and checks that every suggestion answers 200.
- Entries for features not yet shipped are absent from the table.

## R13. Android

**Decision**: The API gains `GET /demo/personas`, `POST /demo/enter` (returns a session token like
the code sign-in), `POST /demo/role`, `POST /demo/start-over` and `GET /demo/mailbox`, in demo builds
only. The Android app shows the role picker and the demo bar when its server answers these. The
Android screens are pending the SDK, like every Android task.
