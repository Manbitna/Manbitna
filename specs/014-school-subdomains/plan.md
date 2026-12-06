# Implementation Plan: School subdomains

**Branch**: `dogganidhal-school-subdomains` | **Date**: 2026-12-04 | **Spec**: [014](spec.md)

## Summary

Serve `/{role}/…` on production school hosts. Use the validated host label to dispatch into
existing role handlers. Keep sign-in cookies host-only and keep serving existing apex links.
The Android contract and page design stay the same.

## Technical Context

Rust/Axum on Workers, existing Postgres school and membership records, OpenTofu and Wrangler.
No new dependency. Reuse 001's typed queries, request context, Arabic error pages and the two
fictional fixture schools. The platform origin is deployment configuration, never a forwarded header.

## Constitution Check

- **Isolation/access:** The host limits where a request may go; only `app.begin_request` establishes
  access. Test a nonmember, a dual-school user, an ended role, and foreign invitation and notice
  links. Existing unrelated-child, payer and expired-cover checks stay in place.
- **Privacy/history:** No personal data, edits to identifiers, audit changes or new demo data.
  The pre-login lookup can resolve one exact public school address; it cannot enumerate schools,
  read records, or set a database context.
- **Arabic/parity:** Reuse the existing Arabic sign-in, role chooser and error pages. This is a
  browser address; the native API and the separate demo remain on their configured hosts.
- **Cost:** One wildcard DNS record and one production Worker route; no per-school deployment,
  cache or service. Keep ordinary authorized role pages on their existing database query path.
  Production applies remain manual approvals in CI.

## Project Structure and Implementation Slices

1. **Address and exposure.** Add a forward-only migration to check hostname-safe, nonreserved
   school slugs and resolve a single nonclosed school. Revoke `PUBLIC`, grant the app only the
   lookup, and update the database function allowlist alongside it.
2. **Web routing.** Read the verified request authority in the shared app router, inside the
   normal security-header layer. Match the exact production apex or one school label. Validate
   the host/path before routing. On public pages resolve the address; on role routes reuse the
   existing membership check. Limit the role chooser and sign-in landing to the requested school.
   The signed-in switcher may explicitly link to another of the person's schools on its own host.
   Check invitation school before preview/accept, notice school before reading the notice, and
   school ID before serving a logo. Do not mount operator or native API functions on school hosts.
3. **Links.** Use the configured production origin and the trusted school slug when building new
   invitation and inbox email links. Browser push retains its validated origin-relative path; a
   registration on a school address opens that school. Preserve existing links and Android locators.
4. **Edge routing.** In `infra/` and `tools/deploy/`, install a proxied wildcard DNS record and a
   wildcard route, not a wildcard custom domain. Install more-specific exclusions for the demo,
   staging and mail hosts before the wildcard can take traffic. Keep apex/custom-domain ownership
   unchanged. Verify generated configuration without applying it.
5. **Canonical role paths (2026-12-06).** Dispatch short paths before Axum matches routes, using
   the host's slug and a recognized role segment. Keep the existing protection layer outside
   dispatch. Redirect legacy GET and HEAD with their query intact and accept legacy same-school
   writes for open forms and queued register work. Use a single school-aware formatter for
   outgoing role paths and use the configured origin for the API's web home link. Scope the
   rendering context to each poll using the existing request nonce pattern to keep it isolated
   across concurrent requests. Keep push subscriptions on their existing origin and let the
   offline worker recognize both register path shapes.

**Acceptance:** [Web contract](contracts/web-routes.md) and [quickstart](quickstart.md).
**Rollout:** Apply the slug check before enabling traffic. If an existing slug conflicts, stop
and report it. The same deployment output enables the wildcard and school links; old or disabled
outputs keep links on the apex. Roll back the wildcard route and DNS record through CI; leave the
apex, exact hostnames and existing school records intact.

## Complexity Tracking

No constitution exception. A redirect-only shortcut was rejected because it loses the school's
address after sign-in. See [research](research.md) and [data model](data-model.md).
