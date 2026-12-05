# Implementation Plan: Branded emails

**Branch**: `dogganidhal-branded-email-redesign` | **Date**: 2026-12-05 | **Spec**: [016](spec.md)
**Status**: Approved in local Plannotator review on 2026-12-05, with no annotations.

## Summary

Give the three existing transactional emails one Askama layout using the existing Waha
neutrals, catalog palette and provider mark. Invitations and inbox alerts lead with their
school. Sign-in codes use only the already-validated SchoolHost, never recipient memberships.
Keep Fluent copy, transports, quotas, consent, access checks and demo ports intact.

## Technical Context

**Language/Version**: Existing Rust workspace, edition 2024.
**Primary Dependencies**: Existing Askama, Axum, Fluent, design crate and brand generator.
**Storage**: Existing Postgres school fields and delivery snapshots; one forward-only
function migration, no new table or school field.
**Testing**: Native cargo tests, database access tests and existing Playwright tooling.
**Target Platform**: Workers plus native devserver; email clients on phones and desktop.
**Project Type**: Transactional email presentation with a limited public branding lookup.
**Performance Goals**: Keep the 10 ms CPU / 50-subrequest ceiling; reuse the public-host
lookup round trip rather than add account-dependent branding queries.
**Constraints**: No new dependency, sender, theme setting, school style or notice content.
**Scale/Scope**: Sign-in codes, school invitations and inbox alerts in production and demo.

## Constitution Check

Pre- and post-design checks pass:

- **Arabic**: Keep Fluent strings and direction, bidi isolation and copyable Western code
  digits. No Arabic copy change is planned; changed copy requires school-user review.
- **Tenant/access**: Add an exact-slug SECURITY DEFINER public identity lookup returning
  only ID, names, palette and logo key. Revoke PUBLIC, grant manbitna_app and update the
  allowlist test in the same change. It sets no context and returns no private records.
  Inbox identity is read within the existing unforgeable school job context.
- **History**: Preserve invitation identity snapshots. Preserve inbox fingerprint rejection
  on changed retries rather than silently resend different content.
- **Configuration**: Use catalog palettes and DEFAULT_STYLE, currently Waha. Daftar is
  not selectable yet; this feature must not introduce a new settings path.
- **Demo**: Reuse existing mailbox-backed ports and two fictional fixture schools.
  No school data is added, so no new seed entities are needed.
- **Platform/cost**: Emails are backend-rendered for every client. No Android contract or
  UI change; native generic sign-in continues to use Manbitna. No provider console action.

## Project Structure

### Documentation

```text
specs/016-branded-emails/
  spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
  contracts/email-identity.md
  checklists/requirements.md
```

### Source Code and Slices

1. **Public branding**: Add the narrow identity function in a new migration and a typed
   wrapper in `crates/db/src/context.rs`. Extend `crates/app/src/school_host.rs` to retain
   this public identity on public routes using its existing exact-host validation. Resolve
   it before handling any recipient address, so branding adds no account-enumeration signal.
   Keep role-route membership checks and logo-school checks unchanged.
2. **Shared rendering**: Add one email base template in `crates/app/templates/email/`.
   Extend the existing email identity/rendering values in `crates/app/src/mail.rs`;
   keep body-specific invitation and code templates. Pass optional validated public
   identity to web sign-in. Generic API sign-in remains provider-branded unless it receives
   the same trusted context; never accept a client-supplied school ID.
3. **Inbox**: Extend `crates/db/src/inbox/dispatch_scope.sql` and the existing claim result
   with school palette and logo fields. Render `inbox.html` through the shared shell using
   that job-scoped identity. Preserve its generic subject, prompt and deep link.
4. **Assets**: Extend `tools/brand` to publish email-sized PNGs of its existing ink and
   school marks into `static/`, using the existing renderer and paths. These are exports
   of approved artwork, not new logo designs. Use absolute URLs built from configured
   origins; school logos use the existing `/logos/` path.
5. **Checks and review**: Extend existing renderer and school-host tests for scoped codes,
   cross-school branding, RTL/LTR, escaping, blocked images and preserved payloads.
   Exercise inbox delivery and demo mailbox checks. Render real templates with fictional
   data for local phone/desktop previews and complete Plannotator diff review.

**Design read**: Transactional school emails for staff and families, in the existing calm
Waha language, ENERGY 1 / RHYTHM 1 / MOTION 1.
**Reasons**: Warm paper and Kufi headings match the app; a school mark/name establishes
context; one code/action is the focal point; spacing separates action from expiry and
contacts; a small provider footer avoids competing with the school. No decorative sections.

**Rendering constraints**: Table layout, inline essential styles, physical direction-aware
alignment, fluid width with a 560-pixel maximum, system Arabic font fallbacks, no script or
inline SVG. The message remains usable when the client ignores custom fonts and images.
Do not add email-client-specific machinery without evidence that the basic template fails.

**Rollout/rollback**: Deploy the forward-only public lookup before the new Worker calls
it. Existing queued invitation JSON remains readable. Rollback the application and keep
the harmless exact-school lookup; no records or IDs are rewritten.

**Acceptance and open gates**: [quickstart](quickstart.md) and
[contract](contracts/email-identity.md). Owner review of rendered designs, native compilation,
database regressions and local diff review remain required. Real-client and staging CPU
checks must be reported as pending if unavailable; do not claim browser previews prove them.

## Complexity Tracking

No constitution exception or new dependency. A shared template avoids three copies of
email styling. A narrow public identity function is necessary because unauthenticated
requests cannot query school rows, and selecting a school from memberships would violate
the approved context rule.
