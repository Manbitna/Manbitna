# 052 · Planning state

Revision 1, 2026-12-26. Plan approved in Plannotator with a note about demo abuse. The follow-up clarifies simulator isolation and proposes three new simulated lessons per copy per ten minutes. The exact threshold was selected during planning. No live demo calls, implementation or rollout.

- Scope agreed. Live voice with RealtimeKit, whole group or subset, direct student and guardian alerts, sound-responsive display. No recording.
- Owner decision in [Plannotator](http://localhost:50101/#thread=msg_01MAS86DTK36SBEJR3ZNSSWT60), thread `msg_01MAS86DTK36SBEJR3ZNSSWT60`. Allow 220 KB total only on the dedicated call page after explicit entry. The 30 KB limit still applies elsewhere, with the separate 032 replay allowance. Constitution 1.16.0.
- Research split between audio_controls and sdk_size. Coordinator drafted and reviewed contracts, lifecycle and rollout. No model switch requested.
- Checks cover the OpenAPI document, links, requirements and whitespace. No provider room, native release build, migration or application test ran during planning.
- No open product questions. Milestone 1 must establish provider enforcement, cost bounds and client footprint. Privacy and transfer approval precede real data.
- Next action is /speckit-tasks, followed by /speckit-analyze against the amended constitution before implementation.


## Implementation batch 1

Development order is web, Android, then iPhone. The shared domain now covers preparation, the lesson deadline, host grace, terminal closure and the simulator's rolling throttle calculation. Six focused tests pass. The 409 allowance response is specified and the OpenAPI validator passes. The simulator still needs the transactional check and route wiring before the throttle applies to real requests.

The [provider verdict](checklists/provider-validation.md) blocks real media. Offline documentation review and domain tests used zero provider minutes. Web simulator work remains available under the approved plan, followed by Android and iPhone. T001–T003 and T010 remain open.

Owner approved app-side single admission for the pilot. Manbitna locks each pupil seat, confirms revocation before takeover and revokes a generation when the provider reports reuse. Provider-level prevention of copied credential reuse is deferred. Cost checks still apply to live rollout.
The Rust admission decisions now cover occupied and pending seats and stale takeover requests. Eight focused tests pass. Database locking, credential issuance and provider cleanup are still part of T021 and T029.


## Web simulator batch

The web demo implements school opt-in, teacher setup and selection, child-specific invitations, simulated admission and takeover, hand and turn controls, closure, the demo mailbox and the copy-wide start limit. Policy and session records are scoped to one school. The route and voice preferences are disabled in production builds. Real media remains gated by the provider verdict. The work does not include Android or iPhone screens, their API routes, production notification dispatch or rollout.

The demo starts from the approved group audience flow. Programme name supplies the subject label because current timetable groups have a programme and no standalone lesson subject record. Demo starts are sent to the mailbox immediately after commit and a repeat of the same start can retry without duplicating alerts.

Owner decision after web simulator review. Automatic audio suspension and early closure on a teacher’s network disconnect are outside the pilot scope. Keep explicit closure, loss-of-authority handling and the scheduled deadline. This amendment covers the specification and planning artifacts. The existing simulator still shows its earlier pause when a teacher explicitly chooses Leave.

Owner took responsibility for RealtimeKit spending. The web pilot uses explicit environment enablement and the school opt-in. Automated allowance enforcement is deferred.


The live web path now provisions a provider meeting on explicit admission, activates it after confirmed teacher presence, rotates provider participants for device takeover and speaking permissions, and uses the existing alert queue. Scheduled reconciliation and delayed closure jobs are wired. Provider event webhooks are deferred in this web slice. Run real browser acceptance in configured staging before rollout.

## Revision 2 · Audio on existing sessions

The founder approved the [session walkthrough](../../design/mockups/052-audio-session-redesign/index.html) and simplified room controls. The revised specification, plan, data model and API describe the target. The current web pilot still uses group starts. No product implementation or deployment is included in this revision.

The coordinator owns review and delivery. A documentation worker updated 052 and packaged the mockups. Tasks T038–T043 cover the transition. Revision 3 supersedes the earlier timing assumptions.

## Revision 3 · Restart and recover

The owner requested repeated starts until session end and recovery from disconnections. T044–T046 cover independent broadcasts, one alert per eligible recipient per confirmed start and muted recovery within the same broadcast. The simplified walkthrough uses one teacher sheet and a direct pupil join. Next, test session identity, cancellation, restarts and dropped connections against the existing access suite.

## Forgotten connections · proposed defaults

The owner clarified that visible rooms never time out for inactivity. FR-020–022 and T047–T048 now apply absence checks only outside the room or in the background. Review the proposed 30 minutes continuously away, 2-minute return window and 5-minute verified empty period. No change to session end or authority limits.

## Revision 3 implementation

2026-12-27. `/speckit-analyze` found no critical issue. Owner chose web only, 30 / 2 / 5 minute away timings and commits on PR 155. Native clients follow. Real media stays gated on T001 and T002 in staging.

The web round is implemented on PR 155: audio on timetable sessions with restart, live markers, participant grid, reconnect, away expiry and empty-room closure. See "Progress on the web round" in tasks.md for what is still open. Next: browser tests against the real provider in staging, then native clients.
