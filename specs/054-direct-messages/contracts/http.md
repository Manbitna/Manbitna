# Contracts: 054

Mobile contracts are added to `specs/031-school-conversations/contracts/openapi.yaml` before client work.
All routes are school- and role-scoped; a refusal for someone else's conversation is 404.

| API | Web | Does |
|---|---|---|
| `GET /messages?kind=all\|private\|groups\|discussions&only=unread\|enquiries\|handover&before=` | `GET /conversations` | one list; items are `conversation` or `thread` |
| `GET /messages/search?q=` | same page, `?q=` | `conversations`, `people`, `posts` |
| `GET /messages/recipients?q=` | new-message dialog | people the actor may write to, by section, with `joined` and, when the actor may see it, `phone` |
| `POST /conversations/direct {personId, as: staff\|guardian}` | `POST /conversations/direct` | open or create; returns the id, or `not_joined` |
| existing `/conversations/{id}/changes`, `/posts`, `/me`, `/reports` | existing | also serve `direct`; no polls, votes or moderation actions |
| `POST /conversations/{id}/review {reason, key}` | same | director or administrator, not a participant |
| `GET /conversations/reports` | office page | open reports on direct conversations, for director and administrators |
| `POST /conversations/reports/{reportId} {status: reviewed\|dismissed, note?}` | same | close a report |

`GET /conversations` (API) excludes `direct` unless `includeDirect=true` is asked for: installed apps never send it, and the phone apps of this story use it to list private conversations until `GET /messages` (US2) lands.

The conversation summary gains `peer {personId, name, role, profile?}` and `reviews [{at, actor, reason}]`.

## Agent access (026)

Director tools: list messages, get a conversation, send, open a direct conversation. Own conversations only; no review tool.

## Screens

As `design/mockups/054-direct-messages/`. Android and iPhone use the same page and component names (parity check).
