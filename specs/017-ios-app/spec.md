# Feature Specification: Native iPhone app

**Feature Branch**: `dogganidhal-spec-ios-application`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "time to spec iOS application"

## Clarifications

### Session 2026-12-05

- Q: Which school roles does the iPhone app cover? → A: Full parity with the Android app: every
  school role, including administration. Same rule as Android: a function may stay web-only only
  if the plan records why. The platform operator console stays web-only.
- Q: Which devices? → A: iPhone only. On an iPad the app runs in its iPhone layout; no iPad layout.
- Q: How is the app distributed? → A: Not decided in this feature. Building, testing on devices and
  the demo build are in scope; store listing, review and public release are a later spec.
- Q: The constitution defers iOS and allows no cost beyond the Play registration and the domain.
  → A: Amend the constitution (`/speckit-constitution`) so iOS is no longer deferred and the Apple
  developer membership is an accepted cost. Done in constitution 1.7.0; 1.7.1 records Swift and SwiftUI (founder decision, 2026-12-05).

## Context

Since 001, iPhone users have used the web app, installed on the home screen with web push. Families
and teachers at the founding school use iPhones as well as Android phones, and the installed web
app falls short on a phone: no background sending of registers, notifications that need the app
installed first and permission granted from inside it, and a sign-in that is lost when the system
clears the site's storage. This feature adds a native iPhone app that does everything the Android
app does, for every school role, so a school no longer has to tell iPhone users "use the website".

The iPhone app adds no school rule, record or permission. Every behaviour it shows is already
specified in 001–016; this spec covers what is specific to delivering those behaviours on an iPhone.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A teacher takes the register on an iPhone, even offline (Priority: P1)

A teacher with an iPhone signs in with the one-time email code, sees her home with today's
sessions, opens a register, marks every pupil with one hand and sends it. In a classroom with no
signal she marks the register anyway; the marks are kept on the phone and reach the school once,
when the connection returns.

**Why this priority**: The pilot scorecard requires a teacher to complete a register on a phone
without help (constitution VII). It is the most frequent school-day task and the reason a native
app beats the installed web app on an iPhone.

**Independent Test**: On an iPhone with the demo build, sign in as a teacher, take today's
register online; then switch to airplane mode, mark a second register, send it, force-close the
app, reconnect and reopen; verify the school sees each register once with the right counts.

**Acceptance Scenarios**:

1. **Given** a teacher with a session today, **When** she signs in with the email code, **Then**
   her home shows today's sessions in Arabic, right to left, in her school's palette and style.
2. **Given** an open register, **When** she marks every pupil and sends it online, **Then** the
   register shows the school's confirmation time and becomes read-only, as in 004 and 015.
3. **Given** no connection, **When** she marks and sends a register, **Then** the app shows
   "saved on this phone, not yet received" and keeps the marks after the app is closed or the phone
   restarts.
4. **Given** saved marks and a returning connection, **When** the app is opened or the system lets
   it run, **Then** the marks are sent once, the indicator changes to sent with the school's time,
   and a retry after an uncertain delivery never duplicates a mark.
5. **Given** marks saved by one account, **When** that person signs out or her membership ends,
   **Then** the marks follow the existing 72-hour, sign-out and revoked-membership rules and a
   second person signing in on the same iPhone never sees them.

---

### User Story 2 - A family reads notices and follows their children (Priority: P1)

A guardian installs the app, signs in, and receives a notification when the school sends a notice.
She taps it, reads the notice, acknowledges it with one tap, switches between her two children,
sees their week and attendance, views a receipt and sends the school a private message.

**Why this priority**: Families are the largest group of users and mostly use phones. Notices,
acknowledgements and private replies (005) are the second daily journey after the register.

**Independent Test**: In the demo build, send a notice from the office to a group; on an iPhone
signed in as a guardian of a child in that group, verify the notification arrives, opens the
notice, records opening and acknowledgement separately, and that a guardian of an unrelated child
receives nothing.

**Acceptance Scenarios**:

1. **Given** a guardian who allowed notifications and whose applicable optional category is enabled
   or whose notice is mandatory, **When** the school sends a notice to her child's group, **Then**
   a discreet push is attempted and, if delivered, tapping it opens the notice in the right school
   and child context.
2. **Given** a guardian who refused notifications, **When** a notice is sent, **Then** it is in her
   inbox the next time she opens the app, and the app offers a way to the system notification
   settings.
3. **Given** an opened notice, **When** she taps acknowledge once, **Then** opening and
   acknowledgement are recorded as two facts; previews, prefetching and revisits never record
   either (015 FR-026).
4. **Given** a guardian of two children under different payers, **When** she switches child,
   **Then** she sees attendance, timetable and receipts only for what her verified relationships
   allow, and the selected child is visible on every screen.
5. **Given** a receipt she may see (once feature 006 provides receipts), **When** she opens it,
   **Then** it shows the school's identity, number, amounts and digits as issued, and she can print
   it or share it through the phone.

---

### User Story 3 - Office staff and the director run the school from an iPhone (Priority: P2)

A director away from her desk opens the app, switches to her director role, invites a new teacher,
changes a role, decides cover for an absent teacher, calls an absent pupil's guardian, reviews the
audit trail and changes a school setting. A finance officer records a payment and issues a receipt.
An office administrator enrols a pupil and imports a roster file from the phone.

**Why this priority**: Parity is a constitution rule for the Android app, chosen here for the
iPhone too, but the office's main tool stays the desktop web (constitution VII). Teachers and
families come first.

**Independent Test**: Walk the parity matrix: for each function the Android app offers to a school
role, perform it on the iPhone with the demo school and check the same result on the web.

**Acceptance Scenarios**:

1. **Given** a person with several roles or schools, **When** she opens the app, **Then** the
   current school and role are always visible and she changes them explicitly (001).
2. **Given** a function available in the Android app for a role, **When** a person with that role
   looks for it on the iPhone, **Then** it is reachable by ordinary navigation, or the plan records
   why it is web-only.
3. **Given** an absent pupil, **When** office staff tap the guardian's number, **Then** the phone's
   dialler opens with that number and the app asks for the call's outcome as one contact attempt
   (015 FR-028).
4. **Given** a roster spreadsheet in the phone's files, **When** the administrator imports it,
   **Then** the file is read on the phone and the result matches the web and Android import of the
   same file.
5. **Given** a staff member without the tuition or pay permission, **When** she browses the app,
   **Then** no tuition or pay screen, figure or link appears.

---

### User Story 4 - Anyone can try the demo school on an iPhone (Priority: P2)

A prospective director installs the demo build, taps "try the demo", picks a role and explores the
fictional school, including the demo mailbox and "start over", exactly as on the web and Android
(010).

**Why this priority**: The demo is how schools are sold and how the founder reviews features
(010). It also gives every iPhone screen fictional data for testing and screenshots.

**Independent Test**: Install the demo build, enter the demo, change role three times, trigger a
notice, find it in the demo mailbox, start over; verify no real message leaves the product.

**Acceptance Scenarios**:

1. **Given** the demo build, **When** a visitor enters the demo, **Then** she gets her own copy of
   the fictional school and the demo bar with "change role", "demo mailbox" and "start over".
2. **Given** any action in the demo that would send something out of the product (email, push),
   **Then** the message lands in the demo mailbox and no real notification or email is sent.

---

### User Story 5 - Everyone can use it: Arabic, large text, VoiceOver, dark mode (Priority: P2)

A grandmother with large text, a teacher who uses VoiceOver and a father with his phone in French
and dark mode all use the app comfortably. Everything reads right to left in Arabic first, the
school's digits and dates are honoured, and names and phone numbers display correctly inside
Arabic text.

**Why this priority**: Arabic first and accessibility are constitution rules (I, VII) and were
re-audited in 015; a new client must meet them from day one rather than be fixed later.

**Independent Test**: Run the teacher register, the guardian home and sign-in with the largest
accessibility text size, with VoiceOver, in dark mode and with the phone's language set to French;
verify every action is reachable, labelled and in the right direction.

**Acceptance Scenarios**:

1. **Given** the school's language is Arabic, **When** any screen opens, **Then** the layout,
   reading and focus order, navigation and back gesture follow right-to-left.
2. **Given** the largest supported text size, **When** a teacher takes a register or a guardian
   switches child, **Then** no action or name is cut off or hidden and both children are
   distinguishable (015 FR-023).
3. **Given** VoiceOver, **When** a teacher marks a pupil, **Then** VoiceOver announces the pupil's
   name and the new mark.
4. **Given** the school's digit preference, **When** amounts, dates and counts appear, **Then**
   they use that preference, and phone numbers, emails and mixed-script names keep their natural
   direction.

### Edge Cases

- **Shared or handed-down iPhone**: signing out removes the account's cached school data; a
  second person never sees the first person's pupils, marks, messages or receipts.
- **Session expired or membership ended while offline**: unsent marks follow the existing rules;
  the app distinguishes an outage, an expired sign-in and a removed role (015 FR-030).
- **Access changed after a notification**: a notification about a child whose guardianship ended,
  or a cover whose window expired, opens to "no longer available", never to the content. Access is
  re-checked when the content is read.
- **Notification for another school or role**: tapping it switches context explicitly and shows
  which school and role is now active, or asks first when the person is mid-task.
- **School address links**: an invitation or inbox-alert link on a school address (014) opens the
  matching screen in the app when installed, otherwise the web, for the right school.
- **System ends the app in the background**: reopening restores the authorized screen and safe
  draft state; marks never depend on the visible screen (015 FR-038).
- **School changes palette or style**: the app shows the new look the next time it loads the
  school, without an app update.
- **Phone language differs from the school language**: one effective language per person, as on
  Android (015 FR-037).
- **iPad**: the app runs in its iPhone layout; every function works.
- **Older iPhone below the supported system version**: the app cannot be installed there; the
  school's instructions point those users to the web app, which keeps working for iPhone users.
- **Notification permission refused or switched off later**: the inbox still holds every notice;
  notifications are an accelerator, never the only channel (constitution VII).

## Requirements *(mandatory)*

### Functional Requirements

**Scope and parity**

- **FR-001**: The iPhone app MUST offer every school-role function that the Android app offers,
  for the same roles, with the same rules, results and audit records. A function may be absent from
  the iPhone app only if the plan records why it is web-only for both phone clients.
- **FR-002**: The iPhone app MUST NOT add, relax or reinterpret any school rule, permission or
  record. All rules stay on the server and are shared with the web and Android.
- **FR-003**: Functions added to the Android app by later features MUST reach the iPhone app in
  the same feature, or the feature's plan records the gap and when it closes.
- **FR-004**: The platform operator console MUST NOT be part of the iPhone app.
- **FR-005**: The installed iPhone web app MUST keep working; the native app is an addition, not a
  replacement.

**Sign-in, identity and context**

- **FR-006**: People MUST sign in with the one-time email code (001); no password is created or
  stored.
- **FR-007**: The sign-in session MUST survive app restarts and system storage clean-up, and MUST
  be removed, with the account's cached school data, at sign-out, at "sign out everywhere" and when
  the server revokes it.
- **FR-008**: The current school and role MUST always be visible; changing them MUST be explicit
  (001, constitution III).
- **FR-009**: Invitation and inbox-alert links, on the main address and on school addresses (014),
  MUST open the corresponding screen in the app for the right school when the app is installed, and
  the web otherwise. Other school-page links open the web, as on Android.

**Tenant isolation and access**

- **FR-010**: Every screen, cached record, notification and file MUST belong to exactly one school
  and one account; nothing cached for one school or account may appear under another.
- **FR-011**: Access MUST be re-checked when content is read, including content reached from a
  notification or from the phone's cache after access ended.
- **FR-012**: The app MUST store on the phone only what offline work and fast start need, MUST
  protect it with the phone's data protection, and MUST NOT include school data in system
  backups, logs or crash reports.

**Offline register and sync**

- **FR-013**: Registers MUST be markable and sendable without a connection, with the same states
  as Android and the web: saved on this phone, received by the school as draft, accepted by the
  school as final (015 FR-024).
- **FR-014**: Saved marks MUST survive app closure, system termination and phone restart, MUST be
  sent when a connection is available and the app or system allows, and MUST never be lost or
  duplicated by retries (015 FR-025, FR-031).
- **FR-015**: The offline rules of 004 and 015 (72-hour limit, sign-out, revoked membership,
  separate accounts on one phone) MUST apply unchanged.

**Notifications**

- **FR-016**: The app MUST receive school notifications on the phone (005). After the first
  authenticated school selection, it explains notifications and offers to request system permission;
  it does not ask before sign-in. Account preferences provide a later activation path (037 FR-003a–b).
- **FR-017**: Tapping a notification MUST open its content in the right school, role and child
  context, re-checking access first. Grouped 037 notifications open the authorised feature list
  instead of an arbitrary item.
- **FR-018**: A notification MUST show only the school name and a generic prompt, with no personal
  details, on the lock screen and everywhere else (005 FR-010).
- **FR-019**: After permission is refused, the app MUST say that notices still arrive in the inbox
  and MUST offer a way to the system notification settings (015 FR-040).
- **FR-020**: Opening and acknowledging a notice MUST be recorded exactly as 015 FR-026 states.

**Phone capabilities**

- **FR-021**: Calling a guardian MUST open the phone's dialler with the authorized number and
  record one contact attempt with an explicitly chosen outcome (004, 015 FR-028).
- **FR-022**: Roster import MUST read CSV and Excel files chosen from the phone's files, on the
  phone, with the same results as the web and Android parsers (002).
- **FR-023**: When feature 006 provides receipts, they MUST be viewable and printable or shareable
  through the phone, keeping the original receipt number and content (006, constitution V). Until
  then this requirement has nothing to show and is checked with 006.

**Language, accessibility and branding**

- **FR-024**: All copy MUST come from the shared translation catalog; no user-facing string may be
  hard-coded in the iPhone app.
- **FR-025**: Arabic MUST be the default; layout, navigation, focus order and the back gesture MUST
  follow right-to-left; mixed-direction values MUST be isolated; the school's digit and date
  preferences MUST apply.
- **FR-026**: The app MUST support the system text sizes up to the largest accessibility size,
  VoiceOver labels for every control and state, and touch targets of at least 44 by 44 points.
- **FR-027**: The app MUST use the school's palette and style (Waha or Daftar) in light and dark,
  from the same shared values as the web and Android (009, 012), so a shared value changes in one
  place.
- **FR-028**: Screens, their blocks and their order MUST match the Android app's for each role;
  platform conventions (navigation bars, sheets, back gesture, system pickers) MAY differ.

**Demo**

- **FR-029**: A demo build MUST offer the demo entrance, role change, demo mailbox and start over
  (010).
- **FR-030**: The demo build MUST NOT be able to send a real notification or email; every outgoing
  message MUST land in the demo mailbox.

**Performance and footprint**

- **FR-031**: The app MUST open to a usable home within 2 seconds on the oldest supported iPhone.
- **FR-032**: The app's download MUST stay under 15 MB.
- **FR-033**: Over a slow or intermittent connection, every screen MUST distinguish loading, empty,
  unavailable and offline, and offer a retry, as Android does (015 FR-030, FR-033).

**UX audit of 2026-12-12 (iPhone side)**

A re-audit of the Android and iPhone apps against the web app scored 9 of 16 (accessibility,
performance, theming, platform conformance, adaptivity). These requirements close the iPhone
findings; the Android app closes its own with the same screens (FR-003).

- **FR-034**: The finance officer, and the director and administrator holding `tuition`, MUST have
  the tuition screens of 006 on the iPhone: the follow-up list with its three figures and filters
  (006 FR-014), a charge, a payer's account, recording a payment with its allocations (006 FR-006,
  FR-007) and reversing one with a reason (006 FR-010). Amounts are integers in the school's minor
  unit, entered in the major unit without floating point, and bidi-isolated on screen. A payment is
  never recorded twice by a retry.
- **FR-035**: A guardian who pays, or has a charge billed to them, MUST be able to read their
  statement (006 FR-012), and one who may only see charges MUST read a child's charges on the child's
  page (006 FR-013). A guardian with no statement is not shown an error. Receipts (006 FR-008,
  FR-009, FR-011) stay deferred, as FR-023 states, because the API has none.
- **FR-036**: The director, administrator and finance officer homes MUST show the blocks of 012
  FR-044 to FR-051, in the same order and with the same counts and calm state as the web and Android:
  decisions with one action each, today's attendance, the afternoon timeline with a "now" marker,
  group capacity, the last announcement with its unread follow-up, contracts ending, fee figures
  and recent payments, and the quick actions "Enrol student" and "New announcement". A finance officer
  sees finance blocks only. The home refreshes at least every 5 minutes while visible and when the
  app returns to it (012 FR-047). A home MUST NOT link to an area the iPhone does not offer
  (012 FR-050).
- **FR-037**: The navigation MUST list every area the role may open, grouped by the web sections
  of `crates/app/src/nav.rs`, in a list that fills the screen height and scrolls, and every area MUST
  be reachable in one step from it. A global search MUST find students, families and staff the
  role may read, from every screen of the shell.
- **FR-038**: The teacher home MUST show the next session as a card and a selector of the week's
  days, as on Android, then that day's sessions. The band, greeting, logo and chevron rows stay.
- **FR-039**: The office MUST have the inventory (021) on the iPhone; the printable directories
  (018) MUST open the web printable page through the share and print sheet; and a notice's read
  tracking and unread-family follow-up (005 FR-021) MUST be shown to those who may see it.
- **FR-040**: The registers list MUST start with the registers to do, label each row with its real
  date, and never call a past register "today's". The student and guardian week views MUST open on the
  next school day, never on the weekly rest day. The check-in screen MUST explain the flow and say
  when it is unavailable. No text MUST contain an empty bidi isolate.
- **FR-041**: Every screen MUST pass the system accessibility audit with VoiceOver reading order,
  traits and labels checked for each role, support Dynamic Type up to the accessibility sizes without
  fixed sizes or clipping, honour Reduce Motion and Increase Contrast, and hold in landscape, with the
  keyboard open and on the smallest supported iPhone, in light and dark.
- **FR-042**: Cold launch to a usable home, and scrolling of the longest list, MUST be measured on the
  simulator and the numbers recorded in `checklists/performance.md` against FR-031. Lists use lazy
  containers and no work on the main thread.

### Key Entities

No new school data. The app uses the records of 001–016. Two device-side concepts matter:

- **Device registration**: the link between a signed-in account, a school membership and this
  iPhone for notifications. It already exists for Android and the web (005) and gains an iPhone
  kind; it ends at sign-out or revocation.
- **Offline work on this phone**: unsent register marks and safe drafts, held per account, school,
  membership and register, under the existing offline rules.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of the rows in the Android parity matrix work on the iPhone for the same roles,
  in both fixture schools, or carry a recorded web-only reason.
- **SC-002**: A teacher at the founding school completes her first register on an iPhone without
  help, in under 2 minutes for a group of 30 pupils.
- **SC-003**: In an airplane-mode register sent, force-closed, restarted and reconnected, zero
  marks are lost or duplicated, across 20 repetitions.
- **SC-004**: Tenant and relationship tests (other school, unrelated child, sibling under another
  payer, expired cover, ended membership, second account on the same phone) show zero leaks
  through screens, cache or notifications.
- **SC-005**: In a controlled staging trial, 95% of eligible notices sent to a reachable iPhone with OS
  permission and the applicable optional category enabled (or a mandatory category) show a
  notification within 1 minute; 100% of notices remain in the inbox regardless of push settings.
  This is a trial target, not a delivery guarantee; suppressed notices are excluded from the push
  denominator.
- **SC-006**: The register, guardian home and sign-in are completed with VoiceOver and at the
  largest text size, and Arabic-speaking school users approve the iPhone wording before release.
- **SC-007**: The app opens to a usable home within 2 seconds on the oldest supported iPhone and
  its download is under 15 MB.
- **SC-008**: In the demo build, zero real notifications or emails leave the product across a
  full walkthrough of every role.

## Assumptions

- Constitution 1.7.0 makes iOS a supported client and accepts the Apple developer membership
  (about US$99 a year) as a cost. The plan records the stack, kept as close as
  possible to the Android app's choices (native, shared rules on the server, client generated from
  the same JSON API contract).
- The oldest supported iOS version and the reference iPhone are chosen in the plan from the
  founding school's devices; older iPhones keep using the web app.
- Store listing, review, release channels and their runbook are a later spec. Until then the app is
  installed on development and test devices only, and only fictional data is used.
- Store-review rules that would change product behaviour (such as an in-app account deletion
  request) are handled in the distribution spec, not here.
- Notifications use Apple's push service behind the existing push adapter of 005; it is free.
- No iPad layout, Apple Watch, widgets, Siri, Sign in with Apple, in-app purchases or analytics.
- Existing iPhone users of the installed web app are not migrated; they sign in once in the app.
- Feature 006 (tuition and receipts) is not built yet; the iPhone receipt screen arrives with it, as
  the Android one will.
