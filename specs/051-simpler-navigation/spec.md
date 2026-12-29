# Feature Specification: Simpler navigation

**Feature Branch**: `051-simpler-navigation`

**Created**: 2026-12-25

**Status**: Draft

**Input**: Users find the side menu too long and overwhelming. Shorten the navigation of the whole product for every role, on the web, Android and iPhone, and question the screens and entries that no longer make sense.

**Design**: approved mockups and decisions in [design/mockups/051-simpler-navigation](../../design/mockups/051-simpler-navigation/). The page is clickable for the six roles and holds a map of where every current page goes.

## Overview

A director with every permission has 22 menu entries under six headings, plus a «المزيد» fold. Several entries lead to the same place, one opens an empty page, and yearly setup sits next to daily work.

The menu keeps what people look for by name most weeks: 11 entries for the office and four for every other role. Each other page becomes a tab, a view or a button of one of these, or moves to «إدارة المدرسة». No page is removed and nobody gains or loses access.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The office finds its work in a short menu (Priority: P1)

A director opens the school on a computer and sees 11 entries, without headings or a fold. They open «اليوم» and find the day's sessions, late registers, absent pupils, absences and cover, and releases as five tabs. A number shows where something is waiting.

**Why this priority**: The office has the longest menu and is where the complaint comes from.

**Independent Test**: Sign in as the demo director at 1440 by 900. Every entry is visible without scrolling the menu, and each page of the placement table opens from the entry it names.

**Acceptance Scenarios**:

1. **Given** a director with every permission, **When** any page opens on a computer, **Then** the menu lists, in order, الرئيسية، الإشعارات، اليوم، الجدول، الطلاب، المجموعات، المعلّمون، الموظفون، الرسائل، المالية, then إدارة المدرسة at its foot, with no heading and no «المزيد».
2. **Given** an administrator without the tuition permission, **When** the menu is shown, **Then** «المالية» is absent and nothing marks its absence.
3. **Given** two late registers, three absent pupils still to call and one session without a teacher, **When** the menu is shown, **Then** «اليوم» carries 6, and its tabs carry 2, 3 and 1.
4. **Given** a person on any tab or record reached from an entry, **When** they look at the menu, **Then** that entry is marked as current.
5. **Given** «اليوم», **When** the office picks another day, or a range of days on the web, **Then** the sessions tab lists those days with the search and filters that «البحث في الحصص» has today.
6. **Given** a long school name, **When** the menu is shown, **Then** the name uses the full row beside the school mark and is not cut.

---

### User Story 2 - Setup and permissions have one home (Priority: P1)

A director needs to add a room, invite a person or check the audit trail. They open «إدارة المدرسة» and find four groups: the school, the school year, accounts and permissions, and working rules.

**Why this priority**: The menu can only shrink if setup has a clear place to go.

**Independent Test**: As the demo director, open each of the 14 rows of «إدارة المدرسة» and return to it. As an administrator without the role-management permission, check that only the permitted rows show.

**Acceptance Scenarios**:

1. **Given** a director, **When** they open «إدارة المدرسة», **Then** they see the four groups and rows of the placement table, each row with its name and, where useful, a short description.
2. **Given** a person who may open only some rows, **When** the page opens, **Then** only those rows show, and a group without rows is absent.
3. **Given** a person who may open no row, **When** the menu is shown, **Then** «إدارة المدرسة» is absent.
4. **Given** a page opened from «إدارة المدرسة», **When** the person goes back, **Then** they return to «إدارة المدرسة».

---

### User Story 3 - The phone shows the same map (Priority: P1)

The office opens the app or the phone web and finds الرئيسية، اليوم، المسح، الرسائل، المدرسة at the bottom. «المدرسة» is a short list of the remaining entries with the same names as on the web. There are no sections to open.

**Why this priority**: The office moves between a computer and a phone. One map means learning it once.

**Independent Test**: Compare the demo director's phone bar and «المدرسة» list on Android, iPhone and a 390-wide browser with the web menu: every web entry is reachable, under the same name.

**Acceptance Scenarios**:

1. **Given** a director on a phone, **When** the app opens, **Then** the bar shows الرئيسية، اليوم، المسح، الرسائل، المدرسة, the scanner only when this person may scan.
2. **Given** «المدرسة», **When** it opens, **Then** it shows the school search, then الجدول، الطلاب، المجموعات، المعلّمون، الموظفون، المالية, then إدارة المدرسة, each with a line naming what is inside.
3. **Given** unread notifications, **When** the office opens Home on a phone, **Then** a bell with the count is in the green greeting and opens «الإشعارات».
4. **Given** a page opened from «المدرسة», **When** the person goes back, **Then** they return to «المدرسة» at the same scroll position.

---

### User Story 4 - Teachers, finance and families have four entries (Priority: P2)

A teacher sees الرئيسية، جدولي، مجموعاتي، الرسائل on the web, and the same on a phone with the scanner in the middle. A guardian sees the same four entries on a computer and on a phone.

**Why this priority**: These menus are shorter today, but the web and the phone do not match. A guardian's web menu has no attendance entry, for example.

**Independent Test**: Sign in as each demo role on the web and on a phone and compare the entries with FR-002.

**Acceptance Scenarios**:

1. **Given** a teacher on a phone, **When** the app opens, **Then** the bar shows الرئيسية، جدولي، المسح، مجموعاتي، الرسائل, and there is no «المدرسة» tab.
2. **Given** a teacher with a register to submit, **When** they open Home, **Then** the register opens in one tap, and «جدولي» shows it under «السجلات» with a count.
3. **Given** a teacher who coordinates cover, **When** they open «جدولي», **Then** it has a «التعويض» tab. Other teachers do not see it.
4. **Given** a guardian on a computer, **When** the menu is shown, **Then** it lists الرئيسية، الحضور، الأسبوع، الرسائل, like the phone.
5. **Given** a finance officer with the tuition permission, **When** the menu is shown, **Then** it lists الرئيسية، المالية، الطلاب، الرسائل on the web and the phone.
6. **Given** a teacher or a student, **When** they open the menu under their name, **Then** «بياناتي» is there.

---

### User Story 5 - Nobody gets lost on the first day (Priority: P2)

A person who used the old menu opens the school after the change. A short note on Home says the menu is shorter and where to look. Bookmarks, links in emails and notifications still open the right page.

**Why this priority**: The change reaches everyone at once, and a school day cannot stop for it.

**Independent Test**: Open every address of the old menu as each demo role and compare with the placement table. Dismiss the note, reload, and check that it stays away.

**Acceptance Scenarios**:

1. **Given** a bookmark to any page of the old menu, **When** it is opened, **Then** the same content shows, under its new entry and tab.
2. **Given** a notification or email sent before the change, **When** it is opened, **Then** it reaches the same record as before.
3. **Given** the note on Home, **When** the person dismisses it, **Then** it does not come back on that device.
4. **Given** a person who types an old name such as «البحث في الحصص» in the school search, **When** results show, **Then** the page that replaced it is offered.

---

### Edge Cases

- A person may open some tabs of an entry: only those tabs show, and the entry opens on the first one. With a single tab left, no tab row shows.
- A permission is removed while a page is open: the next page load drops the entry or tab, and an old link gives the usual refusal without naming what is behind it.
- A finance officer without the tuition permission has only الرئيسية and الرسائل, as today.
- The school has not opted in to group chat, or the person may not use the suggestion box: that tab of «الرسائل» is absent.
- A person holds two roles: the menu is that of the current role, and changes when they switch.
- A count is above 99, or cannot be read: it follows the product's badge rule, or the entry shows without a number. The page never waits for a count.
- A short window, 200% text or a long school name: the entries scroll; the search and the person stay visible.
- JavaScript is off: every entry, tab and row still opens.
- A register is open on a phone: the register's controls replace the bar, as today.
- An app is offline: the entries, «المدرسة» and «إدارة المدرسة» show from the last known permissions, as today.
- An older version of an app is still installed: it keeps its old menu, and every page it opens still answers.

## Requirements *(mandatory)*

### Functional Requirements

**The menu**

- **FR-001**: The office menu on the web MUST list, in this order: الرئيسية، الإشعارات، اليوم، الجدول، الطلاب، المجموعات، المعلّمون، الموظفون، الرسائل، المالية, and إدارة المدرسة at the foot above the person. It MUST have no headings, fold or second level.
- **FR-002**: The other roles MUST have these entries, on the web and on the phone:

  | Role | Entries |
  |---|---|
  | Teacher | الرئيسية، جدولي، مجموعاتي، الرسائل |
  | Finance officer | الرئيسية، المالية، الطلاب، الرسائل |
  | Guardian | الرئيسية، الحضور، الأسبوع، الرسائل |
  | Student | الرئيسية، الحضور، الأسبوع، الرسائل |

- **FR-003**: An entry MUST show only when the person may open at least one page inside it. A tab, a view and a row of «إدارة المدرسة» MUST show only when the person may open it. An entry MUST open on the first tab the person may open.
- **FR-004**: The entry that holds the current page MUST be marked as current, on the web and in the phone bar.
- **FR-005**: The school name MUST keep the full row beside the school mark, and wrap instead of being cut. The search MUST keep its full row under it. No other control may share either row.
- **FR-006**: «بياناتي» (for those who have it today), the account, the change of school or role and sign-out MUST be in the menu under the person's name on the web, and under their picture on the phone's Home.

**Placement**

- **FR-007**: Every page a person can open today MUST be reachable from exactly one place of this table, for the roles that may open it. The scanner is the one exception: it is also in the phone bar. Records open from their list, as before.

  | Entry | Tabs, in order | Also there |
  |---|---|---|
  | الرئيسية | none | Urgent items and quick tasks, as today |
  | الإشعارات | none | |
  | اليوم | الحصص، السجلات المتأخرة، الغائبون، الغيابات والتعويض، الإتاحة للأسر | Extra sessions as a view of «الحصص»; entrance scanner as a button |
  | الجدول | الأسبوع، الأنشطة، العطل والإغلاق، النسخ والمسوّدات | Drafts to publish and the publication log inside «النسخ والمسوّدات» |
  | الطلاب | الطلاب، أولياء الأمور، ملاحظات السلوك، طلبات الحضور | Import and possible duplicates as actions of «الطلاب» |
  | المجموعات | none; a group has الطلاب، الجدول، متابعة الحفظ | |
  | المعلّمون | none | |
  | الموظفون | none | |
  | الرسائل | الإعلانات، التواصل، صندوق الاقتراحات | Received, sent, drafts and private threads as views of «الإعلانات» |
  | المالية | متابعة الرسوم، المطابقة اليومية، جداول الرسوم | Choosing a payer inside «تسجيل دفعة» |
  | إدارة المدرسة | none; groups of rows (FR-008) | |
  | جدولي (teacher) | الأسبوع، السجلات، غياباتي, and التعويض for a cover coordinator | |
  | مجموعاتي (teacher) | مجموعاتي، ملاحظاتي | |

- **FR-008**: «إدارة المدرسة» MUST hold these rows:

  | Group | Rows |
  |---|---|
  | المدرسة | الهوية والإعدادات، الفروع، الجرد |
  | السنة الدراسية | السنوات والفصول، البرامج، القاعات |
  | الحسابات والصلاحيات | الأشخاص والدعوات، الصلاحيات الحسّاسة، وصول الدعم، سجلّ التدقيق |
  | قواعد العمل | الحضور والتعويض (with extra-session types)، خصم الغياب، إعدادات الرسوم، إعدادات الرسائل |

  A finance officer has no «إدارة المدرسة» and MUST reach إعدادات الرسوم from a button of «المالية».
- **FR-009**: These entries MUST leave the menu, because their content is elsewhere: «البحث في الحصص» (the day picker of «اليوم»: up to the same 31 days on the web, one day at a time in the apps) and «جدول المجموعة» (the group's «الجدول» tab).
- **FR-010**: «رواتب المعلّمين» MUST NOT appear anywhere until feature 007 gives it content. It then becomes a tab of «المالية» with its own permission.
- **FR-011**: «الغيابات والتعويض» MUST show teacher absences together with the sessions they leave without a teacher, so that one absence is reported, confirmed and covered from one place. The rules of 004 do not change.
- **FR-012**: «المعلّمون» and «الموظفون» MUST stay two entries with the membership rule of 018 FR-002: a person who teaches is listed only under «المعلّمون».
- **FR-013**: «ملاحظات السلوك» MUST show to the Director role only, and «طلبات الحضور» to those who may open it today.
- **FR-014**: A page MUST show at most one row of tabs. A further choice is a view of the list or a menu on the title.

**Counts**

- **FR-015**: Only these MUST carry a number: «الإشعارات» (unread), «اليوم» (late registers, absent pupils still to call and sessions still without a teacher), «الطلاب» (unread behaviour notes, director), «الرسائل» (unread announcements and chat, by 033 FR-016) and a teacher's «جدولي» (own registers to submit). The tabs that make up a number MUST show their share, and an entry without anything waiting MUST show no number.
- **FR-016**: A count MUST use the same rule as the list it leads to, include only what the person may read in the current school, never include suggestions, and never delay the page.

**Phones**

- **FR-017**: The office bar on Android, iPhone and the phone web MUST be الرئيسية، اليوم، المسح، الرسائل، المدرسة. The teacher bar MUST be الرئيسية، جدولي، المسح، مجموعاتي، الرسائل. The finance officer, guardian and student bars MUST be their FR-002 entries. «المسح» shows only to a person who may scan.
- **FR-018**: Only the office MUST have «المدرسة». It MUST show the school search, then the entries that are not in the bar, in the order of FR-001, then إدارة المدرسة, each with a line naming what is inside. It has no sections and no favourites row.
- **FR-019**: On phones «الإشعارات» MUST be a bell with its unread count in the greeting on the office's Home, and MUST NOT be repeated in «المدرسة».
- **FR-020**: Entry names, tab names and their order MUST be the same on the web, Android and iPhone. A tab or row whose page the apps do not have yet is left out there, the order of the rest is unchanged, and the check holds the list of these exceptions. The parity check MUST fail on any other difference.

**Moving people over**

- **FR-021**: Every address, notification and email link that opens a page today MUST still open the same page or record. No link may lead to a missing page because of this change.
- **FR-022**: Home MUST show each person a short note about the new menu until they dismiss it on that device, for 30 days after release. It MUST NOT cover urgent items, and MUST NOT appear where the person's menu did not change: guardians and students on a phone.
- **FR-023**: The school search MUST offer the new pages by their new names, and by the old names of the entries that moved.
- **FR-024**: Guidance text, empty states and help that name an old entry MUST name the new one.

**Access and quality**

- **FR-025**: This feature MUST NOT change who may open, read or change anything. Every page keeps its own check when it opens, whatever the menu shows.
- **FR-026**: All labels MUST be translated strings, Arabic first and right to left. The menu, tabs and rows MUST work with a keyboard, a screen reader, 200% text and no JavaScript.
- **FR-027**: A check MUST fail when a page that a role may open has no place in the navigation, or has two (the scanner excepted, FR-007).
- **FR-028**: Below 600 px the web MUST look like the apps: the green band only on a home, a plain title bar elsewhere whose one action shows its name, and two or more become icons so they stay on one row (on a phone the fee settings button shows only to a finance officer, and a group's roster drops its repeated «إضافة طالب»), the first in the school tint, and «المدرسة» as a list of cards.

### Access boundaries

The menu shows the current school and the current role only. It names no page the person may not open, and a hidden count never hints at one. Tests cover: a user of another school; an administrator without role management, tuition or contact permission; a finance officer without tuition; a teacher who does not coordinate cover; an administrator looking for behaviour notes; and a teacher who is also a guardian.

### Notifications

This feature sends no push, email or other message: it moves pages and does not create events. Notifications already sent must keep opening their record (FR-021).

### Requirements this feature amends

| Feature | What changes |
|---|---|
| 012 FR-014, FR-015 | Sections and grouping of the menu are replaced by FR-001 and FR-002 |
| 018 FR-001 | «الموظفون» is no longer under «الإدارة»; the two directories do not change |
| 027 FR-001 | The order and headings of the office rail in its screens are replaced. FR-002 there, which keeps every authorised page, still holds |
| 033 FR-001, FR-019 | New office and teacher bars; only the office has «المدرسة»; a finance officer's entries follow the tuition permission |
| 033 FR-002 to FR-005, FR-008, FR-010 | «المدرسة» becomes a flat list without sections or favourites |
| 033 FR-020 to FR-024, FR-027, FR-028 | The phone web follows FR-017 to FR-020; the desktop menu changes; parity also covers the web menu |
| 040 | «ملاحظات السلوك» moves from «التواصل والإدارة» to a tab of «الطلاب» |
| 041 FR-002, FR-003 | «الإشعارات» sits under Home on the web and becomes a bell on phones; its row on Home and its entry in the School tab are removed |
| 047 | «الأنشطة» becomes a tab of «الجدول» |

### Key Entities

No new school data.

- **Entry**: a named destination of the menu, with its order, the roles that have it and the pages inside it.
- **Tab, view or row**: a page's place inside an entry, shown by the page's own permission.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A director with every permission sees 11 entries instead of 22, all visible without scrolling the menu at 1440 by 900.
- **SC-002**: For every demo role, each page of the placement table opens in at most two clicks on the web and three taps on a phone, starting from any page that shows the menu.
- **SC-003**: Every page a role could open before the change is still reachable, and every old menu address still opens: none missing in the check of all six roles.
- **SC-004**: In a moderated test, at least 8 of 10 school staff find late registers, a group's timetable, the rooms and the invitations on their first try, without help, in under 20 seconds each.
- **SC-005**: For each role, the entry and tab names are identical on the web, Android and iPhone.
- **SC-006**: Pages with the menu open as fast as before the change, with every count shown within two seconds.
- **SC-007**: One month after release, the founding school reports that the menu is no longer overwhelming, and no request to bring back a removed entry is left without a decision.

## Assumptions

- An entry earns its place when people look for it by name most weeks. «الجرد» and «الأنشطة» were judged by this rule without usage data. The founding school confirms it before release.
- Everyone gets the new menu at once on the web, and with the next version on Android and iPhone. There is no setting to keep the old one.
- The platform operator console is out of scope.
- The apps have no page yet for «طلبات الحضور» as a list, «المطابقة اليومية», «جداول الرسوم», the publication log, «خصم الغياب» and «إعدادات الرسوم». This feature moves pages and does not add those (FR-020).
- What each page shows does not change, except where two pages merge (FR-011), the day picker (FR-009) and «إدارة المدرسة» (FR-008).
- The director's remote tools (026) do not change, because they work by action and not by menu.
- No demo data or demo mailbox change is needed. The demo school already has every role and page.
- Dark mode, empty states and the inside of the administration pages were not drawn. They follow the existing components and `DESIGN.md`.

## Dependencies

- 046 (lists, views and tabs), 033 (phone layouts and parity), 044 (search), 041 (notification center) and 018 (directories).
- 047 is recent; its phone entries must already be in place when this feature moves them.

## Amendment (2026-12-29): teachers on paper

When [059](../059-paper-teachers/spec.md) is built, «اليوم» gets the tab «المتابعة الورقية» for the director and administrators.
