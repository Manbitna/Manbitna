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
| P1-7 | Web-only functions: inventory, printable directories, read tracking | FR-008 to FR-010 | [ ] | [ ] | inventory done (list, add, item, edit, retire, restore). Printable directories and read tracking NOT done |
| P1-8 | Accessibility: TalkBack, 48 dp, labels, 200% text, contrast | FR-016 | [ ] | [ ] | partly: 48 dp rows in the drawer and home links, selected state on the drawer. No TalkBack walk, no 200% text pass, contrast tokens not rebased |
| P2-9 | Registers list order and date label | FR-011 | [x] | [ ] | code: `MyRegistersScreen` sorts to-do first, dated rows drop the scope word. Not walked on the emulator |
| P2-10 | Week views open on the next school day | FR-012 | [x] | [ ] | code: `nextSchoolDay` in `RoleShell`. Not walked on a rest day |
| P2-12 | Student check-in explains the flow | FR-013 | [x] | [ ] | code: `check-in-explain` above the button. Not walked on the emulator; unavailable state not changed |
| P2-13 | Adaptivity: window size classes | FR-014 | [x] | n/a (iPhone only) | emulator 1600x2400 at 280 dpi: centred 640 dp column. No landscape or multi-window pass; no two-pane layout |
| P3-14 | Empty isolate in the guardian today line | FR-015 | [x] | [ ] | code: line falls back to the group when there is no start time |
| Perf | Cold start, scrolling, size recorded | FR-017 | [x] | [ ] | `performance.md`: cold start about 0.7 s on the emulator, release APK 3.8 MB. Device scroll not measured |
| Dark | Dark mode on every role |  | [ ] | [ ] | emulator dark: search, guardian home, guardian statement. Other roles not walked |
