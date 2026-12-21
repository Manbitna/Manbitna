# Research: Student behaviour notes (040)

Decisions taken while planning. Each has the decision, why, and what else was weighed.

## 1. Build on the shared foundation, never beside it

- **Decision**: 040 adds an item type, two card types and push events on top of three shared pieces built
  first by a separate foundation phase (named "Foundation" below):
  - **F-005**: child-specific items and the per-pupil audience (005 FR-029 to FR-036): recipient
    snapshot, per-pupil copy, opened and acknowledged receipts, reminders, the family private thread,
    corrections, the guardian Home card list and the child's-page list.
  - **F-037**: the «ملاحظات المعلّمين» category (037 FR-019) and the push that opens the item (037 FR-021),
    including category filtering at send time (not wired in the code today: `Category` in
    `crates/domain/src/notifications.rs` has no send-path user).
  - **F-027**: the «يحتاج انتباهك» list on the office home (027 FR-028 to FR-033) and the phone Home
    (033 FR-020); nothing of it exists in code yet.
- **Why**: 038 and 039 use the same pieces; three copies would drift.
- **Alternatives**: a 040-only delivery table and Home card (rejected: duplicates 005 receipts and
  threads, breaks 005 FR-033's single child-page list).

## 2. One note row per child, versions and events append-only

- **Decision**: `behaviour_notes` (who, which pupil, audience), `behaviour_note_versions` (kind, motives,
  text), `behaviour_note_events` (direction actions, withdrawal), `behaviour_note_reads` (staff read
  marks), `behaviour_note_staff_messages` (direction↔author thread), `behaviour_note_items` (insert-only
  link to the 005 item, so no column is ever updated). All tables grant SELECT and INSERT
  only. Current state is derived: latest version, a `withdrawn` event, and 005 receipts.
- **Why**: constitution IV; corrections are new versions (FR-027), withdrawal is an event (FR-029).
- **Alternatives**: a mutable `state` column (rejected: rewrites history); one table with JSON payloads
  (rejected: no constraints on text length or kinds).

## 3. Guardians see the note through a 005 child-specific item

- **Decision**: when a note includes guardians (at send, or at forward), one 005 child-specific item of
  type `behaviour_note` is created for that pupil, pointing at the note. Opened, acknowledged, reminders,
  the family private thread and the significant-correction flag are 005's. A correction publishes a 005
  correction of that item with a fresh acknowledgement request; a withdrawal closes the item with a
  withdrawn state (shown as one line if opened, hidden otherwise; FR-029).
- **Why**: 005 FR-032 says the item type reuses these.
- **Alternatives**: copying the text into a 005 notice body (rejected: the text must stay out of inbox
  previews and search, FR-031; the item only points at the note and renders it).

## 4. Reply routing

- **Decision**: the family thread is the 005 private thread with the note's author as the staff
  participant (005 FR-032 as amended: "the participant the item type names"). The direction↔author
  thread is 040's own `behaviour_note_staff_messages`, since 005 threads are family↔staff only. Pushes for
  both threads use the teacher-notes category (FR-035), never private messages.
- **Alternatives**: a three-party thread (rejected by spec FR-017).

## 5. Gendered presets

- **Decision**: motive presets are fixed keys in `crates/domain` (e.g. `praise.helped_classmate`). Each key is
  one Fluent message with a `$gender` selector (`crates/i18n` `Gender`), resolved on the server for the
  pupil's recorded sex (002 FR-002). The API returns worded labels per pupil, as 029 does, so web,
  Android and iPhone cannot disagree. «أخرى» is the key `*.other`, never shown to the family.
- **Alternatives**: wording in each client (rejected: three copies of gender logic).

## 6. Offline and idempotency

- **Decision**: each note carries a client-made UUIDv7 (`client_note_id`), unique per author; a resend
  returns the stored note. On Android the note is stored in the register's Room database and synced by
  the register's WorkManager worker after the register's own marks; on iPhone in `RegisterStore` and
  `SyncEngine`; on the web the service worker's register queue (`static/sw/register.js`) carries it.
  At sync the server re-checks the teacher's assignment; a refusal returns a reason and the note stays
  in the device outbox (spec edge case).
- **Why**: FR-003, SC-002.
- **Alternatives**: a separate notes queue (rejected: ordering against marks, two sync engines).

## 7. Budget: 10 ms CPU and 50 subrequests (FR-043)

- **Decision**: a send for N pupils is one transaction: one multi-row insert into notes and versions, then
  one outbox row per note. The `EVENTS_QUEUE` consumer (`crates/worker/src/events.rs`) creates the 005
  item and fans out pushes per note in small idempotent chunks. Feed and timeline are one query each,
  paginated (50 rows). Term counts are one grouped query.
- **Recipient snapshot timing**: the 005 snapshot is taken by the queue job seconds after the send; a
  guardian link ended in between is not a recipient. Acceptable under 005 FR-006 (snapshot at
  publication of the item).
- **Alternatives**: creating 005 items inside the request (rejected: a class of 35 pupils exceeds the
  subrequest budget).

## 8. Who reads what (RLS plus Rust)

- **Decision**: RLS isolates the school and narrows `behaviour_notes` to: rows the requester authored
  while still teaching or covering the pupil, or any row for a current Director. Guardians never read
  040 tables directly; they read through SQL functions keyed by the 005 item, which re-check the link.
  Policies `WriteBehaviourNote`, `DirectBehaviourNotes` in `crates/domain/src/policy.rs`.
- **Why**: FR-019, FR-026, FR-032, constitution III.

## 9. Director export

- **Decision**: a CSV of the current feed filter or one pupil's tab, generated in the request when it holds
  at most 200 notes (wording is per pupil, so the cap keeps the request inside 10 ms; measured on staging); larger exports are refused with a message asking to narrow the filter (pilot size
  makes this rare). Each export writes one `audit_events` row with the note ids, not their text. The
  apps get the same CSV from the API and hand it to the system share sheet. Not offered over MCP
  (FR-038).
- **Alternatives**: a queued export to R2 (rejected for the pilot: new storage path and retention).

## 10. Contact outcome link

- **Decision**: the call uses the existing call sheet and `crates/db/src/contact.rs::record_outcome`;
  040 stores the contact attempt id in a `called` event. If the contact table requires a purpose value,
  the migration adds one (`behaviour_note`) to that enum.

## 11. Retention and the law

- **Decision**: no automatic removal (FR-034). School exit (008) removes the rows with the school's
  other data. **Gate**: the Law 18-07 retention period is recorded before real data is imported; the
  pilot runs on fictional data until then.

## 12. What cannot be verified locally

- Arabic copy review by an Arabic-speaking school user (constitution I).
- SC-001 timing and one-handed use on a low-end physical Android phone and the oldest supported iPhone;
  real FCM and APNs delivery and the lock-screen text.
- CPU time against the real Workers limit (only on staging; the local devserver does not enforce
  10 ms).
- SC-007 (share of praise) needs a real pilot term.
