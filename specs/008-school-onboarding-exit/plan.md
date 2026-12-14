# Implementation Plan: School Onboarding

**Branch**: `008-school-onboarding-exit` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)

## Summary

One operator form in the web console creates a school and its first director's invitation in one
database call; the existing invitation email sends it. One button sends a new link. Accepting the
first director invitation activates the school. Existing data uses feature 002's import (nothing to
build).

## Technical Context

- Rust on Cloudflare Workers, Askama + htmx, Postgres on Neon (constitution).
- Reuses: operator console (`crates/app/src/web/ops.rs`, `db::operator`), invitations
  (`db::invitations`, `invitations` table with `created_by` NULL for the platform's first director
  invitation, 0004), invitation email and quota (`crate::jobs`, `crate::mail`, 016 branding, 014
  school host link), `domain::default_permissions`, school address rules (0058 constraints).
- Budget: one form POST = one transaction plus the existing invitation send; within 10 ms CPU and
  50 subrequests.

## Constitution Check

- Arabic first: new strings in `locales/{ar,fr,en}.ftl`, RTL templates from the console's layout.
- One school = one tenant: the operator never enters the school's request context; the new SQL
  functions are `SECURITY DEFINER`, check the operator from the session token, and write only the
  new school's rows. Creating a school grants no record access (support grants unchanged).
- Never rewrite history: a new link revokes the old invitation and inserts a new one; audit events
  `school.created`, `invitation.created`, `grant.created`, `invitation.resent` with
  `actor_kind = 'operator'`.
- New SQL functions revoked from `PUBLIC`, granted to `manbitna_app`, added to
  `APP_CALLABLE_FUNCTIONS` in the same change.
- Demo: the existing template still covers the unchanged school-data tables. Operator routes are
  exposed in demo builds, so their invitation uses `DemoMailer` and the existing mailbox.
  D005 registers the fictional school in existing copy metadata when the first message is stored,
  and preserves platform operator accounts during existing idle cleanup.
- Infrastructure: none.

## Design

### Database (`migrations/0060_operator_school_setup.sql`)

- `app.operator_create_school(p_token_hash bytea, p_school_id uuid, p_slug text, p_name_ar text,
  p_name_latin text, p_timezone text, p_currency text, p_currency_minor_units smallint,
  p_director_person_id uuid, p_director_name_ar text, p_director_name_latin text,
  p_director_name_search text,
  p_director_email text, p_membership_id uuid, p_permissions text[], p_invitation_id uuid,
  p_invitation_token_hash bytea, p_expires_at timestamptz)`: refuses unless the session belongs to
  an active platform operator; inserts the school (`provisioning`, defaults for every other
  setting), whatever minimal rows a school needs to work (for example its campus, as the seed
  does), the director person, the invited director membership (`created_by` NULL), the default
  grants, the pending invitation (`created_by` NULL) and the audit events. `name_search` is computed
  by the existing `db::persons::name_search` helper, preserving Arabic-normalized search without
  rewriting the stored name. Slug problems surface as
  the existing check/unique violations (23514/23505).
- `app.operator_resend_first_invitation(p_token_hash bytea, p_school_id uuid, p_email text,
  p_invitation_id uuid, p_invitation_token_hash bytea, p_expires_at timestamptz)`: operator only;
  school still `provisioning`; the director membership from the platform's first invitation still
  `invited`; updates the person's email when a corrected one is given; revokes any pending first
  invitation; inserts the new one; audits.
- `app.operator_first_invitation(p_token_hash bytea, p_school_id uuid)`: operator only; the latest
  first invitation's state and email for the school page.
- Activation: a narrow invitation-acceptance trigger sets a `provisioning` school `active` when
  the platform's first director membership has become active. It records `school.activated` with
  the director as actor; the existing acceptance function stays unchanged.
- Mail entry: `app.begin_invitation_job(school_id, invitation_id)` verifies the invitation belongs
  to the school. Provisioning is allowed only for its platform-created director invitation.
  Other invitations delegate to unchanged `app.begin_job`; generic jobs retain their existing
  active/suspended restrictions. The new entry is revoked from PUBLIC and app-callable/allowlisted.

### Application

- `GET /ops/schools/new`, `POST /ops/schools/new`: the form (fields of FR-001/FR-002), validation
  with per-field errors keeping typed values, then the invitation send through the same path staff
  invitations use; redirect to the school page.
- `POST /ops/schools/{id}/invite`: send a new link (optional corrected email).
- `GET /ops/schools/{id}`: adds the first invitation's state and the send-again form while the
  school is provisioning.
- Schools list: a "New school" header action.
- The existing invitation quota, queue and delivery consumer are reused. New schools retain the
  database's Arabic/Latin-digit defaults, so their branded invitation uses Arabic and the school host.
  Queue submission failure redirects to the saved school with a localized send-again explanation.
- Forms use existing components, with scoped submit feedback and BFCache reset in `forms.js`.
  Console errors are boxed to avoid the shared `Problem` size lint; HTTP responses are unchanged.

### Demo compatibility (`migrations/demo/D005_operator_school_mailbox.sql`)

- The mailbox admits a provisioning school only for a pending platform-created director invitation
  with the matching recipient and an invited membership. It registers existing `demo_copies`
  metadata and stores the message in one function call; no template records or new tables are added.
- Existing cleanup excludes platform operator accounts from account/session deletion. Setup audits
  otherwise made those service accounts candidates for deletion.
- Demo sign-in and invitation acceptance remain intentionally closed by the existing interceptor.
  Registration occurs on successful mailbox storage, not school creation: a crash or storage failure
  before it leaves the existing startup guard fail-closed until recovery/reset.

### Tests

- `tests/access/tests/operator_school_setup.rs`: operator only (non-operator and revoked operator
  refused, nothing written); atomic create; slug rules; resend revokes the previous link and uses a
  corrected address; accept activates the school; operator still has no record access.
- `crates/app/tests/operator_school_setup.rs`: form render, validation errors keep values, create
  then mail queued (demo mailbox or test sender), resend, refusal for non-operators.

## 2026-12-14 amendment: operator school directory

- Keep the existing operator console entry and its metadata-only query. Match a GET search against
  the two names and slug with the shared Arabic normaliser, and filter by existing lifecycle status
  or usable support grant. A closed school cannot be opened via support. Keep the existing ordering.
- Use the existing web components for the form, status and actions. Offer links to the invitation
  section, to the active school's configured sign-in host and to the existing audited people route
  as applicable. Read the sign-in origin from deployment configuration. Display the selected
  school name on the people view from its existing support request context.
- No new storage or mobile UI is required. The directory uses the existing database calls, with no
  per-school invitation or record lookup. Existing invitation and support handlers still enforce
  permission and auditing, including on direct requests and after grant revocation.
- Check Arabic RTL and translations, name and address matching, combined filters, reset and
  empty results, action eligibility across both fixture schools, refusal of direct cross-school
  access, and grant revocation. Exercise the existing invitation resend and audit assertions.
  The automated scope is platform metadata and approved support. School-role relationships
  (guardian, payer, substitute) are covered by the existing access suites.
