# Research: Branded emails

## R1: Reuse the current renderers

**Decision**: Use a shared Askama email base and keep the three message bodies.
**Rationale**: `crates/app/src/mail.rs` already renders invitations and codes from Fluent;
`crates/app/src/inbox/delivery.rs` renders inbox alerts separately. Their transport payload
is already HTML plus plain text.
**Alternatives considered**: Three independent layouts duplicate styling. An email framework
or new sender adds dependencies without solving a missing delivery capability.

## R2: Explicit school context for codes

**Decision**: Extend the validated public SchoolHost with only public branding.
**Rationale**: `school_host.rs` already validates authority and resolves an exact nonclosed
school through `app.school_host_id`. School rows are protected by RLS before sign-in.
Resolve identity in that host check regardless of whether an account exists.
**Alternatives considered**: Membership-based branding would guess the school and couple
email appearance to account existence. An extra query only for existing accounts could
introduce a timing signal. General public school access exposes too much.

## R3: Reuse catalog and assets

**Decision**: Use the generated design crate and extend the existing brand generator's
static PNG exports.
**Rationale**: Waha is `DEFAULT_STYLE`; Daftar is still a preview. Existing school marks
are SVG, unsuitable for many email clients; the installed renderer already generates PNG.
**Alternatives considered**: Invented initial logos lose the open-book identity. Inline SVG
and external stylesheets are commonly stripped. A new school-style setting is out of scope.

## R4: Preserve inbox privacy and retries

**Decision**: Read branding from the existing `job_school` CTE and keep delivery consent,
generic prompt and fingerprint handling.
**Rationale**: The job already resolves current school and live recipients in one scope.
HTML is already included in the retry fingerprint, so changed identity may correctly cause
an existing retry to be skipped as `request_changed`.
**Alternatives considered**: A new branding cache or an independent school query adds
moving parts. Including notice content would violate 005 FR-026.

## R5: Email resilience

**Decision**: Fluid presentation tables, inline essential styles, explicit text identity,
system-font fallbacks, actual links and light-first colours.
**Rationale**: The existing invitation renderer uses this email-safe approach. Client theme
controls are outside the email; a theme toggle inside a message has no legitimate function.
**Alternatives considered**: Reusing the app's CSS requires unsupported external styles.
Browser previews alone are not proof of Outlook or Gmail rendering.
