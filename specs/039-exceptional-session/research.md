# Research: 039 Exceptional extra session

Each entry: decision, why, what else was weighed. Spec references are to [spec.md](spec.md) unless
another feature is named.

## R1. Store an extra session as a 003 session plus one 039 row

**Decision**: An extra session stays a 003 `sessions` row with `source = 'one_off'`, created through 003's
`session_changes` `add` kind and published at once (003 FR-014's «تأكيد التغيير» path). 039 adds one
row per extra session in a new table `extra_sessions` (1:1 on `session_id`) for what 003 has no column
for: type, note, who added it, channel, the review reset time, and a link to the `add` change, whose
`reason` is the one place the add reason is stored. An office draft keeps type, note and channel in the
`add` change's `after.extra` until publish.

**Why**: Registers (004), expected registers (003 FR-015), session search and scanner resolution
(027 FR-005, FR-019), cover (004) and the week views already read `sessions`. Reusing it gives FR-016
for free. A side table keeps 003's shared table untouched apart from one enum value (R5).

**Alternatives**: new columns on `sessions` (rejected: widens a table every feature reads, and most
sessions are not extra); a separate `extra_sessions` table that is not a session (rejected: every
register and week reader would need a second source).

## R2. Teacher adds go live through the same publish path

**Decision**: A teacher's add, and an office «تأكيد التغيير», write a `session_changes` row of kind `add`
and publish it in the same transaction, which creates the `sessions` row and a `timetable_publications`
row (kind `change`). The office's «حفظ المسودّة» keeps 003's draft path; publishing that draft later is
what triggers 039's notice (FR-028). The `session_changes.reason` becomes optional for extra sessions
(003 amendment).

**Why**: One write path for every one-off session keeps 003's validation at draft time and at publish
(the deferred exclusion constraints block double-booking, FR-011) and its history.

**Alternatives**: a direct `INSERT INTO sessions` for teachers (rejected: bypasses 003's publication
record and validation).

## R3. Editing a date

**Decision**: 003's `time` change carries `{start_time, end_time}`. For a session with an
`extra_sessions` row, its `after` MAY also carry `session_date`. Room and teacher edits reuse the `room`
and `teacher` kinds. Type and note live in `extra_sessions` and are updated there, with the before and
after values in the history (R6). Every edit is a published change with actor and time.

**Why**: Keeps one change table and one publish path. A date change is only allowed for one-off
sessions, so regular timetable sessions are unaffected.

**Alternatives**: a new `change_kind` value `date` (rejected: an enum change for one field; R5 already
needs one enum migration and keeping it to `cancel_reason` is simpler).

## R4. Availability check in one round trip

**Decision**: One SQL function `app.extra_session_check(group_id, session_date, start_time, end_time,
teacher_id, room_id)` returns one row per finding (`kind`, `severity` block or warn, and ids). Rust in
`crates/domain/src/extra_sessions/check.rs` turns findings into the viewer's view: for a teacher it drops
the ids and names of the room holder and of other sessions and keeps only pupils of her own groups
(FR-013); for the office it resolves names. The same code runs for the htmx check fragment, the save,
the JSON API and MCP. Free rooms come from the same call.

**Why**: The 10 ms CPU and 5 round-trip target (constitution, FR-040a). Redaction in one Rust place
means the four channels cannot disagree.

**Alternatives**: one query per rule (rejected: 6+ round trips); redaction in SQL (rejected: harder to
test, and the office needs the names).

## R5. Teacher cancel reason

**Decision**: Add `teacher` to 003's `cancel_reason` enum (its own migration, because `ALTER TYPE … ADD
VALUE` cannot be used in the transaction that adds it). Office cancels of extra sessions keep `office`.
`cancel_note` holds the optional reason. Cancels go through `db::sessions::cancel`, the only cancel
path.

**Why**: 003 cross-check item 9; `reinstate` only lifts the reason it is given, so a teacher cancel must be
distinguishable.

## R6. History and seen marks are insert-only

**Decision**: `extra_session_events` records add, edit, cancel, seen, notice sent, update sent, cancel
notice sent and flagged, with actor, channel, optional reason and before/after JSON. It grants only
`SELECT` and `INSERT`. "Seen" is a row in `extra_session_seen` (membership, session, time). A teacher
edit or cancel sets `extra_sessions.review_reset_at`; a member has seen a session when they have a seen
row at or after that time. Every change also writes a 001 audit event in the same transaction.

**Why**: Constitution IV and FR-035; FR-021's reset needs no delete.

## R7. Session types

**Decision**: `extra_session_types` per school. Five default rows per school with a `default_key`
and no label (the label comes from Fluent, so it follows the reader's language); a rename or a new type
stores the school's own `label`. `active` hides and shows. A trigger keeps 1 to 12 active types. Seeded
on school creation and backfilled for existing schools by the migration. Changes are audited (001).

**Why**: FR-005, FR-005a. Matches how 001 stores school vocabulary.

## R8. Notices and pushes go through the foundation, by queue

**Decision**: 039 does not build notice or push plumbing. It calls the foundation's 005 per-pupil
audience for ordinary notices (005 FR-029, FR-036) with the group's pupils on the session date, and links
the created notice to the session in `extra_session_notices` (session, notice, kind `first`, `update` or
`cancel`). Recipients of the first notice are read from 005's recipient snapshot (FR-030, FR-031). The
request only enqueues a message `extra_session.notify {session_id, kind}`; the queue consumer builds the
notice and hands delivery to 005 and 037 (037 FR-020 for families, FR-022 for staff). Re-delivery is
idempotent on `(session_id, kind, change_id)`.

The consumer follows the existing automatic-notice pattern of the attendance projector
(`crates/db/src/inbox/attendance.rs`, `crates/app/src/inbox/attendance.rs`, consumed in
`crates/worker/src/events.rs` from `EVENTS_QUEUE`).

**Why**: FR-040a, and the founder's rule that the shared pieces are built once in the foundation phase.

## R9. Office card types through the foundation's attention list

**Decision**: Two card providers registered in the foundation's «يحتاج انتباهك» list (027 FR-028 to
FR-033, 033 FR-020): "new extra sessions" (count of teacher-added sessions the viewer has not seen) and
"needing a decision" (FR-024). Each is one query per read for the viewer.

## R10. The mark

**Decision**: `SessionView.extra` (`crates/db/src/timetable/reads.rs`) already flags one-off sessions, and
`crates/app/src/schedule.rs` already shows a «إضافية» chip (`schedule-chip-extra`). 039 promotes it to a
real mark: `SessionMark::Extra` in `crates/app/src/ui.rs`, built in `schedule::session_marks()`, rendered by
the shared week-table components as `.wg-slot[data-extra]` with a plus icon and the word «حصة إضافية»,
and the chip `.chip[data-kind="extra"]`. The flag is narrowed to sessions with an `extra_sessions` row, so
a 003 one-off change that is not an extra session keeps its current look.
Colours come from the palette's accent tokens, so every palette and style is covered by the existing
contrast checks. Android and iPhone get the same mark in their lesson block and chip components, and
`tokens parity` checks them.

## R11. Retention (FR-035a)

**Decision**: Nothing is removed automatically. Removal happens only through 008's exit process. The
legal retention period under Law 18-07 is a rollout gate recorded in this plan: it must be settled
before real school data is imported, together with the constitution's transfer question. Fictional data
only until then.

## R12a. Clients

**Decision**: The Android scheduling client is hand-written (`android/app/src/main/java/com/manbitna/app/api/
SchedulingApi.kt`, `SchedulingModels.kt`; `android/api/build.gradle.kts` generates only 001, 002, 005, 031).
039 adds its calls by hand there, next to 003's, from `contracts/openapi.yaml`. iOS copies contracts with
`ios/ManbitnaAPI/sync-contracts.sh`; 039's contract is added to that copy list.

## R12. Offline and phones

**Decision**: Adding, editing and cancelling need a connection (spec edge case). The register of an
extra session works offline like any register, through the existing 004 offline path.

## R13. Wire decisions fixed at implementation (2026-12-20)

Decided while building, so the server, Android and iPhone agree:

- **003 session payload.** `extra` stays a required boolean (old clients decode it as `Bool`); it is now
  true only for a session with an `extra_sessions` row. A sibling `extra_session` is added:
  `null | {"type": "<label in the reader's language>", "note": "<text>" | null}`.
- **`cancel_reason`** gains `teacher` (migration 0088). Clients decode it as a string.
- **Optional reason.** `session_changes.reason` stays `NOT NULL`; an empty string means "no reason". The
  check is `3..500 characters OR (after ? 'extra' AND <= 500)`. Every change 039 writes for an extra
  session carries `after.extra` (the add: `{type_id, note, channel, role}`; any other kind: `true`).
- **Channel** comes from the request's client kind (web, Android, iPhone, MCP), never from the body.
- **Notify by outbox.** `outbox_kind` gains `extra_session.notify` (0088); a row with payload
  `{session_id, change_id?}` is written in the change's transaction and swept like 004's events.
- **Attention cards.** Kinds `extra_sessions_unseen` (route `extra_sessions`, no id, presentation `page`)
  and `extra_session_needs_decision` (route `extra_sessions`, id = session id, presentation `sheet`).
- **Staff pushes** go through the foundation's staff alert carrier (`db::staff_alerts::enqueue_staff_alert`,
  events `ExtraSessionByTeacher` and `ExtraSessionForTeacher`, target route `extra_session`, id = session id).
  The link answer for a staff alert is `{"membershipId", "staffAlert": {"route": "extra_session", "id"}}`
  (no `noticeId`). 039 registers the route `extra_session`: the direction opens the session's sheet in the
  list, a teacher opens the dated session page. The carrier itself (decoding, registry) is foundation work.
- **App pages** (`SchoolPage`, both platforms, `tokens parity`): `ExtraSessionForm` (add; `id` = session id
  when editing, `relatedId` = group id to prefill and lock, `date`), `ExtraSessions` (direction list;
  `id` = session id opens its sheet), `ExtraSessionTypes`.
- **Announcing.** Migration 0089's triggers (`extra_sessions` insert; `sessions` update of status to or from
  cancelled, date, time or room) write the `extra_session.notify` outbox row, so every path is covered (teacher
  add, office apply, published draft, edit, cancel, holiday, closure, cover). The consumer
  (`crates/app/src/inbox/extra_sessions.rs`) runs first inside 004's events consumer and plans from the session
  as it is now. A session cancelled before its first notice was consumed tells nobody. Staff pushes are written
  in the change's transaction through `db::staff_alerts`. Handlers announce both after their commit
  (`app::extra_sessions::{pending, announce}`); the sweeps cover a lost message.
- **Attention cards** are registered by a middleware in `app::build_router` that adds 039's provider when a
  request carries no `AttentionProviders` (a test's own layer wins).
