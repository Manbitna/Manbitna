# Feature Specification: Mobile Push Notifications

**Feature**: 037-mobile-push-notifications
**Created**: 2026-12-20
**Status**: Draft
**Input**: Mobile push delivery, mandatory and optional categories, default-on settings, and complete communication inventory; include suggestions and progress.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Receive essential communications (Priority: P1)
A guardian receives an urgent school notice and opens the authorised item. A teacher receives a cover assignment. The inbox retains the item even if system permission is denied.

**Independent Test**: Send both events with permission enabled and disabled; verify the destination and fallback.

**Acceptance Scenarios**:
1. Given an urgent notice, when published, then a generic push is attempted for each eligible recipient with permission; no in-app category switch disables it.
2. Given system permission is denied, when the event occurs, then its authorised destination remains available and staff can use established phone follow-up.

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

## Requirements *(mandatory)*

### Notification inventory

This inventory covers the currently specified product through 036. Mandatory means no category opt-out in Manbitna, not an override of operating-system settings. Existing audience, release, acknowledgement and school policies remain in force. New notification types below are product decisions of this feature; they do not imply that their delivery is already implemented.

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

For each notice event, classify it from the underlying notice version at that event: urgent means both important and acknowledgement requested; all other notices are non-urgent. A correction uses its resulting published version; a reminder uses the current version. A version change can therefore change the category for subsequent events but does not reclassify earlier events. A reminder is eligible only while outstanding.

For progress, send only for the listed teacher-authored records and linked corrections that change their family-visible content. A correction changing only the reason or metadata, a no-op save, goals, unit preferences, recognition recomputation, reads and prints produce no separate push. An exercise addressed to a group is resolved per currently enrolled pupil and authorised guardian. Existing source access and 029 correction rules apply.

No automatic push is created for sign-in codes and invitations (existing email flows), finance or pay transactions, inventory changes, profile photos, search, demo operations, moderation actions, ordinary progress reads or printouts, or suggestion status changes without a decision. A future feature must assess its own events under constitution VII; no other existing event is implicitly enabled by this inventory.

### Functional Requirements

- **FR-001**: Generate only the inventory's events, with the specified eligible recipients, category and trigger; respect existing source feature policies and per-recipient deduplication.
- **FR-002**: Offer separate optional category switches per active school membership/role; each category defaults on when no explicit preference exists. Persist changes across devices. Mandatory categories are displayed but cannot be disabled in the product.
- **FR-003**: Respect device permission, OS settings and delivery failure. Explain permission state and offer a path to device settings. Do not equate push acceptance with receipt, reading or acknowledgement.
- **FR-003a**: After the first authenticated school context on an Android or iPhone installation, explain push notifications and offer to enable them or decide later. On acceptance request OS permission when needed and register the current school role; declining or denial must leave the app usable. Offer a clearly labelled route to notification preferences from account preferences. Do not repeatedly prompt after a choice; users can change it later.
- **FR-003b**: Notification settings must let a person retry activation after declining. Request permission again when the OS permits it; always offer a direct route to the device notification settings and recheck when the app returns.
- **FR-004**: Resolve current membership, school, role, relationships, source permissions, category preference and event relevance at dispatch. On opening, re-check current membership, school, role, relationships and source permissions; changing a push preference never removes access to an otherwise authorised destination. Never reveal another school, an unrelated child, another payer, expired cover or revoked access.
- **FR-005**: Send only the school name, generic translated prompt and opaque navigation reference; omit names, message text, counts, marks, money and sensitive details. Authenticate and re-authorise on open; show a safe unavailable state on failure.
- **FR-006**: Preserve source records and the existing inbox or feature destination regardless of push or preference. Do not create a suggestion inbox preview or expose suggestion content or counts in notifications.
- **FR-007**: Process asynchronous delivery in small idempotent batches, with bounded retries, expiry, invalid-target cleanup and one logical delivery per event or group and destination. Retry unknown provider outcomes within the same bounds; this can result in duplicate device notifications. Do not retry permanent failures indefinitely.
- **FR-008**: Register and refresh each installation's destination only after permission and authenticated context; unregister or deactivate it on logout, permission withdrawal, invalidation and membership loss without disabling another device or school role.
- **FR-009**: Android and iPhone offer equivalent Arabic-first RTL preferences, permission guidance, deep linking and delivery behaviour; all strings use the shared translation catalog.
- **FR-010**: Demo uses fictional events and its own mailbox-backed sender, never a real provider. New school data includes demo fixtures and isolated mailbox coverage.
- **FR-011**: Record only minimal delivery status and preference data needed for operation, without device tokens or content in logs. Apply school retention rules and audited corrections where required. No cross-school aggregation.
- **FR-012**: For progress coalesce saves per recipient and pupil over a 15-minute window; for suggestion submissions coalesce per director over 15 minutes. On opening a grouped alert navigate to the authorised feature list, not an arbitrary item. Check current eligibility when dispatching.
- **FR-013**: Update the existing specs 029 and 030 to allow the above events while maintaining their access restrictions; 005 notice delivery and opt-in email fallback follow the amended 005 FR-010, FR-026 and FR-028. Suppressing an optional category alone does not trigger email fallback; fallback still requires no active push destination, separate email opt-in and a verified address.
- **FR-014**: Provision a new, separate staging Firebase project and Android app for fictional staging data, with Cloud Messaging on the free tier. Infrastructure and CI configuration MUST follow the constitution's infrastructure-as-code and secret-handling rules. A real device delivery test is required before claiming staging delivery works.
- **FR-015**: Android push notifications show a monochrome version of the Manbitna app mark as their small system notification icon.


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

## Assumptions

Urgent means both important and acknowledgement requested, matching 005 FR-020. Defaults are product decisions pending school review. Push is best effort, not a safety-critical delivery guarantee. Existing email settings remain independent and off by default. School-specific arrival and guardian attendance eligibility are not replaced by category preferences. Progress alerts cover the explicitly listed saved changes, not views, and exclude finance. No new retention period or real data transfer is authorised here.

### Remaining delivery details

FR-001 and FR-012 use 15-minute UTC windows, dispatched after the window closes. A new enquiry awaiting assignment alerts the current office handover audience and opens the handover list. Once assigned, replies alert current thread participants and assignment alerts only the current assignee. Opening an alert rechecks source access through the selected membership.
