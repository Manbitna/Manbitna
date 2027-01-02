# Manbitna specifications (Spec Kit)

These feature specs are the source of truth for what Manbitna does. They were converted on
2026-11-30 from the original [product brief](../docs/Manbitna-Product-Spec.md) and the
[Arabic director's brief](../docs/Manbitna-Director-Brief-AR.pdf). Project-wide rules live in the
[constitution](../.specify/memory/constitution.md).

## Features and build order

| # | Feature | Covers (from the product brief) | Depends on | Open questions |
|---|---|---|---|---|
| 001 | [School workspace, sign-in and role-based access](001-school-workspace-access/spec.md) | What each person sees after sign-in; school identity and configuration; Arabic from the start | — | 0 |
| 002 | [Student and family records](002-student-family-records/spec.md) | Student and family directory; calling a guardian | 001 | 0 |
| 003 | [Staff, groups and weekly timetable](003-staff-groups-timetable/spec.md) | Staff and groups; weekly timetable | 001, 002 | 0 |
| 004 | [Teacher absence, cover and student attendance](004-attendance-and-cover/spec.md) | Teacher absence and cover; student attendance; reaching a family | 002, 003 | 0 |
| 005 | [School inbox, notices and parent app](005-school-inbox/spec.md) | The school inbox, push and optional email, acknowledgements, private replies; amended 2026-12-20 with a per-pupil guardian audience and child-specific items shown outside الرسائل (FR-029–FR-036) | 001–004, 009, 010 | 0 |
| 006 | [Family tuition, payments and receipts](006-family-tuition/spec.md) | Family tuition; DA receipts; statements | 001, 002 | 0 |
| 007 | [Teacher pay and month-end close](007-teacher-pay-month-close/spec.md) | Teacher pay; cover allowances; month-end output | 003, 004, 006 | 0 |
| 008 | [School onboarding](008-school-onboarding-exit/spec.md) | Operator creates a school and invites its director; existing data via 002 import | all | 0 |
| 009 | [Design system and brand](009-design-system/spec.md) | Brand, school palettes and typefaces, components for web and Android (added 2026-11-30, not in the original brief) | 001 | 0 |
| 010 | [Demo school](010-demo-school/spec.md) | A fictional school anyone can try in one click, each visitor in their own copy; locally with one command and at a demo address (added 2026-12-01, founder request) | 001–003, then each feature adds its data | 0 |
| 011 | [UI/UX cohesion, tabular workspaces and demo polish](011-ui-ux-overhaul/spec.md) | Full 009 convergence across 001–005 & 010, desktop data tables, form/shell geometry, concurrent timetable lanes, live home summaries and WebKit localhost entry (added 2026-12-02) | 001–005, 009, 010 | 0 |
| 012 | [School styles redesign (Waha and Daftar)](012-school-styles-redesign/spec.md) | New visual language and role homes for web and Android; two school-selectable styles over the same screens; supersedes 009's visual foundations and typeface choice (added 2026-12-03, founder decision) | 001–007, 009, 010, 011 | 0 |
| 013 | [UI ergonomics](013-ui-ergonomics/spec.md) | Every timetable as a seven-day week table, readable record lists, the weekly timetables page, the rail under the demo strip, add actions in the header band, one people directory (added 2026-12-04, founder review) | 003, 004, 011, 012 | 0 |
| 014 | [School subdomains](014-school-subdomains/spec.md) | Sign-in and school pages at `https://{slug}.manbitna.com`, with separate browser sessions and existing links preserved | 001, 005, 010 | 0 |
| 015 | [Reliable school workflows](015-school-usability/spec.md) | Reviewed usability fixes for registers, role journeys, family screens, accessibility, recovery and administration on web and Android | 001–005, 009–014 | 0 |
| 016 | [Branded emails](016-branded-emails/spec.md) | Consistent Manbitna emails, school identity for invitations, inbox alerts and school-context sign-in codes | 001, 005, 009, 010, 012, 014 | 0 |
| 017 | [Native iPhone app](017-ios-app/spec.md) | Every school role's Android functions on iPhone: offline registers, notifications, school links, demo build; distribution deferred (added 2026-12-05, founder decision) | 001–016 | 0 |
| 018 | [School directories](018-school-directories/spec.md) | Teachers and employees, direct profile links, and printable office directories | 001–003, 009, 017 | 0 |
| 019 | [Timetables where you look for them](019-timetable-access/spec.md) | The week of any group, teacher, student or room from its own page; teacher reach to pupils' weeks; office draft switch; guardian child switcher; web, Android and iPhone (added 2026-12-09, founder request) | 003, 004, 013, 017, 018 | 0 |
| 020 | [Student cards for QR attendance](020-qr-self-check-in/spec.md) | Teachers and office staff scan school-issued student cards from an active register; office prints cards; flagged guardians are told at the scan (amended 2026-12-12) | 001, 004, 005, 010, 017, 018 | 0 |
| 021 | [School inventory](021-school-inventory/spec.md) | Numbered equipment (tables, computers) with an optional room, condition, retirement and history; office on the web (added 2026-12-11, founder request) | 001, 003 | 0 |
| 022 | [Phone app readiness](022-phone-app-readiness/spec.md) | The UX audit of the Android and iPhone apps: finance screens, Waha office homes, office drawer and search, one header and system Back, web-only functions on the phone, accessibility, adaptivity, performance numbers; target 16 of 16 on the re-audit (added 2026-12-12, founder decision) | 004–006, 012, 017–021 | 0 |
| 023 | [Install a school on Windows and Mac](023-install-school-app/spec.md) | Reopen a school from its own icon, Arabic installation guidance and separate school sessions (added 2026-12-12) | 001, 009, 012, 014 | 0 |
| 024 | [School profile photos](024-profile-photos/spec.md) | Optional student, teacher and staff photos on profiles, creation and invitation forms, and student attendance cards | 001–003, 009, 010, 017, 018, 020 | 0 |
| 025 | [Interactive search](025-interactive-search/spec.md) | Automatically update school search results and action pickers as users type | 001–024 | 0 |
| 026 | [Manbitna MCP server (director role)](026-mcp-server/spec.md) | Remote hosted MCP server with director web-app parity, authenticated via revocable per-membership personal access tokens | 001–006, 010, 012–014, 018–021, 025 | 0 |
| 027 | [Office redesign and student card attendance](027-office-redesign/spec.md) | In progress (web office pages first: shell, Home, Today, late registers, search, session page) · Arabic office screens, dated session attendance and entrance or class scanning on web, Android and iPhone | 001–006, 009–015, 017–020, 024, 025 | 0 |
| 028 | [Mobile school office redesign](028-mobile-redesign/spec.md) | In progress · Android and iPhone navigation, dated registers, scoped late scanning, audience selection and office tasks | 001–006, 009–015, 017–020, 022, 024, 025 | 0 |
| 029 | [Student progress and Qur’an learning](029-student-progress/spec.md) | Memorization marks, repetitions, paired maps, learning units, homework, reports and certificates; web first (amended 2026-12-16) | 002, 003, 004, 012 | 0 |
| 030 | [School suggestion box](030-suggestion-box/spec.md) | Built · Private teacher suggestions and director decisions, with optional staff and guardian access | 001–004, 010, 012, 017 | 0 |
| 031 | [School conversations](031-school-conversations/spec.md) | Built · Group chat, opt-in public notice discussions, moderation, live Cloudflare Durable Object (`SchoolLive`), web, API, Android and iPhone | 001–005, 010, 012, 017 | 0 |
| 032 | [Observability](032-observability/spec.md) | In progress · Structured Worker logs and request-ID correlation, Sentry reporting on Android and iPhone, and production browser error reporting pending deploy | 001, 010, 017 | 0 |
| 033 | [Mobile school hub navigation](033-mobile-school-hub/spec.md) | In progress · phone web matches the apps (2026-12-22); [open findings on the apps](033-mobile-school-hub/checklists/validation.md) and staging Worker CPU pending · Android and iPhone School tab replacing More: search, favourites, five sections filtered by role, one merged Messages destination (announcements, chat, suggestions), Home action cards (added 2026-12-17; supersedes 028 FR-002 More directory) | 017, 025, 027, 028 | 0 |
| 034 | [Google Play release](034-play-store-release/spec.md) | Built · Signed Android release bundle from keys kept outside the repo, a manual CI release job, captioned store screenshots in Arabic, French and English generated from demo screens, store listing text (added 2026-12-19, founder request) | 009, 010, 023, 028, 033 | 0 |
| 035 | [Privacy policy page](035-privacy-policy-page/spec.md) | Draft · Public, versioned privacy policy at /privacy in Arabic, French and English, linked from sign-in and account on web, Android and iPhone and from the Play listing (added 2026-12-19, founder request) | 001, 008, 014, 017, 032, 034 | 0 |
| 036 | [Store reviewer sign-in](036-store-reviewer-sign-in/spec.md) | Built · One fictional reviewer account signs in to the phone apps with a fixed code held only as a secret, so Google Play and App Store reviewers can check the app; off by default (added 2026-12-19) | 001, 010, 034 | 0 |

| 037 | [Mobile push notifications](037-mobile-push-notifications/spec.md) | In progress · Shared push dispatch and mobile preferences for the inventory. Staging device validation pending | 001, 004, 005, 010, 017, 020, 029–031 | 0 |
| 038 | [Guardian presence request](038-guardian-presence-request/spec.md) | Built (local, not deployed); 2026-12-22 amendment "cancel a session from anywhere" built locally, quickstart on phones open · The direction asks guardians to come in, urgent (teacher absent, medical emergency, work finished) or not; answers with arrival time, escalation to a call, hand-over; group request from a cancelled session; guardians see it on Home and the child's page, never in الرسائل (added 2026-12-20, founder request; mockups in `design/mockups/038-guardian-presence-request/`) | 002, 004, 005, 010, 017, 026, 033, 037 | 0 |
| 039 | [Exceptional extra session](039-exceptional-session/spec.md) | Built (local, not deployed) · Teachers and the direction add a one-off session with live conflict checks; the direction is informed, families get a notice and a push; school-editable session types (added 2026-12-20, founder request; amends 003 FR-014/FR-021; mockups in `design/mockups/039-exceptional-session/`) | 003, 004, 005, 010, 017, 026, 037 | 0 |
| 040 | [Student behaviour notes](040-behaviour-notes/spec.md) | Built (local, not deployed) · Teachers write praise, concern or incident notes from the register or student page, to the direction, guardians or both; direction actions; guardian acknowledgement and private reply; corrections as new records (added 2026-12-20, founder request; mockups in `design/mockups/040-behaviour-notes/`) | 002, 004, 005, 010, 017, 026, 033, 037 | 0 |
| 041 | [Notification center and web push](041-notification-center/spec.md) | [In implementation review](041-notification-center/checklists/validation.md) · Direction feed on web, Android and iPhone, with proactive web opt-in and shared preferences. Staging and school-staff validation pending. | 001, 004, 005, 010, 017, 026, 030, 033, 037–040 | 0 |
| 042 | [Fast, trustworthy CI](042-ci-speedup/spec.md) | In implementation, step 1 of 6 | 009, 010, 017 | 0 |
| 043 | [Versioned releases of the phone apps](043-mobile-semver-releases/spec.md) | Built, first release pending · One semantic version per app from git tags; Android and iPhone release jobs with a chosen bump, release pages, iPhone archive command (added 2026-12-22, founder request; replaces the typed version name of 034) | 017, 032, 034 | 0 |
| 044 | [Spotlight search and actions](044-spotlight/spec.md) | Stages 1 and 2 of 3 built (find and start actions; typed dates, amounts and audiences) · Full V3 school search, ranked actions, dates, amounts and audiences on web, Android and iPhone. [Interactive mockups](../design/mockups/044-spotlight/) | 001–006, 010, 012, 017, 025–029, 031, 033, 037–041 | 0 |
| 045 | [Printable documents](045-printable-documents/spec.md) | In progress · Every printable page is a server-built PDF (Cloudflare Browser Run), same on web, Android and iPhone; browser use counted on the operator console (added 2026-12-23, founder request) | 006, 018, 020, 029, 038 | 0 |
| 046 | [One data view for every list](046-data-views/spec.md) | Built · All 64 lists share one layout, search, filters, selection and printing on web, Android and iPhone. [Mockups](../design/mockups/046-data-views/) (added 2026-12-23, founder request) | 011, 012, 013, 015, 017, 018, 038, 045 | 0 |
| 047 | [School activities](047-school-events/spec.md) | Built, gates open · The direction organises trips and other activities: students, supervisors (teachers, staff, guardians), guardian approval, follow-up, printed list and group chats (added 2026-12-24, founder request). [Mockups](../design/mockups/047-school-events/) | 001–005, 017, 031, 037, 041, 045, 046 | 0 |
| 048 | [Pupil and teacher record pages](048-record-pages/spec.md) | In progress · A header band on both records in the apps, teacher editing, and free times as a draggable week (added 2026-12-24, founder request). [Mockups](../design/mockups/048-record-pages/) | 002, 003, 017, 024, 028 | 0 |
| 049 | [Insurance status](049-insurance-status/spec.md) | In progress · Office marks students, teachers and employees as insured; filter and print from the directories and People (replaces form of address there) (added 2026-12-25, founder request) | 002, 003, 013, 018, 026, 046 | 0 |
| 050 | [Email and push for every notification](050-email-notifications/spec.md) | Specified · Every notification can also be emailed, chosen per category, and says what happened. [Mockups](../design/mockups/050-email-notifications/) (added 2026-12-25, founder request). | 005, 037, 038, 039, 040, 047 | Paid email plan, Arabic review |
| 051 | [Simpler navigation](051-simpler-navigation/spec.md) | Built (staging measurements and the moderated test, T061 to T063, remain) · A shorter menu for every role on web, Android and iPhone: 11 entries instead of 22 for the office, four for the others, every other page folded into a tab, a view or «إدارة المدرسة» (added 2026-12-25, founder request). [Mockups](../design/mockups/051-simpler-navigation/) | 012, 018, 027, 033, 041, 044, 046, 047 | 0 |
| 052 | [Audio on scheduled sessions](052-online-course/spec.md) | [Group-based web pilot](052-online-course/quickstart.md) awaiting staging validation. [Approved session redesign](../design/mockups/052-audio-session-redesign/) pending implementation. | 001–004, 010, 012, 017, 019, 037, 041, 046, 050, 051 | 0 |
| 053 | [Operator access to a school](053-operator-access/spec.md) | Planned · Operators open school access themselves (school told, can end it), impersonate any member, console health page; support grants removed (added 2026-12-26, founder request) | 001, 008, 026, 035 | 0 |
| 054 | [Direct messages and findable conversations](054-direct-messages/spec.md) | Built · Staff message any colleague or guardian from wherever they see them; one conversation list, one create button, sectioned group picker (added 2026-12-26, founder request). [Mockups](../design/mockups/054-direct-messages/) | 005, 026, 031, 033, 037, 050, 051 | 0 |
| 055 | [Gradual feature rollout](055-gradual-rollout/spec.md) | Implemented, not released · Release a feature by school, then by teacher, with Cloudflare Flagship; first: 052 live voice (added 2026-12-27, founder request) | 001, 010, 037, 050, 052 | 0 |
| 056 | [Column choices and sorting](056-column-choices/spec.md) | Approved spec · Recommended fields, saved choices on web and phones, optional insurance, three-state table sorting and filter spacing. [Approved mockups](../design/mockups/056-column-choices/) | 001, 017, 045, 046, 049 | 0 |
| 057 | [Invite from anywhere](057-invite-anywhere/spec.md) | Specified · The office invites anyone without an account from wherever they see them, with one short invite form (added 2026-12-27, founder request). [Approved mockups](../design/mockups/057-invite-anywhere/) | 001, 002, 003, 012, 016, 050 | 0 |
| 058 | [Desktop office records](058-office-records/spec.md) | Draft spec · Student and guardian records, inline permissions, contact order, group roster and progress summary. [Approved designs](../design/mockups/058-office-records/) | 002, 003, 012, 027, 029, 046, 049, 056, 057 | 0 |
| 060 | [Read a sheet from a photo](060-sheet-photo-reading/spec.md) | Planned (FR-027 trial gated after Slice 1 before rollout) · One scanner for student cards and sheets; the phone reads the crossed circles of a 061 sheet and a person confirms (split from 061 on 2026-12-29, founder decision). [Approved mockups](../design/mockups/060-sheet-photo-reading/) | 017, 020, 033, 051, 061 | 0 |
| 059 | [Announced absence](059-announced-absence/spec.md) | In progress · A guardian reports, changes or cancels a child's absence; the register, the absent list, Home and the notification center show it (added 2026-12-29, audit issue 173). Built without mockups at the founder's request | 002, 004, 012, 026, 037, 041 | Retention period under Law 18-07 (as 038 G2), Arabic review |
| 061 | [Teachers on paper](061-paper-teachers/spec.md) | Planned · The office prints sheets for teachers who do not use the app and enters them in their name («المتابعة الورقية»); no learning unit is assumed any more (added 2026-12-29, founder request). [Approved mockups](../design/mockups/061-paper-teachers/) | 001–005, 010, 017, 020, 026, 029, 037–041, 045, 046, 051 | 0 |
| 062 | [Business monitoring](062-business-monitoring/spec.md) | Built (DB access execution, wasm32 build, and Grafana Cloud CI apply pending) · Grafana Cloud business metrics (per-school and platform-wide), real-time `ev=biz` domain events, email-only alerts, and OpenTofu dashboards (added 2026-12-30, founder request) | 001–008, 029–032, 037–041, 045, 047, 052–054, 059, 061 | 0 |
| 063 | [Read a sheet from a photo on the web](063-web-sheet-photo-reading/spec.md) | Draft · Extends the web and responsive web scanner (including installed school apps, 023) to read 061 sheets from a live camera, taken photo, or chosen image file entirely in browser memory and populate sheet entry with doubtful-first review (added 2026-12-30). | 023, 027, 060, 061 | 0 |
| 064 | [Public website](064-public-website/spec.md) | Built · Public Arabic, French and English homepage at `manbitna.com` (`/`, `/fr`, `/en`) from the founder-approved Waha 2 design: real fictional-school workflows, paper-friendly onboarding, phone role switcher, 8 palettes, direct demo link and `contact@manbitna.com` forwarding (added 2026-12-31, founder request). [Approved mockups](../design/mockups/064-waha-v2/) | 009, 010, 012, 014, 035 | 0 |
| 065 | [Connect to your school](065-connect-to-school/spec.md) | Built · Full-screen passwordless connect flow on `manbitna.com/connect` handing off via single-use 60-second POST ticket to `{slug}.manbitna.com/connect/enter`, with zero cookies on `manbitna.com` and header/drawer/footer entry points with `#i-school` (added 2026-12-31, founder request). [Approved mockups](../design/mockups/065-connect-to-school/) | 001, 014, 053, 064 | 0 |
| 066 | [Easy timetable changes](066-easy-timetable-changes/spec.md) | Planned · The week is the editor: drag or tap a lesson, answer once or every week, confirm; also from Spotlight and on phones (added 2026-12-31, founder request; amends 003, 013, 019, 037, 038, 039, 044, 050). [Approved mockups](../design/mockups/066-easy-timetable-changes/) | 003, 004, 005, 013, 017, 019, 026, 037–039, 044, 050 | 0 |
| 067 | [Unified weekly timetable and overview](067-timetable-weekly-overview/spec.md) | Built (DB and Playwright CI runs pending) · Restores equal 7-day week overview with cluster cards and on-demand day focus, compact segmented week selector without the verbose range sentence, and unified calendar + 066 editing across school, group, teacher, room, regular, draft, and read-only role timetables (added 2027-01-01, founder request; amends 013, 019, 027, 048, 066). [Approved mockups](../design/mockups/067-timetable-weekly-overview/) | 003, 013, 017, 019, 027, 038, 039, 048, 066 | 0 |
| 068 | [Monthly tuition from billing to reconciliation](068-tuition/spec.md) | [Plan for review](068-tuition/plan.md) · Individual and sibling payments, fee adjustments, credit and refunds, scheduled payer reminders, paper slips and historical reporting. Amends 006 and 050. [Mockups](../design/mockups/068-tuition/) | 001, 002, 006, 007, 009, 010, 012, 017, 022, 026, 029, 037, 041, 045, 046, 050, 056 | 0 |

**031 status (2026-12-16).** Built across PostgreSQL (`0081`), Rust (`domain`, `db`, `app`, `worker`, `devserver`), OpenTofu/wrangler, Web (Askama + htmx + `conversations.js`), OpenAPI 3.0.3, Android, iPhone and demo seed (`VERSION = 17`). Pending before production rollout: the open items in [031's validation](031-school-conversations/checklists/validation.md), including staging Durable Object hibernation/CPU measurements, physical device checks and Arabic school review.

**030 status (2026-12-16).** Built for web, API, Android and iPhone. Pending before rollout: the
open items in [030's validation](030-suggestion-box/checklists/validation.md), including Arabic
review, device checks of the two apps and staging CPU.

**029 status (2026-12-16).** Built for the web (T001–T043). Before rollout: school review of the
Arabic copy and grading rules, the Worker bundle size and A4 printing.

**023 status (2026-12-12).** Implemented school-specific desktop installation for the existing
web app, with an invitation note, first-home setup and sidebar retry. Android and iPhone
show a coming-soon preview until each [store listing is enabled](023-install-school-app/quickstart.md#activate-a-published-app).
Physical Windows and Mac
installation, deployed performance and school review are [pending](023-install-school-app/checklists/validation.md).

**002 status (2026-12-01).** Built on the web, API, database and Android (Jetpack Compose + `:api`
OpenAPI generation): all five user stories (enrolment and guardians, Arabic-tolerant directory
search and two-tap `ACTION_DIAL` call sheet + shared `MbCallSheet`, client-parsed chunked
spreadsheet import with CSV/XLSX parser parity, effective-dated family relationships and desk
verification, student lifecycle and duplicate review, family/office home views), plus the Phase 8
automated polish checks (`students_budget.rs`, `js-budget.spec.ts`,
`no-hardcoded-strings.spec.ts`, Fluent completeness lint, consolidated access matrix review, and
`checklists/validation.md` + `checklists/performance.md`). Pending: the Hyperdrive spike (T008,
waiting on 001 T009), staging Worker CPU measurements (T117), the retention and Law 18-07 legal
gate (T121), Arabic-speaking staff review (T123) and founding-school roster reconciliation (T124).

**004 status (2026-12-01).** Built on the web, API, database, Worker schedule and Android
(Jetpack Compose + Room offline store + WorkManager sync): all seven user stories (teacher absence
reporting/confirmation/amendment and cover coordinator, cover desk with eligibility ranking and
external substitute invitations, offline-first attendance registers with LWW sync protocol and
service worker, office outstanding registers and audited corrections, family attendance visibility
and manual release queue, absent-pupil phone call sheet with separate contact attempts, and daily
vs per-session modes), plus Phase 10 automated polish (`attendance_budget.rs`, `tokens budget` +
`tests/e2e/budget.spec.ts`, `attendance-rtl.spec.ts`, `attendance-headers.spec.ts`,
`checklists/performance.md`, `checklists/validation.md`, `checklists/arabic-review.md`). Pending:
staging Worker CPU measurements (`checklists/performance.md`), Android device/emulator
`connectedDebugAndroidTest` run and Playwright WebKit run (`checklists/validation.md`), and
Arabic-speaking school-user review (`checklists/arabic-review.md`).

**010 status (2026-12-01).** Built on web, API, database, Docker, Android and IaC: the entrance,
copies per visitor, role change, start over and erasure (US1, US2); the one-command local demo,
`docker compose up` (US3); the demo mailbox (US4); dates that fit any day of the visit, the
template coverage check and sample-only imports (US5); things to try (US6); anonymous counts on the
operator console (T050); the Android demo entrance, demo bar and mailbox (T022); the web demo
environment `infra/envs/demo/` and `deploy.yml` `demo` job gated on `INFRA_READY` (T049); and the
local validation record (`checklists/validation.md`, T052). Pending: the web demo budget
measurement once `infra/envs/demo/` is deployed (T051) and the founder's director/staff realism
review (T053). Each later feature adds its demo data in `tools/seed/src/demo/` in its own change
(see [AGENTS.md](../AGENTS.md)); a test fails until it does.

**012 status (2026-12-03).** The Waha style is built on the web (milestone M1): the rail with
sectioned navigation, global search and the signed-in person; the header band with the accent
lattice on every page; the director, administrator, finance, teacher, guardian and student homes;
the register as a focused task with live progress; the office lists as one data table under their summary numbers;
sectioned forms with a form of address on people and staff (migration `0057`); palette previews in
settings; the compact demo strip; and demo data that fills every home block (`D004`). The Android
app (M2) is built in its own session, and Daftar (M3) comes after both are merged. Since 2026-12-12 the
office home and the rail search also come as JSON for the apps (`GET /api/v1/m/{membershipId}/home/summary`
and `/search`, FR-052 to FR-054, built from the same code as the web home and search), and
`cargo run -p tokens -- parity` lists the shell and every home block (FR-055, T087 to T089). Pending:
the founder's showing record (SC-008), the Android and iPhone homes that draw the summary (T083, T084)
and the parity rows turning `built`.

**013 status (2026-12-04).** Built on the web from the founder's review of the same day (approved
mockups in `design/mockups/013-ui-ergonomics/`): every timetable is a seven-day week table, with weekly
rest days shaded and a one-day view with a day switcher on phones, and the demo's Arabic programme
teaches on Saturday; the weekly timetables page shows what is in force, being prepared and scheduled;
attendance and inbox records keep each name and its state on one row, and the office register shows
its state, counts, sender and corrections; add forms open from labelled actions in the header band;
the people page is one directory with a single edit dialog; the rail fits under the demo strip. No
migration. Pending: Android parity (FR-043: week tables, records, header actions and the people
editor in Compose, its own milestone), staging Worker CPU measurements, and the hallway test of
SC-006.

**017 status (2026-12-07).** Planned (constitution 1.7.1: Swift and SwiftUI) and built in part in
`ios/`: project, generated API clients (all six contracts, corrected against the server), tokens,
fonts, icons and strings from the shared sources, the 41 components, the navigation and access port,
sign-in, school and role chooser, role homes, account, demo entrance, the offline register store and
004 sync engine with background sending, the register, inbox, family, student/guardian/import,
staff/timetable/calendar/changes, absence/cover, administration, settings, office attendance and
follow-up screens, the demo bar and mailbox, push registration and link routing; server side the
`apns` device kind and sender, the Apple app-site-association file, the `ios` session client kind
(migrations `0061`–`0062`), the account sessions list (001 FR-010a) and the OpenTofu settings. 419
unit tests, contract tests of every operation the app calls, and the UI journeys V1–V10 (register
offline 20/20, family, office, demo, negative access, accessibility) pass; every screen was run against
the demo school (`checklists/validation.md`). Deferred (`specs/017-ios-app/tasks.md`): ticking the parity
rows (T071), the audit in every UI test file (T077), the fixture-school walk-through (T078), launch
timing (T080), the Arabic review (T081), a CI job for the UI journeys, the APNs spike and device checks (T046, T079: need the Apple Developer membership). Android
follow-ups found while planning: App Links do not list school hosts (014), and
`ANDROID_APP_CERT_SHA256` is not forwarded by `deploy.yml`.

**006 status (2026-12-15).** Built on the web and API: fee schedules and monthly generation, single
charges and opening balances, discounts, waivers and corrections under the school's approval limit,
desk payments with allocation and credit, numbered immutable Arabic A5 landscape receipts with
original/copy and reversal marks, guardian receipt copies and configurable school legal identifiers
(FR-008, FR-009, FR-011; migration `0072`), reversals and refunds, the follow-up of who has not paid,
cash and transfer reconciliation, the home figures, the guardian statement, the JSON API
(`tuition/charges`, `tuition/payers`, `tuition/payments`, `tuition/receipts/{receiptId}`, `statement`)
and demo data (migrations `0065`, `0072` and `D007`). Deferred: server-side PDF generation (Phase R6
spike gate), the Android and iPhone receipt screens (022), and closed periods (007). Pending: the
staging Worker CPU measurement, the physical-printer Arabic review
(`006-family-tuition/checklists/arabic-review.md`) and the reconciliation against the school's own
records (SC-001).

**021 status (2026-12-11).** Built on the web: the numbered list with filters and batch adding, the
item page with moves, retirement, restoration and history, and demo data (migration `0066`).
The JSON API (`/api/v1/m/{membershipId}/inventory`, FR-010, FR-011, contract in
`021-school-inventory/contracts/openapi.yaml`, T011) is built on 2026-12-12. Deferred: the Android and iPhone screens
(FR-012, T012, T013). Pending: the staging Worker CPU
measurement and the Arabic review of the new copy.

**Founding-school pilot** = 001–007, built on the 009 design system (its foundations and core components come first). **Ready for school two** = 008 plus the second-school checks
in every feature's success criteria.

**Deferred (not specified yet)**: online payments, statutory payroll, course content and Qur'an
progress tracking, SMS, consolidated multi-campus reporting. Add them
with `/speckit-specify` when the school asks for them.

## Workflow for each feature

```text
/speckit-clarify   → answer the open questions with the director (updates spec.md)
/speckit-plan      → technical plan, data model, contracts (see docs/Technical-Brainstorm.md)
/speckit-tasks     → ordered, testable tasks
/speckit-analyze   → consistency check across spec, plan and tasks
/speckit-implement → build it
```

Each feature folder contains `spec.md` and `checklists/requirements.md` (the spec quality check
and the list of open questions).
