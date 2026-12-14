# Feature Specification: School Onboarding

**Feature Branch**: `008-school-onboarding-exit`

**Created**: 2026-11-30

**Amended**: 2026-12-14 (operator school directory and shortcuts)

**Status**: Draft

**Input**: Converted from `docs/Manbitna-Product-Spec.md` sections "A product other schools can
buy" ("From sign-up to exit"), and the "Ready for school two" milestone. Founder ambition: "sell
this to other private religious schools", since replaced by the charity model (Session
2026-12-09): other schools are onboarded free.

## Scope amendment (2026-12-06)

The founder narrowed this feature to two operator needs:

1. As an operator, create a school and invite its director.
2. As an operator, get the school's existing data (if any) into Manbitna.

Everything else in the original draft is deferred and will get its own amendment or feature when
needed: the branded demo workspace for a director considering Manbitna, the go-live checklist and
reconciliation sign-off, term roll-forward, suspension, and export and exit. Subscription
tracking is dropped, not deferred: schools are not billed (Session 2026-12-09). Exit is handled manually
by the founder for now.

## Scope amendment (2026-12-14)

The operator's starting point is the school directory. Prioritise creating a school,
following up on first-director invitations, checking a school's sign-in page and opening the
read-only people view during approved support. School lifecycle changes and bulk actions are
outside this release.

## Clarifications

### Session 2026-11-30

- Q: What export window and deletion terms are offered when a school leaves? → A: 90 days to export, then deletion. (Founder decision 2026-11-30; kept for the deferred exit work.)

### Session 2026-12-06

- Q: Where does the operator create a school? → A: In the web operator console (`/ops/`), the
  same place operators already see schools and usage. Android stays for school people.
- Q: How does existing data come in? → A: Through what the product already has. The roster
  (students, guardians and their links) comes in with the spreadsheet import of feature 002
  (US3, FR-013 to FR-015), run by the school's director or administrator once the director has
  joined. Opening balances come in with feature 006's opening-balance entry (FR-005) when that
  feature ships. The operator does not import into a school: without a support grant the operator
  cannot see school records (feature 001), and the import needs someone who knows the data to
  resolve duplicates.

### Session 2026-12-09

- Q: Do schools pay for Manbitna? → A: No. Manbitna is a charity project (constitution 1.8.0);
  other independent schools are onboarded free, with no subscription, pricing or sales. Founder
  decision 2026-12-09.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Create a school and invite its director (Priority: P1)

A platform operator, in the operator console, fills one short form: the school's Arabic name
(and optional Latin name), its web address label, timezone and currency, and the director's name
and email address. The school is created and the director receives the usual invitation email
with a link to the school's own address. Every other setting (colours, typeface, weekend, terms,
languages) starts from a default the director changes later in the school settings (feature 001).
Until the director accepts, the operator sees the invitation's state on the school page and can
send a new link, to the same or a corrected address.

**Why this priority**: The second school cannot exist without it; today a school can only be
created by hand in the database.

**Independent Test**: As the operator, create a fictional second school; open the invitation email
(the demo mailbox in demo builds); accept it as the director; verify the director lands in the new
school only, that the school is active, and that the operator still cannot open its records
without a support grant.

**Acceptance Scenarios**:

1. **Given** an operator in the console, **When** they submit a valid form, **Then** the school
   exists with those settings, the director's invitation is sent, and the school page shows the
   invitation as sent (or queued when the daily email quota is reached).
2. **Given** the address label is already used, reserved or not a valid hostname label, **When**
   the operator submits, **Then** nothing is created and the form shows the problem on that field,
   keeping what was typed.
3. **Given** the director has not accepted yet, **When** the operator sends a new link (optionally
   to a corrected address), **Then** the previous link stops working and only the new one works.
4. **Given** the director accepts the invitation, **When** they sign in, **Then** they are the
   school's director, the school becomes active, and the operator can no longer send a new first
   invitation.
5. **Given** a signed-in person who is not an active platform operator, **When** they open or
   submit the form, **Then** they are refused and nothing is created.
6. **Given** the operator created the school, **When** they try to open its people or records,
   **Then** access is refused without a support grant (feature 001).

---

### User Story 2 - Bring the school's existing data (Priority: P1)

After the director has joined, the school's existing roster is brought in with the spreadsheet
import that already exists (feature 002 US3): the director or an administrator uploads the file
exported from the old system (or typed from paper registers), reviews the preview, resolves the
flagged rows and confirms. The operator helps on a call; they do not run the import themselves.
Opening balances are entered with feature 006 (FR-005) once it ships.

**Why this priority**: A school will not switch without its students; nothing new needs building
for it, only a clear path.

**Independent Test**: In the fictional second school, the new director imports a sample
spreadsheet through the existing import and sees the students and guardians in the school's
directory.

**Acceptance Scenarios**:

1. **Given** the director has joined, **When** they open the students area, **Then** the import is
   reachable as in feature 002 (no operator step needed).

---

### User Story 3 - Find a school and act from the directory (Priority: P1)

An operator finds a school by name or address label, can focus on pending onboarding or schools
with active support, and reaches the next action directly from the directory.

**Independent Test**: With two fictional schools, find the provisioning school, review its
director invitation, and open the other school's people view after its director grants support.

**Acceptance Scenarios**:

1. **Given** schools with Arabic and Latin names, **When** the operator searches by either name
   or address label, **Then** only matching schools appear and the original spellings are shown.
2. **Given** an operator selects a lifecycle status or active support, **When** they search,
   **Then** the directory applies both conditions, displays the selection, and offers a reset
   when a filter is in use.
3. **Given** a school is provisioning, **When** the operator selects its onboarding shortcut,
   **Then** they land at the first-invitation section and can reissue the invitation if eligible.
4. **Given** school-specific sign-in is enabled and a school is active, **When** the operator
   opens its sign-in shortcut, **Then** they reach that school's public sign-in page.
5. **Given** a school has granted support to the operator, **When** the operator opens its
   people shortcut, **Then** the support view checks the grant, names the school and audits the access.
   If the grant has expired or been revoked, the request is refused.

---

### Edge Cases

- Two schools choose the same name: allowed; their address labels differ.
- The operator double-submits the form: the second submission finds the address label taken and
  creates nothing.
- The director's email is mistyped: the operator sends a new link to the corrected address; the
  old link stops working.
- The invitation expires before the director accepts: the operator sends a new link.
- The director's address already belongs to an account (for example a director of another
  school): accepting joins the existing account, as for any invitation (feature 001).
- The daily email quota is reached: the invitation is queued and sent later, as for any invitation.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Active platform operators MUST be able to create a school from the operator console
  with: Arabic name (required), Latin name (optional), address label (required), timezone and
  currency (required, from the supported lists). All other school settings MUST take defaults that
  the director can change in the school settings (feature 001).
- **FR-002**: The same form MUST name the first director: Arabic name (required), Latin name
  (optional) and email address (required). Creating the school MUST create the director as a person
  of that school with an invited director membership (the role's default permissions) and a pending
  invitation, all in one step: either everything is created or nothing is.
- **FR-003**: The address label MUST follow the school address rules of feature 014 (lowercase
  hostname label, 3 to 40 characters, not reserved, not already used). A refusal MUST name the
  field and keep the typed values.
- **FR-004**: The director's invitation MUST be sent through the existing invitation email
  (feature 016 branding, link on the school's own address per feature 014), with the existing
  daily quota and queueing. Demo builds MUST deliver it to the demo mailbox, never a real sender.
- **FR-005**: The operator's school page MUST show the first invitation's state (queued, sent,
  expired, accepted, revoked) and, while the director membership is still invited, let the operator
  send a new link to the same or a corrected address; the previous pending link MUST stop working.
- **FR-006**: Accepting the first director invitation MUST make the school active. A school still
  waiting for its director stays in its provisioning state.
- **FR-007**: Only active platform operators MAY create schools or send first invitations; anyone
  else is refused and nothing is written. Creating a school MUST NOT give the operator access to
  the school's records (feature 001 support grants still apply).
- **FR-008**: Creating the school and every first-invitation send MUST be recorded in the school's
  audit trail with the operator as actor and the time (Constitution Principle IV).
- **FR-009**: All new screens and messages MUST be in Arabic first (RTL), with French and English,
  and no hard-coded user-facing text.
- **FR-010**: Existing data MUST come in through feature 002's roster import (students, guardians,
  links) and feature 006's opening-balance entry; this feature adds no separate import.

- **FR-011**: Active platform operators MUST be able to search the existing school directory by
  Arabic name (including common letter variants and diacritics), Latin name or address label.
  Search MUST compose with an optional filter for provisioning, active, suspended, closed, or
  the operator's active support. Results MUST show each school's lifecycle status, retain the
  input and selection, and explain when a filtered search finds no schools.
- **FR-012**: The directory MUST provide an onboarding shortcut for provisioning schools, a
  public sign-in link for active schools where school-specific addresses are enabled, and a
  read-only people shortcut for schools currently accessible under the operator's support grant.
  Creating a school MUST remain a primary directory action.
- **FR-013**: The directory MUST use only existing operator metadata. Each invitation or
  support operation MUST retain the existing checks for the selected school (FR-005 to FR-008
  and feature 001 FR-021/FR-022). No bulk operation or new record access is granted.

### Key Entities

- **School** (existing, feature 001): created here in its provisioning state.
- **First director invitation**: an ordinary invitation (feature 001) offering the director role,
  created by the platform (no inviting member) and sent by the operator.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An operator creates a fictional second school and its director joins it, with no
  database access and no founder help, in under 10 minutes.
- **SC-002**: Every access check for the new school stays within that school; the operator sees no
  record without a support grant.
- **SC-003**: The new school's director imports a sample roster with the existing import without
  operator help.

- **SC-004**: With two fictional schools, an operator can find either school with one directory
  search, and go from its result to any available shortcut destination in one activation.

## Assumptions

- Provisioning is operator-assisted; self-serve sign-up is out of scope.
- The operator has checked who owns the school before creating it (outside the product).
- Templates are not needed: defaults plus the director's settings are enough for the next schools.
- Assisted setup and historical data clean-up are services quoted separately, not product features.
- Separately owned schools never share records (feature 001).
