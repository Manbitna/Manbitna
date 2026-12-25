# Implementation Plan: Install a school on Windows and Mac

**Branch**: `codex/022-install-school-app` | **Date**: 2026-12-12 | **Spec**: [023](spec.md)

## Summary

Offer the existing school web app as an installable window. Give each school a recognisable
launcher and keep 014's school root as its only start address. Provide installation help
in the member's language. The browser manages the local app and the server continues
to enforce every access decision.

## Technical Context

| Area | Decision |
| --- | --- |
| Runtime | Rust 2024, existing Axum router on Cloudflare Workers, Askama, Fluent, CSS and small plain JS |
| Storage | Existing public school projection and logo store, one browser-local introduction flag per origin and tab-local dismissal |
| Testing | Rust router and access suites, brand inventory, Playwright, real Windows and Mac installs |
| Targets | Current Edge and Chrome on Windows and macOS, Safari on macOS 14+ |
| Budget | ≤10 ms CPU and ≤50 subrequests per request, target ≤5 ms and ≤5 DB trips on common requests. ≤30 KB compressed JS per page including htmx. Usable within 2 s on low-end Android over slow mobile. |
| Scope | Two read-only resources, invitation copy, homes, sidebar and account. No schema, new dependency, native app, deployment or infrastructure changes. |

## Constitution Check

| Gate | Before research | After design |
| --- | --- | --- |
| I, VI – Arabic and school identity | Required | Fluent ar/fr/en, RTL and keyboard review, two different schools and fallback assets |
| II, III – isolation and access | Required | Public 014 lookup only for assets. Unchanged 001 verified contexts for protected reads. Test cross-school denial, unrelated child, sibling under another payer, expired substitute, revoked role and local sign-out. |
| IV, V – history and money | Unaffected | No mutations, corrections or new ledger operations. Existing authorisation and audit paths remain in force. |
| VII, VIII – phones and simplicity | Required | Desktop-only offer, no native screens, no new service. Check mobile regressions, script size and latency. |
| Privacy, demo and costs | Required | Fictional fixtures, no personal data collection, no sender or new stored school data. Preserve generic demo, operator and staging entry. Free-tier measurement before release. |

Design passes both gates. Measurements, live browser checks and Arabic-speaking review
remain release work. No constitutional exception or complexity waiver is needed.

## Project Structure

### Documentation (this feature)

[Research](research.md) records the approach and alternatives. [Data model](data-model.md)
defines the transient fields. [Contract](contracts/desktop.md) covers browser discovery
and controls. [Quickstart](quickstart.md) defines validation. [Tasks](tasks.md) orders delivery.

### Source Code (repository root)

| Area | Files and responsibility |
| --- | --- |
| School identity | `crates/app/src/school_host.rs`, `layout.rs`, `web/mod.rs` and new `web/install.rs` select the scoped layout and serve the contract. Reuse the public projection, with at most one optional bounded logo fetch per resource. |
| Artwork | `tools/brand/src/lib.rs` generates `static/brand/install/` PNGs. Preserve generic manifest and favicons. |
| UI | `crates/app/templates/layouts/`, `homes/`, `account/sessions.html`, shared install partial, `crates/app/src/web/account.rs`, `locales/`, `static/js/install.js` and `static/css/components.css`. Render only in eligible contexts. |
| Checks | `crates/app/tests/`, `tools/brand/tests/`, existing `tests/access/tests/` modules and `tests/e2e/`. Use the real school router for host eligibility and a rendered test fixture for prompt simulation. |

## Onboarding amendment · FR-010 and FR-011

Use the existing school-host routing decision when composing invitations for members
and first directors. Default older queue payloads to no hint. Keep a single activation
action. Render the introduction after role selection on the first eligible home. A
fixed origin-local flag avoids storing account data or adding server calls. Reuse
the current account setup from a compact sidebar link above the person card outside
the scrolling navigation. Keep the installation script off unrelated pages. Test
translations, scope, repeated visits, mobile and standalone suppression, keyboard
focus, absence of storage, budgets and both directions. The original access and
release gates still apply.

### Store artwork · FR-014

Serve unmodified localized vendor badges as same-origin images on phone home and
Account cards. Reserve space for each mark, retain its aspect ratio and use the
existing platform and release checks. Show the upcoming status in the localized
text above the unlinked badge. Test loading, accessible names, link state and small
screens in all three languages. No new script, dependency or data collection.

## Native discovery amendment · FR-012 and FR-013

Keep the existing native clients and verified invitation links unchanged. As in 017,
store submission and release are separate work. Use reviewed source configuration
for each published listing, disabled by default, with the existing Android package
and a positive numeric Apple listing ID. No live availability probe or new dependency.
Render store actions only inside the validated school home and account components.
Before publication render a translated, disabled coming-soon control without a URL.
Distinguish preview and release introductions using separate origin-local flags.
Select the platform locally, reuse the introduction preference and suppress referrers.
Include only available store names in school invitation copy. Test both platforms
and missing listings using fictional fixtures. The existing constitution checks apply.

## Store sentence in notification emails · FR-015

`crates/app/src/mail.rs` gets one helper that returns the sentence for the published listings,
or nothing in demo builds. Invitations and `render_inbox_alert` both use it, with the existing
`email-invitation-*` store strings, so no new translation is needed. `email/inbox.html` prints it
under the link, muted; the plain text puts it before the link, which stays last. No schema, queue, recipient or dependency
change. Until a listing is published the email is unchanged.

## Delivery and release

1. Establish host isolation and generate trusted fallback art. Cover negative routes before promotion.
2. Deliver a single-school launch through browser menus plus home and account entry points.
3. Enhance setup with a one-use direct prompt, browser guidance, dismissal and retry.
4. Verify two simultaneous installs, access changes, scope exits and refreshed branding.
5. Check every platform pair, shared computers, performance and the next-day return trial.
   Hold release on any school mix-up or failed mandatory check.

Rollback removes the promotion and restores generic discovery without changing the school
root or sessions. An icon already on a computer can continue to open the existing school
address. The user controls its removal.
