---
description: Implementation tasks for 052 live voice lessons
---

# Tasks for 052 · Live voice lessons

[Specification](spec.md) · [Plan](plan.md) · [Data model](data-model.md) · [API](contracts/openapi.yaml) · [Validation](quickstart.md)

**Web simulator batch.** The current web implementation includes table-backed policy, lesson and seat state, audience review and role-specific pages. It delivers in-app cards and demo mailbox alerts. Live web uses the RealtimeKit adapter, delayed deadline jobs, scheduled reconciliation and the existing alert queue. Staging acceptance and native API and client parity remain open. A mixed web/native or simulator/live task stays unchecked until its full scope is complete.

Paths are relative to the repository root. Proposed new files are named where needed. Migration numbering follows the next free number at implementation. [P] marks work that can proceed alongside other marked tasks once their shared dependencies are in place.

## Phase 1 · Provider feasibility and setup

- [ ] T001 [P] Measure production web script sizes and startup on a slow phone, then release download sizes and cold launch on Android and iPhone. Record package versions and audio level availability in `specs/052-online-course/checklists/sdk-validation.md` (FR-012, FR-017).
- [ ] T002 [P] Verify provider removal, fresh reconnect, server-enforced speaking and deadline closure during control failures. Check app-side single admission and duplicate peer cleanup separately. Check client-visible metadata and absence of recording. Use the fictional rehearsal in owner-enabled staging in `specs/052-online-course/quickstart.md` and record results in `specs/052-online-course/checklists/provider-validation.md` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015).
- [x] T003 Record owner-managed spending and the environment enablement decision in `specs/052-online-course/research.md` (FR-019).
- [x] T004 Record the feasibility verdict in `specs/052-online-course/checklists/provider-validation.md`. Keep real media disabled and return for architecture review if any gate fails. A simulator-only rehearsal may continue under the approved plan.
- [ ] T005 Generate and check Android and iPhone clients from `specs/052-online-course/contracts/openapi.yaml` using the existing app generators (FR-017).

## Phase 2 · Shared foundation

- [ ] T006 Add school-scoped schema, composite references, forced RLS, indexes, operation uniqueness and append-only history in the next `migrations/*_voice_lessons.sql`. Use [data-model.md](data-model.md) for `School voice policy.school key`, `School voice policy.enabled flag`, `School voice policy.policy revision`, `Voice lesson.ID`, `Voice lesson.group`, `Voice lesson.subject reference`, `Voice lesson.host person`, `Voice lesson.host membership`, `Voice lesson.teaching or cover reference`, `Voice lesson.audience mode`, `Voice lesson.roster revision`, `Voice lesson.state`, `Voice lesson.sequence`, `Voice lesson.created time`, `Voice lesson.first live time`, `Voice lesson.deadline`, `Voice lesson.close reason`, `Voice lesson.close time`, `Invitation.lesson and pupil key`, `Invitation.selection time`, `Lesson event.lesson and sequence key`, `Lesson event.event type`, `Lesson event.actor or named system cause`, `Lesson event.affected seat or path`, `Lesson event.timestamp`, `Lesson event.reason code`, `Lesson event.operation ID` and `Lesson event.request fingerprint` (FR-001, FR-004, FR-005, FR-016).
- [ ] T007 Extend the migration for admission and provider recovery. Use [data-model.md](data-model.md) for `Participation.lesson`, `Participation.seat`, `Participation.generation`, `Participation.acting membership`, `Participation.role`, `Participation.bound sign-in session reference`, `Participation.state`, `Participation.random provider alias`, `Participation.provider participant and peer references`, `Participation.connection times`, `Participation.hand sequence`, `Participation.current grant revision`, `Provider meeting.lesson`, `Provider meeting.generation`, `Provider meeting.opaque provider meeting and session references`, `Provider meeting.state` and `Provider meeting.last confirmed transition` in `migrations/*_voice_lessons.sql` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014).
- [ ] T008 Extend the migration and reuse the transactional outbox. Use [data-model.md](data-model.md) for `Recipient.lesson, pupil, membership and role key`, `Effects.lesson`, `Effects.generation`, `Effects.operation`, `Effects.status`, `Effects.next retry`, `Effects.unique effect key`, `Effects.webhook receipt IDs`, `Effects.semantic key` in `migrations/*_voice_lessons.sql` (FR-006, FR-007, FR-016, FR-019).
- [ ] T009 Revoke PUBLIC from new SQL functions and grant only required calls. Update the allowlist and tenant tests in `tests/access/tests/request_context.rs` and `tests/access/tests/demo_functions.rs`. Register `tests/access/tests/voice_lessons.rs` in `tests/access/tests/main.rs` (FR-005).
- [ ] T010 Implement shared transition rules and tests in `crates/domain/src/voice_lessons.rs`. Add the media port in `crates/app/src/services.rs` and bind a simulator in demo and local development. Exclude the live adapter, secrets and callbacks from the demo Worker in `crates/worker/src/lib.rs` (FR-015, FR-016, FR-018).

## Phase 3 · US1 · Start audio on an existing session (P1)

**Independent test.** In a fictional school with two assigned groups, cancel a whole-group draft, start a subset from the session register and revisit that occurrence from Home. Check one lesson, exact audience and the unchanged timetable.

- [ ] T011 [US1] Cover concurrent starts, stale roster, empty selection, failed host join, policy disablement, expiry and the demo throttle in `tests/access/tests/voice_lessons.rs` and `crates/app/tests/voice_lessons.rs` (FR-001, FR-003, FR-004, FR-019).
- [ ] T012 [US1] Implement teacher and cover scope, policy, roster review, idempotent prepare and host confirmation in `crates/db/src/voice_lessons.rs`. Use the locks and state rules in [data-model.md](data-model.md), including persistence of provider cleanup (FR-001, FR-003, FR-004, FR-005, FR-016, FR-019).
- [ ] T013 [US1] Enforce the copy-wide simulator throttle in the same start transaction in `crates/db/src/voice_lessons.rs`. Return localised 429 and Retry-After from `crates/app/src/api/voice_lessons.rs` and `crates/app/src/web/voice_lessons.rs`. Cover concurrent fourth start, role and device changes, copy isolation, seeded rooms, existing lesson return and exact expiry in `crates/app/tests/voice_lessons.rs` (FR-018).
- [ ] T014 [US1] Wire policy, audience, start and host admission routes in `crates/app/src/api/voice_lessons.rs` and `crates/app/src/web/voice_lessons.rs`. Enforce CSRF on web and preserve register access. Add school opt-in controls (FR-001, FR-002, FR-004).
- [ ] T015 [P] [US1] Add the session action and 046 audience form to `crates/app/templates/attendance/teacher/register.html` and `crates/app/templates/voice_lessons/setup.html` (FR-002, FR-003).
- [ ] T016 [P] [US1] Add the same teacher and director journeys with the generated client in `android/app/src/main/java/com/manbitna/app/voice/VoiceSetup.kt` (FR-001, FR-002, FR-003, FR-017).
- [ ] T017 [P] [US1] Add the same teacher and director journeys with the generated client in `ios/Manbitna/Pages/Voice/VoiceSetup.swift` (FR-001, FR-002, FR-003, FR-017).
- [ ] T018 [US1] Test the teacher journey and timing on all clients using `specs/052-online-course/quickstart.md` (SC-001).

## Phase 4 · US2 · Hear about the lesson and join (P1)

**Independent test.** Seed a live simulator lesson with a student account, a guardian-only pupil, a shared guardian and an uninvited sibling. Check each alert, authorised Home and child card, and muted admission.

- [ ] T019 [US2] Test role and school isolation, unrelated child, sibling under another payer, expired substitute, revoked guardian, teacher-parent role switch, unselected classmate, duplicate delivery and stale links in `tests/access/tests/voice_lessons.rs` and `crates/app/tests/voice_lessons.rs` (FR-005, FR-006, FR-007, FR-008, SC-005).
- [ ] T020 [US2] Snapshot recipient paths, narrow them on access change and enqueue start alerts atomically at confirmed host join. Recheck each recipient on dispatch. Add the student and guardian category and independent push and email preferences in `crates/domain/src/notifications.rs`, `crates/db/src/notifications.rs`, `crates/db/src/voice_lessons.rs` and `crates/app/src/jobs.rs` (FR-005, FR-006, FR-007, FR-008).
- [ ] T021 [US2] Implement scoped card and detail reads, invitation destination, child context checks, explicit muted join, atomic seat reservation and versioned takeover in `crates/app/src/api/voice_lessons.rs`, `crates/app/src/web/voice_lessons.rs` and `crates/db/src/voice_lessons.rs`. Cover allowed and denied contract responses (FR-005, FR-008, FR-009).
- [ ] T022 [P] [US2] Show authorised live session rows and join confirmation in `crates/app/templates/homes/guardian.html` and `crates/app/templates/voice_lessons/call.html` plus the child record entry point (FR-008, FR-009).
- [ ] T023 [P] [US2] Add card, child context and alert routing for Android in `android/app/src/main/java/com/manbitna/app/voice/VoiceInvitation.kt` (FR-006, FR-008, FR-009, FR-017).
- [ ] T024 [P] [US2] Add card, child context and alert routing for iPhone in `ios/Manbitna/Pages/Voice/VoiceInvitation.swift` (FR-006, FR-008, FR-009, FR-017).
- [ ] T025 [US2] Seed fictional live and ended rooms in `tools/seed/src/demo/`. Check coverage in `tests/access/tests/demo_template.rs` and mailbox-only delivery and zero media traffic or credentials in `crates/app/tests/demo_mailbox.rs` and `crates/app/tests/voice_lessons.rs` (FR-018).
- [ ] T026 [US2] Check time to card and alert on 25-pupil fixtures, replay and opt-out in `specs/052-online-course/quickstart.md` (SC-002).

## Phase 5 · US3 · Listen, take turns and finish (P1)

**Independent test.** With one host and two listeners, grant and end a turn, mute, disconnect, retry, and close. Simulate state changes without media in demo. Repeat the media checks after passing the provider gate.

- [ ] T027 [US3] Test simultaneous offers, consent, role switch, removal mid-turn, stale generations, deadline, callback ordering and terminal closure in `crates/app/tests/voice_lessons.rs` and `tests/access/tests/voice_lessons.rs` (FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015).
- [ ] T028 [US3] Implement host-only roster, ordered hands, consent, grants, revocation and confirmed closure in `crates/db/src/voice_lessons.rs` and `crates/app/src/api/voice_lessons.rs`. Wire entitlement-change triggers, due deadlines and scoped recovery in `crates/worker/src/schedule.rs` and `crates/worker/src/queue.rs` (FR-005, FR-010, FR-011, FR-013, FR-014, FR-016).
- [ ] T029 [US3] Implement the provider port and cleanup jobs in `crates/worker/src/voice_lessons.rs`. Validate signed callback handling separately if the provider-event path is added. Enforce meeting generations, provider-confirmed removals, bounded usage, credential handling, duplicate peer revocation and replay-safe reconciliation. Reuse scoped refresh infrastructure in `crates/worker/src/live.rs` (FR-004, FR-005, FR-009, FR-010, FR-011, FR-013, FR-014, FR-015, FR-019).
- [ ] T030 [P] [US3] Implement the web call surface in `crates/app/templates/voice_lessons/call.html` and `static/js/voice-lesson.js`, including simulated states and real SDK loading only after explicit entry in an enabled real environment (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T031 [P] [US3] Implement the same controls, level samples, reduced motion and reconnect on Android in `android/app/src/main/java/com/manbitna/app/voice/VoiceCall.kt` (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T032 [P] [US3] Implement the same controls, level samples, reduced motion and reconnect on iPhone in `ios/Manbitna/Pages/Voice/VoiceCall.swift` (FR-009, FR-010, FR-011, FR-012, FR-013, FR-014, FR-015, FR-018).
- [ ] T033 [US3] Verify speaking, silence, reduced motion, deadline closure, ten muted retries and no changes to attendance or pay using `specs/052-online-course/quickstart.md` (SC-003, SC-004, SC-005, SC-006).

## Phase 6 · Parity, rollout and rollback

- [ ] T034 [P] Export Fluent strings from `locales/`, run i18n and parity checks, and review Arabic RTL, screen readers and school preferences on all clients. Verify authorised read-only connector discovery and notification preference parity in `crates/app/tests/voice_lessons.rs` (FR-008, FR-017).
- [ ] T035 [P] Verify Worker budgets, client sizes, 220 KB dedicated web call ceiling and 30 KB elsewhere using `tests/e2e/budget.spec.ts`. Check startup on representative low-end devices and prevent media prefetch or demo SDK load (FR-017, FR-018).
- [ ] T036 Declare staging and production infrastructure in `infra/modules/` and `infra/envs/`. Verify preset drift, absence of demo bindings, scoped credentials, owner enablement and no exports. Document applicable provisioning and rollback in `infra/README.md` (FR-015, FR-018, FR-019).
- [ ] T037 Run targeted suites and verify redaction, audit, retention and school transfer approvals before live enablement. Rehearse cleanup, disablement, delayed expiry replay and provider cleanup with fictional users. Record results in `specs/052-online-course/checklists/provider-validation.md` (FR-005, FR-015, FR-016, FR-017, FR-018, FR-019).

## Session redesign · revision 3

Apply these changes to the existing web pilot before porting its flows to native clients.

- [ ] T038 [US1] Test occurrence identity, cancelled and reassigned sessions, expired cover, duplicate starts, stale reviews and mismatched schools in `tests/access/tests/voice_lessons.rs`. Race cancellation with host confirmation and verify zero sends (FR-001–005).
- [x] T039 [US1] Add the school and session reference (`Voice lesson.timetable session reference` and `Voice lesson.reviewed session revision` in [data-model.md](data-model.md)), preserve unlinked history and enforce open-room uniqueness in `migrations/`. Drop the 30-minute deadline check from `0114_voice_lessons.sql` with a new migration and remove the 60-second host-absent suspension from `crates/domain/src/voice_lessons.rs` and `crates/db/src/voice_lessons.rs`. Bind start, roster, expiry, revocation and cleanup to the session in `crates/db/src/voice_lessons.rs` and `crates/db/src/voice_lessons/media.rs` (FR-001, FR-004, FR-005, FR-013, FR-016).
- [x] T040 [US1] Replace group setup routes and shortcuts in `crates/app/src/web/voice_lessons.rs`, `crates/app/src/web/teacher/groups.rs` and `crates/app/templates/homes/teacher.html`. Wire the register or session action in both attendance modes. Regenerate clients against the revised OpenAPI contract for T016–017 (FR-002, FR-003, FR-017).
- [ ] T041 [US2] Test an unselected classmate, shared guardian, revoked link and two same-group sessions in `crates/app/tests/voice_lessons.rs`. Replace separate cards with authorised session markers in `crates/app/src/web/family.rs` and `crates/app/templates/components/week_grid.html`. Route `crates/app/src/voice_alerts.rs` destinations through session details and verify muted join (FR-005–009).
- [ ] T042 [US3] Test and implement the teacher grid, offer without a raised hand, decline, confirmed mute, neutral pupil view and return to session in `crates/app/templates/voice_lessons/call.html`, `static/js/realtime-voice.js` and `crates/db/src/voice_lessons.rs`. Verify ending audio never changes the session or register (FR-010–015).
- [ ] T043 [US3] Attach fictional audio to existing sessions in `tools/seed/src/demo/`. Exercise all three stories in `android/`, `ios/Manbitna/` and web, including session changes, access loss, demo mailbox isolation and budgets. Record results in `specs/052-online-course/checklists/provider-validation.md` before cutover (FR-017–019, SC-001–006).

- [ ] T044 [US1] Test and implement sequential broadcasts in `crates/db/src/voice_lessons.rs` and `crates/db/src/voice_lessons/media.rs`. Replace fixed duration with occurrence and authority deadlines. Race starts, stop, restart, stale retry and cancellation in `tests/access/tests/voice_lessons.rs` (FR-001–005, FR-013, FR-016).
- [ ] T045 [US2] Bind dispatch, alert links, stale destinations and demo limits to each new broadcast in `crates/app/src/voice_alerts.rs` and `crates/app/tests/voice_lessons.rs`. Test changed subsets, one confirmed delivery per recipient and no alerts on recovery (FR-005–009, FR-018).
- [ ] T046 [US3] Implement in-place recovery in `static/js/realtime-voice.js`, `android/` and `ios/Manbitna/`. Test single-flight retry, offline return, late credentials, takeover, terminal refusal and muted recovery for both roles. Verify one-sheet start and direct join with screen readers across clients in `tests/e2e/` (FR-009–014, FR-017, SC-003–006).

- [ ] T047 [US3] Using `Participation.view state`, `Participation.view sequence`, `Participation.last visible renewal`, `Participation.away since`, `Participation.warning time`, `Participation.expiry time` and `Voice lesson.empty since` in [data-model.md](data-model.md), test and implement ordered visibility reports, visible-only heartbeat, stale-client reconciliation, away expiry, provider reconciliation and conditional empty-room closure in `crates/db/src/voice_lessons.rs`, `crates/db/src/voice_lessons/media.rs` and `tests/access/tests/voice_lessons.rs`. Race replay, expired cover, takeover, host timeout and join against cleanup (FR-005, FR-013, FR-014, FR-016, FR-020–022).
- [ ] T048 [US3] Add persistent connection status, accessible away countdown, automatic cancellation on visible return, local reminders and immediate leave to `static/js/realtime-voice.js`, `android/` and `ios/Manbitna/`. Verify uninterrupted foreground listening, hidden tabs, suspended apps, lost reports and device handoff in `tests/e2e/` and the device matrix in `specs/052-online-course/quickstart.md` (FR-017, FR-018, FR-020–022, SC-007).

## Web-only round · 2026-12-27

Owner decision. This round implements web only. Android and iPhone voice screens do not exist yet and follow later (T005, T016, T017, T023, T024, T031, T032 and the native parts of T043, T046 and T048).

T040 supersedes T015. T041 supersedes T022 and the card reads in T021. T042 supersedes T030. T044–T048 extend T028 and T029. Close a superseded task together with the task that replaces it.

- [ ] T049 [US3] Web part of T043, T046 and T048. Demo audio on existing sessions, in-place recovery, connection status, away countdown and leave in `tools/seed/src/demo/`, `static/js/` and `tests/e2e/` (FR-009–014, FR-018, FR-020–022, SC-006, SC-007).

### Progress on the web round

T039 and T040 are built. These stay open:

- T038, T044: tests cover one broadcast per session, restart, cancellation, teacher of record, selection, other schools and decline. No concurrency races or cover-expiry cases yet.
- T041: markers are on Home and the child's schedule. The tests are in `tests/access/tests/voice_lessons.rs` and `crates/app/tests/demo_mailbox.rs`. The row links to the lesson page, where the pupil joins, instead of joining from the row.
- T042, T046, T048, T049: built on web. The live client (reconnect, away warning, leave on close) has no automated test and has not run against a real provider. There is no end-to-end test.
- T045: restart creates a new alert through the existing path. Changed subsets and stale destinations are untested.
- T047: built and tested in the database, without the race cases.
- T049: demo data holds one past lesson on a session. A visitor can start live audio only while a session of theirs is running.

## Dependencies and execution

T038 precedes T039. T040 and T041 depend on T039. T044 extends T039. Complete T045 and T046 against T044. T047 and T048 extend T046. Integrate T042, recovery and away handling before T043 cross-client checks.

- Obtain operator enablement before any metered part of T001 or T002. Offline size and API checks may proceed independently. Consolidate at T004. Any provider-dependent task or live trial requires the documented feasibility pass and an authorised staging environment.
- T005–T010 provide the shared contract and simulator. US1 establishes room creation. US2 can develop against a live fixture once the shared foundation exists and integrates after US1. US3 can develop against authorised simulated admissions and integrates after US2.
- For US1, split web, Android and iPhone setup after T014. For US2, split the invitation clients after T021. For US3, split the call clients after the shared actions and simulator are available. Integrate and verify all three before claiming parity.
- The first demonstrable increment is US1 with simulated media. The pilot release requires all three stories, successful provider checks and the rollout rehearsal.
