# HTTP contract · 031 school conversations

**FR-001–007, FR-009–011.** Machine-readable contract: [openapi.yaml](openapi.yaml) (OpenAPI 3.0.3, consumed by `android/api` and `ios/ManbitnaAPI`). Follows [005](../../005-school-inbox/contracts/openapi.yaml) for identity, RFC 9457 localised problems, idempotency, timestamps and `Cache-Control: no-store`.

| Method and relative path | Behaviour |
|---|---|
| GET / PUT conversations/settings | Read or update school opt-in toggles (`groupChatEnabled`, `noticeDiscussionsEnabled`) with audit reason. |
| GET conversations/options | Return organiser capabilities, permitted groups, and addressable staff peers within caller's remit. |
| POST conversations/preview | Validate organiser scope and return unique reach, permitted segment labels, moderator and `previewToken`. Recompute at creation and return 409 on a changed preview. |
| POST conversations | Create a named room from approved segments with purpose, moderator, `clientId` and `previewToken`. |
| GET conversations | Return eligible summaries and unread counts. Never return other participants' private activity. |
| GET conversations/{id}/changes | Accept opaque signed cursor, return ordered visible posts/changes, `nextCursor`, `hasMore` and `resetRequired`. Include moderation and poll updates. |
| POST conversations/{id}/posts | Accept `clientId`, text and optional parent (notice answer), quote (group reply) or pollOptions (2–6 choices) within the same visible conversation. Return a stable post ID, `postPos` and server timestamp. |
| PUT conversations/{id}/me | Advance `lastReadPos` monotonically and update `muted` preference. No effect on 005 acknowledgement. |
| PUT conversations/{id}/posts/{postId}/vote | Set or withdraw own `useful` vote, `like` reaction or `poll` choice. Return permitted aggregates only. |
| GET / POST conversations/{id}/reports | Submit a private report (`POST`, any eligible member) or list open reports (`GET`, moderators/office only). |
| POST conversations/{id}/actions | Authorised `pin_post`, `unpin_post`, `hide_post`, `close`, `reopen`, `archive`, `assign_moderator` or linked `correction` with `clientId` and `reason`. |
| GET conversations/search | Arabic-normalised search strictly scoped to current access and member history floor (`post_pos >= history_from_pos`, `hidden_at IS NULL`). |

Extend 005 general notice draft, preview and publication with `discussionEnabled` (default `false`). Notice detail exposes `discussionConversationId` only when a discussion exists and the caller is eligible. All private replies continue to use 005 private thread endpoints.

Every mutation requires a `clientId` UUID. Recheck current access before replaying an existing write receipt; return 409 on key reuse with a different payload digest, closed/paused posting or stale `previewToken`; 404 on inaccessible resources; 422 on invalid input; 429 on rate limits.
