# Delivery decisions and pilot budget · 2026-12-16

## R1 · Split between 005 private threads and 031 shared conversations

- **Decision**: Keep 005 (`inbox_notices`, `inbox_threads`) as the sole authority for formal notices, acknowledgements, private enquiries, office assignment, and exceptional review. Add `discussion_enabled` to 005 drafts/notices and attach an optional `notice_discussion` conversation row in 031 when enabled. Keep group chat rooms (`group_room`) strictly in 031 tables.
- **Rationale**: Preserves 005's privacy boundary by construction (no shared table mixes private and public messages, no private-to-public forwarding, reading/voting/replying in a discussion never touches 005 acknowledgement rows).
- **Alternatives considered**: Putting public replies inside `inbox_threads` (rejected: risks privacy boundary bugs and breaks 005's one-to-one thread assignment model); third-party hosted chat (rejected: introduces a second permission model and data store, violates Pilot-First Simplicity and Law 18-07 data minimisation).

## R2 · Live delivery transport: Cloudflare Durable Objects with WebSocket hibernation

- **Decision**: Use one hibernating Durable Object class (`SchoolLive`, binding `CHAT_LIVE`, SQLite class migration `v1-school-live`) per environment and school to send generic `{"v":1,"type":"refresh"}` wake frames to tagged sockets. Clients re-fetch authorised changes over HTTP with opaque cursors. Provide an in-process `LocalLiveHub` in `crates/devserver` implementing the same `LiveNotifier` port and `/api/v1/m/{membershipId}/conversations/live` WebSocket protocol (`manbitna.live.v1`) for local development and E2E testing.
- **Rationale**: `worker 0.9.0` exposes `State::accept_websocket_with_tags`, `State::get_websockets_with_tag`, and attachment serialisation. Hibernation avoids burning Free-tier GB-s while sockets sit idle, generic refresh frames never leak message bodies or room IDs, and PostgreSQL remains the sole authority for permissions and ordering.
- **Alternatives considered**: Continuous HTTP polling (rejected: exhausts the 100k Worker requests/day free tier even in quiet rooms); pushing message payloads over WebSocket (rejected: breaks re-check-on-read revocation under Constitution Principle III).

## R3 · Room organiser remit, guardian attribution, and polls/reactions (clarified 2026-12-16)

- **Decision**:
  - Organisers: Office (`director`, `administrator`) may combine any verified school segment (`all_staff`, `teachers_only`, `group_teachers`, `group_guardians`, `committee_member`); `teacher` may combine their currently taught groups (`group_teachers`, `group_guardians`) and named active staff peers (`committee_member`). `guardian`, `finance_officer`, and `student` cannot create rooms; `student` is denied all 031 shared conversations.
  - Guardian attribution: Other guardians see only the localised role label (`وليّ أمر`, never the guardian's personal name); authorised staff and moderators see `name · role`.
  - Reactions & polls: Single toggleable `like` (`أعجبني`) per membership per chat post; any eligible room member may create a single-choice poll (2–6 non-empty distinct options, changeable while active, aggregate counts only).
- **Rationale**: Matches the approved Arabic prototype, prevents accidental family directories, and keeps the data model compact (one `conversation_votes` table covers `useful`, `like`, and `poll` votes).
- **Alternatives considered**: Multi-emoji reaction palettes (deferred: YAGNI for pilot); office-only room creation (rejected: teachers coordinate trips and committees directly in the prototype).

## R4 · Ordering, cursor safety, and idempotency

- **Decision**: Lock the `conversations` row (`FOR UPDATE`) inside each mutating transaction to allocate strictly monotonic `change_pos` (and `post_pos` for new posts). Encode opaque sync cursors as HMAC-signed tokens binding `(school_id, membership_id, role, conversation_id, access_generation, change_pos)`. Require a client UUID (`clientId`) on every write, stored in `conversation_write_receipts` with SHA-256 request digest.
- **Rationale**: Prevents readers from advancing past an uncommitted lower position, automatically forces a clean reset when access generation changes (revocation, rejoin, role switch), and guarantees zero duplicates across interrupted mobile retries (SC-004).

## R5 · OpenAPI 3.0.3 contract and mobile parity

- **Decision**: Author `specs/031-school-conversations/contracts/openapi.yaml` in OpenAPI 3.0.3 (matching 005 and 030 so both `swift-openapi-generator` and `openapi-generator` for Android consume it directly). Register `Conversations031` in `ios/ManbitnaAPI/` and `:api` codegen in `android/api/build.gradle.kts`, and add `Conversations` / `ConversationDetail` to `SchoolPage` in both native apps and `specs/017-ios-app/contracts/parity.md`.
- **Rationale**: Satisfies Constitution Technology Constraints (API contract before implementation, native Android + iPhone parity enforced by `cargo run -p tokens -- parity`).

## R6 · Pilot free-tier budget and staging gate

[Cloudflare's pricing table](https://developers.cloudflare.com/durable-objects/platform/pricing/) lists 100,000 Durable Object requests and 13,000 GB-s per day on Free. Upgrades and internal calls count; outgoing frames are free; incoming WebSocket messages count at 20:1.

Illustrative day with 30 readers active for two hours, 300 posts, ten awake readers per post, one refresh request per reader per post, one immediate object call per post, 60 upgrades and reconciliation every five minutes:

- 720 periodic reads plus 3,000 triggered reads, 300 sends and 60 upgrades give 4,080 Worker requests before extra pages, initial reads, fallback, queues and retries.
- 360 object requests before disconnects, invalidations and extra batches.
- Stress case with 500 connected readers receiving 200 posts each gives 100,000 triggered reads alone. Coalesce bursts, prioritise active views, batch summaries and avoid per-recipient queue jobs.

Measure the real mix against the shared pilot ceilings of 100k Worker requests, 100k database queries and 10k queue operations per day. Each request must fit 10 ms CPU and 50 subrequests, targeting 5 ms and five database round trips. Capture p95 delivery and catch-up, queue retries, hibernation duration and reconnect spikes in staging (`checklists/validation.md`) before enabling live delivery in production. Live delivery stays behind `CONVERSATIONS_LIVE_ENABLED` so it can be disabled independently without losing HTTP history or formal 005 alerts.
