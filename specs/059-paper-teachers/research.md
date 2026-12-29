# Research: Teachers on paper, stage 1

Paths are under `crates/` unless they start elsewhere. Stage 2 (photo reading) is not planned; only what it
needs from the first printed sheet is decided here (R3).

## R1. A paper teacher may have no membership

`staff` rows point to `persons`. A teacher who was never invited has no membership, so nothing can be recorded
with their `actor_membership_id`, which every progress table requires.

**Decision**: the actor stays the office member who enters. The teacher comes from the sheet: each progress
table and `registers` get a nullable `sheet_id`, and the sheet names the teacher (`staff_id`).

**Rationale**: true in the audit trail (constitution IV), no fake membership, one new column per table, and
"entered by, from which sheet, for whom" is one join (FR-018).

**Alternatives**: a membership without an account for each paper teacher (grants a role to someone who never
accepted it, and appears in every people list); a separate link table (the push trigger of R6 fires on insert
and would not see it).

**Consequence**: work in a teacher's name always goes through a sheet, printed or not. For a broken phone the
office creates the sheet and opens it without printing (FR-003).

## R2. What a sheet stores

**Decision**: `paper_sheets.content` (jsonb) freezes what was printed: pupil ids in row order, session ids or
exercise ids in column order, passages as positions, choice labels. No names. State is not stored in it.

**Rationale**: the entry screen must match the paper (FR-017), a reprint must be identical, and stage 2 needs to
know which circle is what. The roster can change after printing: the entry screen shows the frozen rows, then
pupils who joined; it closes the rows of those who left.

**Alternatives**: rebuild from current data (drifts from the paper); store the PDF (045 FR-005 forbids it).

## R3. Number, code, corner marks

**Decision**: a number per school, taken as `max + 1` under an advisory lock. The code is a link,
`{school address}/p/{payload}` (`WebOrigin::for_school`). The payload is 35 bytes in URL-safe base64, 47
characters: type (sheet or teacher), id, layout version, page, and a 16-byte MAC. The MAC uses the secret of the
student cards with its own message prefix and includes the school.

**Rationale**: `check_in.rs` already signs cards this way, and `qrcodegen` is a dependency. A link and `mbc1:` cannot be
confused in the same camera. Another school's sheet fails like an unknown code (FR-039). The layout
version is in the code as well as the row, so a phone can choose the layout before asking the server.

**Why the school's address and not the main one**: sessions belong to a school's address (014), and the server must
know the school before it can read a sheet. The main address would need a lookup across schools, which
row-level security forbids. The address adds about 15 characters; school addresses are never renamed.

**Density**: a link of about 75 characters at medium correction is a 37-module code, 0.6 mm a module at the 22 mm the
sheets print. All codes of the drawn `sheets.pdf` decode at 150 dpi, on screen only. SC-012 checks it on real printers; the lever is the size.

Corner marks are four 5 mm black squares, 5 mm from the edges, in `print/sheet.css`. A test keeps their
position with the layout version: changing either needs a new version.

## R4. Printing within the limits

One request may use 10 ms of CPU and 50 subrequests; Browser Run on the free plan takes one request every 10
seconds. Each page needs a QR code, and cards already print 30 per document.

**Decision**: one document holds at most 30 pages and never splits a teacher. Beyond that the existing batches
page offers one button per document (`print/batches.html`). Rosters, sessions, lessons, exercises and
preferences are read in one query each for all groups of the batch.

**To prove in the first print task**: CPU for 30 pages with 12 recitation rows each, on the staging Worker.
Levers: lower the page limit, or draw the QR as an SVG path instead of an image.

## R5. Suggested passages

`plan` in `app/src/web/progress/maps.rs` already picks the next new passage and the revision, but is private to
the page and starts from the part being viewed when there is no history.

**Decision**: move it to `domain::progress` with an explicit start, and use it from the map and the sheet. The
sheet's revision is the passage most in need of it, or the latest one.

## R6. Families would not be told

`app.capture_feature_push()` (migration 0084) raises the progress push only when the actor's role is `teacher`.
An office entry would be silent, against FR-041.

**Decision**: replace the function so that a row with a `sheet_id` counts as teacher-authored. An office change
without a sheet (unit, goals) stays silent as today.

## R7. A late absence without an alert

`registers::sync_batch` and `registers::release` write the outbox events that alert families.

**Decision**: `registers.quiet`, set at submission when a sheet is entered after the session's date in the
school's time zone. Both functions skip the events of a quiet register. The marks are released as usual, so the
child's page shows them. A correction of a quiet register is quiet too.

**Alternative**: compare dates at release time (a normal register released the next day by the office would lose
its alert).

## R8. Entering attendance

**Decision**: reuse `sync_batch` with an optional sheet. The server builds the marks: crossed pupils as typed,
everyone else on that session's roster present, only if `taken` is confirmed. When the correction window has
closed, the late reason is filled with the sheet's number.

**Rationale**: roster check, conflict rule, receipts for repeated posts, audit and release all exist there. One
session per request, so a refusal on Tuesday does not undo Monday.

## R9. Entering progress for a whole group

`progress::record`, `practise` and `hand_in` take one pupil and cost up to three round trips each. A group of
35 would need over 100.

**Decision**: set-based versions (`record_many`, `practise_many`, `hand_in_many`, `write_notes`) using `unnest`,
with the same checks in the same statement. A sheet is saved whole or not at all: errors come back named by pupil
with everything typed still in the form (FR-030). Row ids derive from the sheet and the pupil, so posting twice
records once.

**To prove**: under 20 round trips for a sheet of 35 pupils.

## R10. The policy

`RecordProgress` is refused to the office, and its relationship check uses the actor's own person.

**Decision**: a new action `EnterForTeacher` whose resource names the teacher's person and the pupil or group. For
the director and administrators it defers to the existing `TeacherTeachesStudent`, `TeacherTeachesGroup` or
`TeacherReachesStudent` check on the teacher, at the date of the work. `RecordProgress` does not change. A second
action, `ManagePaper`, opens the list and printing. Behaviour slips use `DirectBehaviourNotes` plus the teacher's
reach.

**Alternative**: letting the office pass `RecordProgress` (would open every teacher button to them, with no
teacher named).

## R11. "Not set" learning unit

No row in `progress_preferences` already means nobody chose; only `preference()` turns it into a page.

**Decision**: `preference()` returns `Option`. Callers show "not set" and suggest nothing. No data migration
(FR-034). The start is a nullable `start_pos` on the same row. The map still needs a way to divide the page for
reading: it uses pages, labelled as a view, and offers no next passage.

**Effect to announce**: on the day this ships, every pupil without a row loses their suggestion until someone
sets the unit. Setting it for a whole group ships in the same change.

## R12. Three words

**Decision**: `progress_lessons.grade_word` (nullable) beside `mark`. The domain maps متقن, محفوظ and يحتاج مراجعة
to 20, 16 and 10, inside the ranges of `Evidence::of`, and a test ties the two. A typed mark leaves the word empty.

## R13. Ready-made choices

**Decision**: `paper_choices`, append-only, one row holding the nine labels of a school, at most 30 characters each.
Without a row, the defaults come from Fluent. The composed sentence is stored as the ordinary note text, so
reports need no change. The choices are edited in the «قواعد العمل» group of «إدارة المدرسة».

## R14. Behaviour slip

`behaviour_notes.author_membership_id` is required and drives who gets the family's reply.

**Decision**: the director stays the author membership and `written_by` (a person) names the teacher. Families see
`written_by` when present. Replies go to the director, who tells the teacher: a paper teacher reads no reply. The
read policy also lets the person in `written_by` read the note, for a teacher who has an account.

## R15. No new script for entry, except the grid

**Decision**: the entry forms are plain posts that work without JavaScript, using selects and radio groups. One
small script, `paper-entry.js`, adds letter keys, arrows and the warning before leaving with unsent changes. It
stays under 2 KB and loads on entry pages only. Nothing typed is kept in the browser's storage.

## R16. Phones

Both apps read the same entry model and post the same body as the web. The scanner looks at the text: `mbc1:` goes
to student check-in as now, a `/p/` link of the current school to the sheet. An older app posts the link to student
check-in and gets the usual "unknown card".

The contract is `contracts/openapi.yaml`, copied to the iPhone by `ios/ManbitnaAPI/sync-contracts.sh`.

## R17. Opening a link

**Decision**: `GET /p/{payload}` on the school's address. Signed out, it goes through sign-in and returns. Signed in,
the MAC is checked, then the right to the sheet, then it redirects to the entry screen with the place of FR-047.
Every failure is the same "not found" page. The path joins the ones whose token is hidden from logs
(`invalid_log.rs`) and those a school host serves without a role (`school_host.rs`).

- iPhone: `applinks:*.manbitna.com` is already in the entitlements; `/p/*` joins the served association file.
- Android: App Links today name `manbitna.com` and `staging.manbitna.com` only. A filter for
  `*.manbitna.com` with `/p/` is added; the verification file is served by every school address already.
- A person signed in to the app in another school, or in another role, is asked to switch, as notification links do.

## R18. Check-in

**Decision**: two more events, `returned` (with the page) and `return_undone`. A sheet is returned when, for each of its
pages, a `returned` event is newer than the last `printed`, `entered` and `return_undone`. Nothing else changes: due
and missing are computed as before.

**Rationale**: an attendance sheet comes back every day, so "returned" cannot be a flag. Entering a column sends the
paper back to the teacher, which the rule gives for free.

**Alternative**: marking a sheet returned whenever its code is opened. Refused: someone may open it only to look.

The phone posts each scan at once and shows the count; the same page twice changes nothing. On a computer, numbers are
typed or read by a hand scanner, which types the link and Enter: the field accepts both.

## R19. Codes on slips and requests

**Decision**: the payload's type is "teacher", the id is the `staff` id, and the page byte says which form (1 behaviour
slip, 2 request). No row is stored. The link opens `paper/enter` for that teacher and form.

**Rationale**: a slip is handwritten and unnumbered; giving it a record would add sheets nobody expects back.
