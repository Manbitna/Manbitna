# Feature Specification: Mobile Push Notifications

**Feature**: 037-mobile-push-notifications
**Created**: 2026-12-20
**Status**: Draft
**Amended**: 2026-12-20. New categories for 038, 039 and 040: the mandatory «طلبات الحضور العاجلة» and the optional «ملاحظات المعلّمين» and «الحصص الإضافية» (FR-015–FR-022, new inventory rows). Input: `design/mockups/038-040-review/index.html`, 038 NOTES questions 1, 3, 7, 8 and 12, 040 NOTES questions 9, 12 and 14. The existing plan and tasks predate this amendment and need a `/speckit-converge` pass.
**Input**: Mobile push delivery, mandatory and optional categories, default-on settings, and complete communication inventory; include suggestions and progress.

**Amended**: 2026-12-25. [050](../050-email-notifications/spec.md) replaces the generic wording of FR-005, FR-017 to FR-020, FR-022 and FR-024 and the email fallback of FR-013: notifications say what happened and can also be emailed. Not built yet.

**Amended**: 2026-12-30. Timely pushes, direct deeplinks and cross-platform parity:
- New optional guardian-only category `tuition` («الرسوم والمدفوعات», default on) for payment/receipt confirmations (`tuition_payment_recorded`, opens Statement).
- Existing optional `attendance` category now reaches `director`, `administrator`, and `teacher` as well as `guardian` so staff can manage 059 announced-absence alerts.
- Five new timely push deliveries:
  1. `presence_answered` (038): guardian answers urgent presence request (`coming` / `someone_else`) -> urgent follow-up owner (fallback: `sent_by` / active office), mandatory `urgent_presence_requests`, opens `PresenceRequest(request_id)`.
  2. `pupil_absence_*` (059): also pushes affected assigned/covering teacher(s) across the reported span, optional `attendance`, opens earliest affected `Register(session_id)` or falls back to `StudentRecord(student_id)`.
  3. `activity_reply` (047): guardian or supervisor replies to an activity -> director and administrators, coalesced in 15-minute UTC windows per activity, optional `school_notices`, opens `Activities(activity_id)`.
  4. `voice_lesson_started` (052): delivered on mobile FCM/APNs as well as Web Push; mobile opens the live call via authenticated browser handoff (`webPath`).
  5. `tuition_payment_recorded` (006): payment recorded (`kind = 'payment'`) -> verified guardian membership(s) of `payer_guardian_id` (never other payers), optional `tuition`, opens `Statement`.
- Direct resource deeplinking: attendance outbox notices resolve straight to the actionable resource (`register.reminder` -> Register; `cover.decided` -> Register for substitute / MyAbsence for absent teacher; `absence.reported` -> OfficeAbsence; `absence.confirmed` -> MyAbsence; `absence.withdrawn` -> MyAbsence for absent teacher / Inbox notice for substitute; `attendance.visible`/`attendance.arrived` -> FamilyAttendance(student_id)), while keeping the inbox notice as record.
- Parity & bug fixes: split `session` (dated session/register) from `session_cancellation` (teacher-cancelled session review for office); exclude behaviour-note guardian replies from `private_messages` and emit `author_answer_to_family` under `teacher_notes`; add missing `session_cancelled_by_teacher`, `session_changed_by_office`, `presence_answered`, director-authored `note_answered_to_author`, and teacher `pupil_absence_*` checks to `app.staff_web_alert_allowed`; keep mobile staff-alert link resolution on recipient ownership while destination screens re-check access; fix iOS `suggestions` deeplink race; add wildcard `*.manbitna.com` App Links on Android; add cross-school confirmation on Android LinkGate; push Android staff alerts over Home; enable multi-role auto-enrollment once OS permission is granted; create Android channels during onboarding and split optional channels; return `.sound` on iOS foreground alerts; add `voice_lessons` and `tuition` labels and Android bulk optional-alerts toggle; polish Web Push SW icon, badge, `requireInteraction` for urgent presence, and focus-existing-tab click handling.

## Clarifications

### Session 2026-12-20

- Q: Is the push for an urgent presence request (038) in a mandatory category the guardian cannot switch off in the app? → A: Yes. «طلبات الحضور العاجلة» is mandatory, with no in-app switch; operating-system settings still win. (Founder decision; FR-015, FR-016.)
- Q: When the office cancels an urgent presence request, do the guardians asked to come get a push? → A: Yes, in the mandatory «طلبات الحضور العاجلة» category, so nobody comes in for nothing. (Founder decision; inventory, FR-015.)
- Q: When a teacher sends a behaviour note or incident to the direction (040), is the direction pushed? → A: Yes, in the optional «ملاحظات المعلّمين» category, on by default, generic prompt. (Founder decision; inventory, FR-019.)
- Q: What does the lock screen say for a non-urgent presence request or a teacher's note to a guardian, now that these items are not in الرسائل? → A: One neutral line for both, «لديك تنبيه جديد من المدرسة.», naming no child, type or mailbox. Today's «لديك تنبيه جديد في بريد المدرسة.» stays for items that are in الرسائل. (Founder decision, Plannotator Inbox; FR-018, FR-019.)
- Q: Is a note's author pushed when the direction or a family acknowledges or replies to her note (040)? → A: Yes, in the optional «ملاحظات المعلّمين» category, only while she still teaches or covers the pupil, never to the person who acted. (Founder decision, Plannotator Inbox, recorded in 040 FR-035; inventory, FR-019.)
- Q: When a teacher adds an exceptional extra session (039), is the director pushed? → A: Yes, in a new optional staff category, on by default, which the director can switch off. (Founder decision; inventory, FR-022.) Extended by the founder in 039's clarification the same day (039 FR-034): the director and administrators for each extra session a teacher adds, edits or cancels, and the session's teacher when someone else adds, changes or cancels it; never the actor.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Receive essential communications (Priority: P1)
A guardian receives an urgent school notice and opens the authorised item. A teacher receives a cover assignment. The inbox retains the item even if system permission is denied.

**Independent Test**: Send both events with permission enabled and disabled; verify the destination and fallback.

**Acceptance Scenarios**:
1. Given an urgent notice, when published, then a generic push is attempted for each eligible recipient with permission; no in-app category switch disables it.
2. Given system permission is denied, when the event occurs, then its authorised destination remains available and staff can use established phone follow-up.
3. *(Amended 2026-12-20)* Given an urgent presence request (038), when the office sends it, then each selected guardian with an active device gets a push in «طلبات الحضور العاجلة» that has no in-app off switch, shows as time-sensitive on iPhone and on its own high-importance channel on Android, reads «طلب عاجل: نرجو حضوركم إلى {اسم المدرسة}» with no child or reason, and opens the request directly.
4. *(Amended 2026-12-20)* Given a guardian has switched off «ملاحظات المعلّمين», when a teacher's note about their child is delivered, then no push is sent, and the note is still on Home and on the child's page.

### User Story 2 - Choose optional notifications (Priority: P1)
A recipient controls optional categories separately for each school role on both mobile platforms. They start enabled, including newly introduced categories, and persist across devices.

**Independent Test**: Disable one category and send one event in it and one in another category, then switch device and school.

**Acceptance Scenarios**:
1. Given a disabled optional category, when its event occurs, then no push is sent but the underlying item remains accessible.
2. Given a second role or school, when the user changes a preference, then that other context remains unchanged.
3. Given a mandatory category, when preferences are shown, then it has an always-on disabled switch identified as required to assistive technology; system settings remain under user control.

### User Story 3 - Private suggestions and progress (Priority: P2)
A director learns that a suggestion needs review, its author learns of a decision, and a linked guardian learns when meaningful progress is recorded. Notifications contain no private content.

**Independent Test**: Submit and decide a suggestion, save a pupil's progress, and verify only eligible recipients receive a generic alert and can open authorised content.

**Acceptance Scenarios**:
1. Given a suggestion, when submitted or decided, then only current directors or the originating author respectively are eligible; no content or counts appear in the push.
2. Given a saved progress entry, when a linked guardian is eligible, then the guardian may receive a generic optional alert; an unrelated guardian cannot open it.

### Edge Cases

- Permission denied, revoked, device offline, expired token, app uninstalled, logout, role removed, relationship ended, school switched, and token rotated must not expose content; delivery is best effort, never proof of reading.
- Duplicate source events and job replays produce one logical delivery per destination. A provider timeout after possible acceptance has an unknown outcome; a bounded retry can produce a duplicate device notification. Delayed events are suppressed if access, relevance or preference has changed.
- Suggestion review and progress saves may happen in bursts: group events for the same recipient and destination in a bounded window without losing access to any underlying item.
- Arrivals obey 020 FR-014's 30-minute boundary, guardian flag, school setting and deduplication.
- *(Amended 2026-12-20)* A guardian has turned off the Android urgent channel, iPhone time-sensitive delivery or all notifications: the urgent push is delivered only as the operating system allows. The request stays on Home and the child's page, and the office call list (038) is the fallback.

## Requirements *(mandatory)*

### Notification inventory

*Amended 2026-12-31 by 066: guardians are also told of a weekly lesson change and of a change undone after its notice left. Each opens the child's week on that lesson (066 FR-031, FR-033).*

This inventory covers the currently specified product through 036, and 038, 039 and 040 (amended 2026-12-20). Mandatory means no category opt-out in Manbitna, not an override of operating-system settings. Existing audience, release, acknowledgement and school policies remain in force. New notification types below are product decisions of this feature; they do not imply that their delivery is already implemented.

| Event and trigger | Eligible recipient | Category | Classification and source |
|---|---|---|---|
| Urgent notice publication, a significant correction to an urgent notice, or a reminder while that urgent notice remains outstanding | Notice audience still authorised | Essential notices | Mandatory; 005 FR-007, 019–023 |
| Teacher absence reported or amended | Current cover coordinator and director backup | Cover action | Mandatory; 004 FR-004 |
| Cover assignment, change or cancellation published | Assigned substitute and affected teacher, when currently authorised | Cover action | Mandatory; 004 FR-005–011; newly specifies push |
| Non-urgent notice publication, published timetable or room change communicated as a non-urgent notice; significant correction to a non-urgent notice or its outstanding reminder | Current notice audience | School notices | Optional; 003, 005 FR-010, 019, 023 |
| Private enquiry or reply; assignment to office staff | Current thread participants or assignee, excluding actor | Private messages | Optional; 005 FR-013–015; newly specifies push |
| Outstanding register reminder explicitly sent by office | Teacher responsible for the register | Register reminders | Optional; 004 FR-018; 027 FR-004 |
| Absence or lateness released to family | Currently linked guardian flagged for attendance updates | Attendance | Optional; 004 FR-022–023; 005 FR-028 |
| First accepted arrival scan in allowed window | Currently linked flagged guardian, when school enables arrival | Attendance | Optional; 020 FR-014; 028 FR-013 |
| New group conversation post or opted-in notice discussion post | Currently authorised participants excluding actor | Conversations | Optional; 031 FR-001–010; newly specifies push, no per-message alerts to nonparticipants |
| New suggestion submitted | Current directors | Suggestions | Optional; 030 FR-005–007, amended by this feature |
| Suggestion decision or corrected decision | Originating author while still authorised | Suggestions | Optional; 030 FR-004, 006–007, amended by this feature |
| An assigned teacher saves a recitation, repetition assignment or practice addition, homework exercise or hand-in, feedback note or suggested home activity, or a linked correction that changes one of these | Currently linked guardians permitted to read that pupil's progress; exclude actor | Student progress | Optional; 029 FR-003, 005, amended by this feature; coalesce multiple saves |
| Urgent presence request sent, or an office reminder while it is unanswered | Guardians in the request's saved audience who are still linked to that pupil | Urgent presence requests | Mandatory; 038 FR-028; 005 FR-029–FR-034; amended 2026-12-20 |
| Urgent presence request with no answer after the school's escalation delay, or answered «اتصلوا بي» | Urgent follow-up owner, then the backup (005 FR-021) | Urgent presence requests | Mandatory; 038 FR-027, FR-028; amended 2026-12-20 |
| Urgent presence request cancelled by the office | Guardians in the saved audience still linked | Urgent presence requests | Mandatory; 038 FR-026, FR-028; amended 2026-12-20 |
| Non-urgent presence request sent, or an office reminder while it is unanswered | Guardians in the saved audience still linked | School notices | Optional; 038 FR-028; amended 2026-12-20 |
| Behaviour note delivered to guardians (sent by the teacher or forwarded by the direction), a significant correction that asks for a new acknowledgement, or a reminder while unacknowledged | Guardians in the note's saved audience still linked to that pupil | Teacher notes | Optional; 040 FR-035; 005 FR-029–FR-034; amended 2026-12-20 |
| Behaviour note or incident addressed to the direction | The direction members 040 addresses, still in role; exclude actor | Teacher notes | Optional; 040 FR-035; amended 2026-12-20 |
| The direction acknowledges or replies to a behaviour note, or a guardian acknowledges it or replies privately | The note's author while she still teaches or covers the pupil; exclude actor | Teacher notes | Optional; 040 FR-035; amended 2026-12-20 |
| The note's author replies to a guardian's private reply under the note | Guardians in that thread, still linked to the pupil; exclude actor | Teacher notes | Optional; 040 FR-017, FR-035; amended 2026-12-20 (cross-check) |
| Extra session goes live (teacher add, office apply or published office draft) | Guardians with an active link to a pupil who is a member of the group on the session's date | School notices | Optional; 039 FR-028, FR-033; amended 2026-12-20 |
| Extra session's date, time or room changed | Guardians who received the first notice and are still eligible; a guardian made newly eligible by a date change gets the first notice instead, and one no longer eligible gets the cancel follow-up | School notices | Optional; 039 FR-031, FR-033; amended 2026-12-20 (cross-check) |
| Extra session cancelled | Guardians who received the first notice and are still linked | School notices | Optional; 039 FR-030, FR-033; amended 2026-12-20 (cross-check) |
| A teacher adds, edits or cancels an extra session | Current director and administrators, excluding the actor | Extra sessions | Optional; 039 FR-034; amended 2026-12-20 |
| Someone other than the session's teacher (usually the office) adds, changes or cancels an extra session for that teacher | That teacher while currently assigned, excluding the actor | Extra sessions | Optional; 039 FR-034; amended 2026-12-20 |
| Ordinary session cancelled, families' notice ticked | Guardians with an active link to a pupil in the group on the session's date, except those sent the group presence request for the same cancellation | School notices | Optional; 038 FR-055, FR-056; amended 2026-12-22 |
| Cancelled session restored | Guardians who received the cancellation notice and are still linked | School notices | Optional; 038 FR-059; amended 2026-12-22 |
| A teacher starts a live voice lesson (052 FR-006–008) | Invited students with active accounts and their verified guardians, separately per child, excluding the actor | Voice lessons | Optional, on by default. Open the authorised Home invitation. |
| A teacher cancels their own ordinary session | Current director and administrators | Cover action | Mandatory; 038 FR-058; amended 2026-12-22 |
| One-off change or holiday published, for the teachers it affects | The session's old and new teacher and its substitute, while currently authorised, excluding the actor | Cover action | Mandatory; 003 FR-025; amended 2026-12-29 |
| One-off change or holiday published, families' notice ticked | Guardians with an active link to a pupil in an affected group on the session's date | School notices | Optional; 003 FR-025; amended 2026-12-29 |
| The office cancels or restores an ordinary session | The session's teacher and its substitute if covered, while currently authorised, excluding the actor | Cover action | Mandatory; 038 FR-028; amended 2026-12-22 |
| A guardian reports, changes or cancels an absence of their child | Current director and administrators | Attendance | Optional, on by default; the general line only, never the pupil, the days or the reason; 059 FR-011; amended 2026-12-29 |

For each notice event, classify it from the underlying notice version at that event: urgent means both important and acknowledgement requested; all other notices are non-urgent. A correction uses its resulting published version; a reminder uses the current version. A version change can therefore change the category for subsequent events but does not reclassify earlier events. A reminder is eligible only while outstanding.

*(Amended 2026-12-20)* Replies under a presence request use the existing private-messages row (005 FR-013–FR-015; 038 FR-028). Private replies under a behaviour note go between the family and the note's author (040 FR-017), even when the direction forwarded it. Both directions use the teacher-notes rows above, the family's acknowledgement or reply toward the author and the author's answer back to the family, and never also the private-messages row. Withdrawing a behaviour note sends no push; the family sees the withdrawal on the child's page. A presence request's urgency is its own setting in 038, not the notice rule above.

For progress, send only for the listed teacher-authored records and linked corrections that change their family-visible content. A correction changing only the reason or metadata, a no-op save, goals, unit preferences, recognition recomputation, reads and prints produce no separate push. An exercise addressed to a group is resolved per currently enrolled pupil and authorised guardian. Existing source access and 029 correction rules apply.

No automatic push is created for sign-in codes and invitations (existing email flows), finance or pay transactions, inventory changes, profile photos, search, demo operations, moderation actions, ordinary progress reads or printouts, or suggestion status changes without a decision. A future feature must assess its own events under constitution VII; no other existing event is implicitly enabled by this inventory.

### Functional Requirements

- **FR-001**: Generate only the inventory's events, with the specified eligible recipients, category and trigger; respect existing source feature policies and per-recipient deduplication.
- **FR-002**: Offer separate optional category switches per active school membership/role; each category defaults on when no explicit preference exists. Persist changes across devices. Mandatory categories are displayed but cannot be disabled in the product. A role sees only the categories whose events can reach it (050 FR-002): register reminders reach teachers and office members who teach; attendance and student progress reach guardians; cover action reaches staff, since any of them can be the cover coordinator.
- **FR-003**: Respect device permission, OS settings and delivery failure. Explain permission state and offer a path to device settings. Do not equate push acceptance with receipt, reading or acknowledgement.
- **FR-003a**: After the first authenticated school context on an Android or iPhone installation, explain push notifications and offer to enable them or decide later. On acceptance request OS permission when needed and register the current school role; declining or denial must leave the app usable. Offer a clearly labelled route to notification preferences from account preferences. Do not repeatedly prompt after a choice; users can change it later.
- **FR-003b**: Notification settings must let a person retry activation after declining. Request permission again when the OS permits it; always offer a direct route to the device notification settings and recheck when the app returns.
- **FR-004**: Resolve current membership, school, role, relationships, source permissions, category preference and event relevance at dispatch. On opening, re-check current membership, school, role, relationships and source permissions; changing a push preference never removes access to an otherwise authorised destination. Never reveal another school, an unrelated child, another payer, expired cover or revoked access.
- **FR-005**: Send only the school name, generic translated prompt and opaque navigation reference; omit names, message text, counts, marks, money and sensitive details. Authenticate and re-authorise on open; show a safe unavailable state on failure. *Amended 2026-12-20:* FR-017, FR-018 and FR-019 give presence requests and teacher notes their own generic wording; the same limits apply.
- **FR-006**: Preserve source records and the existing inbox or feature destination regardless of push or preference. Do not create a suggestion inbox preview or expose suggestion content or counts in notifications.
- **FR-007**: Process asynchronous delivery in small idempotent batches, with bounded retries, expiry, invalid-target cleanup and one logical delivery per event or group and destination. Retry unknown provider outcomes within the same bounds; this can result in duplicate device notifications. Do not retry permanent failures indefinitely.
- **FR-008**: Register and refresh each installation's destination only after permission and authenticated context; unregister or deactivate it on logout, permission withdrawal, invalidation and membership loss without disabling another device or school role.
- **FR-009**: Android and iPhone offer equivalent Arabic-first RTL preferences, permission guidance, deep linking and delivery behaviour; all strings use the shared translation catalog. [041](../041-notification-center/spec.md) applies this inventory and the same membership preferences to Web Push, and specifies browser opt-in, lifecycle, parity of the center and web delivery validation. FR-016 remains specific to native system presentation.
- **FR-010**: Demo uses fictional events and its own mailbox-backed sender, never a real provider. New school data includes demo fixtures and isolated mailbox coverage.
- **FR-011**: Record only minimal delivery status and preference data needed for operation, without device tokens or content in logs. Apply school retention rules and audited corrections where required. No cross-school aggregation.
- **FR-012**: For progress coalesce saves per recipient and pupil over a 15-minute window; for suggestion submissions coalesce per director over 15 minutes. On opening a grouped alert navigate to the authorised feature list, not an arbitrary item. Check current eligibility when dispatching.
- **FR-013**: Update the existing specs 029 and 030 to allow the above events while maintaining their access restrictions; 005 notice delivery and opt-in email fallback follow the amended 005 FR-010, FR-026 and FR-028. Suppressing an optional category alone does not trigger email fallback; fallback still requires no active push destination, separate email opt-in and a verified address.
- **FR-014**: Provision a new, separate staging Firebase project and Android app for fictional staging data, with Cloud Messaging on the free tier. Infrastructure and CI configuration MUST follow the constitution's infrastructure-as-code and secret-handling rules. A real device delivery test is required before claiming staging delivery works.
- **FR-015** *(amended 2026-12-20)*: Add the mandatory category «طلبات الحضور العاجلة» (urgent presence requests), separate from «الإعلانات الضرورية». It carries only the inventory's urgent presence request events. Preferences show it as required with no in-app off switch (FR-002). It never overrides operating-system settings: permission, a disabled channel, Focus or a turned-off time-sensitive setting win.
- **FR-016** *(amended 2026-12-20)*: Present urgent presence request pushes with the `time-sensitive` interruption level on iPhone; Critical Alerts are not used. On Android, post them on their own high-importance channel named «طلبات الحضور العاجلة», distinct from the school-inbox channel, and create it before the first such push so guardians can manage it in the system settings. Other categories keep their current presentation.
- **FR-017** *(amended 2026-12-20)*: The guardian push for an urgent presence request reads «طلب عاجل: نرجو حضوركم إلى {اسم المدرسة}» under the school name, with no child name, reason, note, waiting place or time. The escalation push to staff reads «طلب حضور عاجل يحتاج متابعتك.» with no child, guardian or reason. *(Amended 2026-12-20 after the spec cross-check.)* The guardian push when the office cancels an urgent request reads «أُلغي الطلب العاجل، لا حاجة للحضور.», with no child or reason; it reveals nothing the first push did not. Final Arabic wording is reviewed with an Arabic-speaking school user (SC-005). *(Amended 2026-12-22: the line names the school instead of «المدرسة».)*
- **FR-018** *(amended 2026-12-20)*: Non-urgent presence requests follow the guardian's school-notices preference. Their push reads «لديك تنبيه جديد من {اسم المدرسة}.» under the school name, with no child, type or mailbox. *(Amended 2026-12-22: the line names the school instead of «المدرسة».)*
- **FR-019** *(amended 2026-12-20)*: Add the optional category «ملاحظات المعلّمين» (teacher notes), on by default like the other optional categories (FR-002). It covers the guardian events, the note or incident sent to the direction, and acknowledgements and replies sent back to the note's author (040 FR-035). Every push in it reads «لديك تنبيه جديد من {اسم المدرسة}.» under the school name, with no child, kind (praise, concern or incident), note text or name of who acted, the same for praise.
- **FR-020** *(amended 2026-12-20)*: 039's extra-session notice to families (039 FR-028), its update after a change of date, time or room (039 FR-031) and its cancellation follow-up (039 FR-030) use the existing optional school-notices category (039 FR-033) and the existing generic prompt, since these notices are in الرسائل.
- **FR-021** *(amended 2026-12-20)*: A push for a child-specific item (005 FR-032), whether a presence request or a behaviour note, opens that item directly after sign-in and re-authorisation, never «الرسائل». If access has ended it shows the safe unavailable state (FR-005). Android and iPhone behave the same (FR-009), and the demo writes each of these pushes to its mailbox (FR-010).
- **FR-022** *(amended 2026-12-20)*: Add the optional staff category «الحصص الإضافية» (extra sessions), on by default, for the two 039 staff events in the inventory (039 FR-034): the direction when a teacher adds, edits or cancels an extra session, and the session's teacher when someone else does. The actor is never pushed. Its push reads «لديك تنبيه جديد من {اسم المدرسة}.» under the school name, with no teacher, group, room or time *(wording amended 2026-12-20 after the spec cross-check)*. Its Arabic name is reviewed with the other new strings (SC-005).
- **FR-024** *(amended 2026-12-22)*: The four session-cancellation events of the inventory (038 FR-028) use existing categories and the generic line «لديك تنبيه جديد من {اسم المدرسة}.», with no group, teacher, time or reason. The staff events are mandatory because pupils may be waiting at school or a teacher may travel for nothing. A family push opens the notice; a staff push opens the dated session.
- **FR-023**: Android push notifications show a monochrome version of the Manbitna app mark as their small system notification icon.


- **FR-024** *(amended 2026-12-22)*: Provision a separate production Firebase project, Android app and sender identity on the free tier, under the same rules as FR-014, with credentials never shared with staging. The owner approved creating it on 2026-12-22. The approval does not settle the data-handling and international-transfer decision, which still comes before any real school data.
- **FR-025** *(amended 2026-12-22)*: Production attaches the events consumer that dispatches inbox push, after the 005 migrations are applied. The owner approved this on 2026-12-22.
- **FR-026** *(amended 2026-12-22)*: The Android release job MUST fail before building when any of the four Firebase client values is missing, so that a build that cannot receive push is never produced.

*Reference for planning, not a requirement (amended 2026-12-20).* The code paths these categories change: `crates/app/src/inbox/delivery.rs` (category, wording and navigation reference per event), `crates/worker/src/push.js` (APNs `interruption-level` and the FCM Android channel), the Android messaging service `android/app/src/product/java/com/manbitna/app/inbox/InboxMessagingService.kt` (the new channel and opening the item) and the iPhone `ios/Manbitna/App/NotificationRouter.swift` (routing to the request or note). `locales/*.ftl` gains the three category names.

### Access Boundaries

All data belongs to one school. A role sees only its own preferences and eligible events. Directors see suggestions only as allowed by 030; authors see only their own, and progress access follows 029. Never use a notification as a grant. A device used for multiple contexts keeps independently revocable registrations.

### Key Entities

- **Preference**: school membership, optional category, enabled value and update time.
- **Device registration**: authenticated context, installation, transport destination and lifecycle state.
- **Notification event and delivery**: source event, category, authorised recipient, idempotency identity, expiry and delivery outcome. Source records remain authoritative.

## Success Criteria *(mandatory)*

- **SC-001**: In test scenarios, every inventory event resolves only its specified eligible recipients, including two schools, unrelated guardians, separate payers and expired cover.
- **SC-002**: All optional categories begin enabled and retain individual changes across both apps; mandatory categories have no in-app off control in all tested contexts.
- **SC-003**: With notifications denied or a category off, all tested source items remain accessible to authorised users and no push is attempted for disabled optional categories.
- **SC-004**: Retry, duplicate, rotated-token and revoked-access tests produce one logical delivery per event or group and destination and no unauthorised disclosure. Simulate provider acceptance followed by a lost response: bounded retries may create duplicate device notifications, which must remain generic and safely authorised on opening.
- **SC-005**: At least four of five school users can find and change a category on a phone in one minute; an Arabic-speaking school user approves the copy.
- **SC-006**: Demo sends zero real pushes and displays isolated mailbox entries for all tested event types.
- **SC-007** *(amended 2026-12-20)*: On a real Android device and a real iPhone, an urgent presence request push arrives on its own channel or as time-sensitive, its lock-screen text has no child name or reason in 100% of checks, and «طلبات الحضور العاجلة» has no in-app off control.

## Assumptions

For notices, urgent means both important and acknowledgement requested, matching 005 FR-020; a presence request is urgent when 038 marks it so. Defaults are product decisions pending school review. Push is best effort, not a safety-critical delivery guarantee. Existing email settings remain independent and off by default. School-specific arrival and guardian attendance eligibility are not replaced by category preferences. Progress alerts cover the explicitly listed saved changes, not views, and exclude finance. No new retention period or real data transfer is authorised here.

### Remaining delivery details

FR-001 and FR-012 use 15-minute UTC windows, dispatched after the window closes. A new enquiry awaiting assignment alerts the current office handover audience and opens the handover list. Once assigned, replies alert current thread participants and assignment alerts only the current assignee. Opening an alert rechecks source access through the selected membership.

### Push delivery monitoring and click attribution (amended 2026-12-30)

- **FR-033**: Push taps across web, Android and iOS may attach the dispatch ID as the optional query parameter `?d={dispatch_id}` on `/api/v1/inbox/links/{locator}` or `/inbox/open/{locator}`. The server records `opened_at` once (`COALESCE(opened_at, now())`) on `inbox_dispatches` or `staff_alert_dispatches` only when the school, recipient and active membership all match the accepted push dispatch, and emits `ev=push_open` per 032 FR-046.
- **FR-034**: The platform operator console exposes `/ops/push` with count-only metrics (never names, contacts or message text): period and school filters (`1`, `7`, `30` days), KPI summary cards (sent, clicked and click-through rate, failed, expired, skipped, stuck), live device reachability by role and platform (`fcm`, `apns`, `web_push`), and a delivery funnel grouped by event, category and channel. A daily cron job (`push_stats_daily`) rolls UTC day counts into the owner-only platform table `push_daily_stats`. In production, `app.business_metrics_hourly()` also exports `push_opened_24h`, `push_expired_24h`, `push_stuck`, `push_reachable_members` and `push_active_members` to Grafana Cloud, feeding the managed `06-push-notifications.json` dashboard and `manbitna-push-alerts` rule group under `infra/modules/grafana/`.
