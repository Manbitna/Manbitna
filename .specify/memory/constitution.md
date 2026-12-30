# Manbitna · منبتنا Constitution

Manbitna is an Arabic-first operations and communication platform for independent Islamic
schools. The founding pilot is a full-time, in-person school in Algeria; the product is built
so a second, separately owned school can run on it without code changes. Manbitna is a charity
project: schools never pay for it, and any independent school that adopts it is onboarded free of
charge. There is no subscription, pricing or sales funnel. These principles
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
- **Aggregate business metrics (operator-only)**: anonymous aggregate operational metrics (counts,
  ratios, durations, and currency-tagged exact integer minor-unit ledger totals) scoped by school
  UUID or summed across the platform are permitted for platform operations, pilot scorecard review,
  and capacity planning. These metrics carry no personal data (no names, emails, phone numbers,
  pupil or class labels, free text, or individual person/student IDs) and are never shown to any
  school.
- Platform operators have no standing access to school records. An operator opens access
  themselves; the school's approval is not asked. Each access is for one operator and one school,
  is `read` (see) or `act` (also change records), has a recorded reason and stays open until the
  operator or the school ends it. Opening one takes a fresh sign-in code.
- The director and every person who manages the school are told when an access opens and when it
  ends, and cannot turn that notice off. Any of them can end it at once. If the access and its
  notice cannot be recorded, it does not open.
- During an access:
  - it is checked again on every request;
  - it reads everything in that school, tuition, phone numbers, salary and teacher pay included,
    and may print, download and export it. Such an export is covered by the access notice and is
    not agreed with the school beforehand;
  - every request, change and export is logged with the operator as actor and shown to the school;
  - Principle IV applies to operator changes: corrections are new records, never edits;
  - the operator cannot keep any access after it ends, give a platform operator's account a
    membership, permission or sign-in address in a school, or alter the audit trail.
- **Impersonation**: during an access the operator may act as any one member of that school and see
  and do exactly what that member can, including salary, tuition, phone numbers and private
  messages. With `read` access it only views. What is done shows in the product as done by the
  member; the audit trail MUST record it as the operator impersonating that member. It never
  reaches another school and never lets the operator widen or keep access.
- Every feature that stores or returns school data MUST ship with automated tests proving that
  a user of school A cannot read, infer or modify data of school B.

Rationale: Manbitna is offered to independent schools that trust it with children's records.
One leak between schools ends that trust and the project with it. Support has to be able to unblock
a school without waiting for it, so every access is reasoned, announced, recorded and ended by the school
when it wants.

### III. Access Follows Verified Relationships

- A person sees data only through a verified relationship or an explicit grant: guardian → each
  linked child, payer → the charges assigned to them, teacher → current teaching or cover
  assignments, staff → their role in the current school.
  Operator access (Principle II) is the only access with neither.
- A shared surname, address, phone number or household NEVER grants access by itself.
- Sensitive areas carry separate permissions: tuition, teacher pay/salary visibility, guardian
  contact numbers. Holding one never implies another.
- Ending a role, assignment, guardianship or cover window removes the associated access.
  Access is re-checked when data is read, not only when it was sent.
- A person with several roles or school memberships switches context explicitly; the current
  school and role are always visible.
- One exception, the signed-in Spotlight search: it MAY combine the results and actions of all the
  roles one person holds in the current school, and need not show the school or role. Each entry is
  checked under the role that grants it, an entry from a role other than the active one is labelled,
  and choosing it switches to that role before anything opens. It never reaches another school.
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
  labels/vocabulary and branding (name, logo, contacts, colour palette, style) are per-school
  configuration.
- Algeria and Algerian dinars (DA, دج) are the first configuration, not constants in code.
- School-facing surfaces (family portal, invitations, receipts) carry the school's identity;
  Manbitna appears as a small provider endorsement. Marketing and operator surfaces use the
  Manbitna master brand.
- A school's colours and look come from Manbitna's curated catalog: named two-colour palettes
  (main and accent) and named styles (Waha, the default, and Daftar). Each style defines its own
  typefaces (Waha: Noto Kufi Arabic for headings and figures, IBM Plex Sans Arabic for text;
  Daftar: IBM Plex Sans Arabic). Each palette and style combination is checked once for contrast
  and Arabic rendering, in light and dark. Schools never enter free colours, fonts or styles.
  Inside a school, the Manbitna icon takes that school's palette; outside any school it is
  uncoloured (ink).
- A feature is not done until it works for a second school with different days, terms, fees
  and branding (at minimum in automated tests with a second fixture school).

Rationale: the second school must be onboarded by configuration, not by a fork.

### VII. Phone-First for Teachers and Families

- Teacher and family journeys (take a register, open a cover session, read and acknowledge a
  notice, reply privately, view a receipt) MUST be completable on a low-to-mid-range Android
  phone, one-handed, over a slow or intermittent connection.
- The office desk (enrolment, timetable, finance) is optimised for a desktop or laptop, but
  every screen remains usable on a phone.
- Push notifications are an accelerator, never the only channel: the inbox always holds the
  notice, and the office can always call the registered guardian.
- Every new feature spec MUST assess its communications for mobile push, record which events
  warrant a notification and their intended recipients, or state why none do. Its plan MUST
  account for the resulting notification requirements and existing access and privacy rules.

Rationale: the pilot scorecard requires a teacher to complete a roster on a phone without
founder help, and families mostly use phones.

### VIII. Pilot-First Simplicity

- Build what the founding school's operating day needs, in priority order. Each user story is
  an independently demonstrable slice.
- Prefer entered-and-approved values over automatic calculations until the school's rules are
  confirmed (e.g. teacher pay basis, fee instalment rules).
- Deferred until observed demand: online payments, statutory payroll, course content, moderated
  class discussions, SMS, multi-campus consolidated reporting. Qur'an progress tracking is in
  scope through feature 029 (owner decision, 2026-12-16).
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
- Demos, tests and demo workspaces use fictional data only. Real school data never appears in
  the repository, fixtures, screenshots or issue trackers.
- Secrets (API keys, tokens, credentials) never enter the repository.

## Technology Constraints

Decided by the project owner on 2026-11-30. The team is the owner plus an AI coding agent, so
the stack favours few moving parts, strong compile-time checks and no servers to operate.

**Performance and footprint**

- Lightning-fast and frugal is a requirement: every choice favours the smallest CPU, memory,
  bundle-size and cost footprint that still meets the specs.
- Every API request MUST fit the Cloudflare Workers Free limits: at most 10 ms of CPU and 50
  subrequests. Target for common requests: at most 5 ms of CPU and 5 database round trips.
- Work that cannot fit (push and email fan-out, imports, exports) MUST run through queues in
  small, idempotent chunks, or in the browser.
- Web pages MUST ship at most 30 KB of compressed JavaScript, including htmx, and become usable
  within 2 seconds on a low-end Android phone over a slow mobile connection.
- Signed-in production pages may load Sentry's replay recorder after the page has loaded.
  The recorder is outside the 30 KB budget (owner decision, 2026-12-26, feature 032 FR-045).
- The dedicated 052 voice call page may ship up to 220 KB total, including the media SDK and all
  deferred scripts (owner decision, 2026-12-26). Load the SDK only after the user explicitly starts
  or joins a call. Skip the replay recorder on the call page. Do not preload the media SDK on Home,
  group pages or invitations.
- The Android and iPhone apps MUST each open to a usable home screen within 2 seconds on a
  low-end phone (for iPhone, the oldest supported model), and each download MUST stay under 15 MB.

**Backend**

- Rust, compiled to WebAssembly and run on Cloudflare Workers (`workers-rs`).
- Domain rules (permissions, money, timetable, Arabic normalisation) and SQL access live in plain
  Rust crates with no Workers dependency and are tested natively with `cargo test`. Only a thin
  adapter touches the Workers runtime, so the same crates can run as a native server if the
  project outgrows Workers.
- Go was considered. Rust was chosen because it runs on Workers (no server, no cold start, free
  tier) and its compiler catches more mistakes in money and permission code.

**Data, files and background work**

- PostgreSQL on Neon, reached through Cloudflare Hyperdrive with the `rust-postgres` driver. SQL
  is written by hand; tenant isolation uses row-level security with a per-transaction school
  setting (Principle II).
- Files (logos, imports, exports) in Cloudflare R2. Background and scheduled work in Cloudflare
  Queues and Cron Triggers.

**Clients**

- A web app and a native Android app from day one, and a native iPhone app (feature 017).
  Business logic lives once, in the Rust crates; each client only presents it.
- **Web (chosen for speed)**: HTML rendered by the Rust Worker with Askama templates, htmx for
  in-page updates, and small plain-JavaScript islands only where needed (timetable editing,
  offline register, web push). No front-end framework and no JavaScript build step. Pages call
  the domain crates directly; likely next pages are preloaded with Speculation Rules.
- **Android**: native Kotlin with Jetpack Compose. Registers work offline (stored on the phone,
  synced in the background); push through Firebase Cloud Messaging.
- **iPhone**: native Swift with SwiftUI, iPhone only (on iPad it runs in its iPhone layout).
  Registers work offline as on Android; push through Apple Push
  Notification service behind the same push adapter. The installed web app with web push keeps
  working for iPhones the app does not support.
- **Parity**: the Android and iPhone apps each cover every school role's functions, including school
  administration (invitations, roles, permissions, settings, and enrolment, timetable and finance
  as those features arrive). A function may be web-only only if its plan records why. The
  platform operator console is web-only; it is not a school role.
- **API contract**: the Android and iPhone apps talk to a JSON API described in OpenAPI, written
  before implementation (the `contracts/` of `/speckit-plan`); both clients are generated from it.
- **Translations**: one catalog (Fluent) is the single source of Arabic and other strings for
  the web pages and the Android and iPhone apps.
- Printable documents (receipts, lists, reports, cards) are server-built PDFs: the Worker renders a
  self-contained HTML page and Cloudflare Browser Run (headless Chrome) turns it into the PDF, behind
  one adapter (feature 045).

**Sign-in**

- Every account signs in with a one-time code sent by email; no passwords are stored. WhatsApp
  verification is added only if it can be done at no cost; SMS comes later (feature 001).

**Cost and vendors**

- The pilot runs on free tiers: Cloudflare Workers Free, Neon Free and a free transactional
  email tier. Browser Run starts on its free allowance; the owner pays for it when measured use
  calls for it (decided 2026-12-23, feature 045). The only accepted costs are the one-off Google Play developer registration, the
  yearly Apple Developer Program membership (from feature 017) and the domain.
- Moving any component to a paid plan (the first expected is Cloudflare Workers Paid) is a
  recorded decision in the relevant plan, taken when measured usage approaches a free-plan limit
  (100k requests/day, 100k database queries/day, 10k queue operations/day, email daily caps).
- Vendor-specific APIs stay behind adapters. No vendor feature is adopted without a reasonable
  replacement path.
- Sentry, on its free Developer plan, is an accepted vendor for crash and error reports from the
  Android and iPhone apps (feature 032). It sits behind a `Telemetry` adapter on each platform and
  can be replaced without changing a screen. It also receives masked recordings of web pages that
  hit an error (FR-045).

**Observability**

- The server writes logs through one typed module with fixed fields. A log entry holds numbers,
  identifiers, enum values and route templates; it never holds free text, personal data, SQL,
  bind values or request and response bodies. A test fails the build when a marker value reaches a
  log.
- One exception (decided by the founder, 2026-12-24, feature 032): a request answered 422 also
  writes one diagnostic entry with what was sent (path, query, headers, form or body values,
  including children's and guardians' details) and the messages shown back, so a refused form can
  be debugged. Credentials are never written: passwords, one-time codes, tokens, cookies,
  authorization headers and push keys. No other response writes such an entry. A test proves both.
- Production exports the Worker's logs and traces to the founder's Grafana Cloud (decided by the
  founder, 2026-12-24). The export is whole: it includes the refused-request entry above, with
  children's and guardians' details, and request URLs, with invitation links. No other environment
  exports.
- The server MAY emit fixed-schema domain event log entries (`ev=biz`, `lvl=info`) through the
  typed logging module with closed-enum event names, the school UUID from the request context,
  actor role, surface, mode, and numeric counts or durations only. Free text and personal data are
  forbidden and blocked by the marker-leak test.
- Production, and no other environment or demo build, exports periodic anonymous aggregate business
  metrics over OTLP (`/v1/metrics`) to the founder's Grafana Cloud behind a vendor-replaceable
  exporter port. Grafana Cloud dashboards and email alert rules are declared as OpenTofu code under
  `infra/`.
- The apps and the web app report crashes and errors through a thin adapter to Sentry. Reports are
  scrubbed on the device before sending and are never sent from a demo build. When someone is signed
  in, a report names them by email address, account and membership numbers, school and role (decided
  by the founder, 2026-12-25); it never holds names, phone numbers, pupil or class names, message
  text or what was typed into a form. Project keys are supplied at build time from CI secrets and are
  never committed, except the iPhone app's public key (032 FR-017).
- The Sentry organisation's team, projects, alert rules and keys are declared in OpenTofu like every
  other provider resource.
- Server and app reports meet at the request ID: the server returns its own ID on every response,
  and the apps send a client request ID that the server logs beside it.

**Infrastructure as code**

- Every cloud resource and setting MUST be declared as code with OpenTofu (open source,
  Terraform-compatible) under `infra/`. This covers:
  - the domain `manbitna.com`, registered with Cloudflare Registrar (auto-renew, transfer lock,
    privacy), and its zone (imported) with DNS records;
  - Workers resources and bindings, Hyperdrive, R2, Queues, cron triggers and rate limits;
  - the Neon project, branches, databases and roles;
  - GitHub repository settings, and Actions variables and secrets.
- Changes are planned and applied from CI. Nothing is created or changed by hand in a provider's
  console; a manual fix is followed at once by the matching code change, or reverted.
- One exception: who a release flag targets (its rules, rollout percentages and on or off state)
  MAY be changed in the Cloudflare Flagship dashboard. The flag application, the flags and their
  defaults stay declared in OpenTofu, which MUST NOT undo dashboard targeting. A release flag only
  offers or hides a feature and never grants access. The exception and its runbook are listed in
  `infra/README.md`.
- State lives in a remote backend and is encrypted with OpenTofu state encryption. Secret values
  come from CI secrets and never appear in the repository.
- Environments (at least `staging` and `production`) are separate state with the same modules.
- Application code deploys (the Worker, static files, database migrations) are a separate CI step
  that reads the OpenTofu outputs; they never create infrastructure.
- What no provider can manage MUST be listed in `infra/README.md`, each with a step-by-step
  runbook:
  - account creation and the bootstrap tokens;
  - the email provider's domain verification and API key;
  - the Google Play Console listing;
  - the Apple Developer account, signing certificates and push key, and the App Store Connect
    listing.

**Hosting and the law**

- Free tiers place data outside Algeria (Neon's EU region, Cloudflare's network). Development
  and demos use fictional data only. Before any real school data is imported, the Algerian
  transfer-authorisation question (Law 18-07 as amended by Law 25-11) MUST be settled and
  recorded.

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

**Version**: 2.2.0 | **Ratified**: 2026-11-30 | **Last Amended**: 2026-12-30
