# Data model — 029

Migrations from `0075`. Every table has `school_id`, tenant RLS, `SELECT, INSERT` grants only,
`actor_membership_id`, `recorded_at` and an identity `position`. “Current” means the row with the
highest `position` for its key. Nothing is updated or deleted.

A passage is a half-open interval `[from_pos, to_pos)`. A position is
`verse_number * 1000 + offset`, with verses numbered 1 to 6214 and `offset` 0 to 999 inside a verse.

| Table | Key of “current” | Fields | Rules |
|---|---|---|---|
| `progress_lessons` | `root_id` | `id`, `root_id`, `student_id`, `from_pos`, `to_pos`, `taught_on`, `kind` (new, recent, distant), `mark`?, `errors`, `prompts`, `target`, `reason`?, `voided` | mark 0–20; errors, prompts 0–99; target 0–999; `from_pos < to_pos`; not future; a correction needs `reason`, same `root_id` and student |
| `progress_practice` | `id` (all rows add up) | `lesson_root_id`, `count`, `practised_on`, `reason`? | count may be negative only with a reason; the sum stays between 0 and 999 |
| `progress_preferences` | `student_id` | `unit` (0–6), `verse_group_size` | size 1–286 |
| `progress_settings` | school | `deduction` | 0–20, default 1 when there is no row |
| `progress_exercises` | `root_id` | `id`, `root_id`, `group_id`, `title`, `subject`, `due_on`, `withdrawn`, `reason`? | title ≤ 120, subject ≤ 60; withdrawal needs `reason` |
| `progress_handins` | (`exercise_root_id`, `student_id`) | `received`, `reason`? | undoing a receipt is a new row with `reason` |
| `progress_notes` | (`student_id`, `term_id`) | `feedback`, `home_activity` | each ≤ 280 |
| `progress_goals` | (`student_id`, `period_kind`) | `new_target`, `revision_target` | new 0–6214, revision 0–2000 |

Actions recorded in the audit trail: lesson corrected or voided, practice reversed, unit changed,
deduction changed, goals changed, exercise withdrawn, hand-in reversed.

## Derived values

- **Mark**: mean of current, non-voided lessons with a mark whose `taught_on` is in the period.
- **Repetitions**: per lesson root, `min(sum(practice), target)`, summed; target 0 is unassigned.
  The lesson’s `taught_on` decides its period.
- **Absence days**: from `student_attendance_effective` with `released_at` set, grouped by date
  (FR-011).
- **Passage state**: FR-006 over the latest mark covering each part of the interval.
- **Outstanding exercise**: not withdrawn, `due_on` before today, pupil enrolled in the group on
  `due_on`, current hand-in not received.
