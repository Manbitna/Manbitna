# MCP tools contract: 039 (director, feature 026)

Same rules as every 026 tool (026 FR-003 to FR-005, FR-015 to FR-018): one director membership in one
school, permissions re-checked per call, the same domain code as the web and API, stable error codes,
localised messages, demo copies route every message to the demo mailbox.

| Tool | Annotation (026 FR-017) | Does | Spec |
|---|---|---|---|
| `extra_sessions_list` | read-only | Week, month or all; filters unseen, teachers, office, cancelled | FR-019 |
| `extra_session_get` | read-only | One session with check and history | FR-020, FR-035 |
| `extra_session_check` | read-only | Availability check with names, free rooms and teachers | FR-011–FR-014 |
| `extra_session_add` | state-changing | Add, live at once or as a draft | FR-002, FR-015 |
| `extra_session_edit` | state-changing | Date, time, room, teacher, type, note, optional reason | FR-025 |
| `extra_session_cancel` | destructive | Cancel with optional reason; sends the families' follow-up | FR-026, FR-030 |
| `extra_session_mark_seen` · `extra_sessions_mark_all_seen` | state-changing | Seen for the calling member | FR-021 |
| `extra_session_types_list` | read-only | All types with state | FR-005a |
| `extra_session_type_add` · `extra_session_type_rename` · `extra_session_type_hide` · `extra_session_type_show` | state-changing | 1–12 active | FR-005a |

Every state-changing call writes an `extra_session_events` row with `channel = mcp` and a 001 audit event.
No 039 capability is excluded from MCP (026 FR-019).
