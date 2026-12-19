# Implementation Plan: Public privacy policy page

**Branch**: `035-privacy-policy-page` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

## Summary

Minimum to publish on Google Play (spec Status line). A public server-rendered page at `/privacy`
in the main web router, so it answers on manbitna.com, school subdomains and the demo. Language from
`?lang=`, then `Accept-Language`, then Arabic. The text is Fluent keys `privacy-*` in
`locales/*.ftl`; the template walks a fixed list of sections and paragraphs, so a missing
translation fails the existing `i18n-export` key check. The page shows version 1 and its effective
date. Android and iPhone add a "Privacy policy" link on the sign-in and account screens that opens
`<web base>/privacy?lang=<app language>` in the phone's browser. The Play listing descriptions end
with the address. `privacy@manbitna.com` forwards to the founder through Cloudflare Email Routing,
created only when the production secret `PRIVACY_FORWARD_TO` is set.

## Technical Context

Rust (axum, Askama) on Workers; Kotlin/Compose; Swift/SwiftUI; OpenTofu (Cloudflare provider 5.27).
No new dependency. Tests: an `app` integration test like `tests/design.rs`; `i18n-export` key test.

## Constitution Check

| Rule | How | Result |
|---|---|---|
| Arabic first, RTL, no hard-coded strings | Arabic default; every sentence a Fluent key; `lang`/`dir` from the translator | Pass |
| One school, one tenant | No school data read; same page on every host | Pass |
| Android and iPhone parity | Same link on the same two screens on both | Pass |
| Infrastructure as code | Email Routing in `modules/cloudflare`; the founder's address is a secret, not in the repo | Pass |
| Free tiers, 10 ms CPU | Static template, no subrequest | Pass |
| Fictional data, no secrets | None | Pass |

## Structure

```text
crates/app/src/web/privacy.rs        route /privacy, language choice, render
crates/app/templates/pages/privacy.html
crates/app/tests/privacy.rs
locales/{ar,fr,en}.ftl               privacy-* keys
android/.../auth/SignInScreens.kt, admin/memberships/MembershipsAndAccountScreens.kt
ios/Manbitna/Auth/SignInView.swift, ios/Manbitna/Account/AccountView.swift
android/fastlane/metadata/android/*/full_description.txt
infra/modules/cloudflare (email routing), infra/envs/production, .github/workflows/infra.yml
```
