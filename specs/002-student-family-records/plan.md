# Implementation Plan: Student and Family Records

**Branch**: `002-student-family-records` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-student-family-records/spec.md`

## Summary

Give the school its directory of learners and families, and the relationships every later feature
reads:
- students and guardians as persons of the school, with effective-dated guardian links, payer
  and attendance flags, and a registered phone number with desk verification;
- search by Arabic name (diacritic and letter-variant tolerant), Latin spelling, school ID and
  guardian number, restricted to what the searcher may see;
- a two-tap call from the student record, with the guardian's name and relationship shown first;
- a spreadsheet import with column mapping, a full preview, duplicate and error flags, and a
  recorded outcome;
- a lifecycle (applicant, enrolled, withdrawn, graduated, re-enrolled) that never rewrites history;
- the guardian and student sides of access (`RelationshipProvider`) that 001 left open.

Technical approach (constitution v1.5.1), building on 001's decisions (cited, not repeated; 002
depends on 001's Phases 1-2, including `schools.phone_region`):
- **Data**: nine tenant tables under 001's RLS conventions; students and guardians extend
  `persons` (research R1); guardian links are half-open date periods guarded by an exclusion
  constraint (R2).
- **Access**: the policy matrix of data-model "Access rules"; guardian and student reach evaluated
  inside the reading SQL on every request; teacher reach delegated to 003's SQL function (R6).
- **Import**: parsed and mapped on the client (browser island, Android), staged in 50-row chunks,
  matched and applied by set-based SQL in resumable chunks, so no request exceeds the 10 ms CPU
  budget and no Queue is needed (R10).
- **Both clients**: every function has a JSON endpoint and a native Android screen; the Worker holds
  every rule.

## Technical Context

**Language/Version**: as 001 (Rust stable 1.97+, Kotlin 2.x, SQL for PostgreSQL 17).

**Primary Dependencies**:
- No new Rust crates and no new Kotlin libraries. CSV parsing and XLSX reading are written in
  about 150 lines per client (plain JavaScript with the browser's `DecompressionStream`; Kotlin with
  `java.util.zip` and `XmlPullParser`).
- PostgreSQL extensions: `pg_trgm` and `btree_gist` (exclusion constraints on uuid plus date range). Both
  are created by 001's first migration and are available on Neon; 002 relies on them and creates neither.

**Storage**: PostgreSQL 17 on Neon through Hyperdrive (001 R1–R3). Nothing in R2: uploaded
spreadsheets are read on the client and never stored.

**Testing**: as 001, plus the 002 access-matrix and isolation cases, a 20-name Arabic search
sample, import fixtures run through both client parsers, an architecture test for the use of `sex`,
and statement counting per endpoint (research R15).

**Target Platform**: as 001.

**Project Type**: Web service + server-rendered web app + native Android app (as 001).

**Performance Goals**: at most 5 ms CPU and 5 statements for common requests, hard limit 10 ms.

| Request | Statements (incl. BEGIN, `begin_request`, COMMIT) | Notes |
|---|---|---|
| Directory search page | 5 | One SQL statement matches students and guardians and computes attention flags; one more counts the views (046) |
| Student record | 5 | Record, links and numbers in one statement; groups from 003 in a second |
| Enrol student with guardians | 6 | Duplicate and shared-phone check, then one CTE statement for every insert, then audit |
| Change, end or verify a link | 5 | One statement, then audit |
| Import chunk upload (50 rows) | 5 | One `unnest` insert |
| Import analyse / apply chunk | 5 / 6 | Set-based SQL functions; the Worker does no per-row work |
| Child profile (guardian) | 4 | Relationship predicate and data in one statement |

**Constraints**: Workers Free (10 ms CPU, 50 subrequests; only the database is called), Hyperdrive
100k queries/day. A pilot import of 500 rows costs about 25 requests (10 uploads, analyse, decisions,
confirm, 10 apply chunks) and about 130 statements. At most 2,000 rows per batch. Strict tenant isolation, Arabic-first RTL, fictional data only until the legal gate of
research R13 is recorded.

**Scale/Scope**: pilot school ~300–600 students, ~600–1,000 guardians; 31 API operations; about 25
web routes (directory, record, enrolment, guardians, duplicates, import); 9 tables; about 16
Android screens.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / section | How this plan complies | Status |
|---|---|---|
| I. Arabic first, RTL | Fluent keys under `students-*`, `guardians-*` and `import-*`, Arabic first. Names stored as entered; search through `crates/arabic` (research R5). Numbers, emails and school IDs in LTR isolates; digits follow the school setting; the phone field accepts Arabic-Indic digits. Relationship and status words are gendered from the student's sex through Fluent (001 R10). Arabic review is part of done (V22) | ✅ |
| II. One school, one tenant | Every table carries `school_id` with FORCE RLS and composite foreign keys. No cross-school match: duplicate, phone and import matching run inside one school. Import staging is tenant data. The same number in two schools is a fixture (V17). New tables join the T033 isolation suite | ✅ |
| III. Access follows relationships | The matrix in data-model "Access rules"; guardian links evaluated on the request date inside the reading SQL; teacher reach through 003; `contact_visibility` gates every number. Shared surname, address or phone grants nothing (imports link a guardian by phone only when the names are compatible, R10). Negative tests: unrelated child, sibling under another payer, link ended yesterday, link not yet started, teacher outside reach, teacher without the grant, guardian seeing a co-guardian, other school | ✅ |
| IV. History preserved | Links and numbers are dated rows; status is an append-only table; nothing is hard-deleted; a mistake is a new row with a reason. Audit written in the same transaction for every change (data-model "Audit actions"); audit never holds clear numbers or emails | ✅ |
| V. Money ledger | No money in 002. Payer and `can_see_charges` are exposed to 006 through `RelationshipProvider`; 002 never reads a charge | ✅ n/a |
| VI. Configured per school | 001's setting `schools.phone_region` (default `DZ`) drives number parsing and display; a region missing from the table of `domain::phone` accepts only international numbers. Digits, dates and months follow the school. The two fixture schools differ on region, digits and on whether the administrator holds `contact_visibility`. Relationship and status labels live in the catalog, not in code | ✅ |
| VII. Phone-first | Directory, record, call and import work on a phone; the call is two taps; the office forms are single-column on phones; tables become rows below 600 px. "The office can always call the registered guardian" holds for every holder of `contact_visibility` (the director by default, desk staff by grant: see Risks); a number is never in a notification | ✅ |
| VIII. Pilot-first simplicity | One current number per guardian; no merge tool; no future-dated status; no Queue; no new Rust crate. Two extra mechanisms are justified in Complexity Tracking | ✅ |
| Data protection | Field inventory with a spec justification for each (data-model); no health, address, photo or document number; sex used only for wording and groups (architecture test); import payload and its derived keys (names, birth date, numbers) erased when the batch ends; retention proposed and the legal gate recorded (research R13); no exports | ✅ (retention figure and legal gate still to be confirmed by the school) |
| Technology constraints | Same stack. CPU and statement budgets above, measured in V21. Import work is client-side plus chunked SQL. JS: the import island is ≤ 6 KB compressed beside htmx. **Android parity**: every web function has an API operation and a native Android screen (table below); nothing is web-only. Free tiers only | ✅ |
| Infrastructure as code | No new cloud resource, no new queue and no new cron trigger: the daily `import_purge` job is registered in the scheduled-handler dispatch table `crates/worker/src/schedule.rs` under the single `*/10 * * * *` trigger (001 R15) | ✅ |
| Spec-driven workflow | Spec → plan → tasks → analyze → implement. Tests required for isolation, access, audit and RTL (research R15) | ✅ |

**Gate result**: PASS. No unjustified violations. Open items are recorded as risks in
[Risks](#risks), not as violations.

**Post-design re-check (after Phase 1)**: PASS. Every new table is under RLS; the API exposes no
cross-school listing; contact data is absent, not masked, without the grant; advisory conflicts
write nothing; the import purges personal payload at the end of the batch; the contracts add 31
operations that mirror the web functions one to one.

## Interfaces with other features

Exact names so the parallel plans fit (the plans of 001-004 were reconciled; names marked as decided are
adopted by the other plan). "002 provides" is what this plan defines; "needs" is what 002 asks of another
feature. Build order: 001, 002, 003, 004. 002 is built first, so what it needs from 003 and 004 is reached
through ports and stubs that those features replace.

### 002 provides

- **Tables** (canonical): `students`, `guardians`, `guardian_links`, `contact_numbers`,
  `student_status_changes`, plus `duplicate_candidates`, `student_number_counters`,
  `import_batches`, `import_rows`. Every one except `student_number_counters` has `UNIQUE (school_id, id)`. Foreign keys from other
  features use `(school_id, student_id)` → `students` and `(school_id, guardian_id)` → `guardians`.
- **Convention**: every date range is half-open, `[starts_on, ends_on)`; "current on D" means
  `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`; D is the school-local date passed as a
  parameter. 003, 004 and 006 use the same (decided).
- **`RelationshipProvider`** (the trait 001 T060 declares in `domain::policy`). 002 implements the
  guardian and student methods in `crates/db/src/relationships/family.rs` (the directory
  `crates/db/src/relationships/` also holds 003's `teacher.rs` and 004's `cover.rs`):

  | Trait method | Used by |
  |---|---|
  | `guardian_can_view_child(person_id, student_id, on) -> bool` | 001 child page, 004, 005 |
  | `guardian_can_see_charges(person_id, student_id, on) -> bool` (payer **or** `can_see_charges`) | 006 |
  | `guardian_receives_attendance(person_id, student_id, on) -> bool` | 004, 005 |
  | `student_owns_record(person_id, student_id) -> bool` | 001 student role |

  The other trait methods are 003's `teacher_reaches_group` and `teacher_reaches_student` and 004's
  `is_cover_coordinator`. The **data queries** are not trait methods; they belong to the db layer
  (`crates/db/src/relationships/family.rs`, called directly): `guardian_children(person_id, on) ->
  Vec<LinkedChild>` (001 child chooser, 005 inbox filter), `guardians_of(student_id, on) ->
  Vec<GuardianLinkView>` in priority order with the contact only if the caller holds
  `contact_visibility` (004 calls, 005 audiences) and `payers_of(student_id, on) -> Vec<PersonId>` (006
  charge generation).
- **SQL functions**: `app.guardian_student_ids(person_id, on)`; a stub of
  `app.student_ids_in_reach(membership_id, on)` that 003 replaces with teaching-assignment reach and 004
  extends with cover reach for the covered session only; `app.reveal_contact_number(person_id, on)`, the
  only function that returns a callable number and only to a holder of `contact_visibility` (or the person
  themselves), used by 002's record and call sheet, 003's staff detail and 004's `tel:` URI;
  `app.next_school_number`.
- **Phone numbers for everyone**: `contact_numbers` is keyed by `person_id`, so 003's staff numbers use it
  too (003 depends on 002 for numbers): `db::numbers::change_number(person_id, number, reason)` and
  `domain::phone` are shared.
- **Ports 002 calls** (traits in `crates/domain/src/ports.rs`, the one file for ports that cross
  features; 002 creates it, 003 adds `RegisterMarksPort` to it; implemented by 003, no-ops until then):
  `EnrolmentPort::list_for_student(student_id)` (returning `EnrolmentSummary` values, a struct 002
  declares beside the trait: the fields of 003's `Enrolment` without the student fields) and
  `EnrolmentPort::end_enrolments_for_student(student_id, effective_on, reason)`. 003 implements them with
  `db::groups::enrolments_for_student` and `db::groups::end_enrolments_for_student`. **002 never writes
  `group_enrolments`**; a transfer is 003's action (`db::groups::transfer`, `POST /group-enrolments/transfer`),
  called from the student record's Groups tab.
- **UI reuse**: the call sheet (a web partial and `MbCallSheet`) is reused by 004 for absence
  entries. It lets the caller add attributes to the `tel:` link (004 adds `data-attempt`) and, on
  Android, pass an `onBeforeDial` callback (004 logs the attempt first).
- **Re-exports**: `crates/db/src/relationships/mod.rs` re-exports `family::*`, so other features call
  `db::relationships::guardians_of` and `guardian_children`.
- **Home sections**: fills 001's `enrolment_queue` (administrator, director) and the `children`
  names of the guardian home.

### 002 needs

- **From 001**:
  1. `schools.phone_region char(2) NOT NULL DEFAULT 'DZ'`, created by 001 (001 T018, data model
     `School.phone_region`, settings contract `SchoolSettings.phone_region`). 002 only reads it and
     has no migration step for it; 001 validates the value as two capital letters, and the region
     table lives in `domain::phone` (a region not in the table accepts only international numbers).
     Optional for 001: show the field on its settings form.
  2. `crates/db/src/persons.rs` helper `insert_person(name_ar, name_latin, email)` and
     `update_person_names(...)` that compute `persons.name_search`; and `audit_many(...)` in
     `crates/db/src/audit.rs` for set-based audit writes.
  3. `domain::policy` actions to add for the 002 matrix (listed in data-model). The
     `RelationshipProvider` trait in `crates/domain/src/policy.rs` already has the method names this plan
     uses (`guardian_can_view_child`, `guardian_can_see_charges`, `guardian_receives_attendance`,
     `student_owns_record`, `teacher_reaches_group`, `teacher_reaches_student`,
     `is_cover_coordinator`). The permission that reveals any phone number is `contact_visibility`; the
     sign-in table is `auth_sessions`; `HomeSection.id` values `enrolment_queue` and `children` are
     already in 001's list. 001's data model calls `persons.name_search` "generated"; 002 relies on it
     being a stored column written by `db::persons` (and by 002's import with a key computed in Rust).
  4. 001's `GET /admin/people` must omit `email` for persons who are guardians unless the viewer
     holds `contact_visibility` (FR-012 in 002).
  5. Security-definer mechanism of 001 R3 reused by `app.purge_stale_imports()`, entered through 001's
     `app.begin_job(school_id)` and `app.active_school_ids()` by the daily job `import_purge`, which 002
     registers in the dispatch table `crates/worker/src/schedule.rs` (one `*/10 * * * *` cron trigger per
     Worker; the job runs in the 02:00 UTC tick).
  6. `ChildSummary` (001 openapi) already has `status` (so a withdrawn child can be shown as such) and
     `is_payer`; 002 fills them: `status` is the student's status, `is_payer` the current link flag. No
     001 amendment is needed.
  7. Optional: invitations of guardians and students keep using 001 `POST /admin/invitations`
     (needs `manage_roles`). A guardian with no email cannot sign in (email-code sign-in only): a
     pilot risk, not a 002 change.
- **From 003**: `app.student_ids_in_reach(membership_id uuid, p_on date) RETURNS SETOF uuid`
  (security invoker; teaching-assignment reach, replacing 002's stub; 004 then adds cover reach);
  `group_enrolments` with `(school_id, student_id)` → `students`, `starts_on`, `ends_on` (half-open);
  `db::groups::{enrolments_for_student, end_enrolments_for_student, transfer}` behind `EnrolmentPort`
  (the response of `GET /students/{studentId}/enrolments` is 003's `Enrolment` schema; 002's
  `GroupEnrolmentSummary` and `EnrolmentSummary` are the same fields without the student ones: `id`,
  `group_id`, `group_label`, `programme_name`, `starts_on`, `ends_on`, `ended_reason`); rosters that also
  require `students.status = 'enrolled'`; the **transfer action** (FR-016) and its endpoint, wired to the
  student record's Groups tab; the teacher side of `RelationshipProvider` (`teacher_reaches_group`,
  `teacher_reaches_student`). A withdrawal dated in the past ends enrolments at `max(effective_on, today)`.
- **From 004**: use `db::relationships::guardians_of` and the 002 call sheet for family contact;
  `family_contact_attempts` references `contact_numbers (school_id, id)`, `guardians (school_id, id)` and
  `students (school_id, id)` with composite foreign keys; 004 never writes `guardian_links`.
- **From 006**: derive the payer of a charge with `payers_of(student, charge_date)`; never write
  `guardian_links`; a payer change is a 002 operation with an effective date. The adult learner's
  `self` link needs a `guardian` membership for the family-app statement.
- **From 009**: a file picker component, `ui::file_picker(name, label, accept, help?)` and
  `MbFilePicker(label, accept, onPicked)` (web `<input type="file">` with a styled label; Android
  document picker). It is **not** in 009's component contract yet and does not block 002: the import
  page uses a plain `<label>` and `<input type="file">` (and the Android wizard the system document
  picker directly) until 009 adds it. Everything else is composed from existing components (#1, #4,
  #7–#13, #16, #18, #21–#24, #26, #30–#31, #33–#38, #40). Two small limits are accepted: #24 offers
  no workflow kinds beyond `neutral`, so 002's chips (status, verified, import row state) are
  `neutral` with the word, and #9 has no `min` date, so "not before today" is enforced by the server.

## Parity: web function, API, Android screen

| Function | Web (web-routes.md) | API operation | Android screen (`android/app/src/main/java/com/manbitna/app/…`) |
|---|---|---|---|
| Search and filter the directory | `GET …/students` | `GET /students` | `students/StudentDirectoryScreen` |
| Enrol a student with guardians | `…/students/new` | `POST /students` | `students/EnrolStudentScreen` |
| Student record and tabs | `…/students/{id}` | `GET /students/{id}`, `/history`, `/guardians` | `students/StudentRecordScreen` |
| Edit a student; change status | `…/edit`, `…/status` | `PATCH /students/{id}`, `POST …/status` | `students/EditStudentScreen`, `students/StatusSheet` |
| Call a guardian | call sheet | (uses the record's `contact`) | `students/CallSheet` (`ACTION_DIAL`) |
| Add, change, end, reorder links | `…/guardians/*` | `POST …/guardians`, `…/change`, `…/end`, `…/reorder` | `students/LinkSheets` |
| Guardian search, record, correct | `…/guardians` | `GET /guardians`, `/guardians/{id}`, `PATCH` | `guardians/GuardianListScreen`, `GuardianRecordScreen` |
| Change number; desk verification | `…/number`, `…/verify` | `POST …/number`, `POST …/verify` | `guardians/NumberSheet`, `guardians/VerifySheet` |
| Reuse a person as guardian | add-guardian sheet | `GET /guardian-candidates` | `guardians/AddGuardianSheet` |
| Duplicates | `…/students/duplicates` | `GET /student-duplicates`, `POST …/resolve` | `students/DuplicatesScreen` |
| Import | `…/students/import*` | `student-imports` operations | `imports/ImportWizardScreen` (file read with the document picker, parsed on the phone), `imports/ImportHistoryScreen` |
| Family: child profile; own profile | `…/guardian/child/{id}`, `…/student/profile` | `GET /children/{id}`, `GET /me/student` | `family/ChildProfileScreen` |
| Enrolment queue on the office home | 001 home section | 001 `GET /home` | 001 home screens |

## Project Structure

### Documentation (this feature)

```text
specs/002-student-family-records/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R15
├── data-model.md        # Phase 1: tables, access rules, audit actions
├── quickstart.md        # Phase 1: validation guide
├── contracts/
│   ├── openapi.yaml     # JSON API used by the Android app
│   └── web-routes.md    # Server-rendered pages, fragments, island endpoints
└── tasks.md             # Phase 2 (/speckit-tasks)
```

### Source Code (additions to 001's layout)

```text
crates/
├── domain/src/
│   ├── students.rs        # Name/ID/date validation, status transitions, guardian-required rule,
│   │                      #   link period operations (add/change/end/reorder), duplicate keys
│   ├── phone.rs           # Normalisation to E.164, region table, display formatting
│   ├── import.rs          # Canonical row validation, date/sex/relationship parsing, issue codes
│   ├── ports.rs           # EnrolmentPort, EnrolmentSummary, NoEnrolments (003 adds RegisterMarksPort)
│   └── policy.rs          # + the 002 actions (data-model "Access rules")
├── arabic/                # + digit parsing (Arabic-Indic → ASCII) if T025 lacks it
├── db/src/
│   ├── students.rs, guardians.rs, links.rs, numbers.rs, status.rs
│   ├── search.rs          # Directory and guardian search; cursor encoding
│   ├── imports.rs         # Batches, chunks, analyse, apply, purge
│   └── relationships/     # mod.rs and family.rs here (guardian and student methods, guardian_children,
│                          #   guardians_of, payers_of); 003 adds teacher.rs, 004 adds cover.rs
└── app/
    ├── src/web/students/  # directory, record, enrolment, links, guardians, duplicates, import
    ├── src/api/students/  # the 31 operations of contracts/openapi.yaml
    └── templates/students/ # Askama templates and the call-sheet partial
migrations/
├── NNNN_students_guardians.sql   # tables, enums, constraints, indexes, RLS, view, functions (no `schools` change)
└── NNNN_student_imports.sql      # import tables and functions (numbers assigned at implementation)
locales/ar.ftl (+ fr, en)         # students-*, guardians-*, import-* keys
static/js/import.js               # Island: read file, map columns, chunk upload, apply loop (≤ 6 KB gz)
tools/seed/                       # + 002 fixtures and fixtures/roster-sample.{csv,xlsx}
tests/
├── access/tests/students_*.rs    # matrix, negative cases, isolation, audit, search, import
├── arch/tests/sex_usage.rs       # FR-002 guard
└── e2e/students/                 # Playwright: directory, enrolment, call sheet, import, RTL shots
android/app/src/main/java/com/manbitna/app/
├── students/                     # directory, record, enrol, status, links, call sheet, duplicates
├── guardians/                    # list, record, number, verify, add-guardian sheet
├── imports/                      # wizard, CSV and XLSX readers, history
└── family/                       # child profile
```

**Structure Decision**: all logic sits in the existing crates; no new crate, binary or service.
The web pages and the API call the same `db` and `domain` functions, so a rule exists once. The
import island and the Kotlin readers only produce canonical rows; they enforce nothing.

## Complexity Tracking

| Choice | Why needed | Simpler alternative rejected because |
|---|---|---|
| Effective-dated guardian link periods with an exclusion constraint (`btree_gist`, created by 001) | "Payer from next term; earlier charges stay with the father" and "who had access when" need a queryable history; overlap must be impossible by construction (research R2) | A mutable row plus the audit log cannot answer "payer on date D" without replaying events |
| Two import parsers (browser JavaScript and Kotlin) producing the same canonical rows | Parsing XLSX on the Worker can exceed 10 ms CPU, and Android must run the import natively (parity). Drift is guarded by shared fixture files in tests (research R10, R15) | Server-side parsing breaks the CPU budget and needs an R2 upload; web-only import breaks parity |
| Two staging tables and set-based SQL functions for analysis and apply | Keeps every request to a few statements and makes apply idempotent and resumable | Per-row inserts from the Worker multiply statements (about 5 per row) and CPU; a single huge transaction has unbounded duration |
| Verification stamps in three tables instead of one table | Identity, number and link change independently (research R4) | One `verifications` table adds a join to the most common read and a table beyond the canonical set |

## Risks

- **Guardians with no email cannot sign in** (001: email-code only; WhatsApp and SMS deferred).
  Phone-only families reach the school but not the app until a no-cost channel exists (001 R4).
- **`contact_visibility` is needed for the number side of the enrolment desk**: an administrator without it can
  enrol names and links and verify identity, relationship and payer role, but cannot enter a number,
  stamp it as verified or call it. The onboarding checklist (008)
  must delegate the grant to desk staff; the fixtures cover both cases.
- **Reads of contact numbers are not audited** (research R6): the control is the permission. If the
  school wants reveal logging, it is a later spec.
- **Retention and the legal gate** (research R13): the retention period for archived students and
  the Law 18-07 transfer authorisation are not decided by this plan. No real roster is imported
  before both are recorded.
- **Import fidelity**: XLSX dates stored as serial numbers and Windows-1256 CSVs are the likely
  failure points. The server flags rather than guesses (R10); the spike must run real-looking
  fictional exports from the school's current tool.
- **Shared-name and shared-number families** (twins, shared family phone): both are advisory by
  design; the office's judgement decides, and the audit records it.
- **Hyperdrive and exclusion constraints**: the exclusion constraints run inside normal
  transactions; the first implementation task (the 001 spike, T009) should include one write to
  `guardian_links` to confirm behaviour under pooling.


## Amendment · One-step office creation

Use the existing directory routes, typed creation forms, tenant-scoped Arabic search and
invitation transaction. Extend the OpenAPI contract before the native clients consume it.
Reuse the existing invitation email port and demo mailbox. There is no new dependency,
schema change or push notification. Display validation and mail outcomes in the existing
localized feedback components. Check unauthorized invitation requests, other-school
search and IDs, shared guardian links, and replay using the same submission identifier.
