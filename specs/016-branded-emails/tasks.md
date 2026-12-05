# Tasks: Branded emails

**Input**: Approved documents in `specs/016-branded-emails/`.
**Tests**: Required by SC-001 through SC-004 and the constitution.

## Phase 1: Setup

- [x] T001 Resolve requirements and obtain spec/plan approval in `specs/016-branded-emails/spec.md` and `plan.md`.

## Phase 2: Foundation

- [x] T002 Extend `tools/brand/src/lib.rs` and `tools/brand/tests/inventory.rs` to publish existing ink and school marks as reproducible static PNGs; update `specs/009-design-system/contracts/brand-assets.md` (FR-004).
- [x] T003 Add shared identity/frame rendering in `crates/app/src/mail.rs` and `crates/app/templates/email/base.html`, preserving the existing Email fields defined in `data-model.md` (FR-001, FR-004 through FR-008).

## Phase 3: US1 - Invitations

**Independent test**: Render both fixture identities with and without logos; existing
acceptance links, expiry, contacts and idempotency remain intact.

- [x] T004 [US1] Extend renderer regressions in `crates/app/src/mail.rs` for actual marks, two schools, escaping, Arabic/French and preserved payloads (FR-002, FR-005 through FR-008).
- [x] T005 [US1] Move `crates/app/templates/email/invitation.html` onto the shared frame, retaining the Invitation identity snapshot defined in `data-model.md` (FR-002, FR-007, FR-008).

## Phase 4: US2 - School-context codes

**Independent test**: Generic codes remain ink; validated school-host codes carry only
that school's public identity, without granting tenant access or changing authentication.

- [x] T006 [US2] Extend `tests/access/tests/school_hosts.rs` for exact public identity, closed/unknown schools and no tenant context, plus `crates/app/tests/us1.rs` for school code requests (FR-003, FR-008, FR-009).
- [x] T007 [US2] Add a forward-only identity function in `migrations/0059_school_email_identity.sql`, its typed wrapper in `crates/db/src/context.rs`, and allowlist entry in `tests/access/src/lib.rs`, following Public code identity constraints in `data-model.md` and `contracts/email-identity.md` (FR-009).
- [x] T008 [US2] Retain public branding during existing host validation in `crates/app/src/school_host.rs` and pass it through `crates/app/src/web/auth.rs` and `crates/app/src/api/auth.rs` to `crates/app/templates/email/sign_in_code.html` via the shared renderer; generic requests remain Manbitna (FR-003, FR-005, FR-008).

## Phase 5: US3 - Inbox alerts

**Independent test**: Opted-in alerts use their sending school's palette/logo and generic
content; demo delivery remains mailbox-only and retries retain existing safeguards.

- [x] T009 [US3] Extend school identity fields in `crates/db/src/inbox/dispatch_scope.sql` and `crates/db/src/inbox/dispatch.rs` from the current job only, following Inbox identity constraints in `data-model.md` (FR-002, FR-008, FR-011).
- [x] T010 [US3] Route `crates/app/src/inbox/delivery.rs` and `crates/app/templates/email/inbox.html` through the shared renderer and extend `crates/app/tests/inbox.rs` and renderer checks; preserve demo mailbox ports and generic content (FR-002, FR-010, FR-011).

## Phase 6: Verification and review

- [x] T011 Run the focused commands in `specs/016-branded-emails/quickstart.md`, render real templates for phone/desktop, check zoom, blocked images, contrast and actual actions; record evidence and unavailable real-client/staging checks there (SC-001 through SC-004).
- [x] T012 Review the final diff through local Plannotator, address findings and record rendered-design/Arabic-review status in `specs/016-branded-emails/quickstart.md` (SC-005).

## Dependencies and execution

T001 precedes all code. T002 and T003 establish the shared frame/assets. T004 precedes
T005. T006 precedes T007/T008. T009 precedes T010. Every story uses T002/T003; no story
depends on another story's behavior. T011 follows all stories; T012 follows verification.

Parallel example for US1: asset inventory tests and renderer test design touch different
files. For US2: database negative-test work can run alongside the shared invitation
presentation. For US3: dispatch field work is independent of code-host integration.
Rendering work shares `mail.rs`, so execute it sequentially rather than create competing edits.

## Implementation strategy

Deliver the shared frame and invitations first, then school-context codes and inbox alerts.
Use current delivery ports and existing tests; add no dependency or new demo sender. No
tenant entity is introduced, so no seed data expansion is needed. Stop for actual review
decisions, never infer approval.
