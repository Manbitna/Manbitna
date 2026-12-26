---
description: Implementation tasks for 052 live voice lessons
---

# Tasks for 052 · Live voice lessons

[Specification](spec.md) · [Approved plan](plan.md) · [Data model](data-model.md) · [API](contracts/openapi.yaml) · [Validation](quickstart.md)

**Web simulator batch.** The current web implementation includes table-backed policy, lesson and seat state, audience review and role-specific pages. It delivers in-app cards and demo mailbox alerts. The live provider adapter, production expiry and delivery jobs, native API wiring and client parity remain separate tasks. A mixed web/native or simulator/live task stays unchecked until its full scope is complete.

Paths are relative to the repository root. Proposed new files are named where needed. Migration numbering follows the next free number at implementation. [P] marks work that can proceed alongside other marked tasks once their shared dependencies are in place.

## Phase 1 · Provider feasibility and setup

- [ ] T001 [P] Measure production web script sizes and startup on a slow phone, then release download sizes and cold launch on Android and iPhone. Record package versions and audio level availability in `specs/052-online-course/checklists/sdk-validation.md` (FR-012, FR-017).
- [ ] T002 [P] Verify provider removal, fresh reconnect, server-enforced speaking and host loss and deadline during control failures. Check app-side single admission and duplicate peer cleanup separately. Check client-visible metadata and absence of recording. Use the fictional, cost-bounded rehearsal in `specs/052-online-course/quickstart.md` and record results in `specs/052-online-course/checklists/provider-validation.md` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015).
- [ ] T003 Confirm voice preset billing, bounded duration and concurrency, account allowance and reset semantics before any billable test. Record evidence or the blocker in `specs/052-online-course/research.md` (FR-019).
- [x] T004 Record the feasibility verdict in `specs/052-online-course/checklists/provider-validation.md`. Keep real media disabled and return for architecture review if any gate fails. A simulator-only rehearsal may continue under the approved plan.
- [ ] T005 Generate and check Android and iPhone clients from `specs/052-online-course/contracts/openapi.yaml` using the existing app generators (FR-017).

## Phase 2 · Shared foundation

- [ ] T006 Add school-scoped schema, composite references, forced RLS, indexes, operation uniqueness and append-only history in the next `migrations/*_voice_lessons.sql`. Use [data-model.md](data-model.md) for `School voice policy.school key`, `School voice policy.enabled flag`, `School voice policy.duration`, `School voice policy.policy revision`, `Voice lesson.ID`, `Voice lesson.group`, `Voice lesson.subject reference`, `Voice lesson.host person`, `Voice lesson.host membership`, `Voice lesson.teaching or cover reference`, `Voice lesson.audience mode`, `Voice lesson.roster revision`, `Voice lesson.state`, `Voice lesson.sequence`, `Voice lesson.created time`, `Voice lesson.first live time`, `Voice lesson.deadline`, `Voice lesson.grace deadline`, `Voice lesson.close reason`, `Voice lesson.close time`, `Invitation.lesson and pupil key`, `Invitation.selection time`, `Lesson event.lesson and sequence key`, `Lesson event.event type`, `Lesson event.actor or named system cause`, `Lesson event.affected seat or path`, `Lesson event.timestamp`, `Lesson event.reason code`, `Lesson event.operation ID` and `Lesson event.request fingerprint` (FR-001, FR-004, FR-005, FR-016).
- [ ] T007 Extend the migration for admission and provider recovery. Use [data-model.md](data-model.md) for `Participation.lesson`, `Participation.seat`, `Participation.generation`, `Participation.acting membership`, `Participation.role`, `Participation.bound sign-in session reference`, `Participation.state`, `Participation.random provider alias`, `Participation.provider participant and peer references`, `Participation.connection times`, `Participation.hand sequence`, `Participation.current grant revision`, `Provider meeting.lesson`, `Provider meeting.generation`, `Provider meeting.opaque provider meeting and session references`, `Provider meeting.state` and `Provider meeting.last confirmed transition` in `migrations/*_voice_lessons.sql` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014).
- [ ] T008 Extend the migration and reuse the transactional outbox. Use [data-model.md](data-model.md) for `Recipient.lesson, pupil, membership and role key`, `Effects.lesson`, `Effects.generation`, `Effects.operation`, `Effects.status`, `Effects.next retry`, `Effects.unique effect key`, `Effects.webhook receipt IDs`, `Effects.semantic key`, `Allowance.allocation`, `Allowance.held and consumed seconds` and `Allowance.reservation per lesson` in `migrations/*_voice_lessons.sql` (FR-006, FR-007, FR-016, FR-019).
- [ ] T009 Revoke PUBLIC from new SQL functions and grant only required calls. Update the allowlist and tenant tests in `tests/access/tests/request_context.rs` and `tests/access/tests/demo_functions.rs`. Register `tests/access/tests/voice_lessons.rs` in `tests/access/tests/main.rs` (FR-005).
- [ ] T010 Implement shared transition rules and tests in `crates/domain/src/voice_lessons.rs`. Add the media port in `crates/app/src/services.rs` and bind a simulator in demo and local development. Exclude the live adapter, secrets and callbacks from the demo Worker in `crates/worker/src/lib.rs` (FR-015, FR-016, FR-018).

## Phase 3 · US1 · Start from a teaching group (P1)

**Independent test.** In a fictional school with two assigned groups, cancel a whole-group draft, start a subset from the group header and repeat from Home. Check one lesson, exact audience and the unchanged timetable.

- [ ] T011 [US1] Cover concurrent starts, stale roster, empty selection, failed host join, policy disablement, expiry and quota boundaries in `tests/access/tests/voice_lessons.rs` and `crates/app/tests/voice_lessons.rs` (FR-001, FR-003, FR-004, FR-019).
- [ ] T012 [US1] Implement teacher and cover scope, policy, roster review, idempotent prepare and host confirmation in `crates/db/src/voice_lessons.rs`. Use the locks and state rules in [data-model.md](data-model.md), including reservation, rollover and holding capacity until provider reconciliation (FR-001, FR-003, FR-004, FR-005, FR-016, FR-019).
- [ ] T013 [US1] Enforce the copy-wide simulator throttle in the same start transaction in `crates/db/src/voice_lessons.rs`. Return localised 429 and Retry-After from `crates/app/src/api/voice_lessons.rs` and `crates/app/src/web/voice_lessons.rs`. Cover concurrent fourth start, role and device changes, copy isolation, seeded rooms, existing lesson return and exact expiry in `crates/app/tests/voice_lessons.rs` (FR-018).
- [ ] T014 [US1] Wire policy, audience, start and host admission routes in `crates/app/src/api/voice_lessons.rs` and `crates/app/src/web/voice_lessons.rs`. Enforce CSRF on web and preserve register access. Add school opt-in controls (FR-001, FR-002, FR-004).
- [ ] T015 [P] [US1] Add group header, Home shortcut and 046 audience form to `crates/app/templates/schedule/teacher_group.html` and `crates/app/templates/voice_lessons/audience.html` (FR-002, FR-003).
- [ ] T016 [P] [US1] Add the same teacher and director journeys with the generated client in `android/app/src/main/java/com/manbitna/app/voice/VoiceSetup.kt` (FR-001, FR-002, FR-003, FR-017).
- [ ] T017 [P] [US1] Add the same teacher and director journeys with the generated client in `ios/Manbitna/Pages/Voice/VoiceSetup.swift` (FR-001, FR-002, FR-003, FR-017).
- [ ] T018 [US1] Test the teacher journey and timing on all clients using `specs/052-online-course/quickstart.md` (SC-001).

## Phase 4 · US2 · Hear about the lesson and join (P1)

**Independent test.** Seed a live simulator lesson with a student account, a guardian-only pupil, a shared guardian and an uninvited sibling. Check each alert, authorised Home and child card, and muted admission.

- [ ] T019 [US2] Test role and school isolation, unrelated child, sibling under another payer, expired substitute, revoked guardian, teacher-parent role switch, unselected classmate, duplicate delivery and stale links in `tests/access/tests/voice_lessons.rs` and `crates/app/tests/voice_lessons.rs` (FR-005, FR-006, FR-007, FR-008, SC-005).
- [ ] T020 [US2] Snapshot recipient paths, narrow them on access change and enqueue start alerts atomically at confirmed host join. Recheck each recipient on dispatch. Add the student and guardian category and independent push and email preferences in `crates/domain/src/notifications.rs`, `crates/db/src/notifications.rs`, `crates/db/src/voice_lessons.rs` and `crates/app/src/jobs.rs` (FR-005, FR-006, FR-007, FR-008).
- [ ] T021 [US2] Implement scoped card and detail reads, invitation destination, child context checks, explicit muted join, atomic seat reservation and versioned takeover in `crates/app/src/api/voice_lessons.rs`, `crates/app/src/web/voice_lessons.rs` and `crates/db/src/voice_lessons.rs`. Cover allowed and denied contract responses (FR-005, FR-008, FR-009).
- [ ] T022 [P] [US2] Add authorised cards and join confirmation to `crates/app/templates/homes/guardian.html` and `crates/app/templates/voice_lessons/invitation.html` plus the child record entry point (FR-008, FR-009).
- [ ] T023 [P] [US2] Add card, child context and alert routing for Android in `android/app/src/main/java/com/manbitna/app/voice/VoiceInvitation.kt` (FR-006, FR-008, FR-009, FR-017).
- [ ] T024 [P] [US2] Add card, child context and alert routing for iPhone in `ios/Manbitna/Pages/Voice/VoiceInvitation.swift` (FR-006, FR-008, FR-009, FR-017).
- [ ] T025 [US2] Seed fictional live and ended rooms in `tools/seed/src/demo/`. Check coverage in `tests/access/tests/demo_template.rs` and mailbox-only delivery and zero media traffic or credentials in `crates/app/tests/demo_mailbox.rs` and `crates/app/tests/voice_lessons.rs` (FR-018).
- [ ] T026 [US2] Check time to card and alert on 25-pupil fixtures, replay and opt-out in `specs/052-online-course/quickstart.md` (SC-002).

## Phase 5 · US3 · Listen, take turns and finish (P1)

**Independent test.** With one host and two listeners, grant and end a turn, mute, disconnect, retry, and close. Simulate state changes without media in demo. Repeat the media checks after passing the provider gate.

- [ ] T027 [US3] Test simultaneous offers, consent, role switch, removal mid-turn, stale generations, host loss, deadline, callback ordering and terminal closure in `crates/app/tests/voice_lessons.rs` and `tests/access/tests/voice_lessons.rs` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015).
- [ ] T028 [US3] Implement host-only roster, ordered hands, consent, grants, revocation, suspension and confirmed closure in `crates/db/src/voice_lessons.rs` and `crates/app/src/api/voice_lessons.rs`. Wire entitlement-change triggers, due deadlines and scoped recovery in `crates/worker/src/schedule.rs` and `crates/worker/src/queue.rs` (FR-005, FR-010, FR-011, FR-013, FR-014, FR-016).
- [ ] T029 [US3] After T004 passes, implement the provider port in `crates/worker/src/voice_lessons.rs` and signed callback handling registered in `crates/worker/src/lib.rs`. Enforce meeting generations, provider-confirmed removals, bounded usage, credential handling, duplicate peer revocation and replay-safe reconciliation. Reuse scoped refresh infrastructure in `crates/worker/src/live.rs` (FR-004, FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015, FR-019).
- [ ] T030 [P] [US3] Implement the web call surface in `crates/app/templates/voice_lessons/call.html` and `static/js/voice-lesson.js`, including simulated states and real SDK loading only after explicit entry in an enabled real environment (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T031 [P] [US3] Implement the same controls, level samples, reduced motion and reconnect on Android in `android/app/src/main/java/com/manbitna/app/voice/VoiceCall.kt` (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T032 [P] [US3] Implement the same controls, level samples, reduced motion and reconnect on iPhone in `ios/Manbitna/Pages/Voice/VoiceCall.swift` (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T033 [US3] Verify speaking, silence, reduced motion, host loss, ten muted retries and no changes to attendance or pay using `specs/052-online-course/quickstart.md` (SC-003, SC-004, SC-005, SC-006).

## Phase 6 · Parity, rollout and rollback

- [ ] T034 [P] Export Fluent strings from `locales/`, run i18n and parity checks, and review Arabic RTL, screen readers and school preferences on all clients. Verify authorised read-only connector discovery and notification preference parity in `crates/app/tests/voice_lessons.rs` (FR-008, FR-017).
- [ ] T035 [P] Verify Worker budgets, client sizes, 220 KB dedicated web call ceiling and 30 KB elsewhere using `tests/e2e/budget.spec.ts`. Check startup on representative low-end devices and prevent media prefetch or demo SDK load (FR-017, FR-018).
- [ ] T036 After T004 passes, declare staging and production infrastructure in `infra/modules/` and `infra/envs/`. Verify preset drift, absence of demo bindings, scoped credentials, free allocations and no exports. Document applicable provisioning and rollback in `infra/README.md` (FR-015, FR-018, FR-019).
- [ ] T037 Run targeted suites and verify redaction, audit, retention and school transfer approvals before live enablement. Rehearse cleanup, disablement, delayed event replay and allowance reconciliation with fictional users. Record results in `specs/052-online-course/checklists/provider-validation.md` (FR-005, FR-015, FR-016, FR-017, FR-018, FR-019).

## Dependencies and execution

- Begin with the spending boundary check in T003 before any metered part of T001 or T002. Offline size and API checks may proceed independently. Consolidate at T004. Any provider-dependent task or live trial requires the documented feasibility pass and an authorised staging environment.
- T005–T010 provide the shared contract and simulator. US1 establishes room creation. US2 can develop against a live fixture once the shared foundation exists and integrates after US1. US3 can develop against authorised simulated admissions and integrates after US2.
- For US1, split web, Android and iPhone setup after T014. For US2, split the invitation clients after T021. For US3, split the call clients after the shared actions and simulator are available. Integrate and verify all three before claiming parity.
- The first demonstrable increment is US1 with simulated media. The pilot release requires all three stories, successful provider checks and the rollout rehearsal.
