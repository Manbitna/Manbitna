# Implementation Plan: Operator Access to a School

**Branch**: `053-operator-access` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Summary

A platform operator opens a school from the console and then uses the ordinary web app and phone
apps, either as "Manbitna support" or as any member. There are no caps: no maximum duration,
printing and exports allowed, salary and pay visible. The school is told, every request is in its
audit trail under the operator's name, and its managers can end the access. School-approved support
grants are removed.

The whole feature hangs on one idea: **an operator session is an ordinary session that carries an
access**. `app.begin_request` recognises it and builds the usual request context for the chosen
membership. Every page, API route and access policy then works unchanged, and the database
enforces what is specific to operators (still open, read-only, audit actor) in one place.

## Technical Context

**Language/Version**: Rust (Cloudflare Workers), Kotlin (Android), Swift (iPhone)

**Primary Dependencies**: Askama, htmx, tokio-postgres, Jetpack Compose, SwiftUI. None added.

**Storage**: Postgres on Neon; new migrations from `0108`

**Testing**: `cargo test` (domain, access suite, app), Android and iPhone test targets

**Target Platform**: Workers, Android, iOS

**Project Type**: web service with server-rendered pages and two native apps

**Performance Goals**: no extra round trip per request; the access checks and the audit line run
inside `app.begin_request`

**Constraints**: 10 ms CPU and 50 subrequests per request; Arabic first; no data across schools

**Scale/Scope**: a handful of operators; 4 new console screens, 1 support bar and 1 person picker
on each surface; support grants deleted from web, API, assistant, Android and iPhone

## Constitution Check

Checked against version 2.0.0 (uncommitted amendment on this branch).

| Gate | Result |
|---|---|
| I. Arabic first, no hard-coded strings | Pass. New keys in ar, fr, en. |
| II. One school, one tenant | Pass. An access names one school; the context carries only that school. |
| II. Operator access rules | Pass as amended: no maximum duration, exports and salary allowed. |
| III. Access follows relationships | Pass through II, the one exception. Impersonation adds no rule of its own: it is the member's. |
| IV. History is never rewritten | Pass. Audit stays append-only; past support grants are kept. |
| Request context unforgeable | Pass. New context columns are written only by the entry function. |
| New SQL functions revoked from `PUBLIC` | Required in every migration, with `APP_CALLABLE_FUNCTIONS`. |
| Exports "logged, and agreed with the school" | Pass as amended: operator exports are announced by the access notice. |
| Free-tier budgets | Pass. No new round trip on the request path. |
| Demo data and demo mailbox | Required: past accesses seeded, notices go to the demo mailbox. |
| Android and iPhone parity | Required in the same change. |

Post-design re-check: unchanged.

**Open legal point, not a design gate**: an access that never expires, can export, and needs no
school agreement is a wider processing of children's data than today's. The privacy policy changes
with this feature (FR-019); whether that is enough under Law 18-07 has not been checked.

## Project Structure

### Documentation (this feature)

```text
specs/053-operator-access/
├── plan.md
├── research.md
├── data-model.md
├── contracts/
│   ├── database.md
│   └── http.md
├── quickstart.md
└── tasks.md          # /speckit-tasks
```

### Source code

```text
migrations/                 0108+ operator access, support membership, grant removal
crates/db/src/              operator_access.rs (new), context.rs, audit_trail.rs, operator.rs;
                            support.rs shrinks to history reads
crates/app/src/             web/ops.rs, web/support_entry.rs (new), auth.rs, api/operator.rs (new),
                            web/admin/support.rs (becomes the access list), MCP catalog (3 tools out)
crates/app/templates/ops/   moved into the app shell
crates/domain/              ManageSupportGrants becomes ManageOperatorAccess; role `support`
android/, ios/              operator school list, person picker, support bar; grant screens out
tools/seed/src/demo/        past accesses
tests/access/tests/         operator_access.rs (new), support.rs rewritten
```

## Delivery order

Each step is usable on its own and ends green.

1. Console in the app shell (FR-021), plus school health (FR-018). No access changes.
2. Database: accesses, session binding, context, audit trigger, read-only, notices. Access tests.
3. Web: open, pick a person, support bar, school's access list and end button.
4. Remove support grants everywhere.
5. Android and iPhone.
6. Privacy policy version 4, corrected product texts, demo data.

Steps 3 to 6 ship together: the privacy policy must not be later than the feature.

## Risks

| Risk | Handling |
|---|---|
| A page writes on `GET` and now fails under an operator (read-only). | A test walks every `GET` route per role under an access; guard what fails. |
| SQL that reads the caller's role from `memberships` instead of the context treats support as nobody. | Classify the 71 `'director'` comparisons in step 2; "am I" uses the context, "who are" keeps excluding support. |
| The support membership shows up in lists, counts or recipients. | Own role value, excluded by default; tests on people directory, search, audiences, last-manager rule. |
| A member with no account has no `account_id` to put in the context. | Test impersonating one, in both levels, before building the picker. |
| Operator's phone keeps school data after the access ends. | Apps keep impersonated data in memory only and wipe on 401. |
| No expiry means a forgotten or stolen access stays open. | Accepted by the founder for now. The school's notice and end button, and the console's list of open accesses, are what limit it. Adding a maximum later is one column check. |

## Complexity Tracking

| Addition | Why needed | Simpler option rejected |
|---|---|---|
| A `support` membership per school and operator | Plain support writes need an author (FR-012), and a school with no director has nobody to impersonate | Impersonation only: cheaper, but cannot help a school before its first director joins |
