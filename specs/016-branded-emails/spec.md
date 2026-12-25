# Feature Specification: Branded emails

**Feature Branch**: `dogganidhal-branded-email-redesign`
**Created**: 2026-12-05
**Status**: Spec and technical plan approved in local Plannotator review on 2026-12-05
**Input**: "we need to redesign emails that we have today, they should use the visual
identity of manbitna and when applies the one of the school for which context the email was sent"

## User Scenarios & Testing

### User Story 1 - Recognise the inviting school (Priority: P1)

An invited staff member or family recognises the school before opening their invitation.
The school's name, logo and catalog colours lead; Manbitna is a small provider endorsement.

**Why this priority**: Invitations establish trust before someone has used the product.
**Independent Test**: Compare invitations for the two fictional fixture schools, with and
without a school logo, and accept each invitation through its existing link.

**Acceptance Scenarios**:

1. **Given** two schools with different identities, **When** their invitations arrive,
   **Then** each shows only its own name, palette, optional logo and configured contacts.
2. **Given** a school without a logo, **When** its invitation arrives, **Then** the existing
   Manbitna open-book mark represents the provider and the school name remains explicit.
3. **Given** images are blocked, **When** the invitation is read, **Then** its school name,
   purpose, acceptance action and expiry remain readable.

### User Story 2 - Recognise the context of a sign-in code (Priority: P1)

Someone requesting a code from a school's validated address receives a code email carrying
that school's identity. A request outside a school receives the uncoloured Manbitna identity.

**Why this priority**: The code should belong visibly to the sign-in the person initiated.
**Independent Test**: Request codes for one fictional account on the Manbitna address and
each fixture-school address; compare identity without changing code verification.

**Acceptance Scenarios**:

1. **Given** a validated school address, **When** a sign-in code is sent, **Then** its email
   shows that school, regardless of which other schools the recipient belongs to.
2. **Given** the Manbitna address or a native sign-in request without validated school
   context, **When** a code is sent, **Then** it shows Manbitna only.
3. **Given** an unknown or closed school address, **When** someone requests a code there,
   **Then** the existing address rejection remains in force.

### User Story 3 - Recognise a school inbox alert (Priority: P1)

A family receiving an opted-in email alert recognises the same school identity as in the
app. The message remains a generic prompt to sign in, never a copy of private school data.

**Why this priority**: Today alerts lack the styling already used by invitations.
**Independent Test**: Deliver opted-in alerts for both fixture schools and open their
existing signed-in notice links; repeat in the demo mailbox.

**Acceptance Scenarios**:

1. **Given** an eligible opted-in recipient, **When** an alert arrives, **Then** its school
   name, palette and optional logo match the sending school and the action opens its notice.
2. **Given** an alert about private school content, **When** its email is read, **Then** it
   contains only school identity, a generic prompt and the existing sign-in-required link.
3. **Given** a demo recipient, **When** an email would be sent, **Then** the same branded
   message appears only in that visitor's mailbox and no real email is sent.

### Edge Cases

- Long Arabic, Latin and mixed-script school names must wrap without colliding with a logo.
- Blocked images or unsupported custom fonts must not hide content or prevent an action.
- School context must not be inferred from an email address, membership list or forwarded host.
- A school identity change between invitation submission and delivery preserves the existing
  invitation snapshot; an inbox alert uses the identity resolved in its existing job context.
- Missing contacts do not produce an empty contact section.
- Delivery retries retain the existing idempotency and changed-request safeguards.

## Requirements

### Functional Requirements

- **FR-001**: All three existing email types MUST share a consistent Manbitna visual language.
- **FR-002**: School invitations and inbox alerts MUST lead with their own school name,
  catalog palette and optional uploaded logo, with a small Manbitna endorsement.
- **FR-003**: Sign-in code emails MUST use school identity only when the requesting address
  has been validated as that school; otherwise they MUST use uncoloured Manbitna identity.
- **FR-004**: Existing brand assets and the current school style MUST be reused. Missing
  school logos MUST leave the school name visible and use the existing provider mark, not
  an invented school logo. No new palette, typeface or school-style setting is introduced.
- **FR-005**: Arabic RTL MUST remain the design source. Existing translations, school
  language and digit preferences MUST be preserved; codes, URLs and contacts MUST remain
  legible in their natural direction.
- **FR-006**: Emails MUST remain usable at a 320-pixel viewport, at 200% text zoom, with
  images blocked and without custom fonts. Normal text MUST meet 4.5:1 contrast, large text
  3:1; actionable links MUST remain keyboard accessible and at least 44 pixels high.
- **FR-007**: Every email MUST retain a meaningful plain-text alternative, existing actions
  and links, expiry information and applicable school contacts.
- **FR-008**: Branding MUST NOT change recipients, account enumeration protections,
  membership verification, notice access checks, consent, quotas, queues or idempotency.
- **FR-009**: Pre-sign-in branding access MUST resolve only one exact nonclosed school's
  public name, palette and logo reference; it MUST NOT expose contacts, people, memberships,
  private records or a usable tenant context.
- **FR-010**: Demo emails MUST use the product rendering and existing mailbox-only ports.
- **FR-011**: Inbox emails MUST retain their existing generic content policy, without
  pupil names, notice bodies, attendance information or attachments. The store sentence of
  [023](../023-install-school-app/spec.md) FR-015 is the one addition (2026-12-25).

### Key Entities

- **Email identity**: Existing public school name, palette and optional logo; provider
  identity when no school context exists. This is presentation, not an access grant.
- **Email message**: Existing recipient, subject, HTML, plain text and idempotency key.
  No new stored messages, personal fields or delivery states.

## Success Criteria

### Measurable Outcomes

- **SC-001**: All three email types show the intended identity for both fixture schools;
  none contains the other school's name, logo or contacts.
- **SC-002**: Every code remains copyable and every existing email action remains usable,
  including when images are disabled and on a 320-pixel phone viewport.
- **SC-003**: Arabic and French examples have no horizontal overflow at phone and desktop
  widths; every normal-text colour pairing meets 4.5:1 contrast.
- **SC-004**: Existing delivery, consent, tenant-isolation and demo-mailbox checks continue
  to pass without changing their expected permissions or recipients.
- **SC-005**: The owner reviews the rendered designs and an Arabic-speaking school user
  reviews any changed Arabic copy before this feature is declared fully approved.

## Assumptions

- Scope is the three emails currently implemented, not future receipts or marketing campaigns.
- The owner approved school-context sign-in branding and one shared layout on 2026-12-05.
- All schools currently render Waha. Future selectable styles are not added by this feature.
- Email-client light/dark handling is native to the client, not a new in-email theme toggle.
- Depends on 001, 005, 009, 010, 012 and 014; their access and delivery contracts remain binding.
