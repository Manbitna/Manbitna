# Validation: Branded emails

## Prerequisites

Use the existing Rust toolchain and local Postgres test setup from `tests/access/`.
Use the repository's existing Playwright installation for local browser previews.
Use fictional fixture schools only; do not send preview emails through a real provider.

## Focused checks

1. Run `cargo test -p app --lib mail::tests` for Arabic/French rendering, escaping,
   image-independent identity, code isolation, school branding and existing payloads.
2. Run `cargo test -p access-tests --test access -- school_hosts:: request_context::` for
   exact-school public branding, closed/unknown lookup, absent tenant context, RLS and
   the EXECUTE allowlist.
3. Run the app's existing school-host, inbox and demo-mailbox integration tests with
   the feature's added cases. Use the existing demo feature flag for mailbox checks.
4. Run `cargo run -q -p brand -- export`, then `cargo run -q -p brand -- check` and the
   generator's existing tests to verify
   reproducible PNG assets and deployable static paths.
5. Run `cargo check -p app` and the existing Worker target check if the wasm target is installed.

## Rendered review

Render actual templates using both fictional school identities, Arabic and French,
generic codes, school codes, invitations and alerts. Check 320/390-pixel phone and desktop
widths, long school names, absent logos/contacts, disabled images and 200% text zoom.

Verify every text/background pair through `design::contrast_ratio`. Use keyboard focus
on acceptance and notice links; confirm their actual existing destinations through the
test app, not live recipient links. Codes must remain selectable left-to-right.

Record browser observations separately from real-client checks. Gmail/Outlook/Apple Mail
and staging Worker CPU measurements are pending unless actually performed.

The owner reviews rendered designs and the final diff through local review. Any changed
Arabic copy additionally needs an Arabic-speaking school user's review.

## Executed local checks

| Check | Result |
|---|---|
| `cargo test -p app --lib mail::tests` | 17 passed |
| `cargo test -p app --test us1 --test inbox` | 18 sign-in/invitation/host tests and 5 inbox tests passed |
| `cargo test -p access-tests --test access -- school_hosts:: request_context::` | 3 school-host and 9 context/privilege tests passed |
| `cargo test -p app --features demo --test demo_mailbox` | 6 passed, including queued notice delivery and no real sender |
| `cargo run -q -p brand -- export` / `check` | 9 new PNG exports; all 69 generated files verified |
| `cargo test -p brand --test inventory` | 13 passed |
| `cargo check -p app` | Passed |
| CI's production and demo `wasm32-unknown-unknown` builds | Passed, including `worker@0.1.0` |
| `git diff --check` | Passed |

Database tests ran against an isolated PostgreSQL 15 cluster with
`MANBITNA_REQUIRE_DB=1`, not the harness's skipped-test fallback. Some HTTP-test database
drops emitted cleanup warnings; this task's isolated cluster was removed after the checks.
The installed compiler was invoked directly to avoid dependency-directory shim lookup.
The Worker linker needed its existing LLVM library directory on `DYLD_LIBRARY_PATH`;
no global tool trust, library installation or provider configuration was changed.

## Browser evidence

Nine actual rendered emails covered Arabic Sidr and French Nour invitations, codes and
alerts, a generic Arabic code, an uploaded-logo fixture, and a long-name invitation with
no contacts. The logo fixture uses existing artwork, not a new school logo.

Chromium checked 27 layouts at 320, 390 and 1280 pixels, 18 cases with all computed text
sizes doubled, and nine cases with image requests blocked. Text ranges stayed inside
the viewport; all 27 normal layouts had zero axe WCAG A/AA violations. No custom fonts
were loaded. The original enlarged code wrapped; the corrected 28-pixel, no-wrap code
remained on one line and selected as exactly `482913`.

| Element | Observed behavior |
|---|---|
| Invitation action | Keyboard reaches the real acceptance anchor with visible native focus; HTTP tests accept a valid fixture invitation and redirect into its school |
| Sign-in code | Browser selection retains six Western digits with images blocked; HTTP tests verify codes and preserve each requested school's role destination |
| Inbox action | Keyboard reaches the real notice anchor; HTTP tests preserve school-host/recipient checks and opening receipts |
| Missing images | School/provider names, purpose, code, expiry and action text remain visible |
| Long names / URLs | Wrap inside 320-pixel layouts; missing contacts leave no empty section |

These are browser and real-router checks, not Gmail/Outlook/Apple Mail observations.
Fictional preview URLs were not treated as live invitation or notice tokens. Screenshots,
the browser driver and its JSON results are retained as session artifacts.

## Local design delivery gate

**PASS for the checked local scope.** This does not constitute owner approval, real-client
approval or a measured staging CPU budget.

### Hard gates

| Rule | Status and evidence |
|---|---|
| R-02 | PASS: rendered copy contains no em dash |
| R-03 | PASS: 27 layouts and 18 double-text-size cases have no escaping text |
| R-17 | PASS: no customer statistics or invented performance numbers |
| R-18 | PASS: no testimonials or people imagery |
| R-23 | PASS: approved existing artwork only; reproducible exports verified |
| R-24 | PASS: no added navigation; existing acceptance and notice destinations retained |
| R-25 | PASS: frame text pairs meet 4.5:1; large-code pairs meet 3:1 across every catalog palette and ink |
| R-26 | PASS: acceptance, code verification and notice opening exercised through real routers |
| R-27 | PASS: static messages need no loading state; missing images/logos/contacts tested |
| R-28 | PASS: no FAQ |
| R-32 | PASS: native keyboard focus checked on every preview action |
| R-33 | PASS: source/templates edited directly; browser state changes used only for testing |
| R-34 | PASS: no in-email theme toggle; client-managed dark mode remains a real-client check |
| R-35 | PASS: native/Worker builds, browser checks and the element evidence above completed |
| R-36 | PASS: no fabricated compliance, security or performance claims |
| R-37 | PASS: approved Waha/Manbitna direction precedes implementation |
| R-38 | PASS: previews use identified fictional fixture data, not customer claims |

### Purpose gates

| Rule | Status and evidence |
|---|---|
| R-01 | PASS: catalog main colours identify the school; no gradients/glows |
| R-04 | PASS: the existing open-book mark identifies the provider |
| R-06 | PASS: Waha Kufi/Plex stacks with native fallbacks; compact code sizing preserves zoom readability |
| R-07 | PASS: warm Waha paper, no background pattern |
| R-08 | PASS: no decorative arrows |
| R-09 | PASS: no badges or duplicate eyebrow |
| R-10 | PASS: no glassmorphism |
| R-12 | PASS: no shadows |
| R-13 | PASS: no glow |
| R-14 | PASS: one message frame, not feature cards |
| R-19 | PASS: static email, no animation |
| R-22 | PASS: no added illustration |

### Liveliness

| Item | Status and evidence |
|---|---|
| Explicit dials | PASS: ENERGY 1 / RHYTHM 1 / MOTION 1 in the approved plan |
| Dial consistency | PASS: predictable shared frame with static content |
| Focal point | PASS: acceptance action, code or notice action leads each body |
| Structural whitespace | PASS: header, action, expiry/contacts and endorsement are separated |
| Deliberate accent | PASS: catalog main colour emphasises the code/action |
| Identity motif | PASS: warm Waha paper, school-coloured book and typographic hierarchy |
| Design read | PASS: audience and visual language recorded before generation in the plan |

### Craftsmanship and quality locks

| Item | Status and evidence |
|---|---|
| C-1 | PASS: palette/layout/type/spacing reasons are recorded in the approved plan |
| C-2 | PASS: existing actions remain functional in real-router tests |
| C-3 | PASS: only identity, message/action, applicable contacts and provider endorsement |
| C-4 | PASS: narrow widths, resizing, blocked images and keyboard use checked |
| C-5 | PASS: no customer claims; fixture previews explicitly identified |
| R-05 | PASS: message-specific bodies, one intentionally consistent shell |
| R-11 | PASS: separate frame, action and code-callout radii; no pill layout |
| R-15 | PASS: existing action-specific Fluent labels retained |
| R-16 | PASS: no added marketing copy |
| R-20 | PASS: actual Manbitna artwork, school palettes and Waha hierarchy |
| R-21 | PASS: existing client-owned email themes, no forced dark default |
| R-29 | PASS: school palette plus shared neutrals, no free colours |
| R-30 | PASS: existing product identity, no imitated external product |
| R-31 | PASS: decision reasons recorded in the plan; zoom refinement backed by screenshots |

## Review and remaining rollout checks

Local Plannotator review titled "Branded email design and code" was approved on
2026-12-05 with no changes requested. Three fictional rendered samples accompanied
the review. Existing Arabic translations were not edited; no separate Arabic-speaking
school-user review has been claimed.
Gmail, classic Outlook, Apple Mail and staging Worker CPU measurements remain pending.
Apply migration 0059 before deploying the new Worker; rollback keeps the harmless public
lookup and restores the previous application. No live email, deployment or merge was performed.
