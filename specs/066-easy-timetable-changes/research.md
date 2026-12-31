# Research: Easy timetable changes

What the code does today, and the decision taken for each open point. Files are named so each finding can be checked.

## R1. Storing a weekly change

**Decision**: Keep the published timetable and give its slots validity dates. A weekly change closes the slot row on a date
(`valid_to`) and inserts a new row with the same `slot_key`, valid from that date (`valid_from`). The double-booking
constraints of `timetable_slots` also compare the validity ranges.

**Rationale**: The database refuses a double booking across all weeks, as it does now inside one version. The old row stays,
so nothing is rewritten (constitution IV). No version is created, so «النسخ والمسوّدات» is not flooded (FR-020). Only the
sessions of the changed slots are touched.

**Alternatives considered**:

- *A new published version for each change* (what 003 does by hand). It fails in three common cases: a draft regular
  timetable already exists (`timetables_one_draft_regular`), a later regular timetable is already published
  (`preview::plan` refuses with `timetable_overlap`), and two changes start on the same day (`timetables_range`).
- *A separate table of overrides* on top of the slots. The exclusion constraints would not see it, and each reader of slots
  would have to merge two tables.

## R2. Applying a weekly change to the dated lessons

**Decision**: In the transaction of the change, reconcile only the changed `slot_key`s, from the first date to the end of
the timetable or of the groups' activity period, in one statement. `reconcile_window` takes an optional list of slot keys.
No queue is involved.

**Rationale**: `reconcile_window` is already one idempotent statement and `app.desired_sessions` is the only rule for which
sessions exist. One slot over a school year is about 40 rows, and a swap about 80. Every later week is settled before the
person sees the confirmation (FR-012, FR-017), and `sessions_*_excl` refuses any clash with a dated change.

**Alternatives considered**: 14 days at once and the rest through the queue, as a publication does. A clash in week 5 would
then appear after the confirmation.

## R3. The first date of a weekly change

**Decision**: A pure function takes the first week in which neither the old nor the new time has started, and returns the
earlier of the two dates in that week. Weeks follow the school's first day.

**Rationale**: Moving Thursday to Monday on a Wednesday must not drop this week's lesson. This week stays as it is and the
change starts next Monday. Moving Thursday to Tuesday on the Sunday before applies in the same week.

## R4. Moving one lesson to another day

**Decision**: Add `sessions.slot_date`, the date the timetable planned, and use it with `slot_key` as the key of a generated
session. `session_date` is then free to change. The override list gets `date`.

**Rationale**: Today the key is `(slot_key, session_date)`. If the date changed, reconcile would create the original lesson
again. The planned date also gives the "moved" mark on the original place (FR-011).

**Kept single changes (FR-017)**: when a weekly change moves the weekday, a single change that is kept gets the `slot_date`
of the new weekday in the same week, so the week has one lesson and not two. When it is replaced, its overrides are cleared
and its values before are stored in the change.

## R5. One record for each change

**Decision**: A table `timetable_changes`, one row for each confirmed change or undo. Single changes keep their
`session_changes` rows, weekly ones their slot rows; both point to the change. A swap is one change with two of them.

**Rationale**: The recent list, undo, the notices, the family card and the assistant all need the same thing: who changed
what, when, and whether it was undone. Before and after are read from the existing rows.

`changes::publish`, which published apps still call, writes the same record, so there is one path for telling people.

## R6. Where the rules live

**Decision**: `crates/domain/src/timetable_change.rs` holds what fits, warnings, swaps, first date, undo rules and the card's
time window. SQL reads facts and keeps the tenant policies, the constraints and the immutability guards.

**Rationale**: Project rule: eligibility is in Rust. The same function answers the drag label, the window, the phones' list
of times, the assistant and the final check, so they cannot disagree. `app.extra_session_check` stays for extra sessions.

## R7. The drag in the browser

**Decision**: When a drag starts, or a lesson is opened, the page fetches the lesson's *blocks* once: day, from, to, kind and
the words of the reason. The island finds the block under the lesson while it moves. Windows and lists are HTML from the
server. The week is placed by the server, including lanes and the open and narrow days.

**Rationale**: The label must follow the pointer without a request for each move. The rules stay on the server and the words
come from the catalogue.

**Page weight**: measured on the built files, the scripts of every signed-in page take 26.7 KB of the 30 KB, of which 2.3 KB
are the web push scripts. The timetable page leaves those out through the existing `web_push_head` block. On a school's
own address, the install offer adds 1.1 KB. Toast takes 0.7 KB, which leaves 3.8 KB for the island. It is 1.8 KB today, with
moving, resizing and the keyboard. `GRID_ISLAND_GZIP_MAX` goes from 4 to 3.8 KB, the page limit stays at 30 KB, and the
budget test counts the install script for this page.

**Alternatives considered**: a script loaded at the first press. It hides weight from the budget test and delays the first
drag.

## R8. Telling people, five minutes later

**Decision**: Use the feature alerts that voice lessons and activities use (`inbox_alert_intents.feature_kind`,
`feature_ready_at`, `inbox_feature_sources`). A change writes one intent for the teachers and one for the guardians, ready
in five minutes, or at once when a lesson starts within two hours. The queue message is delayed by the same time and the
sweep covers a lost one.

**Rationale**: `feature_ready_at` already means "not before", and the audience is read again when it is sent. An undone
change has no audience, so nothing leaves. A change followed by a newer one on the same lesson, still waiting, also has none:
the newer one speaks for both, comparing with the last state people were told. If the two cancel out, nothing leaves.

Extra sessions (039) and cancellations (038) keep their own notices. Their outbox rows get a `not_before`, so an undo within
five minutes is silent there too.

**Alternatives considered**: delaying today's inbox notice. It would stay in «الرسائل», which the founder moved away from.

## R9. A time-sensitive push

**Decision**: A guardian alert for a lesson that starts within two hours uses the event `lesson_changed_soon`. iPhone sends
it with `interruption-level: time-sensitive`. Android sends it on a new channel, «تغييرات عاجلة في الحصص», of high
importance. The category stays the optional one.

**Rationale**: `push.js` and `push_payload` do this for urgent presence requests by category. Here it depends on the event,
because the category also carries ordinary notices. An installed app without the channel uses its default one.

## R10. The card on the family's Home

**Decision**: The card is a read, with no stored card. It takes the changes told to families, for the groups of a linked
child on the lesson's date, and a domain function keeps those inside the time window (FR-032a). «فهمت» stores one row for
the guardian, the child and the item. The read is added to the guardian Home query, not sent as another round trip.

**Rationale**: A card that expires by itself needs no job, and a guardian whose link ended loses it at once.

The notification centre is the office's (041), so guardians get no entry there. The spec was corrected.

## R11. Preparing a timetable

**Decision**: Keep the 003 draft, its clone and its publication. The new page shows it with the same week and the existing
slot routes. Three things are added: the hours window, which updates all the slots in one statement; the list of changes from
the existing `diff_slots`; and undoing one line, which gives the slot its values in the base timetable.

The slot constraints become `DEFERRABLE INITIALLY IMMEDIATE`: without it, moving all the lessons by ten minutes fails on the
first row that touches its neighbour, before the statement ends.

The clone and the comparison read the base as it is valid on the first day of the draft.

## R12. Two people, or a stale window

**Decision**: The window carries a fingerprint of each lesson as it was shown (date, times, teacher, room, state, and slot
revision). Confirming locks the rows and compares. A difference answers 409 with the lesson as it is now. A clash with
another change confirmed at the same moment is refused by the constraints. A client id makes a repeated confirmation
harmless.

## R13. Release

**Decision**: No release flag. Each slice in the plan is complete for the office and the old way stays until the slice that
replaces it. Published apps keep their routes, and the new API is additive.
