# MCP tools: behaviour notes (040, director server 026)

Added to `crates/app/src/mcp/catalog.rs`; each maps 1-to-1 to an API route in `openapi.yaml` and runs under
026 FR-004, FR-005 and FR-015. Demo copies send nothing outside the demo mailbox (026 FR-018).

| Tool | Route | Annotation (026 FR-017) |
|---|---|---|
| `list_behaviour_notes` | `GET /behaviour-notes` | read-only |
| `get_behaviour_note` | `GET /behaviour-notes/{id}` | read-only (records a staff read in the note's history, as on the web) |
| `list_student_behaviour_notes` | `GET /students/{id}/behaviour-notes` | read-only |
| `get_behaviour_compose` | `GET /students/{id}/behaviour-notes/compose` | read-only |
| `preview_behaviour_notes` | `POST /behaviour-notes/preview` | read-only |
| `get_behaviour_forward_preview` | `GET /behaviour-notes/{id}/forward` | read-only |
| `send_behaviour_notes` | `POST /behaviour-notes` | destructive (when guardians are in the audience the family cannot un-receive it; the hint is set on the tool) |
| `correct_behaviour_note` | `POST /behaviour-notes/{id}/corrections` | state-changing |
| `withdraw_behaviour_note` | `POST /behaviour-notes/{id}/withdraw` | destructive |
| `acknowledge_behaviour_note` | `POST /behaviour-notes/{id}/acknowledge` | state-changing |
| `forward_behaviour_note` | `POST /behaviour-notes/{id}/forward` | destructive |
| `set_behaviour_follow_up` | `PUT /behaviour-notes/{id}/follow-up`: a date, `done: true` (FR-045), or neither to cancel | state-changing |
| `record_behaviour_contact_outcome` | `POST /behaviour-notes/{id}/contact-outcome` | state-changing |
| `list_behaviour_staff_messages` | `GET /behaviour-notes/{id}/staff-messages` | read-only |
| `send_behaviour_staff_message` | `POST /behaviour-notes/{id}/staff-messages` | state-changing |

Excluded, documented under 026 FR-019:

- Dialling a call: a phone action on the director's device.
- `exportBehaviourNotes`: a file download; over MCP the director reads notes through the reading tools.

MCP search (026 FR-006) never matches note text or motives (FR-031).
