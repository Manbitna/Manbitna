# Data Model: Student and Family Records

**Feature**: 002-student-family-records | **Date**: 2026-11-30 | **Research**: [research.md](research.md)

## Conventions

All of 001's data-model "Conventions" apply and are not repeated: UUIDv7 keys, `timestamptz` in UTC,
`school_id` on every tenant table, `ENABLE` + `FORCE ROW LEVEL SECURITY` with
`school_id = app.current_school_id()`, `UNIQUE (school_id, id)` (every table except
`student_number_counters`, which has no `id`), composite foreign keys, no hard deletes, and an `audit_events` row written in the same transaction by `crates/db/src/audit.rs`.

002 adds:

- **Date ranges are half-open**: `[starts_on, ends_on)`. `ends_on` is the first day the row no
  longer applies; `NULL` means open. Rows with `ends_on` set also carry `ended_reason`. Dates are
  school-local dates (001 R13); the request date is passed to SQL as a parameter.
- **Same-day supersession**: a period or number replaced on the day it began is closed with
  `ends_on = starts_on`. That is an empty range: it is never current, it cannot overlap anything,
  and it stays in the history with its actor and reason (constitution IV: nothing is edited or
  deleted). Every `CHECK` below therefore reads `ends_on >= starts_on`.
- **Extension**: the exclusion constraints below use `btree_gist`, which is created by 001's first migration;
  002 relies on it and does not create it (justified in plan Complexity Tracking).
- **Naming**: `sessions` in the later features means 003's dated class meetings; 001's sign-in table is
  `auth_sessions`. 002 refers to neither.
- **Append-only tables** reject `UPDATE` and `DELETE` with the same trigger as `audit_events`
  (`student_status_changes`).
- **Extends 001**: 002 reads `persons`, `memberships`, `permission_grants` and `schools.phone_region`
  (created by 001, T018), and writes `persons` through `db::persons`. It changes no column of them
  and adds none to `schools`.

## Enumerations

| Type | Values |
|---|---|
| `sex_kind` | `male`, `female` |
| `student_status` | `applicant`, `enrolled`, `withdrawn`, `graduated` |
| `guardian_relationship` | `mother`, `father`, `grandmother`, `grandfather`, `aunt`, `uncle`, `sibling`, `legal_guardian`, `other`, `self` |
| `contact_language` | `ar`, `fr`, `en` |
| `verification_document` | `id_card`, `family_booklet` |
| `duplicate_status` | `distinct`, `duplicate_archived` |
| `import_status` | `uploading`, `analysed`, `applying`, `completed`, `cancelled` |
| `import_source` | `csv`, `xlsx` |
| `import_date_format` | `auto`, `dmy`, `mdy`, `ymd` |
| `import_row_status` | `pending`, `ready`, `needs_review`, `error` |
| `import_decision` | `create`, `skip` |
| `import_outcome` | `pending`, `created`, `skipped`, `failed` |

## Entities

### Student (`students`, tenant)

A learner. The name, Latin spelling and search column are on the student's `persons` row (research
R1).

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| person_id | uuid | FK `(school_id, person_id)`; `UNIQUE (school_id, person_id)` |
| school_number | text | The school ID. `^[A-Za-z0-9._/-]{1,20}$`; `UNIQUE (school_id, school_number)`; entered or generated (R8); Arabic-Indic digits stored as Western |
| sex | sex_kind | Required. Used only for Arabic wording and group organisation (FR-002) |
| date_of_birth | date | Required; between 1930-01-01 and today. A warning (not an error) when the age is under 2 or over 25 for a non-adult learner |
| adult_learner | boolean | Default false. When true, the learner is their own contact and payer (R12) |
| status | student_status | Default `applicant`; the status **today** (R9) |
| status_since | date | `effective_on` of the latest status change |
| created_by | uuid | Membership |
| created_at, updated_at | timestamptz | |

- **Name rule** (persons): at least one of `name_ar`, `name_latin`; stored exactly as entered
  (FR-003). A Latin-only name is allowed; the Arabic name is completed later.
- **Indexes**: `(school_id, status)`, `(school_id, date_of_birth)`.
- **Guardian rule** (domain, checked in the same transaction): activating a non-adult student
  (`applicant → enrolled`, or re-enrolling) needs a current guardian link. Ending the last current
  link of an enrolled non-adult asks for `confirmations.leave_without_guardian`; the student then
  appears under the attention filter `no_guardian`. There is no database trigger, because the
  acknowledged state is legitimate.
- **State** (every arrow writes a `student_status_changes` row):

  ```text
  applicant ──(activate: needs a guardian or adult_learner)──▶ enrolled
  applicant ──(declined)──▶ withdrawn
  enrolled  ──▶ withdrawn | graduated        (archived: leaves rosters and work lists)
  withdrawn | graduated ──(re-enrol, same record)──▶ enrolled
  ```

- **Derived: enrolment period** (view `student_enrolment_periods`): each change to `enrolled`
  paired with the next change away from it gives `(student_id, started_on, ended_on?,
  end_status?)`.

### Guardian (`guardians`, tenant)

An adult responsible for one or more students. The name and optional email are on the guardian's
`persons` row.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| person_id | uuid | FK `(school_id, person_id)`; `UNIQUE (school_id, person_id)` |
| contact_language | contact_language | Default `ar` |
| identity_verified_at | timestamptz? | Set with the two columns below, or none (CHECK) |
| identity_verified_by | uuid? | Membership |
| identity_verification_document | verification_document? | Never the document number (R4) |
| merged_into | uuid? | The guardian of the same school this duplicate was merged into (FR-026). Set once, never to itself; a merged guardian is not offered in searches, number matches or imports and takes no new link |
| created_by | uuid | Membership |
| created_at | timestamptz | |

- A guardian with no current link is kept (never deleted); it simply appears under no student.
- The registered phone is in `contact_numbers`; the relationship to each child is in
  `guardian_links`.

### Contact number (`contact_numbers`, tenant)

A person's registered phone number, as a history of rows (R3). Keyed by `person_id`, so a guardian's number,
an adult learner's own number and 003's staff numbers use the same table, the same verification stamp columns and
the same permission (`contact_visibility`). 003 therefore depends on 002 for phone numbers: it writes a staff
number through `db::numbers::change_number(person_id, …)` and reads it through `app.reveal_contact_number`. The
current number of a person is the row with `ends_on` null.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| person_id | uuid | FK `(school_id, person_id)` |
| number_e164 | text | CHECK `^\+[1-9][0-9]{7,14}$`; normalised by `domain::phone` |
| starts_on | date | Today when entered or changed |
| ends_on | date? | Set when replaced |
| ended_reason | text? | Required when `ends_on` is set (e.g. "رقم جديد") |
| verified_at, verified_by | timestamptz?, uuid? | `verified_by` is a membership; set together |
| verification_document | verification_document? | Set with the stamp |
| created_by | uuid | Membership |
| created_at | timestamptz | |

- **Constraints**: `EXCLUDE USING gist (school_id WITH =, person_id WITH =, daterange(starts_on,
  ends_on) WITH &&)` allows one current number per person. `CHECK (ends_on IS NULL OR ends_on >=
  starts_on)` (same-day supersession, see Conventions).
- **Lookup**: index `(school_id, number_e164)`. The same number on two persons is allowed (shared
  family phone); creating that is a confirmed action (`shared_phone`).
- **Changing a number** ends the current row and inserts a new, unverified row in one transaction.
  The old row stays readable in the history.
- **State**: `unverified ──(desk check)──▶ verified`; a change always starts at `unverified`.
- **Referenced by** feature 004: `family_contact_attempts.contact_number_id` has the composite foreign key
  `(school_id, contact_number_id)` → `contact_numbers (school_id, id)` (a reference, never the digits).

### Guardian link (`guardian_links`, tenant)

One **period** of the relationship between one guardian and one student (R2). Several rows over
time make up the link's history.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| guardian_id | uuid | FK `(school_id, guardian_id)` |
| student_id | uuid | FK `(school_id, student_id)` |
| relationship | guardian_relationship | `self` only when the guardian's person is the student's person (trigger) |
| priority | smallint | ≥ 1; the server keeps the current links numbered 1..n |
| receives_attendance | boolean | Default true. Read by 004 and 005 (FR-005) |
| can_see_charges | boolean | Default false. Extends 006 visibility to a non-payer |
| is_payer | boolean | Default false. The accountable payer; several are allowed (006 decides how to split) |
| starts_on | date | May be in the past only for the first period |
| ends_on | date? | Exclusive; set by a change or an end |
| reason | text | Why this period exists (`enrolment`, `import`, or the change reason). ≥ 3 characters |
| ended_reason | text? | Required when `ends_on` is set |
| verified_at, verified_by, verification_document | | Stamp for the relationship and payer role (R4). Copied to the next period unless the relationship changed: the stamp says who the person is to the child, and a change of payer or charges flags does not alter that (amended 2026-12-29, FR-028) |
| created_by | uuid | Membership |
| created_at | timestamptz | |
| ended_by | uuid? | Membership |

- **Constraints**: `EXCLUDE USING gist (school_id WITH =, guardian_id WITH =, student_id WITH =,
  daterange(starts_on, ends_on) WITH &&)`; `CHECK (ends_on IS NULL OR ends_on >= starts_on)`.
- **Indexes**: `(school_id, student_id, starts_on)`, `(school_id, guardian_id)`.
- **Current on date D**: `starts_on <= D AND (ends_on IS NULL OR D < ends_on)`. Every access check
  and every list uses this predicate with the school-local date (constitution III: re-checked at
  read time).
- **Timeline example** (payer change from 1 September 2027):

  ```text
  father → Amin:   [2026-09-01, 2027-09-01) payer      [2027-09-01, ∞) not payer
  mother → Amin:   [2026-09-01, 2027-09-01) not payer  [2027-09-01, ∞) payer
  ```

- **Operations** (all audited, reason required):
  - *add* a link: first period, `starts_on` today or earlier;
  - *change* from `effective_on >= today`: ends the current period at `effective_on` and inserts
    the next; a pending future period is replaced by ending it at its own `starts_on` (an empty
    period, see Conventions) and inserting a new one; a period that began today and is changed
    today is closed the same way;
  - *end* at `effective_on >= today`: sets `ends_on`;
  - *reorder*: changes `priority` through *change* from today for the rows that move;
  - *merge* a duplicate guardian (FR-026), today: every period of the duplicate in force or pending is
    closed (today, or at its own start) and copied to the kept guardian, unless the kept guardian has a
    period with that student from today on; then the kept period is changed only when the flags are
    united by confirmation;
  - ending the only payer, or taking the payer flag from them, needs a new payer among the remaining
    guardians (their link is *changed* on the same date to payer and sees charges) or
    `confirmations.leave_without_payer` (FR-028).

### Student status change (`student_status_changes`, tenant, append-only)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| student_id | uuid | FK `(school_id, student_id)` |
| from_status | student_status? | NULL for the first row |
| to_status | student_status | Must follow the state diagram |
| effective_on | date | Not in the future; not before the previous row's `effective_on` |
| reason | text | Required, ≥ 3 characters (the first row: `enrolment`, or `import` for an imported student). Approving an applicant with no reason typed stores `enrolment` (FR-029) |
| changed_by | uuid | Membership |
| created_at | timestamptz | |

A mistaken change is corrected by a new row (for example re-enrolling with the reason "entered in
error"), never by an edit.

### Duplicate candidate (`duplicate_candidates`, tenant)

A reviewed pair of students (R7). Unreviewed pairs are computed, not stored.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| student_a_id, student_b_id | uuid | FKs; `CHECK (student_a_id < student_b_id)`; `UNIQUE (school_id, student_a_id, student_b_id)` |
| basis | text | `name_dob` or `similar_name_dob` |
| detected_via | text | `enrolment` (409 confirmed), `import` (a flagged row created by decision) or `scan` (the review page) |
| status | duplicate_status | `distinct` or `duplicate_archived` |
| reason | text | Required. From a confirmation at enrolment or import the server writes the fixed code `confirmed_distinct_at_enrolment` or `confirmed_distinct_at_import` (shown localised); from the review page, the office's reason of at least 3 characters |
| resolved_by | uuid | Membership |
| resolved_at | timestamptz | |

### Student number counter (`student_number_counters`, tenant)

| Field | Type | Rules |
|---|---|---|
| school_id | uuid | PK |
| next_value | bigint | Default 1; advanced by `app.next_school_number` |

### Import batch (`import_batches`, tenant)

One spreadsheet import (R10). The record stays after the data is purged.

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| file_name | text | As selected; shown in the history (FR-015) |
| source_format | import_source | |
| date_format | import_date_format | Chosen in the mapping step; `auto` refuses ambiguous dates |
| rows_expected | integer | 1–2000 |
| status | import_status | |
| skip_errors | boolean | Set at confirmation |
| rows_ready, rows_needs_review, rows_error | integer | Set by analysis |
| students_created, guardians_created, guardians_linked, links_created, rows_skipped, rows_failed | integer | The FR-015 counts, advanced per applied chunk |
| created_by, created_at | uuid, timestamptz | |
| confirmed_by, confirmed_at | uuid?, timestamptz? | |
| completed_at | timestamptz? | |
| payload_purged_at | timestamptz? | `import_rows.input` was set to NULL |

- **One open batch** (`uploading`, `analysed`, `applying`) per school at a time (partial unique
  index); creating a new one needs the previous to be completed or cancelled.
- **State**:

  ```text
  uploading ──(analyse)──▶ analysed ──(confirm)──▶ applying ──(last chunk)──▶ completed
      ▲                        │                       │
      └──(chunk re-uploaded)───┘                       └──(resume from any session)
  uploading | analysed ──(cancel, or 7 days)──▶ cancelled      (nothing was created)
  ```

### Import row (`import_rows`, tenant)

| Field | Type | Rules |
|---|---|---|
| id, school_id | uuid | |
| batch_id | uuid | FK `(school_id, batch_id)` |
| row_no | integer | Spreadsheet row; `UNIQUE (school_id, batch_id, row_no)` |
| chunk_index | integer | |
| input | jsonb? | Canonical row `{student: {...}, guardians: [...≤3]}` as text values; **NULL after the batch ends**. A phone cell of 8 to 10 bare digits with no `+`, `00` or national `0` is read as a national number whose `0` the spreadsheet dropped (`0555 12 34 56` stored as the number 555123456) |
| student_name_key | text? | `arabic.normalise(name_ar) ‖ ' ' ‖ lower(name_latin)`, computed in Rust; **NULL after the batch ends** |
| guardian_name_keys | text[] | The same key for each guardian slot, computed in Rust. Used for the name-compatibility rule (R10) and as the `persons.name_search` value of created guardians, because set-based SQL never normalises names; **empty after the batch ends** |
| student_dob | date? | Parsed; NULL when invalid; **NULL after the batch ends** |
| guardian_phones | text[] | E.164 numbers of the guardian slots (index for matching); empty when the importer lacks `contact_visibility`; **empty after the batch ends** |
| status | import_row_status | Set by analysis |
| issues | jsonb | `[{code, severity (error|warning), field?, related: {student_id?, row_no?, guardian_id?}}]`; contains no names |
| proposal | jsonb | `{student: create | existing(student_id), guardians: [{slot, action: create|link_existing|link_in_file|create_shared_phone, guardian_id?, row_no?, of_slot?}]}`. `link_in_file` names the first row and slot (`row_no`, `of_slot`) that holds the same guardian, always a slot that creates or links, so apply never follows a chain; apply writes back the guardian it created or linked (`guardian_id`, `new`) so later rows of the file find it |
| group_id | uuid? | The active group whose label the row's «المجموعة» column names, resolved in Rust when the chunk is staged. Not personal data, kept after the batch ends. NULL when the column is empty, unknown or ambiguous |
| decision | import_decision? | Required for `needs_review` rows before confirmation |
| outcome | import_outcome | Default `pending` |
| student_id | uuid? | The created student, or the matched one. The foreign key is `DEFERRABLE INITIALLY DEFERRED`: apply sets the id before it inserts the student, in the same transaction |
| applied_at | timestamptz? | |

- **Issue codes**: errors `name_missing`, `dob_invalid`, `dob_ambiguous`, `dob_serial`, `sex_invalid`,
  `phone_invalid`, `relationship_invalid`, `enrolled_on_invalid`, `school_number_invalid` (not the
  school ID pattern), `school_number_taken`, `school_number_in_file`, `no_guardian`; warnings `possible_duplicate`, `duplicate_in_file`,
  `phone_shared`, `phone_name_mismatch`, `dob_implausible`, `email_in_use` (the email already
  belongs to another person of the school, so the guardian is created without it; R1),
  `group_unknown`, `group_ambiguous`, `group_full` and `group_archived` (the pupil is created without a
  group; the last two are found when the row is applied; FR-024).
- **What apply creates**: a student with status `enrolled` from `enrolled_on` (blank means today; a
  future or unreadable value is `enrolled_on_invalid`), whose first `student_status_changes` row and
  guardian links carry the reason `import`. A row marked `adult_learner` needs no guardian slot: apply
  creates the learner's own guardian and `self` link as in R12, with no number. Any other row without a
  valid guardian slot is the error `no_guardian`. A `possible_duplicate` row created by decision also
  writes a `distinct` `duplicate_candidates` pair per match (`detected_via = import`).
- **Row status**: a row with any error is `error`, except that `dob_ambiguous` (a date such as
  03/04/2015 read under `auto`) puts it in `needs_review` so the preview asks for it; the date
  cannot be guessed, so the only decision it accepts is `skip` (correct the file, or add the student
  by hand). A row with `possible_duplicate`, `duplicate_in_file`, `phone_shared` or
  `phone_name_mismatch` is `needs_review`; the other warnings (`dob_implausible`, `email_in_use`)
  are shown but leave the row `ready`. Decisions (`create`
  or `skip`) are also accepted on `ready` rows.
- **Apply idempotency**: a chunk selects `outcome = 'pending'` rows with `FOR UPDATE SKIP LOCKED`
  and marks them in the same transaction as the inserts. Re-running creates nothing twice; a chunk
  sent for a completed batch creates nothing and returns zero counts.

## Access rules (input to `domain::policy`)

Rows are actions; columns are what 001 calls role plus the grant that changes the answer. "Reach"
for a teacher is `app.student_ids_in_reach` (003); for a guardian the current links on the request
date; for a student their own record. Everything is evaluated on each request (constitution III).

| Action | Director | Administrator | Finance officer | Teacher | Guardian | Student |
|---|---|---|---|---|---|---|
| Search and list students | all | all | with `tuition`: all | in reach | linked children only (family app) | own |
| Student fields: name, school number, status | ✓ | ✓ | ✓ (with `tuition`) | ✓ in reach | ✓ linked | ✓ own |
| Student fields: date of birth, sex | ✓ | ✓ | ✗ | ✗ | ✓ linked | ✓ own |
| Guardian name, relationship, priority | ✓ | ✓ | payers only (with `tuition`) | ✓ in reach | own link only | ✗ |
| Link flags (`receives_attendance`, `can_see_charges`, `is_payer`) | ✓ | ✓ | `is_payer`, `can_see_charges` (with `tuition`) | ✗ | ✗ | ✗ |
| Guardian number, email, verified state (`contact`) | with `contact_visibility` (default) | needs the grant | needs the grant | needs the grant, in reach | ✗ | ✗ |
| Call a guardian | with `contact_visibility` | with the grant | with the grant | with the grant, in reach | ✗ | ✗ |
| Enrol, edit, change status, add/change/end/reorder links | ✓ | ✓ | ✗ | ✗ | ✗ | ✗ |
| Enter or change a number; stamp the number as verified | needs `contact_visibility` | needs the grant | ✗ | ✗ | ✗ | ✗ |
| Verify identity, relationship and payer role (no number involved) | ✓ | ✓ | ✗ | ✗ | ✗ | ✗ |
| Import; review and resolve duplicates | ✓ | ✓ (numbers need the grant) | ✗ | ✗ | ✗ | ✗ |
| Search guardians | ✓ | ✓ | ✗ | ✗ | ✗ | ✗ |

- A shared surname, address or phone number grants nothing (constitution III, FR-015 in 001).
- A teacher's `contact` access also requires reach to the student; a teacher with the grant but no
  reach sees nothing.
- 404 for another school's or unknown ids; 403 for a same-school id outside the caller's reach.

## Personal data inventory

Each field is justified by a spec requirement (constitution, Data Protection). No health,
medical, disability, address, photo or document-number field exists.

| Data | Where | Purpose | Visible to |
|---|---|---|---|
| Student name (Arabic, Latin) | `persons` | Identify the learner (FR-001, FR-003) | By the matrix above |
| School number | `students` | Find the student (FR-001, FR-009) | By the matrix |
| Date of birth | `students` | Duplicate detection (FR-014); age and adult check | Office, guardian, student |
| Sex | `students` | Arabic wording; groups by sex (FR-002) | Office, guardian, student |
| Status and history | `students`, `student_status_changes` | Lifecycle (FR-017–019) | By the matrix |
| Guardian name, optional email | `persons` | Reach the family (FR-005) | Email: `contact_visibility` |
| Registered phone and its history | `contact_numbers` | Call the guardian (FR-005, FR-007, FR-011) | `contact_visibility` |
| Contact language | `guardians` | Language of notices (FR-005) | Office |
| Relationship, priority, three flags | `guardian_links` | Who to call; attendance, charges, payer (FR-005) | By the matrix |
| Verifier, time, document **kind** | verification columns | Evidence of the desk check (FR-008) | Office |
| Import file name, counts | `import_batches` | FR-015 | Office |
| Import payload and derived keys | `import_rows.input`, `student_name_key`, `guardian_name_keys`, `student_dob`, `guardian_phones` | Preview and matching before creation | Importing office staff (numbers only with `contact_visibility`); all erased when the batch ends (R10) |

Retention and the legal gate are in research R13.

## Database functions

| Function | Purpose |
|---|---|
| `app.guardian_student_ids(person_id, on_date)` | Students a guardian person is linked to on that date (SQL, stable, security invoker: RLS applies). Used by the family app and the policy tests |
| `app.student_ids_in_reach(membership_id, on_date)` | Students a teacher may see. 002's migration ships a **stub** returning no rows for teachers; 003 replaces it with teaching-assignment reach; 004 extends it with cover reach for the covered session only |
| `app.reveal_contact_number(person_id, on_date)` | **The only way a callable number leaves the database.** Security invoker (RLS applies). Returns `(contact_number_id, number_e164, verified_at)` for the person's number current on `on_date`, and only when the caller holds an active `contact_visibility` grant (found from `app.current_person_id()` and `app.current_permissions()`, 001's unforgeable request context; no setting is read) or is that person; otherwise it returns no row. Reach to the student or guardian is checked by the calling query. Used by 002's student record and call sheet, 003's staff detail and 004's `tel:` URI |
| `app.next_school_number(school_id)` | Atomic generated school ID (R8) |
| `app.analyse_import(batch_id)` | Set-based matching and issue detection (R10) |
| `app.apply_import_chunk(batch_id, limit)` | Applies the next chunk of rows (what apply creates: Import row) and writes the audit events; returns the counts |
| `app.purge_stale_imports()` | Security-definer; for the current school (set by `app.begin_job`), cancels batches unconfirmed for 7 days and erases `input`, the name keys, the birth date and the phones of ended batches, at most 50 batches per call. Run by the daily job `import_purge`, registered in the dispatch table `crates/worker/src/schedule.rs` and run in the 02:00 UTC tick |

## Audit actions (written by `crates/db/src/audit.rs`)

| Action | Entity | Reason |
|---|---|---|
| `student.created`, `student.updated` | student | updates: required when a field other than a name changes |
| `student.status_changed` | student | required |
| `guardian.created`, `guardian.updated` | guardian | |
| `guardian.merged` | guardian (the duplicate) | required; the kept guardian and the count of links in `changes` |
| `guardian_link.created`, `guardian_link.changed`, `guardian_link.ended`, `guardian_link.reordered` | guardian link | required for change, end |
| `contact_number.added`, `contact_number.changed` | contact number | required for change |
| `guardian.verified` | guardian | document kind in `changes` |
| `duplicate.resolved` | duplicate candidate | required |
| `import.started`, `import.confirmed`, `import.completed`, `import.cancelled` | import batch | counts in `changes` |

`changes` never holds a phone number or an email in clear text: numbers are written as the last four
digits (`…1234`) and emails as `…@domain`, so the audit trail, which the director and administrator
read, does not widen access to contact data. The full history of numbers stays in `contact_numbers`
behind `contact_visibility`. Records created by an import also get `student.created` and
`guardian.created` events carrying the `import_batch_id`.

## Relationships

```text
School 1─* Person 1─0..1 Student 1─* StudentStatusChange
                  │             └─* GuardianLink *─1 Guardian 1─1 Person
                  ├─0..1 Guardian
                  └─* ContactNumber
Student *─* Student (DuplicateCandidate, reviewed pairs)
School 1─* ImportBatch 1─* ImportRow
```

003 adds `group_enrolments` referencing `students(school_id, id)` (002 never writes it; withdrawal and
transfer go through 003's functions) and writes staff numbers into `contact_numbers`; 004 adds `registers`,
`attendance_marks` and `family_contact_attempts` referencing `students (school_id, id)`, `guardians
(school_id, id)` and `contact_numbers (school_id, id)`; 006 reads `guardian_links` through
`RelationshipProvider` and the db function `payers_of`. They plug in without changing this model.
