# Feature Specification: Notification Center and Web Push

**Feature Branch**: `codex/041-notification-center`

**Created**: 2026-12-21

**Status**: Draft · mockups approved · web onboarding amended at the founder's request

**Input**: Send notifications to people using the school web app, especially on mobile, and give the direction a notification center. The founder approved the [Arabic RTL mockups](../../design/mockups/041-notification-center/index.html) and their [navigation and settings notes](../../design/mockups/041-notification-center/NOTES.md) on 2026-12-21.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Review school alerts in one place (Priority: P1)

A director or administrator opens «الإشعارات», sees recent alerts addressed to the active school role and opens the relevant source. «تحتاج متابعة» shows alerts whose source still requires action.

**Why this priority** — The direction can find an escalation or cover request from one place during the school day.

**Independent Test** — Generate an urgent presence escalation, teacher absence, behaviour note, suggestion and extra session in a fictional school. Open the center as a director and as an administrator with different source access.

**Acceptance Scenarios**:

1. Given the direction is signed in, when opening the center on desktop, mobile web or either native app, then the current school and role are clear, and each eligible event appears once in «الكل».
2. Given an unread cover alert, when the user opens the authorised cover work, then the alert becomes read and stays in «تحتاج متابعة» while that work is outstanding. When the source resolves it, it leaves «تحتاج متابعة».
3. Given a director uses «تعليم الكل كمقروء», when opening the center on another signed-in device for the same membership, then eligible alerts included in that action are read. Source acknowledgements and decisions retain their own state, and a later alert is still unread.
4. Given a director-only suggestion or a behaviour note, when an administrator opens the center or inspects an alert link, then access follows the originating feature. Disallowed entries contribute no row, badge, filter result or visible total.

---

### User Story 2 - Receive school alerts on the mobile web (Priority: P1)

A web user sees a proactive setup offer on the next signed-in visit, including when returning to an existing session. They can turn on notifications for a supported browser or the school app installed from the browser. The user can receive an alert after leaving the site and open the authorised destination.

**Why this priority** — Families, teachers and staff using the web can receive timely alerts in the same role as their school activity.

**Independent Test** — Enable Web Push for a fictional role on an Android phone and on an iPhone Home Screen installation. Close the site, initiate an eligible event and open the alert.

**Acceptance Scenarios**:

1. Given a supported Android browser, when an eligible user chooses to enable alerts and grants permission, then activation is shown for this browser and eligible pushes can arrive with the site closed.
2. Given a supported iOS or iPadOS browser tab, when the next signed-in visit shows the setup offer, then it explains how to add the school to the Home Screen and launch it. The installed app offers activation on its first signed-in visit and requests system permission after an explicit enable action.
3. Given permission is blocked, unavailable or revoked, when the user opens preferences, then they see the current state and the applicable recovery guidance. Authorised content remains available in the center or source feature.
4. Given a web recipient signs out of a school session or loses their role, when a subsequent event is evaluated, then it cannot send to that registration. Opening a previously delivered alert re-checks current access and reveals no restricted details.
5. Given an eligible signed-in browser or installed web app has never seen the offer, when the user signs in or reopens the existing session after rollout, including by returning to a previously open tab, then Manbitna shows the setup offer without invoking the system dialog. On «لاحقًا» or dismissal, the user can keep working and enable push later in preferences. Reloading or signing in again in the same context does not repeat the offer.

---

### User Story 3 - Control notification preferences (Priority: P2)

A user can get to notification preferences in their signed-in school role. They can see device delivery separately from the settings that travel with their membership.

**Why this priority** — Users can manage how they receive school alerts and recover a blocked device from a single destination.

**Independent Test** — Use the center settings shortcut and the Account shortcut, change an optional category, check the same membership on another device and try a different school role.

**Acceptance Scenarios**:

1. Given a director opens preferences from the center, when using a native app, then the existing «تفضيلات التنبيهات» screen opens. On the web the preferences destination shows browser delivery state, category preferences and separate email fallback.
2. Given the user disables an optional category, when the same category fires for that membership, then neither web nor native push is attempted. Any eligible center alert and its source stay available. Another role keeps its own preference.
3. Given a mandatory category, when viewing its settings, then it is identified as required, using a labelled immutable state or disabled switch. The device's system permission still controls delivery.
4. Given an enabled web browser, when stopping delivery for that browser, then future events stop targeting that registration and other active devices and school roles retain their own settings.

### Edge Cases

- A redelivered source event or worker retry preserves one center entry per recipient and event. A bounded retry after an unknown provider response can duplicate a system push under 037 FR-007.
- A cover or presence action can transfer to another owner while the previous owner is viewing the list. Recheck access and current responsibility before showing follow-up, and re-authorise again when opening the destination.
- A group of suggestions opens the authorised suggestion review list. Neither the alert nor its preview exposes the author, text or suggestion count.
- An empty feed and each empty filter show a localised empty state. A failed load or read update leaves a retry path and never presents an unconfirmed read as saved.
- Extensions, system settings, network loss and provider failures can delay or prevent push. Presence-request phone follow-up and existing source journeys remain available.
- Signing in to a shared web browser under a different account must not revive the previous account's delivery or inherit their onboarding choice. A revoked permission or invalid subscription cannot count as a usable web destination once detected. If delivery is temporarily unavailable, defer the offer and leave it eligible for the next usable visit.

## Requirements *(mandatory)*

### Functional Requirements

**Entry points and preferences**

- **FR-001** — The center MUST be available to active director and administrator memberships. Subject to its source rules, each alert belongs to one school and recipient membership. Eligible users of every school role MUST be able to reach their web notification preferences through a signed-in Account shortcut. Account settings remain available without push activation.
- **FR-002** — Desktop web MUST expose «الإشعارات» in the school rail. Mobile web MUST expose a labelled full-width row below the Home hero and a second entry immediately above «الرسائل» in the existing «المزيد من الصفحات» bottom sheet. Entry points show the unread badge when its count is positive.
- **FR-003** — Android and iPhone MUST place the same row below any existing Home attention cards and before «حصص اليوم». With no attention cards, the row follows the hero. The «المدرسة» tab MUST also expose the destination under «المجتمع المدرسي» alongside Messages and in service search. Opening from this tab and returning follows 033 FR-010. The tab bar and school identity keep their approved layouts.
- **FR-004** — The center MUST offer a settings shortcut. Native apps MUST reuse the existing «تفضيلات التنبيهات» screen, maintaining its Account route, switches, push activation and system-settings action. Web MUST provide a visible preferences destination reachable from the center and Account, preserving existing authorised preferences links and values. Web MUST present current-device delivery, school-role categories and email fallback as distinct controls.
- **FR-005** — Optional push categories MUST follow 037 FR-002 on every client. Mandatory categories are identified as required and cannot be disabled in the product. Email fallback retains the separate opt-in, eligibility and exclusions in 005 FR-026 and FR-034.

**Center content and follow-up**

- **FR-006** — The center MUST show the eligible events below with a translated title, and a subject that names the pupil, teacher, group and date, or activity it is about, event time, unread state, urgency where applicable and a route to the authorised source. Order by newest event first with a consistent tie-breaker. Present «الكل», «غير مقروءة» and «تحتاج متابعة». The first two filters show recent visible alerts plus older alerts that still need action. The third follows current source work and includes read and unread alerts. Suggestion entries stay generic (FR-010). A source that is missing or no longer readable gives the title alone. A cover alert opens the desk on the date of the absence.
- **FR-007** — The first release MUST include the following center events. Apply the source's audience and current access in addition to the center's role gate. Use the existing source workflow to decide whether action is outstanding. Routine alerts stay out of «تحتاج متابعة».

  | Event | Eligible recipient in the center | Destination | Follow-up condition |
  | --- | --- | --- | --- |
  | Urgent presence escalation or «اتصلوا بي» | Eligible follow-up owner or backup under 038 FR-027–028 and 005 FR-021 | Request tracking | Existing 038 follow-up is still outstanding for this membership |
  | Teacher absence or amendment requiring cover; published cover assignment, change or cancellation for an eligible recipient | Current coordinator and director backup, or affected recipient, per 004 and the 037 inventory | Relevant cover work or affected assignment | Source still requires this recipient to act on uncovered work |
  | Behaviour note or incident addressed to the direction | Director under 040 FR-019 and FR-035 | Note | Unacknowledged incident or due, active follow-up under 040 FR-044 |
  | Suggestion submitted | Current director under 030 FR-005–007 | Suggestion review list | Review is still outstanding for an eligible director |
  | Teacher adds, edits or cancels an exceptional extra session | Current director or administrator, excluding the actor, under 039 FR-034 | Authorised session or its retained cancellation record | Informational |
  | A guardian reports, changes or cancels an absence of their child (059 FR-011) | Current director and administrators | The child's absence reports | Informational |

- **FR-008** — Opening an authorised alert destination from the center MUST mark that alert read for the recipient membership. Mark all as read MUST apply to all alerts visible in «الكل» to the recipient at the time of the action, independent of the current filter and loaded page. Read changes MUST sync across clients for that membership. These actions change only alert read state. A source may independently record opening, acknowledgement or a decision under its own requirements.
- **FR-009** — The center MUST display ordinary alerts for the rolling 30 days from their event time. An alert that still needs action remains visible while current access permits it. The display window MUST preserve source records, audit history and any applicable retention policy. Alert deduplication and read state MUST survive retries and concurrent clients. Alerts first received before launch remain in their source destinations.
- **FR-010** — Recheck current school, membership, source audience and record access for lists, filters, badges, read writes and links. Suppress stale or unauthorised entries before calculating counts. The unread badge MUST count visible unread alerts except suggestions. Suggestion entries MUST use a generic title and link, and MUST omit suggestion content and counts. Keep suggestions out of Home, Messages and general search results as required by 030 FR-007 and 033 FR-016–018. The School hub search can return the notification center destination itself.
- **FR-011** — The center and authorised source items MUST remain available regardless of device registration, delivery outcome and optional push preferences. Today and Messages keep their source journeys. Guardian presence requests and behaviour notes retain their Home and child-page destinations under 038 and 040. Push links continue opening each event's authorised source or grouped destination.
- **FR-012** — Director MCP MUST support listing and filtering authorised center alerts and changing alert read state under 026's existing permissions and action rules. Browser permission prompts and browser-local registration controls run on the user’s device.

**Web delivery**

- **FR-013** — On the first eligible signed-in web visit after rollout, Manbitna MUST proactively offer notifications for the active school membership, including for users who open or return to an existing signed-in session. Show a dismissible in-app offer with «تفعيل الإشعارات» and «لاحقًا» when the browser can enable delivery. On supported iOS and iPadOS browser tabs, offer Home Screen installation instructions and «لاحقًا». On the installed web app's first eligible signed-in visit, offer activation there. If permission is already blocked, offer the route to recovery guidance. Give the user a deliberate enable action before invoking any browser permission dialog or creating a new registration, including where browser permission already exists.
- **FR-014** — Web preferences MUST distinguish delivery enabled, ready to enable, permission blocked, Home Screen installation required and unsupported delivery. Offer the applicable next action, including browser or system guidance for blocked permission. Users MUST be able to stop delivery for the current browser and later opt back in.
- **FR-015** — Web Push MUST use the 037 event inventory, recipient rules, preferences, grouping, expiry and retry semantics, including best-effort delivery while the site is closed. Use the privacy limits and wording in 005 FR-010 and 037 FR-005 and FR-017–022. Native interruption levels and notification channels follow 037 FR-016. Web delivery uses the presentation available to the browser and operating system.
- **FR-016** — A web registration MUST be scoped to the authenticated recipient membership, the browser installation and its school origin. Refresh it only with current permission and authority. Deactivate the matching registration after sign-out, explicit opt-out, detected permission withdrawal, invalidation or membership loss. Keep other valid devices and roles isolated. Reject authorisation mismatches at registration and recheck scope, access and relevance at dispatch and opening. Keep endpoint credentials and payload contents out of logs.
- **FR-017** — The demo MUST include fictional center events and use the isolated demo mailbox for all Web Push delivery. Production registration and external sends MUST be absent from the demo path. Demo recipients and events MUST be isolated between visits and schools.
- **FR-018** — Use shared localised copy on all clients, Arabic first and RTL by default. Honour school digit and date preferences, support scaled text, and expose unread, required and device-permission states to assistive technology. The reviewed Home entry must fit a long school name on narrow screens without crowding the identity, the switcher or hero actions.
- **FR-019** — Implementation MUST respect the constitution's performance, tenant isolation, privacy, audit and data-handling constraints. Validate real delivery on fictional staging accounts before claiming web coverage. Record any rollout dependencies without authorising additional retention or use of real student data.
- **FR-020** — Show the proactive setup offer once per school membership in each browser or installed web app. Switching accounts MUST use the newly active membership's eligibility. Skip already-enabled contexts and browsers with no supported activation or installation path. Treat «لاحقًا», dismissal or deciding at the operating-system prompt as having seen the offer. Preferences MUST remain available for retry. A browser tab's choice MUST NOT suppress the distinct first offer inside the iOS or iPadOS Home Screen app.

### Key Entities

- **Notification center entry** — An event and its eligible school membership, event time, category, display state and reference to the authorised source. Reads add per-membership alert state. Current access and follow-up state come from the source.
- **Browser registration** — The school origin and opted-in browser installation associated with an authenticated membership, its delivery destination and lifecycle state. Destination credentials are used for delivery.
- **Preference** — The existing per-school-membership category and email controls. Device permission is independent of these preferences.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** — At least four of five school users acting as the direction can open the center, find an unread alert and reach its source within 30 seconds on a phone. An Arabic-speaking school user approves the labels and push copy.
- **SC-002** — Across the test inventory, each relevant center event appears once per eligible membership. Opening or marking read preserves every source action and newest-after-action unread state. The follow-up filter responds to every tested source resolution, reassignment and reopened state.
- **SC-003** — Isolation tests across two schools and across director, administrator, guardian, unrelated child, separate payer, expired cover and revoked-role cases show zero unauthorised rows, counts, preference changes, destinations or dispatch attempts. Suggestion badge and preview exclusions pass.
- **SC-004** — A supported physical Android browser and an iPhone Home Screen installation each receive an eligible test push with the site closed and open the correct source after sign-in. Test permission blocked, browser opt-out, sign-out, stale link and school switching. Test first-visit offers after sign-in and on a resumed session, no system prompt before an enable action, suppression after «لاحقًا», and the distinct iOS browser and installed-app offers.
- **SC-005** — In the same membership, category choices apply across web and native devices and a device opt-out affects only the matching registration. Mandatory categories and 005 email fallback rules pass the cross-client checks.
- **SC-006** — Demo validation shows the test alerts and mailbox records in the correct fictional visit, with zero external sends. Web and both native navigation paths pass Arabic RTL layout and focus-order checks, including a 320 CSS pixel mobile web viewport with a long school name.

## Assumptions

- The direction is the first audience for the center. Web Push extends the existing delivery inventory to all eligible roles. No new source triggers or recipient grants are created by this feature.
- The 30-day window is a display default chosen for the pilot. Source history remains available in the relevant feature. Historical center backfill and a retention-policy change are outside this release.
- The deployed web experience does not currently expose notification settings to the founder. The source tree already contains 005's browser preferences and delivery implementation. The plan will verify deployment and reuse what is available.
- The browser prerequisites for iOS and iPadOS are Add to Home Screen support and push permission in the installed app, available from version 16.4. [WebKit](https://webkit.org/blog/13878/)
