# Implementation Plan: Teacher Absence, Cover and Student Attendance

**Branch**: `004-attendance-and-cover` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/004-attendance-and-cover/spec.md`

## Summary

Deliver the school's first operating-day loop (steps 1–2 of the pilot day):
- a teacher, or the office on her behalf, reports an absence; a named **cover coordinator** (the
  director as backup) confirms it, sees every affected session, and for each one assigns a
  substitute, cancels it, or records "uncovered, decided" (FR-001–FR-011);
- the teacher of record (regular or substitute) takes the **register** on a phone, **offline-first**:
  marks survive a lost connection and sync idempotently, and the teacher is always told whether the
  register reached the school (FR-012–FR-016, FR-020);
- registers are submitted once and **never edited**: corrections are linked records with actor, time
  and reason, inside a configurable window (administrators at any time) (FR-017);
- the office follows outstanding registers, releases attendance to families by policy, and phones the
  guardian from an absence entry, recorded as a contact event separate from notice
  acknowledgements (FR-018, FR-022–FR-025);
- daily-register and per-session schools both work from one rule set (FR-019, FR-021).

Technical approach (all decisions cite 001 unless stated):
- **Runtime, data, tenancy, access, audit**: exactly 001 (research R1–R3, R7, R8): Rust on Workers,
  Neon through Hyperdrive, one transaction per request that starts with `app.begin_request`, RLS on
  every tenant table, `domain::policy` plus `RelationshipProvider`, audit in the same transaction.
- **Register model**: a register is keyed by a session; its marks are draft rows while in progress
  and immutable once submitted; corrections are an append-only table; one SQL view yields the
  *effective mark* and is the only read path, so a cancelled session or an unsubmitted register can
  never count as an absence (004 research R1, R2).
- **Offline**: a batch-based sync protocol (client-generated batch ids, per-pupil last-write rule,
  server receipts, explicit conflict answers). Android stores rosters and a queue in Room and syncs
  with WorkManager; the web uses one small JS island with IndexedDB and a service worker (004
  research R3–R5).
- **Cover**: append-only decisions with one current decision per session, optimistic concurrency, a
  derived "teacher of record" view (`app.session_teacher_of_record`, which replaces 003's version and never
  overwrites `sessions.teacher_id`), and access that is re-checked on every read (R6–R9).
- **Notifying families, teachers and the office**: 004 writes a transactional outbox and enqueues
  small idempotent chunks; delivery (inbox, push) belongs to 005 (R12).
- **No new service, no new crate.** Everything lands in the 001 crates and the Android project.

## Technical Context

**Language/Version**: Rust stable (1.97+) for Workers and native tests; Kotlin 2.x for Android; SQL
for PostgreSQL 17. Same as 001.

**Primary Dependencies**:
- Rust: none beyond 001 (`worker`, `axum`, `tokio-postgres`, `askama`, `fluent-bundle`, `uuid`,
  `serde`). Pure logic uses `chrono`/`chrono-tz` (already filtered to school zones in 001 R10).
- Web: htmx 2 (001 R9) and **no new library**: the register island uses `indexedDB`, `fetch` and
  `crypto.randomUUID` directly; the call-tracking island `static/js/contact.js` (at most 0.5 KB gzip) uses
  `navigator.sendBeacon`.
- Android: Jetpack Compose and the generated Ktor client (001 R11), plus two new AndroidX
  dependencies, **Room** (local register store) and **WorkManager** (background sync). See
  Complexity Tracking.
- SQL: `btree_gist` (created by 001's first migration; 004 does not create it) for the no-overlap
  constraint on a teacher's absences.

**Storage**:
- PostgreSQL 17 (Neon, via Hyperdrive, query cache off, 001 R2).
- On the phone: Room database (Android) and IndexedDB plus Cache Storage (web), both holding only
  pupil names, marks and queued operations for the next two teaching days.
- No R2 usage.

**Testing**:
- `cargo test`: domain units (expected registers, correction window, merge rules, cover
  eligibility), SQL/RLS integration through the devserver (001 R14).
- Access matrix and tenant isolation extended for attendance (negative cases listed below).
- Playwright: register flow with the browser offline (Chromium and a WebKit project added to
  `playwright.config.ts` by 004's T008), RTL screenshots in both fixture schools, and the JS-budget check
  `tests/e2e/budget.spec.ts` (register island, service worker and `contact.js`).
- Android: JUnit for the sync engine and view-models, Compose UI tests for the register in RTL,
  instrumented offline test (airplane mode).

**Target Platform**: Cloudflare Workers (free plan), Android 8.0+ (API 26), current mobile and
desktop browsers (Safari iOS 16.4+ as installed web app). Same as 001.

**Project Type**: Web service + server-rendered web app + native Android app (001).

**Performance Goals** (constitution, Technology Constraints):
- At most 5 ms CPU and at most 5 database round trips for a register fetch, a sync batch and a
  cover decision; hard limit 10 ms and 50 subrequests. Statements are pipelined, so a typical sync
  batch is about 7 statements in 4 round trips (research R16).
- Register page: at most 30 KB compressed JS in total (htmx included). The register island is
  budgeted at 6 KB and the service worker at 3 KB.
- Register opens from the phone cache in under 1 s with no network; a 25-pupil roster takes under
  2 minutes to complete (SC-002).
- Android: home within 2 s; the offline store adds well under 1 MB to the download.

**Constraints**:
- Workers Free: 100k requests/day, 10 ms CPU, 50 subrequests; Hyperdrive Free 100k queries/day;
  Queues Free 10k operations/day; Neon Free 1 GB. The pilot estimate is in research R16.
- Fictional data only; no secrets in the repository.
- Roster data on phones is limited to names and marks (no contact numbers, no dates of birth) and
  is purged after 72 hours or on sign-out (research R4, R5).

**Scale/Scope**:
- Pilot: about 20 teachers, 300 pupils, 5 sessions a day. Per-session mode writes about 270k mark
  rows a year (about 70 MB with indexes); daily mode about 54k.
- 004 delivers about 42 web routes (method and path pairs in `contracts/web-routes.md`), 30 API operations, 12 tables,
  4 views (one of them replaces 003's), 5 SQL functions and 18 Android screens and sheets (the list in
  `contracts/web-routes.md` "Web ↔ API ↔ Android parity").

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / section | How this plan complies | Status |
|---|---|---|
| I. Arabic first, RTL | Every screen and every problem `title` comes from the Fluent catalog (keys `attendance-*`, `absence-*`, `cover-*`, `register-*`, `contact-*`). The register uses control #14 with its four Arabic labels; schools may rename labels without changing meaning (FR-013). Names are shown as stored, never normalised. Phone numbers in the call sheet are LTR isolates (`<bdi>`). Times and dates follow the school's digit, month and calendar settings. Arabic copy review of the register, cover desk and notifications is part of done. | ✅ |
| II. One school, one tenant | All 12 new tables carry `school_id` with `ENABLE`+`FORCE` RLS, `UNIQUE (school_id, id)` and composite foreign keys, including to 002 and 003 tables. Sync receipts, outbox rows and queue messages carry `school_id`; the consumer opens a transaction in that school only. Phone caches are keyed by membership and purged on sign-out. Isolation tests with the two fixture schools cover every endpoint. | ✅ |
| III. Access follows relationships | A teacher opens a roster only as teacher of record of that session (planned teacher, or substitute while the cover assignment is active), never by shared group or surname. Cover reach is limited to the covered session and is **re-checked on every read** against the assignment and the correction window. Guardians see only released marks of children they are linked to by a current link; a student sees only their own. Calling needs the `contact_visibility` permission. Negative tests: unrelated child, expired substitute, removed substitute, absent teacher after cover is published, teacher-who-is-a-parent, other school, unreleased register, cancelled session (research R17). | ✅ |
| IV. History preserved | Submitted registers are immutable (database triggers and column-level grants). A correction is an `attendance_corrections` row with actor, time, reason and the mark before and after. Cover decisions and assignments are append-only and superseded, never edited or deleted. A confirmed absence is changed only by a linked replacement with a dated reason. Removing a substitute is a new decision with a reason, never a deletion. Mode and coordinator changes are effective-dated. Every correction, decision, confirmation, release and settings change is written to `audit_events` in the same transaction. | ✅ |
| V. Money ledger | No money in 004. Absences and cover are **evidence** for 007 through two read-only views; there is no pay column, no foreign key to a pay table, and a test asserts that no 004 operation touches one (FR-003). | ✅ n/a |
| VI. Configured per school | `attendance_mode` (001), release policy, correction window (in teaching days of the school's calendar), cutoff time and grace, mark labels, excuse-conversion roles and the cover coordinator are per-school settings; times use the school timezone. Fixtures: Sidr is `daily` with release on submission; Nour is `per_session` with office release, Europe/Paris (daylight saving) and a same-day correction window. | ✅ |
| VII. Phone-first | The register, the teacher's absence report and the substitute's cover session are complete journeys on a low-end Android phone, one-handed, offline. Cover options open in a bottom sheet. The office screens stay usable on a phone and are optimised for desktop. Push is never the only channel: the outstanding list and the absent-pupil list are the office's source of truth, and the call action needs no app on the family side. | ✅ |
| VIII. Pilot-first simplicity | No new service or crate. Assigning cover publishes at once (no draft state). Daily mode anchors on the group's first session (no designation UI). No automatic reminders, no automatic cover suggestions beyond "free teachers". Android adds Room and WorkManager, justified below. | ✅ |
| Data protection | New personal data, each justified in the spec: attendance marks (FR-012), absence reason (FR-001, optional, with a UI hint not to write health details), contact outcome and optional short note (FR-024). No device identifier is stored: batch ids give idempotency and ordering needs only the marks' times. The contact event stores a reference to the number dialled, never the number. Rosters cached on phones hold names and marks only. Fictional data only. | ✅ |
| Technology constraints | Rust crates for rules and SQL; Askama + htmx + one island; Android native with generated client; JSON API written before implementation. **Parity: every web function below has an API operation and an Android screen** (the table in `contracts/web-routes.md` maps them; no function is web-only). Budgets are checked in the first task and in CI (research R16). Free tiers only. | ✅ (budget spike pending, research R16) |
| Infrastructure as code | One new Queue (binding `EVENTS_QUEUE`, queue `<prefix>-events`, reused by 005) is added by 004's tasks to `infra/modules/cloudflare` and the rendered `wrangler.jsonc`; nothing is created by hand. No cron trigger is added: the outbox sweep (every 10 minutes) and the daily receipt purge are two jobs registered in the dispatch table `crates/worker/src/schedule.rs` of the single `*/10 * * * *` trigger. | ✅ |
| Spec-driven workflow | Plan → tasks → analyze → implement. Tests for isolation, access, audit, RTL and offline are listed in research R17. | ✅ |

**Gate result**: PASS. No unjustified violations.

**Post-design re-check (after Phase 1)**: PASS. The data model keeps every new table under RLS and
makes the immutable tables immutable in the database (triggers, plus column-level `UPDATE` grants and
no `DELETE` grant), not only in code. Every read of attendance goes through
`student_attendance_effective`, so FR-021 holds in one place. The contracts expose no cross-school
listing and no guardian contact number: the call operation returns a `tel:` URI only to a caller
holding `contact_visibility`. The sync protocol keeps unsent marks on the device until the server
acknowledges them, so no failure mode silently drops a mark.

## Interfaces with other features

Exact names, so the parallel plans fit (the plans of 001–004 were reconciled; "decided" names are adopted by
the other plan). Build order: 001, 002, 003, 004.

### 004 needs

| From | Need |
|---|---|
| **001** | `auth_sessions` is the sign-in table, so `sessions` is 003's (decided). `app.begin_job(school_id)` and `app.active_school_ids()` for the dispatch-table jobs and queue consumers. `HomeSection.id` values `registers_due`, `uncovered_sessions`, `cover_desk`, `next_session`, `my_attendance` and `children`, which are already in 001's `HomeSection` enum and which 004 **fills** (see "Home sections" below; 004 does not add ids). The permission that reveals any phone number is `contact_visibility`. The `cover_announcements` exception is already in 001's data model (`Permission grant.granted_by`: the cover desk may create that grant scoped to `{group_id}` with a required `ends_at`, audited); 004 only uses it, and 001's grant code must accept it. **An invitation with a membership window**: 004 needs a db function `db::invitations::create(person_id, role, starts_on, ends_on, grants)` and a way to set `persons.email` for a staff person with no address, so the cover desk can invite an external substitute for the cover window only (001's `InvitationCreate` has no dates today; this is a 001 change, not a 004 task). `btree_gist` in 001's first migration. `RelationshipProvider` gains `is_cover_coordinator` (004's own addition to the trait, T032). Membership `ends_on` is exclusive. The scheduled handler dispatches from `crates/worker/src/schedule.rs` |
| **002** | `guardian_links (priority, receives_attendance, can_see_charges, is_payer, starts_on, ends_on)`, `contact_numbers` keyed by `person_id` (current row has `ends_on` null) with 002's verification stamp columns, `app.reveal_contact_number(person_id, on)`, `db::relationships::guardians_of`, `RelationshipProvider::{guardian_can_view_child, guardian_receives_attendance}`, `app.student_ids_in_reach` (stub, replaced by 003, extended here), the call sheet (`MbCallSheet`) |
| **003** | `app.lock_session`, `app.session_teacher_of_record` (004 replaces the view), `db::sessions::{cancel, reinstate}`, `RegisterMarksPort` (004 implements `has_marks`), `app.next_teaching_day`, `db::timetable::{free_teachers, teacher_sessions, needs_teacher}`, `staff`/`staff_availability`/`sessions` column names as in data-model "Dependencies", and whole-term session generation (004 never asks for it) |
| **005** | A consumer for `EVENTS_QUEUE` (004 creates the queue) that resolves recipients at delivery (for `absence.reported` by calling `db::absences::report_audience`), the `attendance-visible` inbox item, generic push text, audience rules that accept a group with an active `cover_announcements` grant, and `static/sw/push.js` added to 004's service-worker dispatcher |
| **009** | Component #14 shows the school's mark labels: `ui::attendance` and `MbAttendanceControl` take an optional `labels` parameter (the four marks), because 009's contract has none today (FR-013); 009 #40 for field messages |

### 004 provides

| To | What |
|---|---|
| **003** | The replacement of `app.session_teacher_of_record` (cover appears in teachers' timetables with no 003 change), `db::registers::has_marks` (implements `RegisterMarksPort`), the extension of `needs_teacher` with `absent_uncovered` and of `SessionView.cover`, and calls `app.lock_session(session_id, false)` when a register row is first created and `(session_id, true)` on submit |
| **002** | The extension of `app.student_ids_in_reach` with cover reach for the covered session only, and `family_contact_attempts` (references `contact_numbers (school_id, id)`, `guardians (school_id, id)` and `students (school_id, id)`; 004 never writes `guardian_links`) |
| **005** | `attendance_outbox`, the six event kinds, their `dedupe_key` rules and the message schema on `EVENTS_QUEUE` (payloads carry ids only); `db::absences::report_audience(absence_id)`: the coordinator if one is designated, otherwise all active administrators, plus all directors, which 005 calls at delivery to resolve the audience of `absence.reported`; `static/sw.js` dispatcher and `static/sw/register.js` |
| **007** | The views `absence_evidence_v` and `cover_given_v` |

**Home sections** (001 `HomeSection.id`; every id below is already in 001's enum, so 004 only fills them):
`uncovered_sessions` (director: pending sessions and today's absences), `registers_due` (teacher: own registers due;
director and administrator: registers outstanding school-wide), `cover_desk` (administrator: sessions without a decision;
also shown on a **cover coordinator's teacher home**, whose entry point to the desk it is), `my_attendance` (student), and
the cover badge inside `next_session` and `registers_due` for a substitute. 001's role-home lists name `registers due` for
the teacher and "missing registers" for the director; its administrator list does not name it, so that list needs
`registers_due` added (a 001 change, not a 004 task).

## Clarifications

### Analysis 2026-11-30

- **Removing a substitute is a new cover decision with a reason**, not a separate operation: either `uncovered` (the
  session returns to the desk as uncovered, still needing cover) or `cancelled`. The old assignment ends with cause
  `replaced` and the substitute loses access at once. There is no `removed` end cause.
- **Mode functions are Foundational.** `app.mode_on` and `app.expected_registers` (both modes, the daily anchor rule and
  `due_at`) are created and tested in Phase 2 (T017, T026). User Story 7 is the scope-aware UI (daily register versus
  session) plus the verification of both fixture schools; it adds no SQL.
- **The settings page, with the cover coordinator, belongs to User Story 1** (T050): FR-004 needs a designated coordinator
  from the first absence, and the db functions are Foundational (T035).
- **A register's due time is stamped when its row is created** (`registers.due_at`), so changing the cutoff or grace later
  never rewrites past on-time results.

## Project Structure

### Documentation (this feature)

```text
specs/004-attendance-and-cover/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R19
├── data-model.md        # Phase 1: tables, views, state transitions, sync rules
├── quickstart.md        # Phase 1: validation guide (V1–V34)
├── checklists/          # requirements.md now; performance.md, validation.md and arabic-review.md by the Polish tasks
├── contracts/
│   ├── openapi.yaml     # JSON API used by Android (and by the web island's sync endpoint)
│   └── web-routes.md    # Server-rendered pages, htmx fragments, island and service worker
└── tasks.md             # Phase 2 (/speckit-tasks), not generated here
```

### Source Code (repository root)

004 adds to the 001 layout; it creates no crate.

```text
crates/
├── domain/src/
│   ├── attendance/       # Pure rules: mark, register status, expected registers (daily/per-session),
│   │                     #   correction window, sync merge (last-write per pupil), submit validation,
│   │                     #   effective mark, release rules. No I/O.
│   ├── absence/          # Absence validation, state machine, affected-session derivation, overlap
│   ├── cover/            # Eligibility (free / needs override / blocked), decision rules, conflict rules
│   ├── policy.rs         # (001) gains the actions below; RelationshipProvider gains cover and register reach
│   └── events.rs         # Event kinds and payloads emitted to the outbox (consumed by 005)
├── db/src/
│   ├── registers.rs      # Roster, register fetch, sync batch (pipelined), corrections, release
│   ├── absences.rs       # Report, confirm, withdraw, amend, list, affected sessions
│   ├── cover.rs          # Desk, options (one query with 003 availability), decide, history
│   ├── attendance_settings.rs  # Settings, mode-period reads, cover coordinator designation (US1; Foundational db layer)
│   ├── contact.rs        # Contact attempts (reads 002 numbers through its reveal function)
│   ├── outbox.rs         # Outbox writes (same transaction), sweep, mark processed
│   └── relationships/cover.rs  # 004's part of RelationshipProvider (`is_cover_coordinator`), the cover extension of
│                                #   `app.student_ids_in_reach`, register reach (002 owns family.rs, 003 teacher.rs)
├── app/
│   ├── src/web/{teacher,office,family}/attendance/   # Page handlers (see web-routes.md)
│   ├── src/api/{registers,absences,cover,attendance}.rs   # JSON handlers over the same db functions
│   └── templates/attendance/                          # Askama: register, absences, cover desk, outstanding, family
└── worker/src/{events.rs,schedule.rs}  # EVENTS_QUEUE producer helpers; jobs `outbox_sweep` (every tick) and
                                         #   `register_syncs_purge` (02:00 UTC tick) registered in the dispatch table
migrations/
├── NNNN_attendance_settings.sql   # attendance_settings, attendance_mode_periods, cover_coordinators, triggers on schools
├── NNNN_absence_and_cover.sql     # teacher_absences, cover_decisions, cover_assignments, guards, views
├── NNNN_registers.sql             # registers, attendance_marks, attendance_corrections, register_syncs,
│                                  #   student_attendance_effective, app.expected_registers, grants
└── NNNN_contact_events_outbox.sql # family_contact_attempts, attendance_outbox, purge function
locales/                           # ar.ftl gains attendance-*, absence-*, cover-*, register-*, contact-*, problem-*
static/
├── js/register.js                 # The offline register island (≤ 6 KB gzip)
├── js/contact.js                  # The `tel:` beacon island (≤ 0.5 KB gzip), call sheet and absent list only
├── sw.js                          # Dispatcher: `importScripts('/static/sw/register.js')` (005 adds `sw/push.js`)
└── sw/register.js                 # The offline-register module, ≤ 3 KB gzip
tools/seed/                        # Extended by 004's own tasks with its fixtures (see quickstart "Fixture additions")
spikes/register-budget/            # The budget spike of research R16 (T003)
tests/
├── access/tests/attendance_*.rs   # Access matrix, tenant isolation, immutability, cover reach
├── e2e/attendance-*.spec.ts       # Register (online/offline), cover desk, family view, RTL
├── e2e/budget.spec.ts             # JS budget: register island, service worker, contact island, 30 KB page total
└── fixtures/attendance/           # The recorded offline scenario shared by Rust, Playwright and Android
android/app/src/main/java/com/manbitna/app/   # 18 screens and sheets in all
├── attendance/                    # MyRegistersScreen, RegisterScreen, CorrectionSheet; sync engine, local store (Room), prefetch worker  (3)
├── absence/                       # ReportAbsenceScreen, MyAbsencesScreen, AbsencesScreen, AbsenceDetailScreen  (4)
├── cover/                         # CoverDeskScreen, CoverOptionsSheet, CoverHistoryScreen  (3)
├── followup/                      # OutstandingRegistersScreen, ReleaseQueueScreen, AbsentPupilsScreen, CallSheet, PupilAttendanceScreen  (5)
├── family/                        # ChildAttendanceScreen, MyAttendanceScreen  (2)
└── admin/attendance/              # AttendanceSettingsScreen  (1)
```

**Structure Decision**:
- **Reuse, do not add.** 004 is domain rules plus SQL plus pages in the crates 001 created. The only
  new runtime pieces are the queue producer helpers and two jobs in the dispatch table of the existing `worker` crate.
- **One code path per operation.** The web pages, the web island's sync endpoint and the JSON API all
  call the same `db` functions, so the offline protocol is tested once and both clients exercise it.
- **Settings with the cover coordinator are User Story 1** (the page, API and Android screen exist from the first absence).
- **Offline code is isolated.** The island and the Android sync engine implement the same protocol
  (data-model.md "Sync rules"); contract tests replay one recorded scenario through both.

## Amendment 2026-12-29: no mark lost or overwritten (FR-026 to FR-030)

- The compare-and-set lives in `domain::attendance::decide_merge`, so the web, the apps and MCP share it. No
  migration: `from_mark` is part of the request, not of the stored mark.
- `MyRegisterItem::view` is the one definition of to do, upcoming, closed and sent; the list, Home, the badge
  and the JSON read it. The range starts at the first day still inside the correction window, which counts
  teaching days and can be older than `OVERDUE_LOOKBACK_DAYS`.

## Amendment 2026-12-29: an unanswered call keeps the family on the list (FR-031)

One rule, `db::contact::to_call_sql`, decides who is still to be called; the list's views, the JSON field
`contact.concluded` and the menu count all read it. The web call sheet carries the attendance entry
(`mark`, then `attendance_mark_id`), so a call from a past day's list belongs to that day. No migration.

## Amendment 2026-12-29: one short flow for an absent teacher (FR-041 to FR-043)

- The late rule needs the affected sessions, so `db::absences` computes "an affected session has started" and
  passes it to `domain::absence`; the table check of `teacher_absences` no longer requires `late_reason`.
- An office entry is confirmed in the same transaction as its report. Both history records are kept.
- The options answer carries `change_reason_required`, `late` and the absence's status; the page and the apps show
  the field from it instead of guessing.
- `db::cover::decide` refuses a cancellation from anyone outside the direction, so every channel answers 403.

## Complexity Tracking

| Choice | Why needed | Simpler alternative rejected because |
|---|---|---|
| Room and WorkManager on Android (two AndroidX libraries) | The constitution requires registers to work offline, stored on the phone and synced in the background. Room gives a transactional local store with migrations; WorkManager gives guaranteed deferred work with a network constraint, back-off and process-death survival. Together well under 1 MB. | A hand-written file store loses atomicity on process death; a foreground service is battery-hostile and is killed on low-end phones. |
| Service worker and IndexedDB in the web island | The same requirement on the web (installed web app for iPhone users and desktop office staff). Cache Storage holds the roster pages for today and tomorrow; IndexedDB holds the queue. About 9 KB gzip in total, no library. | Online-only web registers contradict the constitution; a library such as Workbox is larger than the whole budget. |
| A transactional outbox plus a queue consumer | Notifying guardians, the coordinator and substitutes must not run inside the request (10 ms CPU, constitution). The outbox makes the event durable in the same transaction; the queue delivers in chunks of 25; the 10-minute `outbox_sweep` job re-enqueues lost messages. | Enqueuing directly from the request can lose events if the Worker dies after commit, and doing delivery inline breaks the CPU budget. |
| Append-only corrections and decisions instead of edit-in-place with an audit diff | Constitution IV requires linked correction records, and the offline protocol needs a compare-and-set on the previous mark. | Audit-diff-only history cannot answer "what did the guardian see on Tuesday" and makes conflicts invisible. |
| Effective-dated attendance mode (`attendance_mode_periods`) | 001 stores one current `attendance_mode`; past expected-register counts must not change when a school switches mode. | Reading the current mode for old dates would rewrite history. |
