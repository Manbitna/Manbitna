# UX audit findings (2026-12-12), Android and iPhone

Score before: 9 of 16 (performance unscored). Target: 16 of 16. Evidence column names a test, a
screenshot or a measurement; fill it when the box is ticked.

| # | Finding | Spec | Android | iPhone | Evidence |
|---|---|---|---|---|---|
| P0-1 | Finance officer has no job: finance screens and guardian statement | FR-007 | [x] | [x] | emulator: finance officer home, tuition list, payer account, payment 5 000 allocated 3 500 + 1 500, guardian statement; `PaymentAllocationTest` / iPhone: tuition follow-up, charge, payer, desk payment, reversal, guardian statement; unit and contract tests; tuition audit-clean at largest text |
| P0-2 | Office home is a link menu: Waha home blocks | FR-006 | [x] | [x] | emulator: director, administrator, finance home; `OfficeApiParseTest` / iPhone: `OfficeHomeView` from `/home/summary`; director, administrator, finance walked on the simulator; `OfficeHomeTests` |
| P1-3 | Office roles have no navigation: drawer and search | FR-003, FR-004 | [x] | [x] | emulator: drawer per role, search screen; `OfficeNavigationTest`. Search results not walked with typed Arabic text / iPhone: sectioned drawer, search via `/search`; `NavSectionsTests`, `GlobalSearchTests`; UI audit of drawer and search |
| P1-4 | Back inconsistent and broken: one header, system Back everywhere | FR-001, FR-002 | [x] | [ ] | emulator Back on every page; `SchoolBackWalkTest` walks every SchoolPage and role |
| P1-5 | Office home differs from iPhone: band, logo, switcher, row affordance | FR-005 | [x] | [x] | emulator: band, logo, switcher, greeting / iPhone: band, greeting, logo, chevron rows kept; audit walk of every role home |
| P1-6 | Teacher home: keep Android's next-session card with week selector | none | [x] | [x] | / iPhone: next-session card, week-day buttons open the tapped day, registers below |
| P1-7 | Web-only functions: inventory, printable directories, read tracking | FR-008 to FR-010 | [x] | [ ] | inventory (list, add, item, edit, retire, restore); directories print, with the search and status filters of the list carried, through the system print sheet from `GET /students/print` and `/staff/print` (print icon on students, teachers, employees; walked on the emulator: the sheet shows the server's RTL document, first batch of 100 rows, no filters carried); notice read status opens from the home info line (`notice_recipients`). The print icon was not seen on the emulator and the web page was not opened |
| P1-8 | Accessibility: TalkBack, 48 dp, labels, 200% text, contrast | FR-016 | [x] | [ ] | `HomeBlocksAccessibilityTest`: every control in the home blocks, drawer and shared components is named and at least 48 dp, also at 200% text; `uiautomator` sweep of the home of every role, the drawer pages and search finds no unnamed or small control; contrast tokens come from the shared branch (`tokens check` 517 rules). The TalkBack service was enabled on the emulator but its speech cannot be read headlessly: no spoken walk was done; reading order was checked from the accessibility tree of every role's home (no page reads out of order; the week tiles read as one unit each) and finance and inventory screens have Paparazzi baselines |
| P2-9 | Registers list order and date label | FR-011 | [x] | [x] | emulator, teacher dark: not started first, each row dated, no 'daily register' word / iPhone: `AuditFixesTests` |
| P2-10 | Week views open on the next school day | FR-012 | [x] | [x] | emulator, student on Saturday: the week opens on 13 to 19 December / iPhone: `Components2Tests` |
| P2-12 | Student check-in explains the flow | FR-013 | [x] | [x] | emulator, student home: explainer above the check-in button / iPhone: `check-in-explain`, `check-in-when`; not walked |
| P2-13 | Adaptivity: window size classes | FR-014 | [x] | n/a (iPhone only) | emulator 1600x2560 and 2560x1600 and phone landscape: drawer stays open beside the page from 840 dp, 640 dp reading width otherwise; students, teachers and groups show list and detail side by side from 840 dp (walked: students list with an open record at 2560x1600); split-screen not driven |
| P3-14 | Empty isolate in the guardian today line | FR-015 | [x] | [x] | code: line falls back to the group when there is no start time / iPhone: `AuditFixesTests` |
| Perf | Cold start, scrolling, size recorded | FR-017 | [x] | [ ] | `performance.md`: cold start median 0.64 s over 10 runs, release APK 3.8 MB, 1.4 to 3.2% janky frames while flinging the tuition list (emulator) |
| Dark | Dark mode on every role |  | [x] | [ ] | emulator dark: director, administrator, finance officer, teacher, guardian, student homes, search, guardian statement; Paparazzi dark baselines of the blocks and the drawer |

## Android follow-ups (re-audit P2/P3)
- Directory print follows the `cursor` field and joins up to 20 batches (2 000 rows) into one table (`DirectoryPrintPagingTest`).
- List and detail: the list is keyed by its page, so opening a row keeps its search text and scroll.
- Paparazzi baselines added for the inventory list and item, the tuition charge and the payment reversal, light and dark.
- Split-screen: the system split could not be started on the emulator (`--windowingMode 6` stayed fullscreen). Checked instead by resizing the display to half height (1080x1150) and half width; the home lays out without clipping. Not a real multi-window run.
- Unsent-registers decision: the web shows a count badge plus a flag word; Android now does the same (count chip plus an "Overdue" chip when late), matching the iPhone chip.
- Back control: already at the leading edge beside the title on Android and iPhone; the Material predictive back animation is kept. No change.
