# UX audit findings (2026-12-12), Android and iPhone

Score before: 9 of 16 (performance unscored). Target: 16 of 16. Evidence column names a test, a
screenshot or a measurement; fill it when the box is ticked.

| # | Finding | Spec | Android | iPhone | Evidence |
|---|---|---|---|---|---|
| P0-1 | Finance officer has no job: finance screens and guardian statement | FR-007 | [x] | [ ] | emulator: finance officer home, tuition list, payer account, payment 5 000 allocated 3 500 + 1 500, guardian statement; `PaymentAllocationTest` |
| P0-2 | Office home is a link menu: Waha home blocks | FR-006 | [x] | [ ] | emulator: director, administrator, finance home; `OfficeApiParseTest` |
| P1-3 | Office roles have no navigation: drawer and search | FR-003, FR-004 | [x] | [ ] | emulator: drawer per role, search screen; `OfficeNavigationTest`. Search results not walked with typed Arabic text |
| P1-4 | Back inconsistent and broken: one header, system Back everywhere | FR-001, FR-002 | [x] | [ ] | emulator Back on every page; `SchoolBackWalkTest` walks every SchoolPage and role |
| P1-5 | Office home differs from iPhone: band, logo, switcher, row affordance | FR-005 | [x] | [ ] | emulator: band, logo, switcher, greeting |
| P1-6 | Teacher home: keep Android's next-session card with week selector | none | [x] | [ ] adopt | |
| P1-7 | Web-only functions: inventory, printable directories, read tracking | FR-008 to FR-010 | [x] | [ ] | inventory (list, add, item, edit, retire, restore); directories print through the system print sheet from `GET /students/print` and `/staff/print` (print icon on students, teachers, employees; walked on the emulator: the sheet shows the server's RTL document, first batch of 100 rows, no filters carried); notice read status opens from the home info line (`notice_recipients`). The print icon was not seen on the emulator and the web page was not opened |
| P1-8 | Accessibility: TalkBack, 48 dp, labels, 200% text, contrast | FR-016 | [x] | [ ] | `HomeBlocksAccessibilityTest`: every control in the home blocks, drawer and shared components is named and at least 48 dp, also at 200% text; `uiautomator` sweep of the home of every role, the drawer pages and search finds no unnamed or small control; contrast tokens come from the shared branch (`tokens check` 517 rules). The TalkBack service was enabled on the emulator but its speech cannot be read headlessly: no spoken walk was done |
| P2-9 | Registers list order and date label | FR-011 | [x] | [ ] | emulator, teacher dark: not started first, each row dated, no 'daily register' word |
| P2-10 | Week views open on the next school day | FR-012 | [x] | [ ] | emulator, student on Saturday: the week opens on 13 to 19 December |
| P2-12 | Student check-in explains the flow | FR-013 | [x] | [ ] | emulator, student home: explainer above the check-in button |
| P2-13 | Adaptivity: window size classes | FR-014 | [x] | n/a (iPhone only) | emulator 1600x2560 and 2560x1600 and phone landscape: drawer stays open beside the page from 840 dp, 640 dp reading width otherwise; no two-pane list and detail; split-screen not driven |
| P3-14 | Empty isolate in the guardian today line | FR-015 | [x] | [ ] | code: line falls back to the group when there is no start time |
| Perf | Cold start, scrolling, size recorded | FR-017 | [x] | [ ] | `performance.md`: cold start 0.7 s, release APK 3.8 MB, 1.8% janky frames while flinging the tuition list (emulator) |
| Dark | Dark mode on every role |  | [x] | [ ] | emulator dark: director, administrator, finance officer, teacher, guardian, student homes, search, guardian statement; Paparazzi dark baselines of the blocks and the drawer |
