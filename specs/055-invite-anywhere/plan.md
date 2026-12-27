# Implementation Plan: Invite from anywhere

**Branch**: `055-invite-anywhere` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

## Summary

One shared invite service, one form and one account-state query, used by every place that shows a
person. No schema change. The new server work is a set-based bulk invite and a batched queue send;
the rest is showing state and a button on existing pages, on web, Android and iPhone.

## Technical Context

**Language/Version**: Rust (Cloudflare Workers, Askama, htmx), Kotlin (Compose), Swift (SwiftUI)

**Primary Dependencies**: none new

**Storage**: Postgres on Neon; feature 001 tables, no migration

**Testing**: `access-tests`, `app` tests, Android and iPhone test classes, `tokens -- parity`

**Target Platform**: web, Android, iPhone, director MCP server

**Constraints**: 10 ms CPU and 50 subrequests per request; daily email quota

**Scale/Scope**: a few hundred families and staff per school; 12 places

## Constitution Check

| Principle | How | Result |
|---|---|---|
| I Arabic first | all copy in `locales/*.ftl`, RTL mockup approved | pass |
| II One tenant | existing request context and RLS; no new function | pass |
| III Verified access | `ManageInvitations` re-checked on every action; contacts rule kept | pass |
| IV History | create, resend, revoke and email change already audited | pass |
| V Money | not touched | n/a |
| VI Per school | nothing school-specific | pass |
| VII Phone first | both apps; no push, the invitee has no account | pass |
| VIII Simplicity | no dependency, table, job type or script | pass |
| Workers limits | bulk is chunked and set-based (research R3) | to prove in the bulk task |

Re-checked after design: unchanged.

Required negative tests: another school's person, a teacher, a finance officer, an administrator
without role management, a guardian address without the contacts permission, an inapplicable
permission, a `back` path of another school.

## Project Structure

```text
specs/055-invite-anywhere/   plan.md research.md data-model.md quickstart.md contracts/invite.md

crates/db/src/invitations.rs       account_states, create_many
crates/app/src/people.rs           invite-or-resend, permission check, bulk
crates/app/src/mail.rs             enqueue_many
crates/worker/src/adapters.rs      send_batch
crates/app/src/web/invite.rs       new: the routes
crates/app/templates/components/invite.html   new: form, state chip, row button
crates/app/src/api/admin/people.rs, mcp/catalog.rs
crates/app/src/web/{admin,office,students,inbox}/…   state and button per place
android/…, ios/Manbitna/Pages/…
tools/seed/src/demo/               people in all four states
tests/access/tests/invite_anywhere.rs (+ mod line), crates/app/tests/invite_anywhere.rs
```

**Structure Decision**: existing layout. One new web module and one new template; everything else
extends what is there.

## Slices

Each is usable alone and in the order of the stories.

1. **Core**: state query, invite-or-resend, permission check, access tests.
2. **Web one tap** (story 1): teachers, employees, guardians, guardian rows (layout C), pages,
   People; state chips; undo.
3. **The form** (story 2): replaces the People sheet and the add-employee invitation block.
4. **Bulk** (story 3): `create_many`, `enqueue_many`, summary, selection and header actions.
5. **Remaining places** (story 1 and 4): student lists, group page, search, message picker, absence
   follow-up, notice recipients, home card.
6. **API and MCP**, then **Android**, then **iPhone**. A screen ships on both apps together (017
   FR-003).
7. **Demo data**, Arabic review, checks in [quickstart.md](quickstart.md).

Slices 1 to 3 are a sensible first pull request.

## Risks

- Bulk may not fit the limits at 50 a chunk; the chunk size is the lever.
- Twelve places is a wide diff. Every one uses the same component, and a test per place checks that
  a person without an account can be invited from it (SC-003).
- Android and iPhone do not have all twelve screens; each app gets the control where the screen
  exists, and `tasks.md` lists which.

## Complexity Tracking

None.
