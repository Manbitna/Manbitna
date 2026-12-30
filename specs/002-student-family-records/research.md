# Research: Student and Family Records

**Feature**: 002-student-family-records | **Date**: 2026-11-30 | **Plan**: [plan.md](plan.md)

Feature 001 already decided the stack, tenancy, request context, audit and testing approach. This
file does not repeat them (cited as "001 R2" and so on). It resolves what 002 adds. Each item is
in the format **Decision / Rationale / Alternatives considered**. No `NEEDS CLARIFICATION`
remains.

---

## R1. Students and guardians extend `persons`

**Decision**:
- A student and a guardian are each a row in their own table that points at one `persons` row
  (001 data-model): `students.person_id` and `guardians.person_id`, both `UNIQUE (school_id, person_id)`.
- The name (`name_ar`, `name_latin`, `name_search`) and the optional `email` stay on `persons`.
  002 adds no name column.
- One person can be a guardian and a teacher at once (Amina), a guardian and a student (an adult
  learner), and so on. The roles stay separate memberships (001 FR-014).
- A guardian's optional email is `persons.email`. It is the same column 001 uses for the
  invitation address, so it keeps 001's rule "one person per email per school". A second guardian
  who shares a family email address is stored without an email and is reached by phone; the
  response carries the warning `email_in_use` (an import row carries the issue of the same name).
- 002 writes persons through the shared `db::persons` helper, which computes `name_search` with
  `crates/arabic` in Rust (001 T025). Set-based SQL never normalises names itself (R10).

**Rationale**:
- One identity per human per school is what makes "the teacher who is also a parent" work
  (constitution III) and what lets 001 send one invitation to a person.
- Search, diacritics handling and the `pg_trgm` index are reused instead of duplicated.

**Alternatives considered**:
- **Names on `students` and `guardians`**: duplicates the search index and splits a person in two
  when they hold two roles.
- **A separate `guardian_email` column**: allows a shared email, but an account cannot be shared
  by two people, so the second guardian could never sign in anyway.

---

## R2. Guardian links are effective-dated periods

**Decision**:
- `guardian_links` holds one row per **period** in which a guardian's relationship to a child had
  one fixed set of values (relationship, priority, three flags). A change from a date ends the
  current row and inserts the next one; an end only closes the row.
- Ranges are half-open: `[starts_on, ends_on)`. `ends_on` is the first day the row no longer
  applies. "Ended today" therefore removes access today (US4-1), and the next row can start on the
  same date without a gap or overlap. This applies to every date range 002 defines.
- An exclusion constraint (`btree_gist`) forbids overlapping periods for the same guardian and
  student. Two payers, or two guardians with the same priority, are allowed.
- Access is evaluated on the request date in the school timezone (001 R13), passed as a
  parameter: `starts_on <= $today AND (ends_on IS NULL OR $today < ends_on)`.
- A change or an end must have `effective_on >= today`; only the first `starts_on` of a link may
  be in the past (an enrolment recorded late). This keeps "a change applies from a date forward"
  (constitution IV). A mistake is corrected by ending the row with the reason "entered in error".
- A period replaced on the day it began (a correction at the desk, or a pending future period
  replaced before it starts) is closed with `ends_on = starts_on`: an empty range that is never
  current and never overlaps, kept in the history. A strict `ends_on > starts_on` check would make
  the same-day correction impossible without editing the row in place.
- A new period copies the verification stamp unless the relationship or the payer flag changed
  (R4).
- Priority is a plain integer. The server renumbers the current links 1..n on every write; ties
  break on `starts_on, id`. There is no uniqueness constraint.

**Rationale**:
- "The payer changes from next term; earlier charges stay with the father" (US4-2) needs "who was
  payer on date D", which a single mutable row cannot answer. 006 asks `payers_of(student, date)`.
- A period model gives the readable history of FR-019 directly, with actor and reason on each row,
  and 001's audit event gives the diff.

**Alternatives considered**:
- **One mutable row plus the audit trail**: history only through JSON diffs; "payer as of D" needs
  replaying the log.
- **Separate tables for flags and for the pair**: three joins for every read; the pilot has one
  period per link most of the time.
- **Inclusive `ends_on`**: "ended today" would have to store yesterday, which reads as a lie in
  the history.

---

## R3. Phone numbers

**Decision**:
- `contact_numbers` holds a person's registered number as a history of rows: `number_e164`,
  `starts_on`, `ends_on` (half-open), `ended_reason` and the verification stamp. An exclusion
  constraint allows one current number per person (pilot simplicity, constitution VIII); the
  table can hold more without a migration.
- Entry accepts Arabic-Indic and Western digits, spaces, dots and dashes. Normalisation to E.164
  is a small function in `crates/domain/src/phone.rs`:
  - `+CC…` and `00CC…` are international;
  - a single leading `0` is national and takes the school's calling code from a **region table
    keyed by `schools.phone_region`** (001's setting, default `DZ`; 001 accepts any two-letter
    region, so a region missing from the table accepts only `+CC…` and `00CC…` numbers and the
    settings page of 001 is not asked to know the table);
  - 8–15 digits in all once the country code is included (the `number_e164` CHECK), otherwise
    `phone_invalid`.
- Display is formatted by region (DZ: `0555 12 34 56`) in a left-to-right isolate (constitution
  I); the dial link uses the E.164 form.
- Changing a number ends the current row with the reason and inserts a new, unverified row, in one
  transaction. It takes effect today (the columns are dated, the pilot UI offers no future date).
  A number corrected on the day it was entered closes the first row as an empty period (R2).
- One number on two guardians is allowed with a warning and a confirmation (`shared_phone`); each
  keeps separate links and access (spec edge case; constitution III).
- Search by number: the query is normalised the same way; four or more digits match the end of
  `number_e164` (`LIKE '%' || digits`). The match is over the current rows of one school, at most
  a couple of thousand, so no index beyond `(school_id, number_e164)` is needed.

**Rationale**:
- Staff type numbers the way the school writes them (`0555 12 34 56`, `٠٥٥٥…`). Storing E.164
  makes the dial link and the equality checks (shared phone, import match) exact.
- `libphonenumber` ports are hundreds of KB of WebAssembly; the pilot needs one region and a
  length check.

**Alternatives considered**:
- **Store as entered**: equality and import matching become fuzzy.
- **A country code on every form**: friction for the pilot, where every number is Algerian.
- **Several numbers per guardian now**: not in the spec; the model leaves room.

---

## R4. Desk verification

**Decision**:
- The administrator (or director) verifies at the desk on sight of an ID card or the family
  booklet (spec clarification). The stamp is `verified_at`, `verified_by` (membership) and
  `verification_document` (`id_card` or `family_booklet`). The document number is never accepted
  by any endpoint or stored.
- The stamp lives where each fact lives, because the facts change independently:
  - the **guardian's identity**: `guardians.identity_verified_*`, never reset;
  - the **phone number**: `contact_numbers.verified_*`, a new number starts unverified;
  - the **relationship and payer role**: `guardian_links.verified_*`; a change of relationship starts a
    new period that is unverified (R2). A change of the payer or charges flag keeps the stamp (amended
    2026-12-29, FR-028), otherwise the remaining parent would lose access when the payer changes.
- One action, `POST …/guardians/{id}/verify`, stamps identity, the current number and the chosen
  links with the same actor, time and document, and writes one audit event.
- An unverified number can still be called (the office needs the family reachable); the screen
  marks it "غير موثّق".
- Entering or changing a number, and stamping the number as verified, need the
  `contact_visibility` permission (R6). Verifying the guardian's identity, relationship and payer
  role touches no number, so the default Administrator can do it without the grant (FR-008 names
  the administrator as the verifier); `verify_number` is then false.

**Rationale**: the spec requires "who, when, which kind of document". Three small stamps are
simpler than a verification table and make "unverified" a plain column check for work lists.

**Alternatives considered**:
- **A `verifications` table**: more joins for the most common read (the student record); an
  extra table beyond the canonical set.
- **Block calling an unverified number**: the number may be right; blocking costs a family
  contact in an absence emergency.

---

## R5. Name, school ID and phone search

**Decision**:
- The query is normalised with `arabic::normalise` and split into tokens. Every token must match:
  `persons.name_search ILIKE '%token%'` (served by the 001 `pg_trgm` GIN index). A token of
  digits also matches `students.school_number` and, from four digits, the end of a current number
  (R3).
- One endpoint, `GET /students?q=`, searches students by their own name and school number **and**
  by their linked guardians' names and numbers. Each hit says why it matched
  (`matched_via`: `student`, `guardian_name`, `guardian_phone`). Guardian numbers are searched
  only for callers holding `contact_visibility`. `GET /guardians?q=` serves the guardian-first view.
- Order: names that start with the query first, then the normalised name, then id. The cursor
  carries the three sort keys, so paging stays stable. Names sort on the normalised string with
  `COLLATE "C"`.
- A teacher's results are restricted to students in reach through `app.student_ids_in_reach`
  (R6); a guardian never reaches this endpoint (the family app lists only linked children).
- Page size 25, at most 100.

**Rationale**:
- SC-003 asks that a diacritic-free name finds the student on the first page. The index and the
  prefix ranking do that without a ranking function.
- Guardian-first search through the student endpoint means the office never has to know which
  table a person lives in.

**Alternatives considered**:
- **A separate search table**: one more table to keep in sync; `persons.name_search` already is
  the search column.
- **`similarity()` ordering**: not keyset-friendly, and tokens in any order already match.

---

## R6. Access rules and field visibility

**Decision**:
- Three layers (001 R7): RLS isolates the school; `domain::policy::can()` decides the action; the
  SQL that reads also carries the relationship predicate, so the read and the check are one
  statement and run at read time (constitution III).
- 002 implements the guardian and student methods of the `RelationshipProvider` trait (001 T060:
  `guardian_can_view_child`, `guardian_can_see_charges`, `guardian_receives_attendance`,
  `student_owns_record`) in `crates/db/src/relationships/family.rs`. The data queries `guardian_children`,
  `guardians_of` and `payers_of` are db-layer functions in the same file, not trait methods. 002's
  migration ships `app.student_ids_in_reach(membership_id, on_date)` as a stub returning no rows; 003
  replaces it with teaching-assignment reach (and implements `teacher_reaches_group` and
  `teacher_reaches_student`); 004 extends it with cover reach for the covered session only. The matrix is in
  [data-model.md](data-model.md) "Access rules".
- Contact data (`contact` object in responses: number, verified state, email, language) is
  present only for a caller holding the `contact_visibility` grant (001 FR-017). The default
  Administrator does not hold it, the Director does. Without it the key is absent, never `null`.
- Writing a number or stamping it as verified also needs `contact_visibility`: someone who cannot
  see numbers must not type or confirm them. The pilot therefore grants it to the enrolment-desk
  administrators; the fixtures do so for مدرسة السدر and not for مدرسة النور so both paths are
  tested. Verifying identity, relationship and payer role needs no such grant (R4).
- Link flags (`receives_attendance`, `can_see_charges`, `is_payer`) go to Director, Administrator
  and, for payer data, a Finance officer holding `tuition`. Teachers see guardian name,
  relationship and priority only. A guardian never sees a co-guardian.
- The teacher view omits date of birth and sex (data minimisation, FR-002).
- Unknown or other-school ids answer 404 (RLS hides the row). A same-school id the caller may not
  see answers 403, like 001's web routes.
- Reads of contact numbers are **not** audited (a write per page view is out of budget, and
  004 records the call as a contact event). The control is the permission. Recorded as a risk.

**Rationale**: keeps the three named cases of the constitution testable in one place and keeps
numbers out of every payload that does not need them.

**Alternatives considered**:
- **Fixed masking** (`05** ** 34 56`) for staff without the permission: leaks a partial number
  and invites guessing; absent is simpler.
- **Auditing every reveal**: an audit write on every record view; deferred until observed demand.

---

## R7. Duplicate detection is advisory

**Decision**:
- A student is a **possible duplicate** when another student of the same school has the same
  `date_of_birth` and an equal or similar (`similarity >= 0.6`) Arabic name, Latin spelling or whole
  key. The two spellings are compared apart (FR-027, amended 2026-12-29): a missing one lowers nothing
  and an empty one matches nothing. The basis is `name_dob` when either spelling is equal. The Arabic
  part is cut from `persons.name_search`, so there is no new column.
  The date of birth narrows the set to a handful, so no trigram index is needed.
- Manual enrolment checks before writing. A hit answers `409 possible_duplicate` with the matches.
  The client resubmits with `confirmations.distinct_from = [ids]`, which inserts a
  `duplicate_candidates` row per pair with status `distinct`, the actor and the fixed reason
  `confirmed_distinct_at_enrolment` (the confirmation box has no free text; the review page asks
  for a reason).
- `duplicate_candidates` stores only **reviewed** pairs (`distinct` or `duplicate_archived`).
  Unreviewed pairs are computed by `GET /student-duplicates`, which excludes reviewed ones. There
  is no merge: constitution IV forbids rewriting history. A true duplicate is archived through a
  status change with the reason "duplicate", and the pair is marked `duplicate_archived`.
- A returning student is found by the same search before creating (US5-3, FR-018). The enrolment
  form shows "ابحث قبل الإضافة" first.
- A guardian match is by phone only (FR-014). It proposes a link only when the names are
  compatible (R10); a shared phone never links by itself (constitution III).

**Rationale**: the spec says "the flag is advisory and the administrator can confirm they are
different people". Storing only the decision keeps the table small and the check cheap.

**Alternatives considered**:
- **A merge tool**: destructive and not requested.
- **A block instead of a warning**: twins sharing a name and birthday exist; the spec says advisory.

---

## R8. School ID generation

**Decision**: `students.school_number` is text, 1–20 characters of `A–Z a–z 0–9 . _ / -`, unique per
school. When the office leaves it empty, `app.next_school_number(school_id)` returns the next value
of a per-school counter (`student_number_counters`), skipping any value an entered ID already
took. Arabic-Indic digits are converted to Western digits.

**Rationale**: schools have their own numbering (FR-001 "entered or generated"); one atomic
`INSERT … ON CONFLICT DO UPDATE … RETURNING` is safe under concurrency and costs one statement.

**Alternatives considered**:
- **`max(school_number) + 1`**: races, and entered IDs are free text.
- **A random ID**: unreadable on a phone call.
- **A database sequence per school**: sequences cannot be created per tenant at runtime in a
  migration-only model.

---

## R9. Lifecycle, status and enrolment periods

**Decision**:
- `students.status` is `applicant`, `enrolled`, `withdrawn` or `graduated`; `withdrawn` and
  `graduated` mean **archived**. Every change is a row in `student_status_changes` (append-only,
  with `effective_on`, actor and a mandatory reason) and updates `students.status` in the same
  transaction.
- A status change may not be dated in the future and may not precede the previous change. So the
  stored status is always the status today and no nightly job is needed. A planned departure is
  recorded on the day it happens.
- The **enrolment period** of the spec is derived: a view pairs each change to `enrolled` with the
  next change away from it. A returning student gets a new period on the same `students` row and
  the same school ID.
- Activating (`applicant → enrolled`, or re-enrolling) requires a current guardian link unless
  `adult_learner` (US1-3). Ending the last current link of an enrolled minor asks for
  `confirmations.leave_without_guardian` and lists the child under the attention filter
  `no_guardian`.
- Withdrawing calls a port implemented by 003, `EnrolmentPort::end_enrolments_for_student(student,
  effective_on, reason)`, in the same transaction (003's `db::groups::end_enrolments_for_student`; 002 never
  writes `group_enrolments`). A withdrawal dated in the past is allowed for the status record, but 003 ends
  enrolments at `max(effective_on, today)` so past rosters are not rewritten. 003 rosters also require
  `students.status = 'enrolled'`.
- Archived students leave directories, rosters and work lists by default (`status` filter shows
  them). Their guardian links stay, so a guardian still reaches the archived child's history
  (registers, notices, receipts) but nothing current (constitution IV, FR-017).
- A **transfer** (FR-016) is data in 003 (`group_enrolments`). 002 owns the student record's
  Groups tab and the withdrawal rule; the transfer action is 003's, called from that tab.

**Rationale**: no scheduled job, one source of truth for today's status, and the history is
queryable.

**Alternatives considered**:
- **Future-dated status**: needs a scheduled job to flip it, or a lateral join on every list.
- **A soft `archived_at` separate from status**: two ways to say the same thing.
- **002 writes `group_enrolments` for transfers**: crosses the 003 ownership boundary.

---

## R10. Spreadsheet import without exceeding the Worker budget

**Decision**:
- **Parse and map in the client.** The browser island (`static/js/import.js`) and the Android app
  read the file locally and send **canonical rows** (text values already mapped to fields) to the
  API. The Worker never parses a file and nothing is stored in R2.
  - **CSV**: UTF-8 (BOM stripped) or Windows-1256 (Arabic Excel default; chosen when strict UTF-8
    decoding fails); delimiter `,`, `;` or tab detected from the header line.
  - **XLSX**: first sheet only. The browser unzips with the native `DecompressionStream` and
    parses the XML; Android uses `java.util.zip` and `XmlPullParser`. Both emit the same canonical
    rows. Date-formatted cells become ISO text; any other numeric cell is sent as text and the
    server flags it if it lands in the date column.
  - Mapping suggestions come from header synonyms (Arabic, French, English) and are always
    confirmed by the user. The last mapping is remembered in `localStorage` (convenience only).
- **A row is one student with up to three guardian slots** (the shape of the school's sheets). A
  guardian shared by two students appears in two rows with the same phone.
- **Staging in two tables.** `import_batches` (file name, counts, status) and `import_rows`
  (canonical input as `jsonb`, computed keys, issues, proposal, decision, outcome). The computed
  keys are the student name key, one name key per guardian slot, the parsed birth date and the
  guardian numbers; they are personal data too and are erased with the input (retention below).
- **Chunks of 50 rows.** `PUT …/chunks/{n}` stores a chunk idempotently (it replaces the rows with
  the same `row_no`). The Worker validates and normalises each row in Rust, computes the name key
  and the E.164 numbers, and inserts the chunk with one `unnest` statement.
- **Analysis in the database.** `POST …/analyse` runs `app.analyse_import(batch)`: set-based SQL
  that matches students (R7), matches guardians by number, finds duplicates inside the file, and
  writes `status`, `issues` and `proposal` per row. At most 2,000 rows per batch.
- **Guardian proposals**: `link_existing` only when exactly one current guardian has that number
  **and** the names are compatible (same name key, or one contains the other, or
  `similarity >= 0.5`). Otherwise the row needs review with a `phone_shared` issue and, if the
  office accepts, a new guardian is created with the shared-phone warning. A phone shared by two
  rows of the file with compatible names becomes one guardian; with incompatible names, two.
- **Decisions** per flagged row: `create` or `skip`. Rows with errors cannot be created; confirming
  needs `skip_errors: true` to skip them. Confirmation is refused while a flagged row has no
  decision (`import_unresolved`).
- **Apply in resumable chunks driven by the client**: `POST …/apply` applies the next 50
  undecided-or-`create` rows in one transaction using `app.apply_import_chunk(batch, 50)`
  (set-based `INSERT … SELECT`, `FOR UPDATE SKIP LOCKED`, rows marked `applied`) and returns the
  progress. Closing the browser leaves the batch `applying`; any administrator resumes it. Audit
  events for the created records are written set-based in the same statement.
- **Counts for FR-015**: `students_created`, `guardians_created`, `guardians_linked` (to an
  existing guardian), `links_created`, `rows_skipped`, `rows_failed`, plus actor, dates and file
  name.
- **Retention of staging data**: when a batch completes or is cancelled, `input`, the name keys,
  the birth date and the numbers are erased in the same transaction (NULL or empty); the row
  skeleton (row number, outcome, created ids, issue codes) stays for review.
- **What apply creates**: students with status `enrolled` (first status row and link reason
  `import`), guardians with `persons.name_search` taken from the precomputed key, and, for a row
  marked `adult_learner`, the learner's own guardian and `self` link as in R12. A flagged
  `possible_duplicate` row created by decision also stores the `distinct` pair
  (`detected_via = import`). A batch not confirmed within 7 days is cancelled and purged by the daily job `import_purge`
  through `app.purge_stale_imports()` (a security-definer function, same mechanism as 001 R3; it erases
  the same columns). The job is
  registered in the dispatch table `crates/worker/src/schedule.rs` (the single `*/10 * * * *` cron trigger
  per Worker; daily jobs run in the 02:00 UTC tick), lists schools with `app.active_school_ids()` and enters
  each through `app.begin_job(school_id)`; it does only the small bounded purge, never an import.
- Created records get ids from `gen_random_uuid()` inside the set-based SQL (UUIDv7 is generated
  in Rust everywhere else; PostgreSQL 17 has no `uuidv7()`). Ordering of import-created rows is
  not relied on.

**Rationale**:
- Parsing an XLSX in WebAssembly can pass 10 ms of CPU for a few hundred rows; the browser and the
  phone have the CPU and the file already.
- Every Worker request only validates 50 small rows and runs one or two statements, so it stays
  within 5 ms and 5 queries. The heavy matching is database work.
- No Queue is needed, so no extra binding and no daily queue-operation budget spent.

**Alternatives considered**:
- **Server-side file parsing**: over the CPU budget for XLSX; needs R2 for the upload.
- **Apply through a Queue consumer**: valid under the constitution, but adds a binding and
  failure mode; the client-driven loop is resumable already and the batch is small.
- **One transaction for the whole import**: a 500-row insert in one request is likely within CPU
  (the work is in SQL) but its duration is unbounded as schools grow, and a failure loses all.
- **A row per student-guardian pair**: forces the school to re-shape its sheet.

---

## R11. Calling a guardian

**Decision**:
- The call action opens a **call sheet** (009 #36): the guardian's name and relationship (for
  example "الأم — فاطمة"), the number in an LTR isolate, the verified state, and one primary
  button "اتصال". From the student record that is two taps: the guardian's row, then the button
  (SC-004).
- The button is a plain `tel:+E164` link on the web, and an `ACTION_DIAL` intent on Android (no
  `CALL_PHONE` permission). The call goes out from the staff member's own phone; nothing is placed
  or recorded by 002 (spec assumption). 004 records contact events from absence entries and reuses
  this sheet.
- Only a caller holding `contact_visibility` is offered the action.

**Alternatives considered**:
- **`ACTION_CALL`**: needs a runtime permission and skips the confirmation the spec asks for.
- **A WhatsApp deep link**: deferred (001 R4).

---

## R12. Adult learners

**Decision**: when `adult_learner` is true, the student's own person also gets a `guardians` row and
a `self` link (starting at enrolment, priority 1, receives attendance, can see charges, payer). The
`self` relationship is accepted only when the guardian's person is the student's person (a
deferred constraint trigger). The learner is thereby their own contact and payer with the same
queries as any family, and 004 and 006 need no special case.

**Rationale**: one code path for "who do we call" and "who pays" (FR-005, edge case).

**Alternatives considered**: nullable `guardian_id` on charges and calls, which pushes the special
case into every later feature.

**Consequence**: the learner needs a `guardian` membership to see their own statement in the
family app (006); listed in plan.md Interfaces.

---

## R13. Data protection, retention and the legal gate

**Decision**:
- **Field justification**: every personal-data field is tied to its requirement in
  [data-model.md](data-model.md) "Personal data inventory". No health, address or photo is stored
  (spec assumption).
- **Sex** is stored only for Arabic grammatical gender (001 R10) and group organisation (003). An
  architecture test (`tests/arch`) fails if SQL or Rust outside `i18n` gender arguments, the
  003 group filter and the student form references the column (FR-002).
- **Retention proposal** (to be confirmed by the school and the Law 18-07 review before real data
  is imported): student, guardian, link, number and status history are kept while the school
  subscribes and until the exit process of 008 erases or exports them. Archived students are kept
  for the same period, because attendance and receipts refer to them. Import payloads are kept
  until the import ends or 7 days, whichever is first (R10). Files are never stored.
- **Legal gate**: the real roster import (SC-001) and any real student or guardian record wait
  until the Algerian transfer-authorisation decision (constitution, Hosting and the law) is
  recorded. Until then development, tests, demos and screenshots use the fictional fixtures.
- **Exports**: 002 offers none. A later export must be scoped, logged and agreed with the school.

**Alternatives considered**: a stated numeric retention period now. Rejected: it would be a legal
claim the plan cannot make; the decision belongs to the school and the legal review.

---

## R14. API conventions specific to 002

**Decision**:
- Same style as 001: `/m/{membershipId}/…`, bearer auth, RFC 9457 problems with a stable `code`.
  The `code` is an open string with the known values documented (the closed enum of 001 would
  otherwise have to change with every feature).
- **Conflict with confirmation**: when the server finds something advisory (`possible_duplicate`,
  `phone_in_use`, `last_guardian`), it answers `409` with `matches` and `needs`, and nothing is
  written. The client resends the same body with the matching `confirmations` field set.
  Double submits are caught by the duplicate check, so there is no `Idempotency-Key`.
- Writes that change a record return the full updated representation, so a client refreshes with
  no second call.
- Cursor pagination, 25 by default.
- Audit actions are `student.*`, `guardian.*`, `guardian_link.*`, `contact_number.*`, `import.*`
  and `duplicate.*` (full list in data-model.md); each carries a reason for changes and ends.

**Alternatives considered**: `422` for advisory warnings (loses the "this is fine" path); a
separate `/check` endpoint (an extra round trip, and a race between check and write).

---

## R15. Testing and fixtures

**Decision**:
- **Fixtures** are added to `tools/seed` by 002's own tasks (not by 001's seed task) and are listed in
  [quickstart.md](quickstart.md). They are the people the 003 and 004 fixtures build on, so the names are
  shared. They include: Amina's daughter سلمى (teacher and guardian), and enough further students that Sidr
  has 32 active students in all; siblings sharing a mother with different
  payers; names with diacritics; an adult learner; a withdrawn student to re-enrol; a duplicate
  pair (two unreviewed students that the review page lists; the enrolment check is tested by
  enrolling a third); an applicant with no guardian; a shared family phone; the same phone number in both schools; and a sample CSV with a
  duplicate, a shared guardian and an invalid date. The two fixture schools differ on phone
  region, digit system and on whether the administrator holds `contact_visibility`.
- **Access-matrix additions** (`tests/access`): every row of the 002 matrix, plus the negative
  cases of constitution III: unrelated child; sibling under another payer; guardian link ended
  yesterday; link not yet started; shared phone or surname granting nothing; teacher outside
  reach; teacher without `contact_visibility`; guardian seeing a co-guardian; the other school.
- **Isolation**: each new tenant table is added to the T033 suite; import staging included.
- **Audit**: one assertion per audit action with actor and reason; the history endpoint is
  checked against the rows.
- **Search**: the 20-name sample of SC-003 on a fixture list, with and without diacritics and
  letter variants (`أ/إ/آ/ا`, `ة/ه`, `ى/ي`).
- **RTL**: Playwright screenshots of the directory, the student record, the call sheet, the
  enrolment form and the import preview in both fixture schools; Android Compose tests for the
  directory and the call sheet.
- **Budget**: a test counts statements per endpoint (≤ 5 for the common ones) and the spike
  measures CPU per request in Workers observability, including a 50-row import chunk.
- **Import**: shared fixture files run through the JavaScript parser and the Kotlin parser must
  yield identical canonical rows (guards the two implementations against drift).
