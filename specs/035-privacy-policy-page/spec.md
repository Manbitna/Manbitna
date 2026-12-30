# Feature Specification: Public privacy policy page

**Feature Branch**: `035-privacy-policy-page`

**Created**: 2026-12-19

**Status**: Draft · Scope for Google Play (founder, 2026-12-19): US1, the phone links of US2 (FR-009) and FR-010 now; FR-008 web links and US3 versions (FR-011, FR-012) deferred.

**Input**: User description: "A public privacy policy page at manbitna.com/privacy, in Arabic, French and English, readable without signing in, given to Google Play and linked from sign-in and account on the web, Android and iPhone. It says truthfully what the product collects and why, who sees it, the kinds of service providers used (by category, some outside the user's country), retention, rights, children, security and changes. Operator: the founder, contact privacy@manbitna.com."

**Depends on**: [001](../001-school-workspace-access/spec.md) (public pages, sign-in, languages), [008](../008-school-onboarding-exit/spec.md) (90-day export window then deletion when a school leaves), [014](../014-school-subdomains/spec.md) (school subdomains), [017](../017-ios-app/spec.md) and the Android app (sign-in and account screens), [032](../032-observability/spec.md) FR-018 (the notice must describe crash reports), [034](../034-play-store-release/spec.md) (Google Play needs the URL).

## Clarifications

### Session 2026-12-19

- Q: Who publishes the policy and who answers privacy requests? → A: The founder as an individual operator; contact privacy@manbitna.com.
- Q: How are service providers described? → A: By category only (hosting and database, email delivery, push notifications, crash reporting), saying some operate outside the user's country. No company names, no regions. The policy does not mention legal authorisation steps, legal review or the pilot status (founder decision).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Anyone can read the policy in their language (Priority: P1)

A parent invited by their child's school, a Google Play reviewer or a curious visitor opens manbitna.com/privacy. Without signing in, they read the policy in Arabic, or switch to French or English, and understand what Manbitna collects, why, who sees it and whom to ask.

**Why this priority**: Google Play rejects the app without a working public policy URL, and families are entitled to this information before they use the app.

**Independent Test**: open the page in a private browser window with no account, read it in all three languages, and check that each section listed in FR-005 is there.

**Acceptance Scenarios**:

1. **Given** no session, **When** a visitor opens `/privacy` on manbitna.com, **Then** the policy shows in Arabic, right to left, with no sign-in prompt.
2. **Given** the policy page, **When** the visitor picks Français or English, **Then** the same policy shows in that language, left to right, and the choice is kept in the address so the link can be shared.
3. **Given** a browser that prefers French and no language in the address, **When** the visitor opens `/privacy`, **Then** the French version shows.
4. **Given** any school subdomain or the demo, **When** a visitor opens `/privacy`, **Then** the same Manbitna policy shows, not a school-specific one.
5. **Given** the page, **When** the visitor reads its top, **Then** it shows the version number and the date it took effect.

---

### User Story 2 - The policy is one tap away wherever someone signs in (Priority: P2)

A guardian signing in for the first time on the phone sees a "Privacy policy" link under the sign-in form. Later, from their account screen, they can open it again.

**Why this priority**: Google Play and the App Store expect the policy to be reachable inside the app, and people read it at the moment they hand over their email.

**Independent Test**: on the web, Android and iPhone, find the link on the sign-in screen and on the account screen, and check it opens the policy in the current app language.

**Acceptance Scenarios**:

1. **Given** the web sign-in page or the account page, **When** the user looks at the page footer, **Then** a "Privacy policy" link opens `/privacy` in the page's language.
2. **Given** the Android or iPhone sign-in screen or account screen, **When** the user taps "Privacy policy", **Then** the policy opens in the phone's browser in the app's language, and going back returns to the same screen.
3. **Given** the Play Store listing text of 034, **When** a reader reaches its end, **Then** it gives the policy address.

---

### User Story 3 - Earlier versions stay readable (Priority: P3)

The founder changes the policy. A parent who agreed to the earlier version can still read what it said, and sees from the new version what changed and when.

**Why this priority**: a policy that silently changes loses trust and makes past consent unclear. It matters only once there is a second version.

**Independent Test**: publish a second version in a test, open `/privacy` and check it shows the new version with its date and a short list of changes, and that the earlier version is still reachable from a list of earlier versions.

**Acceptance Scenarios**:

1. **Given** two versions, **When** a visitor opens `/privacy`, **Then** the newest version that has taken effect shows, with a link to earlier versions.
2. **Given** the list of earlier versions, **When** a visitor opens one, **Then** it shows that version's full text and date, clearly marked as no longer in effect.
3. **Given** a version whose date is in the future, **When** a visitor opens `/privacy` before that date, **Then** the current version shows, with a notice of the upcoming version and its date.

### Edge Cases

- An unknown language in the address: show Arabic, the default, and keep the page usable.
- A requested earlier version that does not exist: a clear "not found" page in the visitor's language with a link back to the current policy.
- A translation missing for one sentence in French or English: the build fails rather than showing a mixed-language policy.
- The page is opened with JavaScript off or on a slow connection: it is fully readable, since it is a plain page.
- Printing or saving as PDF: the page prints cleanly without navigation chrome.

## Requirements *(mandatory)*

### Functional Requirements

**Page and access**

- **FR-001**: The policy MUST be readable at `/privacy` on manbitna.com, on every school subdomain and in the demo, without signing in, and MUST show the same Manbitna policy everywhere.
- **FR-002**: The policy MUST be available in Arabic (default, right to left), French and English, with a visible language switch. The language comes from the address first, then the browser's preferred language, then Arabic. A language choice MUST be kept in the address so links can be shared.
- **FR-003**: Every sentence of the policy MUST come from the project's translation catalog, like all user-facing text. The three languages MUST have the same sections and the same facts.
- **FR-004**: The page MUST show the operator (the founder of Manbitna), the contact address privacy@manbitna.com, the version number and the date it took effect.

**Content** (each a section of the page)

- **FR-005**: The policy MUST contain these sections, in this order:
  1. **Who we are and the roles**: Manbitna provides the service to schools. Each school is responsible for the data of its pupils, families and staff and decides what is entered; Manbitna processes that data on the school's behalf and for no other purpose.
  2. **What we collect**, per kind of person (staff, guardians, pupils): From version 6: the days and the reason category of an absence a family reports (059), who sees the reason, and its 90 days.
     - identity and contact details: names, email addresses, phone numbers, the role in the school;
     - pupil records: enrolment, groups, guardians and their relationship, profile photos where the school adds them;
     - school life: timetables, attendance marks and corrections, student card scans, student progress and Qur'an learning records, absences and cover;
     - communication: notices and acknowledgements, conversations, suggestions;
     - money: tuition charges, payments and reversals, teacher pay;
     - school equipment records (inventory);
     - device and sign-in data: sign-in codes sent by email, a session cookie, the name of the signed-in device, push notification tokens;
     - crash and error reports from the apps, which contain no personal details; from version 3, reports from the apps and the website, which name the signed-in person by email address (032 FR-042);
     - emails sent to people (sign-in codes, invitations, notices when chosen);
     - from version 2, technical logs of requests (address requested, IP address, browser or app), and what was sent and shown back when a request is refused as invalid, including details about pupils and guardians; sign-in codes and session cookies are never kept (032 FR-040).
  3. **Why we use it**: to run the school's service (registers, notices, fees, timetables), to sign people in securely, to send the messages people or their school ask for, to keep the service working and fix faults. Nothing else.
  4. **Who sees it**: access follows each person's role and permissions in their school; one school never sees another school's data; families never see other families' contact details; Manbitna staff access data only to provide support the school asked for, and that access is recorded. From version 2: Manbitna's founder also reads the technical logs to find and fix faults, without a request from the school.
  5. **What we never do**: no selling of data, no advertising, no advertising or analytics trackers in the apps or on the site, no use of data to profile anyone.
  6. **Service providers**: data is stored and processed with the help of providers of hosting and database, email delivery, push notifications and crash reporting, each used only to run the service. Some of these providers operate outside the user's country. No provider names and no regions are given (Clarifications). From version 2: log monitoring too.
  7. **How long we keep it**: as long as the school uses Manbitna and as agreed with it; corrections never erase history, they are added as new records; when a school leaves, it has 90 days to export its data, after which its data is deleted (008). From version 2: technical logs are kept for a short time, then deleted automatically.
  8. **Your rights**: to see, correct and ask for deletion of data about you or your child, first through your school, or by writing to privacy@manbitna.com, which answers or passes the request to the school; how to ask for an account to be deleted (a link to the account deletion path once it exists; until then, by writing to privacy@manbitna.com).
  9. **Children**: data about pupils, who are often minors, is entered by their school; children do not create accounts themselves; a pupil's guardians see only their own children.
  10. **Security**: data travels encrypted; sign-in uses one-time codes sent by email, not passwords; each school's data is kept apart and access is checked on every request; sensitive actions are recorded.
  11. **Cookies**: one cookie that keeps a person signed in; no other cookies, so there is no cookie banner. From version 6: also cookies that remember a display choice on the device (the columns of a list, the last child opened); none is used for tracking.
  12. **Changes**: changes are published here with a new version and date; important changes are announced to schools before they take effect; earlier versions stay readable.
  13. **Contact**: privacy@manbitna.com.
- **FR-006**: The policy MUST describe only what the product does at the time the version takes effect. A feature that adds a new kind of personal data or a new kind of provider MUST update the policy in the same change (a new version).
- **FR-007**: The policy MUST NOT name providers or regions, and MUST NOT mention legal authorisation steps, legal review or the pilot status (Clarifications).

**Links**

- **FR-008**: The web sign-in page, the sign-in code page, the invitation page and the account page MUST link to the policy in the page's language.
- **FR-009**: The Android and iPhone sign-in and account screens MUST link to the policy in the app's language; the link opens the page in the phone's browser, like the apps' other web links.
- **FR-010**: The full description of the Play Store listing in all three languages (034) MUST end with the policy address.

**Versions**

- **FR-011**: Each version MUST have a number and an effective date. `/privacy` MUST show the newest version in effect; earlier versions MUST stay readable from a list on the page, marked as no longer in effect.
- **FR-012**: A version with a future effective date MUST NOT replace the current one before that date; the current page MUST announce it with its date.
- **FR-013**: A version, once in effect, MUST NOT be edited; a correction is a new version (constitution IV).

### Key Entities

- **Policy version**: number, effective date, a short summary of changes, the full text in three languages.
- **Policy section**: heading and text of one of the thirteen sections of FR-005, per language.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A visitor with no account reads the full policy in each of the three languages; Google Play accepts the address as the app's privacy policy.
- **SC-002**: From the sign-in screen on web, Android and iPhone, the policy is reached in one tap or click.
- **SC-003**: All thirteen sections of FR-005 are present in all three languages, checked by a test.
- **SC-004**: An Arabic-speaking reviewer and the founder approve the Arabic text as clear and faithful; a reader takes under 10 minutes to read the whole policy.
- **SC-005**: The page is fully readable at 320 pixels wide without horizontal scrolling and meets the product's accessibility rules (headings, contrast, keyboard).
- **SC-006**: Every statement in the policy matches the product: the founder signs off a checklist mapping each kind of data in section 2 to the feature that collects it.

## Assumptions

- The privacy@manbitna.com address receives mail (forwarded to the founder). Setting up that forward is part of this feature's plan, as infrastructure in code.
- The account deletion path is a later spec. Until it exists, section 8 and the store listing point to privacy@manbitna.com for deletion requests.
- Terms of service, a cookie banner and per-school privacy notices are out of scope. Schools remain free to give families their own notice.
- The text is plain-language, not legal boilerplate. It does not cite laws.
- Version 1 takes effect on the day the page is published.
- Version 2 takes effect on 2026-12-24, with the refused-request log and the log export of 032 (FR-040, FR-041). Version 1 stays readable at `/privacy?version=1`. FR-012's notice of a future version is not built until a version is dated ahead.
- Version 3 takes effect on 2026-12-25, with the signed-in person on error reports (032 FR-042). Versions 1 and 2 stay readable and are linked from the page.
