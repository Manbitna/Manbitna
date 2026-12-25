# Research · 050 simpler navigation

Read against the code at `55463306`. File references are to that commit.

## R1. One table of places drives every client

**Decision**: replace `DEFS`, `Section`, `SCHOOL`, `favourite_ids` and the fold in `crates/app/src/nav.rs` with one `ENTRIES` table: entry, then tabs, then the pages each owns, each page with the `Action` it already checks. The web menu, the tab rows, the phone web bar, the School list, «إدارة المدرسة» and the search pages are all read from it.

**Rationale**: today a page's place is written in five tables (`DEFS`, `SCHOOL`, `daily_ops_tabs`, `admin/nav.rs::tabs`, `settings.rs::admin_tabs`), which is how «البحث في الحصص» became both an entry and a tab, and why late registers have no tab. FR-027 (one place per page) becomes one test over one table.

**Alternatives**: editing `DEFS` only and leaving the tab functions (keeps the drift); configuration in the database (nothing per school to configure).

## R2. The shell renders the tab row

**Decision**: `Shell::at(path)` already finds the current entry by longest owned path. It also finds the tab. A partial, `layouts/_place_tabs.html`, prints the row under the page header. Pages of an entry include it in place of their own `nav::tabs(...)` call, and `daily_ops_tabs`, both admin tab functions and `message_tabs` go away. Record pages show no tab row, as today.

A page whose place depends on its query says so: `office/calendar?tab=exceptions` belongs to «الجدول», the other three to «إدارة المدرسة». Its handler calls `Shell::within("closures")` or `within("years")`.

**Alternatives**: rendering the row in `app.html` as `message_tabs` does (it would sit above the page's green header, against the mockup).

## R3. «اليوم» absorbs the session search

**Decision**: one handler serves `office/today` and `office/sessions` with the session search's list definition, which already defaults to today alone and allows 31 days. The recent entrances and the scanner button show when the range is today. Both addresses stay; the title is «اليوم» and the tab «الحصص».

**Rationale**: `office/sessions` is already a superset of `office/today` (filters, views, range). Redirecting one to the other would lose nothing but costs a request and breaks `ret` links.

The apps' day list takes one date, from the API it already uses. The range stays on the web: on a phone «الأسبوع» shows the days around it.

«الحصص الإضافية» keeps its page and address, because its list has different columns and views. It is offered as a link in the views row of «الحصص» and marks the same tab.

## R4. Absences and cover share a tab, not a query

**Decision**: «الغيابات والتعويض» has two views in its views row: «تحتاج قرارًا» (`cover`) and «الغيابات» (`absences`). It opens on the first. Both pages, their addresses and 004's rules stay.

**Rationale**: FR-011 asks for one place. The cover list is per session and the absence list per absence, so one table would need a new model for no gain. The absence page already lists the sessions it hits, with their cover decision.

**Alternatives**: a merged list (new SQL, new print document, two apps to follow).

## R5. «إدارة المدرسة» is a new page of links

**Decision**: `GET /s/{slug}/{role}/admin` lists the FR-008 groups from the table. The address is free (only `admin/...` exists). Pages under it get a back arrow to it in place of the admin tabs. `office/calendar` shows one section at a time and drops its own tabs. It opens for a role that may open at least one row, else 403.

## R6. Counts come from one request after the page

**Decision**: the page renders without counts. The menu then asks `GET /s/{slug}/{role}/menu/counts` once, and the answer fills the badges of the menu, the bar and the tabs by out-of-band swap. It replaces `messages/badge`. The apps ask `GET /api/v1/m/{membershipId}/menu/counts`.

| Figure | Source | Round trips |
|---|---|---|
| Behaviour notes unread | already read with the actor (`actor.behaviour_unread`) | 0 |
| Late registers, sessions without a teacher, absent pupils to call | one new statement, `db::menu::today` | 1 |
| Notifications unread | `db::notification_center::badge` | 1 |
| Messages unread | `inbox::list_notices` and `conversations::rooms::unread_total`, as `messages_badge.rs` | 2 |
| A teacher's registers to submit | part of `db::menu::today` for a teacher | same |

With the request's own `begin`, the office uses five round trips, which is the constitution's target.

**Rationale**: SC-006 says pages open as fast as before, and FR-016 that a count never delays the page. `db::homes::office` holds two of the three office figures but reads the whole home in one statement, too much to run on every page.

**Definitions**: late registers and sessions without a teacher are the home's `outstanding` (seven days and today) and `uncovered` (today). A pupil to call is a row of the list's own «للاتصال» view: a mark of today that is absent, late or excused, with no contact attempt. The number follows that view, so it always matches what the tab opens on (FR-016). The predicates are shared with the lists (constants beside `contact::absent_pupils` and `homes`), and a test compares each number with its list.

**Cost**: one more light request per page view on computers; phones already make it. At the pilot's size this is far below the Workers Free daily limit. Marked in code: `shortcut: one request per page view, keep the answer in sessionStorage for 30 s if daily requests pass 50,000`.

**Alternatives**: counts inside the page (slows every page); polling (more requests, no need).

## R7. No second tab row

FR-014 affects two pages. A subject's week shows its versions as tabs when a draft is open, and the group progress roster shows its period as tabs. On the web both become a select in the page header, as the apps did for versions (048 FR-021). The pupil record and the progress report are records without an entry tab row, so they keep theirs.

A group gets a page-level row (الطلاب، الجدول، متابعة الحفظ) linking its three existing pages.

The office week page (`office/timetables`) holds two things today: the week and the list of timetable versions. The week stays there as the tab «الأسبوع». The versions list and its «إعداد جدول» sheet move to `office/timetables/versions`, the tab «النسخ والمسوّدات», with links to the drafts to publish and the publication log. It is the same handler as the week with a flag, so a refused sheet comes back to it. Forms keep posting to the addresses they have.

## R8. Old addresses and old names

**Decision**: every address keeps its handler, so nothing needs a redirect except two: `…/school` for a teacher or a finance officer answers 303 to their home, and `office/groups?pick=week` opens the plain groups list. Saved phone routes: `SchoolPage` cases are kept, and a restored `School` root for a teacher or finance officer falls back to `Home`.

Search (044) builds its page rows from `nav::items`. It will read the table's pages, so tabs and administration rows become findable, which entries alone no longer cover. Old names go into the aliases that exist for this, `spotlight-alias-page-{id}` in the Fluent catalog.

Installed apps open a page result by its id (`pageRoute` in `SearchScreen.kt`, `spotlightPage` in `SearchViews.swift`). So a page keeps its id, `staff` still means teachers, and the JSON search leaves out ids that are new here unless the client says `places=1`, as `roles=all` works today. The web always lists them.

**Alternatives**: new ids for a tidier table (an older app would open the wrong list or nothing).

## R9. The note on Home

**Decision**: a hidden block on Home, shown by script when `localStorage` has no `manbitna:menu-note:050`, as `web-push-offer.js` does. The apps use their existing preference stores. All three stop on a fixed date, a constant set in the release change to 30 days after it. Without JavaScript the note does not show; the menu itself needs no explanation to work.

The guardian's and the student's phone menus do not change, so their apps never show it, and the web shows it to them only from 600 px. The office, teachers and the finance officer see it on both, each time with the client that changed.

**Rationale**: FR-022 asks for per-device memory, so no table and no migration.

## R10. What the phones lack

The apps have no screen for the presence request list, daily reconciliation, fee schedules, the publication log, the absence deduction setting and the fee settings. The constitution allows a web-only function when the plan records why: this feature moves pages, each missing screen belongs to its own feature (038, 006, 003, 029), and the office can still handle an urgent request from Home and the pupil's record. `tokens parity` names the six as exceptions, so closing one means deleting a line.

The Android tablet side sheet (022) shows the same flat entries.

## R11. Order of work

**Decision**: the new table is added beside the old one, the web menu switches first, and the phone web, Android and iPhone switch together in a later change that deletes the old tables.

**Rationale**: `tokens parity` compares the phone web with Android, and 017 FR-003 ties Android to iPhone, so those three must move in one change. The computer menu is compared with nothing today, so it can ship first and answer the complaint sooner.

Two rules keep each release whole:

- When an old entry's page is split or loses its tabs, the same pull request gives its parts another way in. So the old menu gets a «إدارة المدرسة» entry in pull request 2, one more until the new menu replaces it. Pointing two old entries at the same page was rejected: `nav.rs` tests that no page is listed twice.
- Anything the phone web still reads (bar, School list, message segments, its badges) stays until the phone release.

**Consequence**: between the two releases, computers have the new menu and phones the 033 one. Page names are already the new ones in both.
