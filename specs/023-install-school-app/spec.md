# Feature Specification: Install a school on Windows and Mac

**Feature Branch**: `codex/022-install-school-app`

**Created**: 2026-12-12

**Status**: Draft for review

**Input**: Let people who struggle to remember web addresses reopen their own school from a
familiar icon on Windows or Mac. Keep the existing web experience and one installation per school.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open my school tomorrow (Priority: P1)

A secretary follows her invitation. With help if needed, she installs the school once.
The next morning she recognises its name and icon and starts work without finding the email.

**Why this priority**: Remembering the address should never be part of the morning routine.

**Independent Test**: Install from the school's home on each platform. Close every window,
reopen from the icon with a live session, then sign out and repeat.

**Acceptance Scenarios**

1. **Given** a member on the school home, **when** they choose installation, **then** the
   offer identifies the school and lets them confirm or decline without interrupting work.
2. **Given** a completed installation, **when** the member opens it afresh, **then** the
   school opens in its own window without a normal address bar or tabs, at their role home
   or the school's role choice if needed. No school selection or typing an address is required.
3. **Given** no valid session in that window, **when** the icon opens, **then** the same
   school's sign-in appears. After verification only active roles there are available.
4. **Given** a member in the window, **when** they open a record, return to its list, open
   home, change role if allowed and sign out, **then** each step works using visible controls.
5. **Given** a school invitation, **when** a recipient opens it, **then** activation is
   the only action. One sentence explains how to open the school from a computer icon
   after activation. After signing in and choosing a role if needed, the first desktop
   home offers setup without automatically asking for browser permission.

### User Story 2 - Install with one click or try later (Priority: P1)

A director clicks Install and confirms in the browser. A colleague who dismissed the offer finds
it again without asking for another invitation.

**Why this priority**: Members who struggle with web addresses also struggle with browser menus.

**Independent Test**: In Chrome, cancel the browser's confirmation, then retry from account
settings after a reload. Open the same page in Safari and in an unsupported browser.

**Acceptance Scenarios**

1. **Given** a browser that can install, **when** the member clicks Install, **then** the browser's
   confirmation opens with no other step.
2. **Given** a dismissal, **when** the member returns home in the same visit, **then** the
   suggestion stays dismissed.
3. **Given** Safari on a Mac, **when** the member opens account settings, **then** one sentence
   names the Add to Dock menu item.
4. **Given** an installed school or a browser that cannot install, **when** the member visits any
   page, **then** no install offer or link appears.
5. **Given** a desktop sidebar and a browser that can install, **when** the member chooses Install
   above their user card, **then** the browser's confirmation opens (Safari opens account settings).

### User Story 3 - Keep two schools apart (Priority: P2)

A teacher at Sidr who is a guardian at Nour wants to recognise each school before opening it.

**Why this priority**: Two installations are less common. Isolation is mandatory from the first release.

**Independent Test**: Install two differently branded fictional schools under one computer
profile. Alternate launches, sign out of one, then end the person's membership there.

**Acceptance Scenarios**

1. **Given** both icons, **when** either opens, **then** the intended school appears with
   its own branding and sign-in state. Neither installation replaces the other.
2. **Given** two live sessions, **when** the member signs out locally at Sidr, **then**
   Nour still opens normally. With access ended at Sidr the icon grants no further access.
3. **Given** a link leaving the school, **when** followed, **then** the destination is
   distinguishable from the original school and another school requires its own access check.

### User Story 4 - Find the native phone app (Priority: P2)

A member who activated on the web wants to find the native Manbitna app for their
phone. They can continue using the web and return to Account later.

**Independent test**: Enable each fictional listing separately and then together.
Check the first phone home, dismissal, repeat visits and Account on both platforms.

1. **Given** a released app for this phone, **when** a member first reaches a school
   home, **then** they see the matching store and a way to continue on the web.
2. **Given** no listing for the device, **when** the member visits the first home or
   Account, **then** the matching store appears as coming soon without a clickable URL.
3. **Given** a dismissed offer, **when** the member opens Account, **then** the
   matching store remains accessible without another invitation.
4. **Given** a published listing, **when** a member receives an inbox notification email,
   **then** one plain sentence by the existing link names the published app or apps.
5. **Given** no published listing, **when** that email is sent, **then** it is unchanged.

### Edge Cases

- A missing or unsuitable logo uses the school-coloured Manbitna mark. Long and mixed-script
  names stay readable in our guidance even when the computer shortens an icon label.
- A school rename or logo change leaves the launch destination intact. The computer may
  retain an older label or icon until it accepts an update or the user reinstalls.
- A first launch may require sign-in even after setup. Closing a window on a shared desk
  does not guarantee sign-out. The person must be able to sign out explicitly.
- An unknown or closed school cannot open another workspace. Suspended schools retain
  their existing restrictions. A failed connection grants no additional offline access.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001** The first eligible school home MUST offer optional desktop installation to signed-in school
  members of every role when the computer can install. Account settings MUST allow a later retry
  under the same condition. The main site, demo, operator area and mobile journeys MUST receive
  no desktop promotion.
- **FR-002** Installation MUST propose the current school's Arabic name, logo when suitable
  or school-coloured fallback, and palette where supported. No account, role, pupil,
  invitation or private data may appear in the installation identity or saved destination.
- **FR-003** A fresh launch MUST open that school's usual entry in a dedicated window
  without ordinary browser tabs or address bar on supported systems. It MUST never replay
  a setup link, form or last private page. The school and current role remain visible in use.
- **FR-004** Installation MUST be one action on the member's click: the browser's own confirmation
  (Edge and Chrome on Windows and Mac). Safari on macOS has no such action, so it gets one sentence
  naming the Add to Dock menu item. When neither applies, including when already installed, no
  offer, link or instruction MUST be shown. No browser chooser or step list.
- **FR-005** A member MUST be able to decline, cancel or continue on the web. Dismissal suppresses
  repeat suggestions for that school in the current tab's visit. Installed windows MUST hide the
  offer. Absence of a prompt alone cannot imply success.
- **FR-006** All new text MUST follow language preferences, Arabic RTL by default, and support
  keyboard navigation and visible focus.
- **FR-007** Existing web tasks MUST work in the installed window, including visible
  return and home navigation, role choice, sign-out, printing and downloads where offered.
  External destinations MUST be distinguishable from the school window.
- **FR-008** Two schools MUST install independently. Each launch and protected action
  MUST honour that school's ordinary sign-in, expiry, revocation, relationships and grants.
  Local sign-out MUST leave other schools unaffected. No silent school switch is allowed.
- **FR-009** Only the addressed school's public branding may be offered. Changes to branding
  MUST leave the destination stable. Unknown or closed addresses MUST yield no school
  installation identity or workspace. Existing suspension rules continue to apply.

- **FR-010** School-host invitation emails MUST include a short desktop setup note
  in the school's language in HTML and plain text. Preserve the existing activation
  link. Omit the note in code emails, demo and generic-host invitations.
- **FR-011** Show the prominent offer on the first visible desktop home per school
  and browser profile, even for an existing member. With storage available, subsequent
  visits and role changes MUST avoid repeating it. Clearing site data resets this
  preference. A shared computer profile shares this preference only within the school.
  Keep an independent setup link above the user card wherever the desktop sidebar
  is available, including after dismissal. Keep account setup available without a sidebar.

- **FR-012** Show the native Android or iPhone app matching the phone. Gate each
  link independently. Show an unavailable store as coming soon with an inactive
  control. Publication permits a fresh introduction. Use a dismissible first home suggestion
  and a permanent Account action. Avoid desktop controls, automatic redirects and
  claims that installing signs the member in. Retain the existing sign-in flow.
- **FR-013** Store destinations MUST be official, fixed and common to all schools.
  Never pass a referrer, school, account, invitation or session to the store. A
  school invitation may name available stores as plain text alongside the desktop
  hint, preserving one activation action. Never claim an unpublished app is available.
- **FR-014** Use the familiar official Google Play and App Store download badges in
  Arabic, French and English for the corresponding phone. Keep preview status visible
  outside the artwork, and keep the preview inactive until publication. Give each
  control an accessible name and avoid third-party requests for the artwork.
- **FR-015** *(Added 2026-12-25.)* Inbox notification emails MUST carry one short sentence
  naming the published app or apps, in the email's language, in HTML below the link and in plain text just before it,
  so the link stays last. These
  emails mostly reach people with no active push destination, and existing members get no
  second invitation. The sentence has no link, badge or second action, and is the same for
  every recipient: it MUST NOT depend on their device or on whether they have the app. Omit
  it when no listing is published, in demo builds and in sign-in code emails.

### Key Entities

- **School identity** combines the stable school address and its public name and artwork.
- **Installed school** is a local way to reopen one school. Anyone using that computer
  profile can see the icon. It carries no membership rights.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** At least four of five Arabic-speaking pilot users reopen the right school
  unassisted within 30 seconds the next day, without an address, search or invitation.
  Stop timing at the school's sign-in, role choice or home.
- **SC-002** On all five supported browser and platform pairs a tester can install from
  home in under two minutes using the guidance, close and reopen, and reach the right school.
- **SC-003** Across ten alternating launches per platform with two schools there are zero
  wrong destinations or disclosures, including after local sign-out and revoked membership.
- **SC-004** On each platform testers complete the navigation, print, file-saving and sign-out
  checks without typing an address. Cancellation and unavailable installation never block work.

- **SC-005** For each supported language, one school invitation has one activation
  action, one desktop home introduction and a working sidebar retry after dismissal.
  A visit to a second school still offers its own introduction.

- **SC-006** In all four release combinations, both phone platforms show exactly
  the applicable store, active only after publication. Requests carry no school data. Dismissal leaves
  Account available.

## Assumptions

- Features [001](../001-school-workspace-access/spec.md), [009](../009-design-system/spec.md),
  [012](../012-school-styles-redesign/spec.md) and [014](../014-school-subdomains/spec.md)
  supply the existing access rules, identity, homes and school addresses.
- Target current desktop releases on supported operating systems with installation enabled.
  The computer controls confirmation, icon placement, window decorations and updates.
  Other browsers keep normal web access. Setup can be assisted once.
- No separate desktop download, store listing, new offline functions, automatic start,
  new sign-in method, device tracking or change to native phone apps.
