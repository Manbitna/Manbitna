# Manbitna · منبتنا Constitution

Manbitna is an Arabic-first operations and communication platform for independent Islamic
schools. The founding pilot is a full-time, in-person school in Algeria; the product is built
so a second, separately owned school can run on it without code changes. These principles
govern every specification, plan, task and line of code in this repository.

## Core Principles

### I. Arabic First, Right-to-Left by Default (NON-NEGOTIABLE)

- Arabic is the primary language of every screen, notification, receipt, export and error
  message. Features are designed and reviewed in Arabic RTL first; other languages (French,
  English) are translations, never the design source.
- Layout, reading order and keyboard/focus order MUST be RTL on mobile and desktop.
- Phone numbers, emails, IDs, amounts and mixed-script names MUST render legibly in their
  natural direction inside RTL text (bidi isolation).
- Names are stored exactly as entered. Search MUST match Arabic with or without diacritics and
  across common letter variants (e.g. أ/إ/آ/ا, ة/ه, ى/ي) without altering stored spelling.
- Digit style (Arabic-Indic or Western) and date display are school preferences and MUST be
  honoured on screen and on printed receipts.
- No user-facing string is hard-coded; all copy goes through the translation layer.
- Receipts, error messages and notifications MUST be checked by an Arabic-speaking school user
  before a feature is considered done.

Rationale: the product's core promise to directors is ease of use in Arabic. Retro-fitting RTL
and Arabic search later is expensive and visibly broken.

### II. One School, One Tenant

- Every record belongs to exactly one school. Every read, write, search, export, file,
  notification and background job MUST be scoped to a single school.
- No feature may read or combine data across schools. Cross-school reporting requires a future,
  explicit agreement and permission model and an amendment to this constitution.
- Platform operators have no standing access to school records. Access requires a
  school-approved, time-limited support grant with a recorded purpose; every access under the
  grant is logged.
- Every feature that stores or returns school data MUST ship with automated tests proving that
  a user of school A cannot read, infer or modify data of school B.

Rationale: the business model is selling to independent schools. One leak between schools ends
that business.

### III. Access Follows Verified Relationships

- A person sees data only through a verified relationship or an explicit grant: guardian → each
  linked child, payer → the charges assigned to them, teacher → current teaching or cover
  assignments, staff → their role in the current school.
- A shared surname, address, phone number or household NEVER grants access by itself.
- Sensitive areas carry separate permissions: tuition, teacher pay/salary visibility, guardian
  contact numbers. Holding one never implies another.
- Ending a role, assignment, guardianship or cover window removes the associated access.
  Access is re-checked when data is read, not only when it was sent.
- A person with several roles or school memberships switches context explicitly; the current
  school and role are always visible.
- Every feature spec MUST state its access boundaries, and every plan MUST include negative
  tests (unrelated child, sibling under another payer, expired substitute, other school).

Rationale: the system holds children's records, family contacts and salaries. The two named
test cases in the product brief (teacher-who-is-a-parent; sibling under a different payer) are
the minimum bar, not the whole bar.

### IV. History Is Preserved, Never Rewritten

- Memberships, assignments, timetable slots, guardianships and agreements are effective-dated.
  A change applies from a date forward; the past stays readable and attributable.
- Submitted attendance registers, taught sessions, sent notices, receipts and payments are
  never edited in place. A correction is a new linked record with actor, timestamp and reason.
- Changes to permissions, balances, pay, attendance, message audiences and exports are written
  to an audit trail (who, what, when, why) that school administrators can review.
- Archiving removes a record from current work lists while preserving authorised historical
  access. Deletion of personal data happens only through the agreed retention/exit process.

Rationale: schools must be able to answer "who changed this, when and why" for a register, a
balance or a teacher's pay, months later.

### V. Money Is a Ledger; Teacher Pay Is Independent of Tuition

- Amounts are stored as exact integers in the school's currency minor unit; no floating point.
- Tuition and teacher pay are separate ledgers with separate permissions. Nothing billed,
  collected, waived or overdue on the tuition side changes a teacher's agreed pay.
- Payments are allocated explicitly to one or more charges; money received before allocation is
  recorded as unapplied credit, never guessed.
- Receipts are uniquely numbered per school and immutable. A reprint keeps the original number.
  A correction is a linked reversal/refund plus a replacement, with reason and actor.
- A closed financial period accepts further corrections only with a recorded approval.
- The pilot records money received and paid outside the platform. Online collection, bank
  payouts and statutory payroll are out of scope until a spec explicitly adds them.

Rationale: the director and finance officer must be able to reconcile cash at month-end and
trust that a statement or receipt is what was actually issued.

### VI. Configured per School, Not Hard-Coded for the Pilot

- Timezone, currency, weekend days, academic terms, teaching days, attendance mode (daily
  register vs per-session), language and digit/date preferences, enabled programmes, local
  labels/vocabulary and branding (name, logo, accent, contacts) are per-school configuration.
- Algeria and Algerian dinars (DA, دج) are the first configuration, not constants in code.
- School-facing surfaces (family portal, invitations, receipts) carry the school's identity;
  Manbitna appears as a small provider endorsement. Marketing and operator surfaces use the
  Manbitna master brand.
- A feature is not done until it works for a second school with different days, terms, fees
  and branding (at minimum in automated tests with a second fixture school).

Rationale: the second customer must be onboarded by configuration, not by a fork.

### VII. Phone-First for Teachers and Families

- Teacher and family journeys (take a register, open a cover session, read and acknowledge a
  notice, reply privately, view a receipt) MUST be completable on a low-to-mid-range Android
  phone, one-handed, over a slow or intermittent connection.
- The office desk (enrolment, timetable, finance) is optimised for a desktop or laptop, but
  every screen remains usable on a phone.
- Push notifications are an accelerator, never the only channel: the inbox always holds the
  notice, and the office can always call the registered guardian.

Rationale: the pilot scorecard requires a teacher to complete a roster on a phone without
founder help, and families mostly use phones.

### VIII. Pilot-First Simplicity

- Build what the founding school's operating day needs, in priority order. Each user story is
  an independently demonstrable slice.
- Prefer entered-and-approved values over automatic calculations until the school's rules are
  confirmed (e.g. teacher pay basis, fee instalment rules).
- Deferred until observed demand: online payments, statutory payroll, course content and Qur'an
  progress tracking, moderated class discussions, SMS, multi-campus consolidated reporting.
- New dependencies, services or architectural layers MUST be justified in the plan's
  Complexity Tracking section.

Rationale: a small team serving one pilot school wins by finishing the school day end to end,
not by breadth.

## Data Protection and Privacy

- The platform processes personal data about minors and their families. Collect only what a
  spec requires; every new personal-data field MUST be justified in its spec.
- Guardian phone numbers and staff contact details are visible only to authorised staff; other
  families never see them, including in message threads, audience previews or exports.
- Exports are scoped to the requester's permissions, logged, and agreed with the school
  (recipients and retention).
- Hosting location, cross-border transfer, retention periods and breach procedures MUST comply
  with the law of each school's country (for the pilot, Algeria's personal-data protection law,
  Law No. 18-07) and are decided in the technical plan before any real school data is imported.
- Demos, tests and sales workspaces use fictional data only. Real school data never appears in
  the repository, fixtures, screenshots or issue trackers.
- Secrets (API keys, tokens, credentials) never enter the repository.

## Development Workflow (Spec-Driven)

- All product and code changes follow Spec Kit: `/speckit-specify` → `/speckit-clarify` (when
  `[NEEDS CLARIFICATION]` markers remain) → `/speckit-plan` → `/speckit-tasks` →
  `/speckit-analyze` → `/speckit-implement`.
- `specs/NNN-name/spec.md` is the source of truth for behaviour. Code that contradicts a spec is
  a bug in the code or requires a spec amendment first; never silently diverge.
- `docs/` holds the original product brief and director materials as background input. When a
  spec and `docs/` disagree, the spec wins and `docs/` is updated or annotated.
- Each plan MUST pass the Constitution Check gate; violations need a written justification in
  Complexity Tracking.
- Required automated tests for any feature touching school data: tenant isolation, role and
  relationship access (including the negative cases in Principle III), audit trail entries for
  corrections, and RTL rendering of the feature's main screens.
- Definition of done includes: acceptance scenarios pass, Arabic copy reviewed, works with the
  second fixture school, no new personal-data field without spec justification.

## Governance

- This constitution supersedes other practices in this repository. Agents and humans alike
  follow it; `AGENTS.md` points every contributor here.
- Amendments are made with `/speckit-constitution`, recorded with a version bump and a dated
  entry, and reviewed by the project owner. Plans and specs affected by an amendment are
  re-checked with `/speckit-analyze`.
- Versioning: MAJOR for removing or redefining a principle; MINOR for adding a principle or
  section or materially expanding guidance; PATCH for wording and clarifications.
- Compliance is reviewed at each plan's Constitution Check and at code review. Unjustified
  complexity or an unjustified principle violation blocks merge.

**Version**: 1.0.0 | **Ratified**: 2026-11-30 | **Last Amended**: 2026-11-30
