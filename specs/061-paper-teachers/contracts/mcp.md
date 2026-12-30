# Director assistant tools (026)

Added to `crates/app/src/mcp/catalog.rs`, over the JSON API and with its checks.

| Tool | Operation | Kind |
|---|---|---|
| `paper_sheets_list`, `paper_sheet_get`, `paper_sheet_resolve` | same names | read |
| `paper_sheet_create`, `paper_sheet_save`, `paper_sheet_finish`, `paper_check_in`, `paper_return_undo` | same names | write |
| `paper_attendance_send` | `paperAttendanceSend` | write; may alert families |
| `group_learning_unit_set`, `staff_work_set` | same names | write |
| `paper_choices_get`, `paper_choices_set` | same names | read, write |

`paper_attendance_send` and `paper_sheet_save` are described as telling families. For attendance the assistant is
told to call it with `preview` first and show the result.

No printing tool: an assistant cannot hand over a PDF. `send_behaviour_notes` gains `written_by`.
