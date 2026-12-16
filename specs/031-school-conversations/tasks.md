# 031 prototype tasks
## Setup and foundations
- [x] T001 Build RTL workspace and fictional catalog under design/mockups/031-school-conversations (FR-007).
## Stories in order after T001
- [x] T002 [US1] In that workspace show official answers, helpful votes, separate private and public drafts (FR-002–003).
- [x] T003 [US2] Add group creation, chat, poll and partnership storyboard there (FR-004–005, FR-008).
- [x] T004 [US3] Add notice publishing, policy and closure there (FR-001, FR-006).
## Validation after all stories
- [x] T005 Exercise quickstart.md flows and capture desktop and phone previews.

## Planned production work · separate implementation PRs

- [ ] T006 Validate the Rust class, hibernation, reconnect and free-tier budget in a fictional staging spike per research.md (FR-009–010).
- [ ] T007 Finalise contracts/openapi.yaml, generated mobile clients and fixtures, including errors and replay, before implementation (FR-001–011).
- [ ] T008 Add migrations, 001 access tests, append-only audit and transactional delivery in crates/db. Register the new module in tests/access/tests/main.rs. Cover all negative cases in plan.md (FR-002, FR-004, FR-006–011).
- [ ] T009 [US1] Extend 005 policy, discussions, private destination and official answers in crates/domain and crates/app with web, Android and iPhone parity (FR-001–003).
- [ ] T010 [US2] Implement group eligibility, posts, votes, polls, mute, pins, search and unread state across all three clients with grant expiry tests (FR-004–005).
- [ ] T011 [US3] Deliver reporting, closure, moderation, corrections and school controls in all clients before enabling shared writing (FR-006, FR-011).
- [ ] T012 [US4] Add the Cloudflare adapter in crates/worker, CI-rendered bindings, outbox recovery, targeted refresh and session invalidation. Exercise contracts/live.md (FR-009–010).
- [ ] T013 Include fictional fixtures in tools/seed/src/demo/ and mailbox coverage with each slice. Test no partnership route exists. Run RTL, parity, device, budget, second-school and SC-001–004 checks before release (FR-007–008).
