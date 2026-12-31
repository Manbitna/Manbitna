# Assistant tools (026)

Same rules as every 026 tool: one membership, permissions checked for each call, the same code as the web, stable codes.

| Tool | Kind | Does |
|---|---|---|
| `timetable_week_get` | read-only | The week, for the school, a group, a teacher or a room |
| `lesson_change_options` | read-only | Times, swaps, teachers and rooms |
| `lesson_change_preview` | read-only | Before, after, warnings and audience for both answers to «متى؟» |
| `lesson_change_apply` | state-changing | Confirms. Needs the fingerprints of a preview, so it cannot skip it |
| `lesson_changes_list` | read-only | Recent changes |
| `lesson_change_undo` | state-changing | Undoes |

One-off sessions and single cancellations use `extra_session_add` and `session_cancel`. Preparing a timetable uses the
existing `timetable_*` tools; the hours window gets `timetable_hours_update`.
