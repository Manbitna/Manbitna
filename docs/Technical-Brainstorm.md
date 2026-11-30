# Manbitna: technical brainstorm

**Status**: discussion draft, 2026-11-30. Nothing here is decided. Once decided, choices go into
the constitution (a "Technology constraints" section, v1.1.0) and into each feature's
`plan.md` / `research.md` through `/speckit-plan`.

---

## 1. What the specs force on the architecture

| Requirement (spec) | Technical consequence |
|---|---|
| One school = one tenant; sell to other schools (001, 008) | Multi-tenant SaaS with isolation enforced in the database, not only in app code |
| Access by relationship: guardian→child, payer→charge, teacher→group, substitute→session (001–007) | A central authorisation module with relationship tables, checked on every read |
| Never rewrite history; corrections with actor/time/reason (constitution IV) | Effective-dated tables, correction records, append-only audit log |
| Parent app with push; teachers on phones (005, 004) | One native mobile app (iOS + Android) with push; office on desktop web |
| Registers on a weak classroom connection (004 FR-016) | Offline queue for attendance marks on the phone |
| Unique receipt numbers, no gaps; reversals; period close (006, 007) | Ledger with integer money, gapless per-school counters, locked periods |
| Arabic first; search without diacritics; Hijri; digit preference (001, 002) | Arabic normalisation in search, ICU messages (Arabic has 6 plural forms and gendered wording), bidi-safe UI and PDFs |
| Printed Arabic receipts (006) | Server-side PDF rendering with real Arabic text shaping |
| Algerian personal-data law (constitution) | Hosting location is a legal decision; design for regional deployments |

## 2. Recommended shape: a modular monolith

One backend, one database, modules that mirror the specs. No microservices: one developer plus
agents, one pilot school.

```text
┌──────────────────────────┐   ┌──────────────────────────┐
│ Mobile app (one app)     │   │ Office web app           │
│ guardians · students ·   │   │ director · admin ·       │
│ teachers                 │   │ finance · operator       │
│ offline attendance queue │   │ desktop-first, RTL       │
└────────────┬─────────────┘   └────────────┬─────────────┘
             │       typed API (OpenAPI)    │
┌────────────┴──────────────────────────────┴─────────────┐
│ API: modules = specs                                     │
│ identity · records · timetable · attendance · inbox ·    │
│ tuition · pay · onboarding   + policy (authz) + audit    │
├──────────────────────────────────────────────────────────┤
│ Worker: push, reminders, PDF receipts, imports, exports  │
└────────────┬─────────────────────────────────────────────┘
             │
   PostgreSQL (row-level security, exclusion constraints,
   trigram search, job queue)  +  object storage (logos, PDFs, exports)
```

## 3. Stack options (decision 1)

### Option A: TypeScript everywhere (recommended default)

- **Monorepo**: pnpm workspaces + Turborepo: `apps/api`, `apps/web`, `apps/mobile`,
  `packages/domain` (money, Arabic normalisation, permissions), `packages/i18n`,
  `packages/contracts`.
- **API**: Node LTS with NestJS (one module per spec, guards for the policy layer) and Drizzle or
  Kysely (typed SQL that still lets us write RLS policies, exclusion constraints and triggers by
  hand).
- **Contracts**: zod schemas → OpenAPI → typed clients for web and mobile. These are the
  `contracts/` that `/speckit-plan` produces.
- **Web**: React + Vite SPA (TanStack Router/Query). The office app sits behind a login, so it
  needs no server rendering. The marketing site is a separate static site.
- **Mobile**: Expo (React Native) with Expo Router, `expo-notifications`, SQLite for the offline
  attendance queue, and EAS Build for the stores.
- **Jobs**: pg-boss, a queue stored in Postgres, so there is no Redis to run.
- **Why**: one language across three apps. Validation, money formatting, Arabic search
  normalisation and translation strings are written once and shared. Agents are very strong in
  this stack.

### Option B: Rails 8 API + Expo

- Rails 8 (API mode; Hotwire is possible for the office web), Solid Queue, Pundit policies,
  `acts_as_tenant` + Postgres RLS, rails-i18n (Arabic plural rules built in). Expo app as in A.
- **Why**: very fast for admin and workflow-heavy apps, strong conventions, and close to the
  Doctolib stack (Rails + React). The cost is two languages and less shared code with the app.

### Options considered and not recommended

- **Supabase/Firebase-style backend-as-a-service**: fast start, but the ledger and the
  relationship-based permissions end up scattered across database functions and edge
  functions. Hosting location is also fixed by the vendor, which clashes with section 5.
- **Microservices**: no benefit at this scale (constitution VIII).
- **PWA only, no store app**: possible as a stopgap. But on iPhone, web push requires
  "add to home screen", and the brief promises a downloadable parent app.

**Decision rule**: choose the stack the main builder is fastest in. If no strong preference, go
with A.

## 4. Cross-cutting design (valid for either stack)

### 4.1 Tenancy

- Shared database and schema. Every table has `school_id NOT NULL`.
- Postgres row-level security on every school table. The API sets
  `SET LOCAL app.school_id = …` per transaction. The app's database role has no `BYPASSRLS`.
  A bug in a query then returns nothing instead of another school's data.
- Composite foreign keys include `school_id`, so a row can never point at another school's row.
- Tenant-isolation tests run against two fixture schools in CI (constitution II).
- **Regional deployments ("cells")**: the same code is deployed once per legal region (e.g. an
  Algeria cell and an EU cell). A school lives in exactly one cell. This keeps data residency
  open without per-school databases.

### 4.2 Authorisation

- One `policy` module answers `can(actor, action, resource)` from relationship tables:
  `guardian_links`, `payer` flags, `teaching_assignments`, `cover_assignments`,
  `permission_grants`, `support_grants`.
- Queries go through policy-aware repositories (e.g. `studentsVisibleTo(actor)`). Access is
  re-checked on read, never cached in a token.
- An **access matrix test** is generated from a table of roles × resources × relationship
  cases. It includes the named negative cases: sibling under another payer, teacher-who-is-a-parent,
  expired substitute, other school.
- No external authorisation service (OpenFGA, SpiceDB) for now; that is overkill for the pilot.

### 4.3 History and audit

- Effective dating uses a `valid_during daterange` column, plus exclusion constraints so the
  same student cannot have two overlapping memberships in one group.
- Corrections are new rows linked to the original (`corrects_id`, `reason`, `actor_id`).
  Submitted registers, receipts and payments are never updated.
- An append-only `audit_events` table is written in the same transaction as the change. Its
  database role can only `INSERT`.

### 4.4 Timetable

- Recurring slots are expanded into dated **sessions** when published. Attendance, cover and
  exceptions attach to sessions, so later slot edits never touch the past.
- Postgres exclusion constraints block double-booking at the database level:
  `EXCLUDE USING gist (school_id WITH =, teacher_id WITH =, during WITH &&) WHERE (status <> 'cancelled')`
  (and the same for room and group).
- Sessions store the school's local date and time plus the timezone, and are converted to
  timestamps when expanded.

### 4.5 Money

- `bigint` amounts in the currency's minor unit. No floats anywhere.
- A small double-entry journal sits underneath, with accounts per payer (receivable, unapplied
  credit) plus cash, transfers and discounts. Charges, payments, allocations and receipts post
  journal entries. Balances are sums, so reconciliation and month-end come almost for free.
- **Gapless receipt numbers**: one counter row per school, locked with `SELECT … FOR UPDATE` in
  the payment transaction. Postgres sequences leave gaps on rollback, which the spec forbids.
- **Period close**: a closed period rejects new entries dated inside it unless they carry an
  `approval_id` (enforced by a trigger).
- Teacher pay is a separate set of tables with a separate permission. There is no foreign key
  between tuition and pay (constitution V).

### 4.6 Arabic

- **Search**: a normalisation function strips diacritics (U+064B–U+065F, U+0670) and tatweel
  (U+0640), and unifies أ إ آ ٱ → ا, ة → ه, ى → ي, ؤ → و, ئ → ي. It feeds a generated column
  with a `pg_trgm` index for fuzzy matching. The original spelling is kept as entered. Latin
  spelling gets its own indexed column.
- **Translation**: ICU MessageFormat (FormatJS or i18next-ICU). Arabic has six plural
  categories and gendered wording ("ابنك/ابنتك"), which is why spec 002 records the student's sex.
- **Digits**: CLDR defaults Maghreb Arabic (`ar-DZ`) to Western digits (12000), while the
  director brief's PDF uses Arabic-Indic digits (١٢٠٠٠). So the school setting must be explicit
  (`numberingSystem: 'arab' | 'latn'`) and applied everywhere, including PDFs.
- **Hijri**: shown with `Intl.DateTimeFormat(…, { calendar: 'islamic-umalqura' })`, for display
  only. Algeria sets Ramadan and Eid by moon sighting, so computed Hijri dates can be off by a
  day. Never base business logic on them.
- **RTL**: a `dir="rtl"` root and CSS logical properties only (`margin-inline-start`, never
  `margin-left`). Names, phone numbers, IDs and amounts are wrapped in `<bdi>` or
  `unicode-bidi: isolate`. React Native: `I18nManager.forceRTL(true)` by default.
- **Fonts**: the Noto Arabic and Kufi fonts already in `demo/source/assets` are OFL-licensed,
  so they can be bundled in the app and embedded in PDFs.
- **PDF receipts**: HTML rendered to PDF in headless Chromium with the same fonts. Common PDF
  libraries (pdfkit, jsPDF) shape Arabic badly.

### 4.7 Mobile app, push and offline use

- One store app for guardians, students and teachers. The invitation decides the school and
  role, and the navigation follows the active role (spec 001).
- Push goes through Expo Push (FCM/APNs). The payload holds only a notice ID and generic text
  (spec 005 FR-010).
- Huawei phones sold without Google services receive no FCM push. The inbox and phone calls
  still cover them, which is consistent with constitution VII. Measure how common this is in
  the pilot.
- **Offline use is limited to attendance**: today's rosters are cached. Marks are queued in
  SQLite with idempotency keys and synced when the connection returns. The UI shows
  "sent to school ✓" or "waiting for network".

### 4.8 Sign-in (ties to the open question in spec 001)

- **Staff**: phone or email plus password. Two-step verification for director and finance.
- **Guardians**: suggested pilot default is an **invitation QR code or code handed over at the
  office**, then a PIN or passkey on the device. This costs nothing and fits an in-person
  school. SMS one-time codes can be added for recovery once costs and delivery in Algeria are
  checked.
- Use a maintained auth library; never hand-roll password or token handling.

### 4.9 Files, operations and observability

- S3-compatible object storage in the same region for logos, imports, exports and PDFs, served
  through short-lived signed links.
- Structured logs that contain no personal data, and error tracking hosted in the same region.
- Daily encrypted backups plus point-in-time recovery. Restore is rehearsed every term.
- CI on GitHub Actions: unit tests, access matrix, tenant isolation, ledger invariants, and
  Playwright end-to-end tests.

## 5. Hosting and the law (decision 2, needs a lawyer)

- Algeria's personal-data law, **Law 18-07 (2018), amended by Law 25-11 of 24 July 2025**,
  supervised by the ANPDP. Per secondary sources, transfers of personal data abroad require
  **prior ANPDP authorisation**, with limited exceptions. Unauthorised transfer is a criminal
  offence. Processing must also be declared or authorised. This must be checked against the
  official text with an Algerian lawyer.
- This is children's and families' data. Each school is the controller and Manbitna is the
  processor, so a data-processing agreement is needed with each school.
- **Options**: (a) host in Algeria with a local provider (check reliability, backups and
  support); (b) host in the EU (France or Germany, low latency to Algiers) after ANPDP
  authorisation; (c) cells: Algerian schools in Algeria, others where their law requires.
- **Suggestion**: build and demo on any cloud with fictional data. Design for cells from day one.
  Decide pilot hosting before importing any real school data, as the constitution already
  requires.

## 6. Testing strategy

- Two fixture schools in every test run:
  - **مدرسة السدر**: Algeria, DA, Fri–Sat weekend, Western digits.
  - **A fictional second school**: e.g. France, EUR, Sat–Sun weekend, Arabic-Indic digits,
    different terms and branding.
- An access matrix and tenant-isolation suite are mandatory for every feature that touches data.
- Ledger property tests: allocations never exceed payments, balance = charges − discounts −
  allocations, and receipt numbers are gapless.
- A Playwright end-to-end test of the "operating day" storyline (absence → cover → attendance →
  notice → acknowledgement → payment → receipt → month-end), mirroring the demo tour.
- RTL screenshot tests of each role's home screen, plus an Arabic search test set covering
  diacritics and letter variants.

## 7. Delivery slices

1. **Registers on phones**: 001 (staff roles, invitations), 002 (manual enrolment), 003 (groups,
   timetable), 004 (attendance, cover). The school stops using paper registers.
2. **Families connected**: 001 (guardian sign-in), 005 (inbox, push, acknowledgements).
3. **Money**: 006 (charges, payments, receipts), 007 (pay, month-end close).
4. **School two**: 008 (provisioning, demo workspace, roll-forward, export).

## 8. Decisions needed

1. **Stack**: A (TypeScript everywhere) or B (Rails + Expo)? Which is the builder fastest in?
2. **Mobile**: store app from slice 1 (recommended) or a PWA until slice 2?
3. **Hosting jurisdiction**: Algeria, EU with ANPDP authorisation, or cells? Who is the legal
   contact?
4. **Guardian sign-in**: office-issued code + PIN (recommended) or SMS one-time code?
5. **Receipt printer** at the desk: A4/A5 office printer, or a thermal receipt printer?
6. **Team**: solo developer + agents, or more people? This affects how much convention to
   impose.

## 9. Turning this into Spec Kit artifacts

1. Record decisions 1–4 with `/speckit-constitution`, adding a "Technology constraints"
   section (v1.1.0).
2. Run `/speckit-clarify` on 001, then `/speckit-plan` on 001 with this document as input. The
   plan's `research.md` records each choice with its alternatives.
3. Repeat per feature in the order of section 7.
