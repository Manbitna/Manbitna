# 052 · Live voice lessons with Cloudflare RealtimeKit

[Specification](spec.md) · [Approved screens](../../design/mockups/052-audio-session-redesign/index.html) · [Review state](state.md)

Revision 3 · Restarts, session deadlines and interruption recovery, pending implementation. Revision 1 covered the group-based web pilot.

## Summary

The teacher turns on audio from a scheduled session. Invited pupils and guardians see a live marker on that session and get a child-specific start alert. A pupil joins muted, raises a hand and chooses whether to speak when offered the floor. The teacher can end the turn or close the lesson for everyone.

Manbitna decides who may enter and speak. Cloudflare RealtimeKit Core carries voice between devices. The first milestone tests whether Cloudflare can enforce those decisions. For the pilot, Manbitna serializes admission per seat and confirms revocation before issuing a replacement. A provider-reported duplicate triggers revocation and a fresh join. Cloudflare may briefly accept multiple peers on one credential. Native provider prevention of this case is deferred by owner decision. The owner manages spending. An explicit environment flag enables live service after staging and the owner’s billing decision. Automatic allowance enforcement is out of scope. Automatic suspension on teacher disconnect is outside the pilot scope.

No recording, transcripts, replay, video, chat, shared links, scheduled courses or changes to registers and pay. Plan approval does not approve spending or a production rollout.

## Technical Context

| Area | Choice |
| --- | --- |
| Backend | Rust 2024 domain and application modules, Workers adapter, Neon PostgreSQL through Hyperdrive. Reuse 001 request and job context, outbox, queues and existing scheduled recovery. |
| Media | RealtimeKit Core behind a Rust provider port and a small adapter per client. One opaque meeting per lesson. No media passes through the Worker. |
| Clients | Askama and htmx with a dedicated call page, Kotlin and Compose on Android API 26+, Swift and SwiftUI on iOS 17+. Generate both API clients from [OpenAPI 3.0.3](contracts/openapi.yaml). |
| Load | Pilot trial of 25 pupils and one host for a full 60-minute session, including a stop and restart. Test whole groups and selected pupils. The owner controls environment enablement. |
| Budgets | 10 ms Worker CPU and 50 subrequests maximum. Aim for 5 ms and five database round trips. Home usable within two seconds. Both app downloads under 15 MB. Dedicated call page at most 220 KB gzip after explicit start or join, 30 KB elsewhere. |
| Verification | Rust domain, tenant and route tests, simulated provider failures, web RTL and budget checks, native device and parity tests, then a controlled fictional trial. |

## Web-only round

Owner decision, 2026-12-27. Revision 3 ships on web first. Voice has no Android or iPhone screens yet, so parity (017 FR-003, FR-002 here) is deferred to a later round rather than partly built. Native clients keep no voice entry point meanwhile.

## Constitution Check

**Before research.** The 001 school boundary, verified relationships, explicit consent and separate ledgers apply unchanged. No paid service or real data authorised. Check web size, native footprint, provider enforcement and free usage before committing to a live integration.

**After design.** The constitution includes the approved call-page budget. Live release remains blocked pending milestone 1 evidence, school privacy approval and the acceptance checks. The founder approved the call-page budget on 2026-12-26. The call page skips the Sentry replay recorder and retains browser error reporting.

| Principle | Design and required evidence |
| --- | --- |
| I, VI, VII | Arabic RTL, Fluent export, school styling and local times. Validate large type, screen readers, reduced motion, weak connections and a second school. Home remains useful without push. |
| II, III | Forced tenant isolation, current assignment and child checks at every boundary, immediate revocation. Test unrelated child, sibling under another payer, expired substitute, teacher-parent role switch, revoked guardian and other school. |
| IV, V | Immutable invitation and event history, actor, time and reason. Verify that attendance, teaching records, tuition and pay never change. |
| VIII | The owner manages provider spending. No standing operator access, media storage or owned media servers. Justifications below. |
| Privacy and operations | Opaque provider identities, no secrets in URLs, logs, 422 diagnostics or telemetry. Document retention, hosting and transfer decisions before real users. Separate environments managed from CI. |

## Project Structure

[Research](research.md) records provider evidence and alternatives. The [data model](data-model.md) defines locks, lifecycle and audit. The [room contract](contracts/room.md) supplements OpenAPI with UI, callback and authorisation rules. The [quickstart](quickstart.md) defines acceptance checks.

| Existing location | Planned change |
| --- | --- |
| `crates/domain`, `crates/db`, `migrations/` | Voice state transitions, audience and current eligibility queries, seat ownership, grant revisions and effects. Reuse timetable and cover rules. Revoke new SQL functions from PUBLIC and allowlist only required app calls. |
| `crates/app`, `crates/worker`, `crates/devserver` | Shared handlers, authenticated web and JSON routes, provider session confirmation and recovery. Reuse the live refresh mechanism in `crates/worker/src/live.rs` with independent voice access checks. |
| `crates/domain/src/notifications.rs`, `crates/db/src/notifications.rs`, `crates/app/src/jobs.rs` | Add voice category for student and guardian roles, active-recipient dispatch, deduplication and demo delivery. Keep 039's whole-group notice path separate. |
| `crates/app/templates/`, `static/js/`, `android/`, `ios/Manbitna/`, `locales/` | Session register and details, Home and timetable rows, child-specific join confirmation, call, retry and closure. Reuse 046 selection and 051 navigation. Match approved designs on all clients. |
| `tools/seed/src/demo/`, `tests/access/tests/`, `tests/e2e/`, `infra/` | Seed active and ended rooms, register one access module in main.rs, add isolation, budget and device checks, declare environment-specific resources. |

## Session redesign delivery

1. Bind new audio to the school and 003 session in an additive migration. Read the teacher through `app.session_teacher_of_record` and recheck 004 cover. The session supplies the group, subject and school-local times. Include schedule changes in review conflicts. Revalidate after provider work and before dispatch. Test cancellation during preparation, stale writes and a second occurrence for the same group.
2. Update the [room contract](contracts/room.md) and generated clients together. Join authorised live markers to 019 schedule reads in batches. Replace group starts and independent invitation lists. Keep existing session access separate from permission to hear audio. Use one audience sheet and direct muted join from the session row. Verify both attendance modes.
3. Ship the approved grid, turn controls and session return on all clients. Verify that only the invited child sees a live marker, no pupil sees another name and a muted microphone never opens remotely. Check web budgets before enabling the new entry points.
4. Drain legacy rooms before cutover. Keep old audit records unlinked where no session can be proven. Reject stale group starts and old invitations that lack a verified occurrence. On rollback disable new starts, finish cleanup and retain the additive schema. Never infer a session from group and time.

## Restart and recovery

The occurrence supplies the end time. Check the school clock and current authority at preparation and again at host connection. Never extend the deadline on reconnect. After closure, the teacher may start again while the session is active. Each new broadcast has an independent ID, room, invitation snapshot, delivery keys and participant generations. Reject obsolete reviews and commands. Alert once per eligible recipient on each confirmed broadcast. Keep old links tied to their original broadcast.

Implement the [recovery contract](contracts/room.md) on web, Android and iPhone. Use one retry loop per active admission. Simulate lost responses, late provider callbacks, offline transitions and takeover while a retry is pending. Measure reconnect load against the Worker budget. Test that a full session passes the former 30-minute boundary, closes exactly at its authorised end and leaves no media active after revocation.

## Prevent forgotten connections

Use FR-020–022’s proposed 30 minutes continuously away, 2-minute return window and 5-minute verified empty-room grace. An open, visible room has no absence deadline. Implement ordered, admission-scoped view updates and a lightweight visible-room heartbeat. Coalesce renewals with existing traffic when possible. Keep these writes out of the roster version and notification paths. Reconcile stale clients in the existing trusted jobs. Load-test simultaneous transitions, duplicate signals and cleanup against the Worker budget.

Implement the [visibility contract](contracts/room.md) on web, Android and iPhone. Use the actual room route and foreground visibility. When away, provide direct return, mute and leave. Show the remaining countdown on any other in-app screen during the warning. Restore the room without a prompt. Exercise silent foreground listening, background suspension, offline recovery, app death and handoff. Keep the existing session and authority boundaries.

## Milestones and acceptance

### 1 · Prove the media boundary first

Use fictional accounts in a staging environment the owner has enabled. Start with offline SDK and contract tests. No production credentials. Measure one host, two listeners and an offered speaker across all three clients. Verify simultaneous app joins result in one admission, then test confirmed takeover and provider-reported duplicate cleanup. Test stale reconnect, revocation during speech, simultaneous grants and a missed shutdown callback. Verify listener privacy from the peer data exposed by the SDK. Measure package and page sizes.

**Exit** — Document provider-side enforcement and measured limits for FR-005, FR-009, FR-010, FR-011, FR-012, FR-013, FR-014 and FR-019. If any fails, keep the adapter off and return for architecture review before building dependent live functionality. No fallback to shared links or client-only controls.

### 2 · Start and deliver a lesson in the demo

Implement policy, current teaching access, snapshot review and atomic start with the simulated adapter. Provision outside database transactions. A verified host join commits the live deadline and the alert outbox together. Replay never triggers a second alert. Push defaults on and email independently off. Recheck each path at dispatch and suppress stale jobs. Join the authorised invitation to its existing Home, timetable and child schedule row. The demo mailbox receives all simulated deliveries.

#### Demo abuse prevention · FR-018

The public demo permits **zero live calls**. Visitors can try the controls with fictional participants and simulated levels. The demo build binds only the simulator, even if a director enables voice lessons or someone supplies provider credentials. Omit the live provider adapter, webhook route, secrets and bindings from demo deployments. Clients connected to the demo must never initialise the SDK, request microphone access or connect peers. Keep simulated alerts inside that copy's mailbox.

Proposed starting limit for the simulator is three new lessons per demo copy in a rolling ten-minute window. This allows a whole-class example, a subgroup and one retry. Count successful creations across accounts, roles and devices in that copy. Opening, joining, leaving or ending a lesson remains available. Feature 010 FR-007 already limits new copies per network address and bounds active copies. No new visitor identifier is needed.

**Exit** — Demonstrate FR-001, FR-002, FR-003, FR-004, FR-006, FR-007, FR-008 and FR-018 on all clients. Run two concurrent starts, retry after a lost response and revoke a guardian before queued delivery. SC-001 and SC-002 define the targets.

### 3 · Complete a live lesson

Add the dedicated live screen, provider adapter, single-device takeover, hand queue, turn consent, interruption handling and closure. An on-device level meter follows the current speaker, settles within one second and stops immediately on mute. Reduced motion uses text states. An authorised teacher can rejoin before the original deadline. Switching school or role tears down the connection.

**Exit** — Run SC-003 through SC-006 on all clients, including the 25-pupil trial. Confirm FR-015, FR-016 and FR-017 with denied recording, redaction, audit, connector and parity checks. Require school review of Arabic copy and private data flows.

### 4 · Rollout and rollback

Use OpenTofu and CI for separate apps, presets, scoped secrets and policies. Verify provider coverage before provisioning. Record any unmanaged prerequisite in `infra/README.md` under the repository exception procedure. Reject missing or drifting presets at deployment. Activate only after a fictional staging rehearsal and explicit school opt-in.

Measure aggregate start failures, rejected admissions, time to first audio, cleanup backlog and dispatch delay. Use fixed reason codes, no room labels or media. An unexpected second peer revokes its seat and requires a fresh join. Failed removal prevents replacement admission. Disable the feature, invalidate all active generations, mark meetings inactive and verify zero active peers. Keep cleanup jobs and audit records through rollback. Restore only after reconciliation and another passing rehearsal.

**Exit** — Demonstrate disablement during a speaking turn, delayed event replay after shutdown and ordinary school operations throughout. No new alerts, paid usage or reopened calls.

## Complexity Tracking

| Addition | Why needed | Simpler option considered |
| --- | --- | --- |
| RealtimeKit Core and three adapters | Managed voice transport, device audio and connection handling while retaining Arabic controls. | External URLs bypass audience checks. Owning a media service creates an operating burden. |
| Dedicated web call page | Browser SDK alone measured 167,592 bytes gzip. The 220 KB ceiling covers the entire page after explicit entry. | Loading the SDK on Home breaks its 30 KB budget. A hosted iframe cannot establish the required controls. |
| Admission generations | Separate concurrent actors and stop stale provider results. | Browser device flags cannot enforce a single app admission. |
| Provider presence and recovery jobs | Confirm teacher presence and close expired rooms independently of browser tabs. | Browser unload events disappear on a crash. |
