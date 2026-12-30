# Contract: real-time business events (`ev=biz`)

`ev=biz` entries follow `specs/032-observability/contracts/log-fields.md`. Every field is a closed enum, UUID, or integer. Free text and personal data are prohibited by type construction.

## Keys

| Key | Type | Required | Description |
|---|---|---|---|
| `ev` | `"biz"` | yes | Entry kind |
| `lvl` | `"info"` | yes | Always `info` |
| `env` | enum | yes | `production`, `staging`, `demo`, `dev` |
| `rev` | text | yes | Deployed short commit |
| `req` | UUID | yes | Server request ID |
| `school` | UUID | when known | School ID from request context |
| `event` | enum | yes | `BizEvent` snake_case variant |
| `role` | text | when known | Verified actor role from request context |
| `surface` | enum | yes | `web`, `api`, `mcp`, `system` |
| `mode` | enum | optional | `BizMode` variant (e.g. `offline`, `qr`, `paper`, `urgent`, `read`, `act`) |
| `count` | integer | yes | Number of items represented (`>= 1`) |

## Allowed `event` values

`register_submitted`, `register_synced`, `check_in_scanned`, `teacher_absence_reported`, `cover_decided`, `extra_session_created`, `session_cancelled`, `notice_published`, `notice_acknowledged`, `conversation_posted`, `behaviour_note_created`, `activity_published`, `activity_answered`, `suggestion_submitted`, `suggestion_decided`, `presence_requested`, `presence_answered`, `presence_escalated`, `pupil_absence_announced`, `student_enrolled`, `import_applied`, `invitation_sent`, `invitation_accepted`, `progress_recorded`, `voice_lesson_started`, `voice_lesson_closed`, `payment_recorded`, `payment_reversed`, `receipt_issued`, `paper_sheet_entered`, `operator_access_opened`, `operator_access_ended`, `pdf_printed`, `mcp_tool_called`.

## Allowed `mode` values

`online`, `offline`, `qr`, `paper`, `urgent`, `routine`, `group`, `direct`, `praise`, `concern`, `incident`, `payment`, `reversal`, `refund`, `read`, `act`, `manual`, `auto`.

## Emission rules

- Emitted only for requests that finish with HTTP 2xx or 3xx.
- Bounded to 32 `ev=biz` entries per request.
- Never includes names, emails, phones, titles, notes, bodies, raw paths, SQL, or individual person/student/group IDs.
