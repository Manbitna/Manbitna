# Feature Specification: Audio on scheduled sessions · صوت مباشر

**Created**: 2026-12-26
**Status**: Revised design approved. Implementation pending.

**Amended**: 2026-12-30 (with [037](../037-mobile-push-notifications/spec.md)). Live voice lesson start
alerts (`voice_lessons`) now dispatch to mobile FCM and APNs as well as Web Push; mobile apps show
the category toggle and open the live call via authenticated browser handoff (`webPath`).
**Input**: The founder requested restarts until session end and safe recovery from interruptions. The [session walkthrough](../../design/mockups/052-audio-session-redesign/index.html) and [room controls](../../design/mockups/052-audio-session-redesign/room.html) build on the approved redesign. They replace the group launch and separate invitations in the [original design](../../design/mockups/052-online-course/index.html). See [review notes](../../design/mockups/052-audio-session-redesign/NOTES.md).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Turn on audio for an existing session (Priority: P1)

A teacher opens Tuesday's 10:00 Maths session from Home or the timetable. On the session register she chooses «تشغيل الصوت», checks the audience and confirms. The same session keeps its date, time, room and attendance record.

**Why this priority** — A teacher may teach the same group several times. The chosen occurrence determines who can start audio and who may listen.

**Independent test** — Use two occurrences for the same group, one under cover. Check the action on the correct teacher's session only. Start audio, then compare both timetable entries and registers with their original values.

**Acceptance scenarios**

1. Given five eligible pupils, when the teacher selects «كل المجموعة» and confirms, then only those five are invited and the teacher sees a live room.
2. Given a subset of three, when the teacher switches views or searches, then the selected names and count persist. Clearing all disables Start. Cancelling leaves no invitations.
3. Given a membership change before confirmation, when the teacher starts, then the changed audience requires review. A failed start sends nothing.
4. Given a session in progress, when the host opens the same occurrence again, then the action returns to its live audio without another invitation.
5. Given a cancelled or reassigned occurrence, when the former teacher confirms an earlier review, then no audio starts and nobody is alerted.

### User Story 2 - Hear about the lesson and join (Priority: P1)

An invited pupil taps their own start alert. A younger pupil uses a verified guardian's phone. Both find «صوت مباشر» on the existing Maths row on Home and in the timetable, even with alerts disabled. The row shows who is joining and who can hear them. They tap «الانضمام للاستماع» once.

**Why this priority** — Direct student access and guardian-assisted access must both work in the pilot.

**Independent test** — Use a live fixture with an enabled student account, a guardian-only pupil, a shared guardian and an uninvited sibling. Check each inbox, Home, child page and device.

**Acceptance scenarios**

1. Given push enabled, when the teacher connects successfully, then each invited active student account and eligible guardian receives a start alert. A student with a linked guardian still receives their own alert.
2. Given a guardian viewing a different child, when they open an alert, then they must enter the authorised school and role and see the invited child's identity before joining. An uninvited sibling sees only their ordinary schedule, even if they attend the same class.
3. Given push denied and email off, when an invited pupil opens Home, then they can join muted. Denying microphone access still allows listening.
4. Given a stale alert, when opened after closure or loss of eligibility, then it cannot admit anyone or disclose restricted details.

### User Story 3 - Listen, take turns and finish (Priority: P1)

The pupil sees the teacher speaking, raises a hand and waits for permission. The teacher offers a turn. The pupil chooses whether to unmute. The teacher ends the call for everyone.

**Why this priority** — Spoken participation needs clear feedback and teacher supervision.

**Independent test** — With a teacher and two listeners, alternate speech, silence and mute. Try simultaneous hand raises, reduced motion, a network drop and closure.

**Acceptance scenarios**

1. Given a quiet speaker, when speech grows louder and stops, then the visible level grows and settles. Muting stops movement immediately. Reduced motion retains a readable speaking state.
2. Given two raised hands, when the teacher grants one turn, then only that pupil may choose to transmit. Ending the turn stops their audio even if their microphone was open.
3. Given a dropped connection, when the pupil reconnects, then eligibility is checked again and the microphone stays off. A temporary interruption never ends the broadcast. If the teacher has since restarted audio, show that the previous broadcast ended and require a new join.
4. Given confirmation to end, when the teacher confirms, then everyone disconnects and can return to the same session. Attendance, pay and the timetable stay unchanged. Cancelling the confirmation leaves the call intact.

5. Given a 60-minute session, when the teacher stops at minute 35 and restarts at minute 40, then the new audience receives fresh invitations. The register stays open. At minute 60 audio ends and no further starts succeed.
6. Given a host or speaking pupil loses connectivity, the room reports progress without navigating away. Restore the network and verify a single muted return to the same broadcast with no new alerts. Revoke access instead and verify that retries stop.

7. Given a teacher and pupil who keep the room visible, neither receives an absence prompt, even without interaction for the entire class. When only the teacher switches away and times out, the pupil remains connected. Returning to the room before expiry cancels the warning automatically.

### Edge Cases

- A rescheduled session cannot inherit live audio. A stale alert cannot grant access to the replacement.
- A teacher is also a parent. Switching role or school leaves the current audio context before showing another one.
- Two guardians try to join for one pupil. An explicit takeover disconnects the old device before the new one can hear or speak.
- A pupil joins the class after start. The invitation snapshot does not expand. A removed pupil loses access immediately.
- A teacher loses connectivity. Automatic audio suspension and early closure on teacher disconnect are out of scope for the pilot. The original lesson deadline still applies.
- A room cannot start because the service is unavailable. Explain the failure to the teacher, offer retry when available and leave ordinary school work usable.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Schools MUST opt in. Only the teacher of record or valid substitute for that published, non-cancelled session may start or supervise. A staff title, payer relationship or matching surname alone grants no access.
- **FR-002**: On web, Android and iPhone, Home and the timetable MUST open the existing session. Offer «تشغيل الصوت» in its register or session details when no per-session register applies. Preserve 051 navigation and attendance actions. Show the group, subject, date, time, room if assigned and audio deadline before confirmation. Remove independent group starts and separate audio lists.
- **FR-003**: The teacher MUST choose all current pupils or a nonempty selection from that group with search, visible selection count and review. Use one centred dialog on desktop or one bottom sheet on narrow screens. Default the first start to the full group. On restart let the same teacher review the previous selection against current eligibility. Never silently widen a subset. Show the selected names and count inline, with one confirmation. Revalidate at confirmation and require review if the roster, assignment or session details changed.
- **FR-004**: Each audio room MUST belong to one existing timetable occurrence. Allow at most one open room per occurrence, group and host. Repeated starts MUST return the existing authorised session or a conflict without leaking another group's details. Only a connected host triggers invitations. During the scheduled interval the authorised teacher MUST be able to stop audio and choose «إعادة تشغيل الصوت» repeatedly. Each deliberate restart after closure creates a fresh broadcast on the same occurrence. Retrying an earlier request never starts another broadcast.
- **FR-005**: Within each broadcast the confirmed audience MUST remain fixed and eligibility may only narrow. Check school, active role, session validity, membership on the session date, current eligibility, assignment or cover and relevant child link on every read, dispatch, join, return and reconnect. Remove affected active connections on revocation. Stop audio on cancellation, rescheduling or loss of host authority.
- **FR-006**: Each invited pupil with an active student account MUST receive their own invitation. Each currently verified guardian of an invited pupil MUST receive one for that child, including when there is no student account. Exclude the initiating actor from outward alerts. Never alert the whole group for a subset.
- **FR-007**: On each broadcast’s first confirmed start, including a deliberate restart, dispatch one logical alert per eligible account, role, child and broadcast under «الحصص الصوتية» in 037 and 050. Send separate alerts for invited siblings, each naming only its own child. Push defaults on, email independently off. Honour role preferences, verified addresses, web and device permissions. Suppress stale deliveries, duplicates, reconnect alerts and reminders. No end alert.
- **FR-008**: Alerts MUST identify the school and start event in the recipient's language following 050, open the authenticated session for the intended child and never carry join credentials, a reusable call link or a class list. Opening an alert never activates audio. While live, show «صوت مباشر» and a route to join on that session in Home, the timetable and the linked child’s schedule. Only eligible invitees see this marker. Hide it on closure or revocation and preserve ordinary session visibility. Keep it out of chats and announcements. Old alerts never join or redirect to a later broadcast. The current schedule shows the new action only after a fresh access check.
- **FR-009**: Show the child, teacher, group, subject, date, time, room if assigned, voice-only status and who can hear speech before joining. When those details fit the session row, offer «الانضمام للاستماع» there without another confirmation. An alert opens the same details. Require a deliberate join and at most one current Manbitna admission per pupil per lesson, shared by the pupil and authorised guardians. Require confirmation and verified removal of the prior admission before takeover. If the provider reports reuse of a current credential, revoke that admission and require a fresh join. Provider-side prevention of concurrent use of a copied credential is deferred. Start muted. Only request microphone permission when the user chooses to speak. A teacher must have working microphone access to start.
- **FR-010**: The teacher sees a participant grid with names, connection and microphone states, and numbered requests in hand order. Pupils see only the teacher, themselves and an unnamed active speaker. Pupils may raise or lower their own hand once per turn. Show the teacher's identity and use a neutral speaker label for another pupil. Expose no participant directory, contact details or private calling.
- **FR-011**: Keep the teacher’s own mute control visible. On each connected pupil’s tile the teacher MAY offer a turn even without a raised hand, revoke an offer or mute the current pupil by ending the turn. Allow one pupil turn at a time. The pupil may decline. Confirm removal from audio for the rest of the call separately. Granting permission never activates someone else's microphone. Replacing a turn first silences its previous holder. Enforce these restrictions even if someone bypasses the displayed controls.
- **FR-012**: The speaker display MUST respond to actual live sound levels. Vary bar height with loudness, settle within one second of silence and stop immediately on mute, disconnect or closure. Never animate a looping imitation of speech. Label speaking, silent, muted and reconnecting states in text. With reduced motion, use static state changes. Screen readers announce state transitions without narrating individual level changes. Discard levels after display.
- **FR-013**: Label the teacher action «إيقاف الحصّة» (Stop session) in the room and register. Require confirmation explaining that audio stops for everyone while the scheduled class and attendance record remain unchanged. On deliberate leave, stop media and retries immediately. Return pupils to the same session in their schedule and teachers to the register or session details. While still authorised, teachers may separately confirm stopping audio there. Offer an explicit muted return only to the same live broadcast after fresh checks. On closure remove that return action. End automatically at the displayed deadline or loss of teaching authority. Disconnect everyone on end and refuse all later joins to that broadcast. The deadline is the session end or earlier loss of teaching authority, including cover expiry. No fixed audio duration applies. A teacher’s temporary network disconnect does not require automatic suspension or early closure.
- **FR-014**: On interruption keep the room open, stop media immediately and announce the connection state accessibly. Retry transient failures automatically with increasing bounded delays. Offer manual retry and leave. Pause attempts offline and resume on network return. Recheck FR-005 and FR-009 for the same person, role, child, device admission and broadcast. Restore teacher and pupil muted. A pupil needs a fresh turn and explicit consent to speak. Stop retrying on leave, access loss, confirmed takeover, broadcast end or context switch. Never join a replacement broadcast automatically.
- **FR-015**: Support live voice only. Recording is out of scope by founder decision, including teacher-only recording. Disable recording, replay, transcription, video, screen sharing, file exchange and room chat. Keep no audio, sound history or speaker profiles. Never change attendance, pay, ordinary timetable sessions or 039 notifications from call activity.
- **FR-016**: Preserve school-scoped, attributable history of audience, start, end, removal and access changes with time and reason. Retain only identifiers and event facts needed for authorisation and audit. No participant names or credentials in operational logs. Agree retention, processing locations and transfer arrangements before real use.
- **FR-017**: Apply school language, branding, timezone, digits and date preferences. Review Arabic RTL first, including large text and long names. The assistant connector follows the same access and notification preferences. Joining, microphone consent and moderation require an interactive client.
- **FR-018**: Demo schools MUST attach simulated live and ended audio to existing fictional sessions with fictional pupils, speech levels and hand raises. Deliver alerts only to the demo mailbox. No demo microphone capture, external calls or real messages. Demo users MUST never exchange live audio, even within one copy. Limit new simulated lessons per copy across roles and devices. Keep existing lessons accessible when the limit is reached.
- **FR-019**: Require explicit operator enablement of live voice per environment. Since 055 (FR-008), this is the live voice release, per school and teacher. The owner manages provider spending. Automatic allowance reservation and enforcement are outside the web pilot.

- **FR-020**: While connected, keep the connection and microphone states visible in words and offer «مغادرة» in one action. If audio continues outside the room view, show a persistent way back and a leave control. On phones use the available system call controls. Give a private local reminder where permitted. Never depend on background delivery.
- **FR-021**: A visible room MUST have no absence timer, warning or check-in. No touches or speech are required. Start the away interval only when the person navigates away from the room while audio continues, hides the tab, backgrounds the app or locks the device. Returning to another screen leaves the interval running. Show any remaining warning there. Returning to the same visible room before expiry cancels the interval and local reminder automatically. Never open a microphone or restore a lost speaking grant on return. Never record or analyse audio for presence.
- **FR-022**: The server MUST expire only the affected admission after continuous absence. Stop media and retries, clear the turn and require deliberate muted re-entry if still eligible. A host timeout alone MUST NOT end audio for connected pupils. Reconcile dead clients separately from screen visibility. Protect the current device against stale events after handoff. Close an abandoned broadcast after a verified empty interval. Session end, cancellation and authority loss always take precedence.

### Away timings

After **30 minutes continuously outside the room**, give a **2-minute** warning to return. Expire that seat at 32 minutes away. A later departure starts a new interval. Close a live broadcast after **5 consecutive minutes** with no verified participants, unless an earlier mandatory end applies. The founder confirmed these pilot timings on 2026-12-27. None imposes a maximum call length.

### Key Entities

- **Session audio** — One broadcast tied to an existing school timetable occurrence. It has an authorised host, start, deadline, state and closure reason. The occurrence supplies the teaching group, subject and schedule.
- **Invitation** — One confirmed pupil in a lesson, with current student and guardian rights checked separately.
- **Participation** — A temporary connection for a host or pupil, its actual acting account, hand and speaking permission. Ends on departure or revocation.
- **Lesson event** — Attributable history of the decisions in FR-016, separate from a register.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: At least 4 of 5 teachers independently enable audio for three pupils from the correct session in under 45 seconds. All five can identify the audience before sending.
- **SC-002**: In a 25-pupil trial, every eligible student and guardian sees the live marker on the correct Home and timetable row within 10 seconds. At least 95% of enabled online test devices receive the alert within 30 seconds. No duplicate alert follows retry.
- **SC-003**: At least 9 of 10 families join with one tap from a complete session row when no takeover is needed and complete a speaking turn without assistance. No initial join or reconnect transmits pupil audio.
- **SC-004**: Across all three clients, speech, silence, mute and reduced motion pass FR-012. During a 60-minute class with 25 pupils, all connected listeners hear the teacher and only the permitted pupil can transmit.
- **SC-005**: In two differently configured schools, zero unauthorised reads, alerts, joins or continuing audio in tests for cross-school access, unrelated child, sibling under another payer, unselected classmate, revoked link, expired cover, role switch and ended room.
- **SC-006**: Across ten interrupted calls, every authorised pupil can retry muted after connectivity returns. Every room closes by its original deadline, including any earlier empty-room cleanup. A lost connection creates zero duplicate notifications or broadcasts. Replaying a closed broadcast’s commands cannot change the active one. No test creates recordings or changes attendance or pay.

- **SC-007**: With a controlled clock, an uninterrupted visible room shows zero warnings for a full hour without input. A return during the away warning clears it with no microphone change. Expiry disconnects only the absent seat, with no automatic return, extra alerts or attendance changes. In the empty-room test a confirmed join before expiry prevents cleanup.

## Assumptions

- The published session’s start and end use the school timezone. A failed preparation may be retried while eligible. Successful restarts count as new broadcasts for the existing demo-only throttle.
- Dependencies include 001 identity, 002 verified links, 003 sessions, 004 cover, 010 demo, 012 family Home, 017 parity, 019 timetables, 037 and 050 notifications, 041 web push, 046 selection and 051 navigation.
- Planning must verify weak-network behaviour, safe moderation, provider privacy and client size budgets before choosing a service. This specification authorises no spending.
