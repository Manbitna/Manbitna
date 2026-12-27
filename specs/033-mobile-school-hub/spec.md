# Feature Specification: Mobile school hub navigation

> **Amended by [054](../054-direct-messages/spec.md)** (FR-015, FR-016): الرسائل also holds direct conversations, their unread posts count in the tab number, and the page stays when chat is switched off.

**Feature Branch**: `claude/peaceful-bose-1597bf`

**Created**: 2026-12-17

**Status**: Draft

**Amended**: 2026-12-22. The web app on a phone takes the same navigation, School page, Messages destination and home order as the two apps (User Story 7, FR-021 to FR-028). Desktop is unchanged.

**Amended**: 2026-12-20. The director's and administrator's Home shows the office home's shared "needs attention" card list ([027](../027-office-redesign/spec.md) FR-028 to FR-033), used by 038, 039 and 040 (FR-020).

**Input**: User description: "Mobile navigation shell revamp (Android and iPhone), role-aware. Replace the bottom bar's fifth More slot with a School (المدرسة) hub tab: search, favourites and grouped sections that expand in place, filtered by role and grants. Home surfaces what needs action. Announcements, group chat and suggestions merge into one Messages destination. Design reference: option A of the mobile-v3 comparison (16 December 2026)."

**Supersedes**: the full searchable *More* directory of [028](../028-mobile-redesign/spec.md) FR-002 and screen M01, and the separate entry points to the inbox (028 M06), conversations ([031](../031-school-conversations/spec.md)) and the suggestion box ([030](../030-suggestion-box/spec.md)) on phones. Their content, rules and access stay as specified there; only where they are reached changes. Everything else in 028 stands.

## Clarifications

### Session 2026-12-22

- Q: How closely should the web app on a phone match the Android and iPhone apps? → A: Same structure, not the same pixels: the bottom bar, the School page, one Messages destination and the home block order. Desktop stays as it is. (Founder decision.)

### Session 2026-12-20

- Q: How do presence requests (038), extra sessions (039) and behaviour notes (040) show up on the phone Home? → A: In the same shared "needs attention" card list as the web office home, not as each feature's own card. (Founder decision in the Plannotator Inbox, thread "Specs 038–040 · cross-check"; FR-020.)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find any school service from the School tab (Priority: P1)

A director has about twenty-five destinations across the app. Today they scroll a flat list under المزيد. With the new tab they open المدرسة, see up to six labelled sections, expand the one they want and tap a page.

**Why this priority**: the director has the most destinations and the reason for the revamp. Without it nothing else in this feature has a home.

**Independent Test**: sign in as a demo director on Android and iPhone, open المدرسة, reach fees, absences, groups and the calendar in at most three taps from Home, with no other change shipped.

**Acceptance Scenarios**:

1. **Given** a director on any main screen, **When** they look at the bottom bar, **Then** the fixed order from right to left is الرئيسية، الجدول، المسح، الرسائل، المدرسة, each with a label, the selected one marked apart from the emphasised scanner.
2. **Given** the School tab, **When** it opens, **Then** it shows global search, the favourites row, and the sections community, planning, attendance, learning, finance and administration (those the role may use), each collapsed with a short subtitle.
3. **Given** a collapsed section, **When** the director taps it, **Then** it expands in place to its pages without leaving the tab, and tapping again collapses it. The scroll position and expanded sections are kept when returning from a page.
4. **Given** an expanded section, **When** the director taps a page, **Then** that page opens as a pushed page with رجوع, and Back returns to the School tab with the section still expanded.

---

### User Story 2 - Different roles see only what they may use (Priority: P1)

A teacher, administrator, finance officer, guardian or student opens the same app and sees only the sections and pages their role and grants allow.

**Why this priority**: showing a page the person cannot open is a failure of the access rules (constitution), so this ships with Story 1.

**Independent Test**: sign in as each demo role and compare the School tab to the role's grants. No page appears that the role cannot open, and no authorised page is missing.

**Acceptance Scenarios**:

1. **Given** a user whose grants cover no page in a section, **When** the School tab opens, **Then** that section is not shown at all.
2. **Given** the selected role uses the Simple layout (guardian, student), **When** the app shows its bottom bar, **Then** there is no المدرسة tab and the bar keeps its 028 destinations (الرئيسية، الحضور، الأسبوع، الرسائل); its pages (children, attendance, fees) are reachable from Home.
3. **Given** a grant is removed while the app is open, **When** the School tab is next shown, **Then** the affected page and any now-empty section disappear, and a stale link to the page explains that access ended.
4. **Given** a user without the scanning grant, **When** the bottom bar is shown, **Then** the scanner is hidden as in 028.

---

### User Story 3 - Search the school from one field (Priority: P2)

A director types a student name, a group or a service name into the search field at the top of the School tab and reaches it directly.

**Why this priority**: faster than expanding sections once the user knows what they want, but the sections already give access.

**Independent Test**: type part of a pupil name, a group name and a service name in Arabic; each returns its own labelled result and opens the right page.

**Acceptance Scenarios**:

1. **Given** the search field, **When** the user types, **Then** results update as they type and are grouped as services, announcements and rooms, each showing only what the user may open (025), and a people row opens the school's existing student, group and staff search for the typed text.
2. **Given** typed text with no match, **When** results are empty, **Then** a message and a clear-search action are shown.
3. **Given** a school with many pupils, **When** the user searches, **Then** student results come only from the active school (constitution: one school, one tenant).
4. **Given** Arabic text with or without diacritics or alef variants, **When** it is typed, **Then** it matches the same names.

---

### User Story 4 - One Messages destination for announcements, chat and suggestions (Priority: P1)

A director, teacher or guardian opens الرسائل and finds everything the school says to them and everything they say back in one place: official announcements, group chats and, where allowed, the suggestion box. They no longer wonder which entry point holds a reply.

**Why this priority**: it removes the scattered entry points that the revamp set out to fix, and the bottom bar slot already exists for every role.

**Independent Test**: as a director, a teacher and a guardian in the demo school, open الرسائل, see only the segments each may use, read an announcement, open its discussion, open a group chat and send a suggestion (teacher), with no other entry point needed.

**Acceptance Scenarios**:

1. **Given** the الرسائل destination, **When** it opens, **Then** it shows segments الإعلانات، المحادثات، الاقتراحات, and only those the user may use. A segment the school has not enabled or the role may not open is not shown.
2. **Given** the الإعلانات segment, **When** it opens, **Then** the 028 M06 folders (الوارد، المرسل، المسودات، الأرشيف) and إعلان جديد (for permitted staff) behave as before, and a notice with discussion enabled opens to its discussion/private-reply switcher (031) without a separate entry.
3. **Given** the المحادثات segment, **When** it opens, **Then** the user sees the rooms they belong to with unread markers (031 FR-005), and permitted organisers see a create-room action (031 FR-004).
4. **Given** the الاقتراحات segment for a teacher, **When** opened, **Then** the 030 sending-identity explanation and one-field form appear; for a director, the 030 queue appears; for roles without access, the segment is absent.
5. **Given** unread announcements and unread chat posts, **When** the bottom bar is shown, **Then** the الرسائل tab carries one count that adds only announcements and chat items the user may read. It never includes suggestions, private thread contents for other people or items from another school, and it clears as items are read.
6. **Given** a search from the School tab or Home, **When** results are listed, **Then** announcements and rooms the user may read appear as a services-and-content group, and suggestions never appear (030 FR-007).

---

### User Story 5 - Favourites for the daily jobs (Priority: P2)

Each role sees a row of up to four shortcuts for its daily jobs, such as students, registers and fees for a director.

**Why this priority**: removes a tap for the most common destinations, but the feature works without it.

**Independent Test**: open the School tab per role and check the row matches that role's list, never shows a page the role cannot open, and has no edit control.

**Acceptance Scenarios**:

1. **Given** a director, **When** the School tab opens, **Then** the favourites row shows the director's fixed shortcuts in order.
2. **Given** a favourite the user may not open, **When** the row is built, **Then** that shortcut is left out and the row never shows an empty slot.
3. **Given** v1, **When** the user looks for editing, **Then** there is none; favourites change only through a later feature.

---

### User Story 6 - Home shows what needs action (Priority: P2)

A director opens the app and Home shows first what needs action: incomplete registers and the current session, before any summary.

**Why this priority**: it is the director's reason to open the app each day, but it exists in part in 028 and needs only reordering and tightening.

**Independent Test**: with two overdue registers and one live session in the demo school, Home shows an alert with the count and a current-session card; clearing the registers removes the alert.

**Acceptance Scenarios**:

1. **Given** registers are incomplete for ended sessions, **When** Home opens, **Then** an alert card at the top shows the count and the end time of the latest affected session, and one tap opens the outstanding registers list.
2. **Given** a session is running now, **When** Home opens, **Then** a card shows its name, teacher, room, time range and a status tag, and tapping opens its register.
3. **Given** no register is outstanding and no session is live, **When** Home opens, **Then** neither card is shown and Home shows a calm message instead of blank space.
4. **Given** a teacher or guardian, **When** Home opens, **Then** their own 028 home is kept; only the director and office roles get the alert and now cards in this feature.
5. *(Amended 2026-12-20)* **Given** an escalated urgent presence request and a teacher-added extra session the director has not seen, **When** the director opens Home, **Then** the «يحتاج انتباهك» block comes first with the request card on top, then the extra-session card, each with one action, and both match the web office home.

### User Story 7 - The same school on a phone browser and in the apps (Priority: P1)

A director, teacher or guardian who uses the apps opens the school in a phone browser and finds the same bar, the same School page, the same Messages destination and the same home order. Today the browser shows a different bar for every role, a flat "المزيد" list of up to 17 links and three separate messaging pages (checked on 2026-12-22 in the demo school).

**Why this priority**: people move between the two, and help given for one must hold for the other.

**Independent Test**: sign in as each demo role in a browser 390 points wide and in the app, and compare the bar, the School page, the Messages segments and the order of the home blocks. Then widen the browser past 600 points and see the side navigation as before.

**Acceptance Scenarios**:

1. **Given** any role on a window narrower than 600 points, **When** the page loads, **Then** the bottom bar has the same destinations, order and labels as that role's bar in the apps (FR-001, FR-019).
2. **Given** a director on a phone browser, **When** they tap المدرسة, **Then** they see the two search entries, the favourites and the same sections as the app, and there is no "المزيد" tab or sheet.
3. **Given** the الرسائل tab, **When** it is opened, **Then** الإعلانات، التواصل and صندوق الاقتراحات are segments of one destination, only those allowed are shown, and the old page addresses still open.
4. **Given** a director on a phone browser, **When** Home opens, **Then** the attention block comes first, then the classes running now, then the day summary, as in the apps.
5. **Given** a window of 600 points or more, **When** any page loads, **Then** the side navigation and the home layout are those of today.
6. **Given** JavaScript is off, **When** the School page is used, **Then** every section still opens and every link works.

---

### Edge Cases

- A person holds two roles (director and teacher, or teacher and guardian): the layout follows the selected role, and the bar changes on switch without losing the other role's state.
- A new role is added without a table entry: it uses the Simple layout until one is added.
- A grant is added or removed: pages appear or disappear, the bar does not change.
- Very large text size or the longest section name: the bar labels and section rows wrap or truncate without hiding the destination or its selected state.
- No network: sections, favourites and pages that need no network still render from the last known grants; a page that needs the network shows its normal offline message.
- A user belongs to several schools: the School tab shows the active school's name and the account switcher stays reachable (028 FR-002).
- Right-to-left: the bar order, chevrons, back arrows and the expand indicator all mirror correctly; numerals and times follow 028.
- The user is inside a register: the bottom bar is replaced by the register controls as in 028.
- A school has not opted in to group chat or discussion (031 FR-011): the المحادثات segment and the discussion switcher are absent, announcements and private replies are unchanged.
- A school disables chat while a user has a room open: new posts stop, history the user may read stays, and the segment disappears on the next access check.
- A muted room (031 FR-005): it adds nothing to the Messages count, but formal notices still do.
- The user has only one segment (a guardian with no chat or suggestions): الرسائل opens straight to it with no segment bar.
- Every destination of 028's More directory (release queue, publishing tasks, cover, settings) is placed in a section here or has a documented exception: none may become unreachable.
- A role gains a new grant after a release: the new page appears under its section with no app update beyond the release that added the page.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The selected role MUST determine one of two fixed layouts (FR-019). In the Hub layout (a finance officer has no working destination: Home, الرسائل، المدرسة) the bottom bar MUST offer, from right to left, الرئيسية، the role's working destination (الجدول for the office, السجلات for a teacher, as in 028), المسح when the school lets the person scan, الرسائل، المدرسة, each destination with a visible label and an accessible name, the selected one marked apart from the emphasised scanner. A page pushed above a tab (a chat opened from الرسائل, a record opened from المدرسة) keeps that tab marked as selected; a page pushed from Home keeps الرئيسية marked. The selected destination is a tinted pill behind its icon with a stronger label; the scanner is a disc in the school colour inside the bar's height, so it never covers the page above, and every destination keeps a tap target of at least 48 points.
- **FR-002**: The School tab MUST show, in order, the school name and account switch, a global search field, a favourites row, and the school sections.
- **FR-003**: Messaging pages are not a School section: announcements, conversations and suggestions live only in الرسائل (FR-015). The sections MUST be community (students, guardians, groups, staff, directories, inventory), planning (week, timetables, calendar, changes, cover desk, teacher absences), attendance (scan, today, outstanding registers, absent pupils, release queue, attendance settings), learning (progress and programmes, appearing when it reaches the phones), finance (fees and statements) and administration (people and roles, employees, settings, campuses, grants, audit, support), with every page of the current authorised directory placed in exactly one section.
- **FR-004**: A section MUST expand and collapse in place, remember its state while the app is open, and show only pages the user may open.
- **FR-005**: A section with no page the user may open MUST NOT be shown. Grants only remove pages and empty sections inside a layout and MUST NOT add or remove the School tab or any other bottom destination, except the scanner, which stays hidden without its grant (028).
- **FR-006**: Access to every page, favourite and search result MUST come from the user's verified relationship and explicit grants, re-checked when the page opens, never from what the screen was showing earlier.
- **FR-007**: Search MUST cover services, announcements and rooms of the active school only, and MUST hand people (students, groups, staff) to the existing people search with the typed text, update as the user types, match Arabic names with or without diacritics and alef variants, group results by kind, and offer a clear-search action when empty.
- **FR-008**: The favourites row MUST show up to four fixed shortcuts per role, omit any the user cannot open, and offer no editing in this version.
- **FR-009**: Home MUST show, for director and administrator (the roles with the outstanding-registers grant) and before any summary, an alert card for incomplete registers (count, latest end time, one tap to the list) and a card for the current session (name, teacher, room, time, tag, one tap to its register), and show neither when there is nothing to do.
- **FR-010**: Opening a page from the School tab MUST push it with رجوع on the leading edge; Back MUST return to the tab with scroll position, expanded sections and search text preserved.
- **FR-011**: Every label MUST be a localised string, Arabic first, RTL by default, with scalable text, mirrored icons and a logical focus order; no hard-coded user-facing text.
- **FR-012**: Android and iPhone MUST ship the same tab, sections, order, labels, favourites and Home cards in the same change; `cargo run -p tokens -- parity` MUST pass.
- **FR-013**: The demo school MUST include a director, an administrator, a teacher, a finance officer, a guardian and a student whose different layouts demonstrate FR-001–FR-009 and FR-019, with fictional data only.
- **FR-014**: The change MUST add or alter no server data, no school data and no external sender; sections, favourites and ordering are defined with the app and driven by the existing grants.
- **FR-015**: The الرسائل destination MUST group, as segments, الإعلانات (inbox folders, compose and private replies from 005 and 028 M06, with the notice discussion from 031), المحادثات (031 rooms) and الاقتراحات (030), showing only segments the role, the grants and the school's opt-ins allow, and opening directly to a single segment when only one remains.
- **FR-016**: The الرسائل tab count MUST be one number combining unread announcements and unread chat the user may read, MUST exclude suggestions, muted rooms and anything from another school, and MUST be recomputed under the user's current access each time it is shown.
- **FR-017**: Announcements and group chat MUST keep their separate rules unchanged: announcements keep audience, deduplicated recipient count, acknowledgement and no default replies (005, 031 FR-001–003); chat keeps membership, moderation and opt-in (031 FR-004–011). The merge MUST NOT let a chat post appear as an official notice or a reply widen an audience.
- **FR-018**: Search and Home MUST include announcements and rooms the user may read, and MUST NOT include suggestions or counts of them (030 FR-007).
- **FR-019**: A fixed table MUST map each role to a layout, its favourites and its sections. Hub layout (director, administrator, teacher, finance_officer): the FR-001 bar with the School tab. Simple layout (guardian, student): no School tab, the existing 028 bar of Home, Attendance, Week and Messages, and the shortcuts on Home. A user with several roles gets the layout of the role currently selected, and switching role switches layout. A role with no table entry (including operator) MUST fall back to the Simple layout.

- **FR-020** *(amended 2026-12-20)*: For director and administrator, Home MUST show the office home's «يحتاج انتباهك» block (027 FR-028 to FR-033) first, then FR-009's outstanding-registers and current-session cards. Cards, order, visibility and leaving rules are 027's; a card's action opens a bottom sheet or pushes its page with رجوع (FR-010). Android and iPhone ship the block in the same change (FR-012). New workflow attention cards belong in this block. [041 FR-003](../041-notification-center/spec.md) adds the notification center navigation row below the block and the School hub destination under «المجتمع المدرسي».

### Phone web (amended 2026-12-22)

"Phone web" is the web app in a window narrower than 600 points, the width at which it already swaps the side navigation for a bottom bar.

- **FR-021**: On phone web the bottom bar MUST match FR-001 and FR-019 for the selected role: same destinations, order, labels and icons as the apps, the scanner emphasised, the unread count on الرسائل (FR-016). The "المزيد" tab and sheet are removed.
- **FR-022**: Phone web MUST have a School page at the role's own address with the content of FR-002 to FR-008, in the same section order. Sections MUST open and close without JavaScript.
- **FR-023**: Every page the web offers a role MUST stay reachable on a phone: each is a bar destination, a Messages segment, an entry of one School section or, for the Simple layout, a shortcut on Home. Pages only the web has (FR-024) are placed in the section whose subject they share. A test MUST fail when a page has no place or two.
- **FR-024**: The School page MAY list pages the apps do not have yet (duplicate review, import, behaviour notes feed, progress settings and any like them). They appear after the shared entries of their section.
- **FR-025**: On phone web the inbox, conversations and suggestion box MUST show one segment row under the title الرسائل (FR-015), with the rules of FR-016 and FR-017. Their addresses, permissions and page contents do not change.
- **FR-026**: On phone web the home blocks that the apps also have MUST come in the apps' order: school and greeting, attention, late registers where shown, classes running now, day summary, quick actions. Blocks only the web has stay after them. The web's late-registers strip stays hidden as decided in 027 FR-004.
- **FR-027**: Desktop and tablet widths (600 points and more) MUST keep the current navigation and pages.
- **FR-028**: `cargo run -p tokens -- parity` MUST compare the phone web's bar and section entries with the apps' tables and fail on a difference, so the three cannot drift apart unnoticed.

### Key Entities *(include if feature involves data)*

- **School section**: one of the six named groups of pages; has a label, subtitle, order and the pages inside it.
- **Messages segment**: one of الإعلانات، المحادثات، الاقتراحات inside الرسائل; shown by role, grants and school opt-in; carries its own unread state except الاقتراحات.
- **School page**: a destination (such as fees, absences, groups) with a label, a section, and the grant that allows it. The same page is never in two sections.
- **Favourite shortcut**: a page chosen for a role's row; fixed per role in this version.
- **Role layout**: the fixed entry for a role: Hub or Simple, its bottom bar, favourites and sections. Chosen by the selected role, never by grants.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A director reaches any authorised page from Home in at most three taps, and any favourite in two.
- **SC-002**: In the demo school, 100% of pages that a role can open appear in exactly one section, and 0 pages a role cannot open appear anywhere in the School tab, favourites or search.
- **SC-003**: In a moderated test, at least 8 of 10 school staff locate fees, absences and the calendar on their first try, without help, in under 20 seconds each.
- **SC-004**: A search for a pupil, a group and a service each shows its first result within one second on the demo school on a mid-range phone.
- **SC-005**: Android and iPhone show identical bars, sections, labels and favourites for every demo role, checked by the parity command and a side-by-side review.
- **SC-006**: At 200% text size and in RTL, every bar label, section header and favourite remains readable and tappable with a target of at least 44 points.
- **SC-007**: In the demo school, a teacher goes from Home to reading a notice discussion, a group chat and sending a suggestion in under 30 seconds each, using only الرسائل, and the tab count matches the unread items shown in the first two segments.

- **SC-008**: For every demo role, the phone browser and both apps show the same bar labels in the same order and the same School sections, and every page the role could open before on phone web is still reachable in at most three taps.

## Assumptions

- The six sections and their page lists are fixed in this version; school-specific section names or ordering are out of scope.
- Layouts are set per role, not computed from grants (decided 2026-12-17; roles corrected after reading the code): Hub for director, administrator, teacher and finance officer; Simple for guardian and student. A finance officer keeps the School tab because today it reaches the student directory, search, fees and its own staff record, and 028 FR-002 forbids dropping an authorised destination.
- Home in the Simple layout carries the shortcuts that the School tab would otherwise hold (children, attendance and fees for the guardian; own profile for the student).
- Favourites per role are: director and administrator, students/outstanding registers/fees/الرسائل (fees only with the tuition grant); finance officer, fees/students/search; teacher, none; Simple-layout roles, none. A role with no favourites hides the row.
- Merging is of entry points only: 005, 030 and 031 keep their own data, rules and live behaviour, and no server change is made.
- The 028 row المحادثات الخاصة stays reachable inside الإعلانات, next to the folders, and from each notice.
- The bar order from 028 (الرئيسية، الجدول، المسح، الرسائل) is kept and only the last slot changes.
- Existing grants (015, 017, 028) are the only source of access; no new grant is introduced.
- Search reuses the interactive search behaviour of 025 and the global people search of 028.
- The design reference is option A of the 16 December 2026 mobile-v3 comparison; the other options (launcher grid, customisable dashboard) are out of scope, as are web changes and editable favourites.
- Dependencies: 017 (iPhone parity), 025 (interactive search), 028 (bar, Home, registers), 027 (office grants).
- Phone web is chosen by window width alone; installed web apps behave as the browser does. Native behaviour (system Back, sheets, offline registers, push settings) is not copied.
- The web's finance officer home keeps its fees card. The Android finance home not showing the fee figures and recent payments of 012 FR-053 is a defect fixed with a test, not a change to this spec.
