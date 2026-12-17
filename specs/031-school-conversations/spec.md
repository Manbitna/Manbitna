# Feature Specification: School conversations

**Status** Clarified & ready for planning · 2026-12-16 · 031-school-conversations
**Input** Group chat for school segments, a possible inter-school extension and public or private responses to director and staff notices.

[Technical plan](plan.md) · [Prototype walkthrough](quickstart.md) · [Delivery contract](contracts/live.md)

![Arabic phone views of a notice, team chat and private reply](../../design/mockups/031-school-conversations/overview.png)

## Clarifications

### Session 2026-12-16

- Q: Who may create group chat rooms and combine verified segments? → A: Office (director & administrator) across any school segment plus explicit adult committee grants; teachers for their own taught groups and named staff peers. Guardians, finance officers, and students cannot create rooms.
- Q: How should guardian author attribution appear on shared discussion and guardian-room posts? → A: Show only the role label (`وليّ أمر`, no personal name) to other guardians; show the guardian's name alongside the role label to authorised staff and moderators.
- Q: What reaction set and poll-creation permission apply in group chat rooms? → A: Single `أعجبني` (like) toggle per member per post; any eligible room member can create a single-choice poll (2–6 options, vote changeable while open, aggregate counts only).
- Q: What surfaces are delivered in this implementation? → A: Full vertical implementation across PostgreSQL, Rust domain/db/app, Cloudflare Worker `SchoolLive` Durable Object + OpenTofu/wrangler, Web (Askama + htmx + WebSocket island), OpenAPI 3.1 + Android Compose + iOS SwiftUI parity, Fluent i18n, demo seed/mailbox, and automated access/unit/E2E tests.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ask once or ask privately (Priority: P1)

A teacher asks about bus departure under a director's trip notice. Another reader finds the official answer. A personal scheduling issue goes privately to the office. This saves repeat enquiries while protecting families.

**Independent test** Open the trip as a recipient, ask in both places and inspect a second recipient's view.

1. Given discussion is enabled, when a recipient asks a question, eligible readers see it with its answers grouped beneath it.
2. Given an unsent private draft, when switching back to discussion, neither its text nor its existence appears there.

### User Story 2 - Coordinate a group (Priority: P1)

The director brings teachers and office staff together for a trip. A teacher replies to a specific message and votes on a meeting time. This keeps logistics out of official notices.

**Independent test** Create a room from overlapping segments, send a message, reply and reopen it.

1. Given two qualifying segments, when previewing membership, each person counts once.
2. Given a teacher loses their last qualifying assignment, when opening an old link, the room and previews are unavailable.

### User Story 3 - Publish and moderate (Priority: P2)

A permitted staff member chooses the audience and reply policy before publishing, then closes discussion after answering. This bounds the work of moderating a notice.

**Independent test** Publish one private-only notice and one with discussion and compare controls.

1. Given a private-only notice, when opened, no discussion composer exists.
2. Given a closed discussion, when reopened by a recipient, prior answers remain readable and private contact remains available.

### User Story 4 - Stay in sync on a phone (Priority: P1)

A teacher loses reception after sending a reply. On reconnection the teacher sees a single copy and catches up on the group. A former substitute returning to the same link sees no history.

**Independent test** Disconnect after the server commits, retry, then revoke the substitute while a second device is open.

1. Given the same send is retried, when the sender is still eligible, both devices converge on one post in the same position.
2. Given access has ended, when the device reconnects, it clears the conversation and cannot replay a pending send or obtain new activity.
3. Given live updates are unavailable, when a reader refreshes, the inbox still shows authorised committed content.

### Edge Cases

A role switch clears the visible thread. Recheck access and closure before retrying an offline send. Suppress duplicate deliveries and hide quoted content when its source is hidden. A correction links to the original and never widens the audience.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** Directors and authorised staff can publish within 005's audience limits. Show deduplicated reach and default to private replies. Allow an explicit additional audience discussion for general notices. Existing and individual notices, financial, attendance and automated alerts remain private.
- **FR-002** Public means the sender and still-eligible original recipients only. 005 FR-016 still protects all private threads. Preserve 005 FR-013–015 for private threads, including logged exceptional review. Never expose private counts, contact fields or recipient lists to peers. No private-to-public forwarding.
- **FR-003** Separate drafts by school, role, notice, visibility and reply target. Label destination before sending. Allow one level of answers, one useful vote per reader per question and a clearly identified official answer from the publisher. Reading, voting or replying never acknowledges.
- **FR-004** Authorised organisers — office staff (director and administrator across any school segment plus explicit adult committee members) and teachers (for their own taught groups' teachers or guardians, plus named staff peers) — can name a room and combine verified segments (staff, teaching teams, class guardians, committees with explicit grants) within their remit. Guardians, finance officers and students cannot create rooms. Preview unique reach, purpose and moderator. Recheck current membership for every operation. Members see posts from their latest join onward. No public links. Only adults can join or publish in shared spaces. Keep 005's existing student enquiries private.
- **FR-005** Support chronological messages, quoted replies, a single toggleable reaction (`أعجبني`) per member per post, single-choice polls created by any eligible room member (2–6 options, vote changeable while the room is open, aggregate results only), pinned context, unread markers, room mute and Arabic search. Muting does not suppress formal notices. Retry failed sends without duplication.
- **FR-006** Readers can report a post. Designated moderators can hide with reason, close posting or archive. Preserve originals and audit actor, time and reason for moderation, corrections and membership changes. For family contributions, show only the role label (`وليّ أمر`, never the guardian's personal name) to other guardians, while showing name and role label to authorised staff and moderators; warn against sharing personal information. No family directory.
- **FR-007** Keep school and role visible in Arabic RTL on phones and desktop. Apply 001 identity and 005 discreet delivery rules, including demo mailbox. Search, counts, quotes, alerts and deep links obey identical access boundaries.
- **FR-008** No school can discover or access another. A future partnership concept may illustrate mutual approval, named adult delegates, a stated purpose, expiry and unilateral withdrawal. No lookup or invitation until Principle II is amended and a separate agreement and access model are reviewed.
- **FR-009** While connected, readers see new messages without refreshing. Recover missed, duplicate and reordered updates after resume. Indicate pending and failed sends separately from accepted posts. Never reuse a pending send across roles, schools or visibility choices.
- **FR-010** On loss of access, deny further reads and sends, remove stale content on the next access check and stop subsequent alerts. Clear local state on sign-out or context change. Keep manual refresh and sending available during a live-update outage.
- **FR-011** Schools opt in separately to group chat and discussion. Disabling either stops new shared posts there and retains authorised history. Each shared space requires an active staff moderator. Pause contributions when there is no eligible moderator. Closing a discussion leaves private enquiries open.

### Key Entities

A room has segment rules and dated grants. A notice retains its audience snapshot and reply policy. A contribution records author, time, parent and destination for attribution and threading. Votes need a membership reference to prevent duplicates. Moderation records protect history. No new profile fields.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** In a phone trial, 5 of 5 readers correctly predict who sees each reply and send a private question without assistance.
- **SC-002** At least 4 of 5 staff find the official departure time within 20 seconds and create the intended group within one minute.
- **SC-003** Zero unauthorised disclosures in the access matrix, including after revocation.
- **SC-004** With 30 active readers on a healthy pilot connection, 95% of accepted text messages appear within 3 seconds. On reconnection a reader one page behind catches up within 5 seconds in 95% of trials. No duplicate committed messages across 100 interrupted sends.

## Assumptions

This request supplies demand for exploring moderated discussion under Principle VIII. School opt-in, adult participation and text-first chat are proposed defaults. No change to live 005 until approved. Calls and file sharing are outside this review.
