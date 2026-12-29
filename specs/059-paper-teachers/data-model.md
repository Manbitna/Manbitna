# Data model: Teachers on paper, stage 1

Next free migration when built (0121 today). Every table has `school_id`, tenant row-level security through
`app.enable_tenant_rls`, and grants to `manbitna_app` of `SELECT, INSERT` only. No new function for the app to
call. Rules live in `crates/domain`.

## New tables

### `staff_work_marks` (way of working, FR-001)

| Field | Notes |
|---|---|
| `id` | uuid |
| `person_id` | the teacher, → `persons` |
| `on_paper` | boolean |
| `set_by`, `set_at` | membership, time |

The latest row counts; no row means the app. Same shape as `insurance_marks`.

### `paper_sheets`

| Field | Notes |
|---|---|
| `id` | uuid |
| `number` | integer, unique per school |
| `kind` | `attendance`, `recitation`, `start`, `exercises`, `term`, `availability` |
| `layout` | smallint, version of the printed layout, from 1 |
| `staff_id` | the teacher, → `staff` |
| `group_id` | null for `availability` only |
| `session_id` | `recitation`, and `attendance` of one covered session |
| `term_id` | `term` and `availability` |
| `starts_on`, `ends_on` | period, inclusive |
| `content` | jsonb, frozen at creation, ids only (below) |
| `replaces_id` | the sheet this one replaces, unique |
| `created_by`, `created_at` | membership, time |

`pages` is derived from the number of pupils and the layout version.

`content` by kind, always with `students: [id]` except `availability`:

- `attendance`: `sessions: [id]`, one per expected register, so a school with a daily register has one column a day
  (004 FR-019)
- `recitation`: per pupil `new`, `review` (`[from, to]` or null), `owed: { lesson, asked }`
- `exercises`: `exercises: [root id]`
- `term`: `labels: [9 strings]`

### `paper_sheet_events` (append-only)

| Field | Notes |
|---|---|
| `id`, `sheet_id` | |
| `kind` | `printed`, `returned`, `return_undone`, `entered`, `finished` |
| `page` | `returned` only |
| `actor_membership_id`, `at` | |

`entered` is one save. `finished` closes a sheet with nothing more to enter; it needs no reason.

### `paper_choices`

`id`, `labels text[]` (exactly 9, each 1 to 30 characters), `actor_membership_id`, `recorded_at`. The latest row
counts; none means the defaults.

## New columns

| Table | Column | Why |
|---|---|---|
| `progress_lessons` | `sheet_id`, `grade_word` | FR-018, FR-024 |
| `progress_practice`, `progress_exercises`, `progress_handins`, `progress_notes`, `progress_goals` | `sheet_id` | FR-018 |
| `progress_preferences` | `sheet_id`, `start_pos` (1000 to 6214999) | FR-018, FR-033 |
| `registers` | `sheet_id`, `quiet boolean NOT NULL DEFAULT false` | FR-018, FR-021 |
| `behaviour_notes` | `written_by` → `persons` | FR-018 |

All nullable except `quiet`. `grade_word` is `mastered`, `memorized` or `revision`, only with a mark. The column
grants and the guard trigger of `registers` are extended so both columns are set with the submission and never
after.

Replaced: `app.capture_feature_push()`, so a progress row with a `sheet_id` counts as a teacher's (research R6).
Changed: the read policy of `behaviour_notes` adds `written_by = app.current_person_id()`.

## State of a sheet (derived)

| State | When |
|---|---|
| not printed | no `printed` and no `entered` event |
| with the teacher | printed, nothing due yet |
| not returned | something is due, not entered, and the sheet is not returned |
| returned | every page checked in since the last print or entry (research R18), something left to enter |
| entered | nothing left |
| replaced | another sheet has it as `replaces_id` |

Due and left, by kind:

| Kind | Left to enter | Due |
|---|---|---|
| `attendance` | sessions not cancelled whose register is not submitted | from each session's end |
| `recitation` | until `finished` | from the session's end |
| `start` | pupils still in the group without a unit | at once |
| `exercises`, `term`, `availability` | until `finished` | from `ends_on` |

"Waiting" in the list and on the home card means "not returned" and "returned" together (FR-005, FR-006). A register sent from elsewhere also empties its column.

Saving recitation, exercises, term or availability writes `entered`, and `finished` unless the office keeps the
sheet open for rows not yet returned.

## Rules

- `Sheet.can_enter`: the actor is office, the sheet is not replaced, and the teacher held the relationship on the
  date of the work: teacher of record for a session, assignment for progress (research R10).
- `Sheet.reprint`: same number while `content` rebuilt today is equal; otherwise a new sheet replaces it. A sheet
  with anything entered is not replaced: what is missing gets its own sheet.
- `Sheet.landing`: today's unsent session, else the first unsent one that is over, else the first empty row.
- `Sheet.warnings`: replaced, already entered, period not begun, pages missing.
- `Code.sheet`, `Code.teacher`: type, id, layout or form, page, MAC over school and all of them.
- `Attendance.taken`: required to send a column. Without it nothing is written.
- `Attendance.quiet`: entered after the session's date, school time.
- `Grade.word`: mastered 20, memorized 16, revision 10.
- `Repeat.done`: all or half of what was asked, rounded down, or a typed number up to what is owed.
- `Note.compose`: groups in order, labels joined by the Arabic comma, then typed text. Feedback and home activity
  at most 280 characters each.
- `Unit.missing`: no row in `progress_preferences`.
- `Unit.group`: writes only for pupils with none.

## Audit

Actions: `paper_mode_set`, `paper_sheets_printed`, `paper_returned`, `paper_entered`, `paper_choices_changed`. Corrections and
registers keep their own actions, with the sheet's number added.

## Demo data

`tools/seed/src/demo/paper.rs`: سعيد قدّور and رشيد زيتوني on paper, one sheet in each state, a group with one
pupil without a unit. The other seeded pupils get an explicit unit, so the demo does not open on "not set"
everywhere.
