# Feature Specification: Phone app readiness (Android and iPhone UX audit)

**Feature Branch**: `claude/android-office-shell-and-home-6fc84d` (Android), `claude/ios-office-shell-and-home-2c7084` (iPhone)

**Created**: 2026-12-12

**Status**: In progress (Android)

**Input**: A UX audit of the Android and iPhone apps against the web app scored 9 of 16 (accessibility,
performance, theming, platform conformance, adaptivity, each out of 4; performance was not scored).
Founder decision of 2026-12-12: fix every finding and re-audit to 16 of 16. This feature lists the
requirements the audit found missing. It changes no school rule: every rule stays on the server
(017 FR-002). The Android app is built here; the iPhone app follows in the same feature (017 FR-003)
and ticks its own column in `checklists/audit.md`.

## Clarifications

### Session 2026-12-12

- Q: Do receipts come with the finance screens? → A: No. Receipts stay deferred (006 FR-008, FR-009,
  FR-011) because the JSON API has none. Payments are listed on statements without a receipt number,
  as on the web.
- Q: Which roles get the drawer? → A: Director, administrator and finance officer (the office roles).
  Teachers, guardians and students keep the bottom bar (012 R17). The drawer lists the same
  sections as the web navigation (`crates/app/src/nav.rs`) and only what the role may open.
- Q: Does the teacher home change? → A: No. Android's next-session card with the week selector is the
  richer design (audit P1-6). The iPhone app adopts it.
- Q: Where do printable directories open? → A: The web printable page opens in the system share and
  print flow (018 plan: A4 printing is a browser job). No print layout is built natively.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The finance officer has a job (Priority: P1)

A finance officer signs in on the phone, sees what is overdue, opens a family, records the payment
that was handed over at the desk and allocates it. A guardian who pays reads the family statement.

**Independent Test**: Sign in as the demo finance officer; the home shows outstanding, overdue and
collected figures and the five latest payments. Open the follow-up list, filter on overdue, open a
payer and record a payment that clears one charge. Sign in as a guardian who is a payer and open the
statement.

**Acceptance Scenarios**:

1. **Given** a finance officer with the tuition grant, **When** the home opens, **Then** it shows
   only finance blocks (tuition figures, overdue count with a link to the filtered list, recent
   payments) and never a school count.
2. **Given** the follow-up list, **When** the officer filters by status or searches a name,
   **Then** rows show student, payer, outstanding and next due date, largest overdue first.
3. **Given** a payer account, **When** the officer records an amount with a method and a date,
   **Then** the allocation lines are pre-filled oldest due first, any remainder becomes credit, and
   the account shows the new payment.
4. **Given** a guardian who is a current payer, **When** they open the statement, **Then** they see
   charges, payments (reversals marked), credit and balance; a guardian who pays nothing sees no
   statement action.

### User Story 2 - The director's home says what needs a decision (Priority: P1)

The director, administrator and finance officer open the app to the same Waha home as the web: a
school-coloured band with greeting, logo and switcher, then the blocks of 012 US1.

**Independent Test**: Open the director home on the demo school and compare counts and order with
the web home of the same copy.

**Acceptance Scenarios**:

1. **Given** the director home, **Then** it shows, in this order: the decision block (counts, one
   action each, the calm state when empty), today's attendance numbers, the afternoon timeline with
   a "now" marker, group capacity tiles (at most 8), the last announcement with how many families
   have not read it, contracts ending within 120 days, fees figures with recent payments, and the
   quick actions "Enrol student" and "New announcement" (012 FR-021, FR-044 to FR-051).
2. **Given** the home is visible, **Then** it refreshes at least every five minutes and when the app
   returns to the foreground (012 FR-047).
3. **Given** a row that names people or groups and shows fewer than its count, **Then** it says how
   many more there are (012 FR-049).
4. **Given** the finance officer, **Then** only the finance blocks show (012 FR-025).

### User Story 3 - Every area is one tap from anywhere (Priority: P1)

An office user opens a menu from any page and reaches any area they may use, or searches for a
person, group or student.

**Acceptance Scenarios**:

1. **Given** any office page, **When** the menu button is pressed, **Then** a drawer lists the
   sections of the web navigation with only the areas the role may open; choosing one opens it with
   the drawer's page as the new root entry, so Back returns to the home.
2. **Given** the drawer or the home, **When** the user opens search and types, **Then** results
   group students, guardians, staff and groups, each opening its record.

### User Story 4 - Back and headers behave the same everywhere (Priority: P1)

**Acceptance Scenarios**:

1. **Given** any page below a home, **Then** it has one header: back arrow (48 dp, labelled), title,
   optional subtitle and actions. No page shows a full-width Back button or a second school/role bar.
2. **Given** any page, **When** the system Back button, gesture or predictive-back swipe is used,
   **Then** exactly one entry is removed and the previous page shows; on a home the app leaves.
3. **Given** a loading or failure placeholder, **Then** it keeps the same header, so Back still works.

### User Story 5 - Web-only functions reach the phone (Priority: P2)

1. **Inventory (021)**: the office lists, filters, adds, moves, retires and restores items on the
   phone, on the JSON API of the shared contract.
2. **Printable directories (018)**: from the teachers, employees and students lists the office opens
   the web printable page in the system share/print flow.
3. **Notice read tracking (005)**: from the home or a sent notice the office sees who has not read
   it and can remind them, as on the web.

### User Story 6 - Small defects that undermine trust (Priority: P2)

1. **Registers list**: shows "to do" first; a past-dated row names its real date, never "today's
   register"; last week's sent registers come after.
2. **Week views** of a student and guardian open on the next school day, not on the weekly rest day.
3. **Student check-in** explains the flow (scan the code the teacher shows) and says when it is not
   available instead of a title and a duplicate button.
4. **Guardian today line** never shows an empty isolate ("حصة … · ⁨⁩").

### User Story 7 - It works for everyone, on any phone (Priority: P1)

1. **Accessibility**: every role passes a TalkBack walk; every link, row and chip is at least 48 dp;
   labels and roles are set; the app is usable at 200% text; contrast follows the fixed tokens.
2. **Adaptivity**: tablets, foldables, landscape and multi-window use window size classes; no
   stretched phone layouts.
3. **Theming**: light and dark on every role.
4. **Performance**: cold start to a usable home, list scrolling and download size are measured and
   recorded (`checklists/performance.md`).

## Requirements *(mandatory)*

- **FR-001**: Every page below a role home MUST use one header component with back arrow (48 dp,
  labelled "رجوع"), title, optional subtitle and actions (audit P1-4). No full-width Back button.
- **FR-002**: System Back, the back gesture and predictive back MUST remove exactly one navigation
  entry on every page, and a test MUST walk every `SchoolPage` to prove it (audit P1-4).
- **FR-003**: The office roles MUST have a drawer reachable from every page, listing the sections of
  the web navigation the role may open, and a search entry (audit P1-3; 012 FR-015).
- **FR-004**: Search MUST read the school search of the shared contract, group its results and open
  each result's record; it never searches across schools (constitution II).
- **FR-005**: The office home MUST have the school-colour band with lattice, greeting, school logo
  and switcher, and rows with a chevron or an action instead of plain links (audit P1-5).
- **FR-006**: The director and administrator homes MUST show the blocks of 012 US1 with the counts,
  order and calm state of the web (012 FR-021, FR-044 to FR-051); finance officers see finance blocks
  only (012 FR-025); blocks refresh at least every five minutes and on resume (012 FR-047).
- **FR-007**: The Android finance officer MUST have the follow-up list, the payer account, desk
  payment with allocation and the guardian statement on the 006 JSON API (006 FR-006, FR-007, FR-012,
  FR-014). Receipts stay deferred.
- **FR-008**: The Android app MUST offer the office inventory screens of 021 on its JSON API.
- **FR-009**: The Android app MUST open the printable directories of 018 in the system share and
  print flow.
- **FR-010**: The Android app MUST show notice read tracking and reminders (005) from the home and
  the sent notice.
- **FR-011**: The registers list MUST put registers still to do first and label each with its own
  date (audit P2-9).
- **FR-012**: A student or guardian week MUST open on the next school day, using the school's weekly
  rest days (audit P2-10).
- **FR-013**: The student check-in page MUST explain the flow and state when it is unavailable
  (audit P2-12; 020).
- **FR-014**: Layouts MUST adapt to window size classes: compact (phone), medium and expanded
  (tablet, foldable, landscape, split screen) (audit P2-13).
- **FR-015**: A text row that would end in an empty bidi isolate MUST drop the separator and the
  isolate (audit P3-14).
- **FR-016**: Touch targets MUST be at least 48 dp; every icon-only control MUST have a label;
  rows and chips MUST expose a role; the app MUST remain usable at 200% font scale (audit P1-8;
  012 contracts rule 6).
- **FR-017**: The Android download MUST stay under 15 MB; cold start to a usable home and list
  scrolling MUST be measured on the Pixel 8 emulator profile and recorded (audit "performance";
  012 FR-041).
- **FR-018**: Every new string MUST exist in Arabic first, then French and English, in
  `locales/*.ftl`, and the completeness lint MUST pass (constitution I).
- **FR-019**: A feature that adds an Android screen MUST add its iPhone screen in the same change
  (017 FR-003); `cargo run -p tokens -- parity` reports the school pages that differ.

## Success Criteria

- **SC-001**: The re-audit scores 16 of 16 (four criteria out of four) for Android and for iPhone.
- **SC-002**: Every audit finding in `checklists/audit.md` is ticked with its evidence (test,
  screenshot or measurement).
- **SC-003**: On the Pixel 8 emulator every role is walked in light and dark and one tablet profile
  is walked once; screenshots are checked.

## Access boundaries

No new permission. Finance screens need `tuition` (view) and record rights exactly as the API checks
them; the app hides what the role cannot open and the server refuses the rest. The drawer lists only
what `SchoolAccess` allows. Search and inventory use the server's own scoping (one school, constitution II).
