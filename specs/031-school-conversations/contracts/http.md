# HTTP design for web and native clients

**FR-001–007, FR-009–011.** Draft operations under `/api/v1/m/{membershipId}`. Complete OpenAPI 3.1 schemas and generated-client fixtures before implementation. Follow [005](../../005-school-inbox/contracts/openapi.yaml) for identity, localised problems, idempotency, timestamps and no-store responses.

| Method and relative path | Behaviour |
|---|---|
| POST conversations/preview | Validate organiser scope and return unique reach, permitted segment labels and moderator. Recompute at creation and require reconfirmation on a changed preview. |
| POST conversations | Create a named room from approved segments with purpose, moderator and preview token. |
| GET conversations | Return eligible summaries and unread counts. Never return other participants' private activity. |
| GET conversations/{id}/changes | Accept opaque cursor, return ordered visible changes, next cursor and hasMore. Include moderation and poll changes. |
| POST conversations/{id}/posts | Accept text and optional parent, quote or poll within the same visible conversation. Return a stable post ID, position and server timestamp. |
| PUT conversations/{id}/me | Advance read position monotonically and update mute preferences. No effect on 005 acknowledgement. |
| PUT conversations/{id}/posts/{postId}/vote | Set or withdraw own useful vote, reaction or poll choice. Return permitted aggregates. |
| POST conversations/{id}/reports | Submit a private report to eligible moderators. |
| POST conversations/{id}/actions | Authorised pin, hide, close, archive or linked correction with target and reason. |
| GET conversations/search | Normalised text search within current access and history window. Apply access before matching, counting and paginating. |

Extend 005 general notice preview and publication with a private-only default and an optional discussion policy. Persist the policy on the audience snapshot. Notice detail exposes a discussion locator only to eligible readers. Use 005 private thread creation and messaging for every private reply. A public post cannot reference a private thread. Reject incompatible audience flags and unsafe policies.

Require a client UUID on each mutation. For example, an authenticated post includes `{"clientId":"10000000-0000-4000-8000-000000000001","text":"متى نلتقي؟"}`. Recheck current read access before returning an existing receipt. Return 409 on key reuse with a changed payload, closed posting or changed preview, 404 on inaccessible resources, 422 on invalid content and 429 for rate limits. On a stale cursor return an authorised reset instruction, discard stale pages and reload. Never replay a different destination automatically.
