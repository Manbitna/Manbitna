# 051 · Simpler navigation: mockup notes

Status: round 2 reviewed ("looks fantastic"), its comment on the bell settled. Approved,
with both phone bar changes. Spec: `specs/051-simpler-navigation/`. No product code yet.

Open `index.html` over HTTP from the repo root. The web and phone frames are clickable, with a role
switch. `overview.png` is the whole page. Fictional school, Sunday 27 December 2026.

## Why

Users say the side menu is overwhelming. A director with every permission has 22 entries under 6
headings, plus the «المزيد» fold. The source is `crates/app/src/nav.rs`.

## Proposal

- Office: 11 entries, no headings, no fold: الرئيسية، الإشعارات، اليوم، الجدول، الطلاب، المجموعات،
  المعلّمون، الموظفون، الرسائل، المالية، and إدارة المدرسة at the foot.
- Teacher, finance officer, guardian and student: 4 entries each, the same on the web and the phone.
- A menu entry is something people look for by name, most weeks. Yearly setup goes to «إدارة المدرسة».
- Every other page is a tab or a view of one of these. Old addresses keep working.
- «الإشعارات» is an entry right under Home on the web, and a bell in the Home greeting on phones. Own record and account move under the person's name.
- Only the office keeps the phone's «المدرسة» tab, as a short list without sections or favourites.

`index.html` has the reason for each change and, per role, a map of how every current page folds into the
new menu.

## Decided (founder, round 1, 2026-12-25)

- The direction is approved overall.
- Teachers and other staff stay separate entries, because schools asked for it. The first draft merged them.
  «الموظفون» lists everyone except teachers, which is already the rule (018 FR-002).
- Added the fold map.

## Decided (founder, round 2, 2026-12-25)

- The bell must not share a row with the school name, because real names are long. The mockup now uses a long name.
- On the web «الإشعارات» is an ordinary menu entry under Home (rejected: beside the school name, beside the
  search, beside the person's name, in the green page header).
- On phones the bell sits in the green greeting on Home.

## Problems found in the current product

- «رواتب المعلّمين» opens an empty page, because 007 is not built.
- «جدول المجموعة» opens the groups list with a message, not a page of its own.
- «البحث في الحصص» is both a menu entry and a tab of «حصص اليوم».
- Late registers have no tab on «حصص اليوم», unlike the rest of the daily work.
- «طلبات الحضور» has a list page but no menu or School entry.
- «الأشخاص» is a tab of the settings pages, but opening it replaces those tabs with a different set.
- A guardian's web menu has no attendance entry, while the phone bar does.

## Screens drawn

Every entry and tab for the six roles, on web, Android and iPhone. Also the group page, notifications,
own record, the person menu and the phone's «المدرسة» tab.

Not drawn: the inside of administration pages, empty and error states, dark mode, the date picker on
«اليوم», the extra «التعويض» tab for a teacher who coordinates cover, and the one-time notice.

## Questions (the drawn answers are the spec's starting answers; 1 and 2 decided by the founder)

1. Phone bar for the office, «اليوم» or «الجدول»? «اليوم». Changes 033 FR-001.
2. Do teachers lose the «المدرسة» tab? Yes. «مجموعاتي» takes its place and registers move inside
   «جدولي». Changes 033 FR-001 and FR-019.
3. Someone who teaches and also works in the office? Listed under «المعلّمون» only, as today (018 FR-002).
4. Inventory inside «إدارة المدرسة»? Yes. Check with the founding school; there is no usage data.
5. Which entries carry a number? «الإشعارات», «اليوم», «الرسائل» and «الطلاب» only.
6. Switch everyone at once? Yes, with a one-time note on Home.

## For the spec

- Amends 012 FR-014 and FR-015 (rail), 027 FR-001 and FR-002 (office rail), 033 FR-001 to FR-003,
  FR-008, FR-019, FR-021 to FR-024 and FR-027 (phone bar, School tab, desktop unchanged), 041 FR-002
  (notification entries) and 018 (teacher and employee directories).
- Permissions do not change. An entry shows when at least one of its tabs is allowed, and opens on the
  first allowed tab. An administrator without `manage_roles` sees a shorter «إدارة المدرسة».
- Counts on the menu need a cheap source: every request must fit 10 ms of CPU.
- Tests: `navigation_us1.rs`, the unit tests of `nav.rs`, and `tokens -- parity`. Every page the menu
  loses must stay reachable, and every old address must still answer.
- Android and iPhone change with the web (017 FR-003). Spotlight (044) needs the new page names.
- No new school data, so no demo seed. No new message, so no demo mailbox port. No MCP change.
