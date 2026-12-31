# 065 · Connect to your school: mockup notes

Status: **approved, founder, round 2 (2026-12-31)**.

Open `index.html` over HTTP from the repo root (for example `python3 -m http.server 8765`). Fictional schools and people only (`مدرسة النور النموذجية`, `مدرسة السدر`, `أمينة بوزيد`). Review controls at the top of `index.html` are mockup chrome only and are excluded from production.

## Founder feedback, round 1 (decided)

1. Remove the repeated «جرّب منبتنا» button from the top header (keep it once in the hero, and keep «الدخول إلى مدرستي» alone at the end of the header; mobile drawer drops the duplicate «جرّب منبتنا» too).
2. Add the shipped school icon (`#i-school` from `static/icons.svg`) to the «الدخول إلى مدرستي» / «مدرستي» button and footer member trigger.
3. Make sign-in a dedicated full-screen flow (`/connect`, `/connect/code`, `/connect/schools`, `/connect/handoff`), not a modal or bottom sheet.

## Screens drawn

1. Desktop entry points on `manbitna.com`: outlined «الدخول إلى مدرستي» button with `#i-school` icon alone at the end of the header, plus an inline trigger with icon in the footer member banner.
2. Phone web entry point (`390 px`): compact «مدرستي» button with `#i-school` icon beside the `☰` menu, plus «الدخول إلى مدرستي» inside the opened menu.
3. Full-screen `/connect` (email): quiet top bar with back link to `manbitna.com` and locale switcher, uncoloured Manbitna mark, email field (`name@example.com` placeholder), single full-width primary action («إرسال الرمز»), and invitation-only hint.
4. Full-screen `/connect/code` (6-digit code): constant non-enumerating intro, shipped six-box LTR code input (accepts Arabic-Indic digits), single-row action bar («إعادة إرسال الرمز» beside «تأكيد الرمز»), plus the invalid-code error state.
5. Full-screen `/connect/handoff` (single school): school palette badge, host (`nour.manbitna.com`), manual fallback button, and note that no session cookie is stored on `manbitna.com`.
6. Full-screen `/connect/schools` (multiple schools): `.switch-list` / `.switch-row` chooser (`مدرسة النور النموذجية · معلّمة` and `مدرسة السدر · وليّ أمر`) plus the empty state when an account has no active role.
7. Phone full-screen views (`390 px`): `/connect` email and `/connect/schools` two-school chooser with a clean top back link and `48 px` / `72 px` tap targets.

## What the product already gives

- `001`: passwordless email six-digit code sign-in (`request_sign_in_code`, `verify_sign_in_code`), rate limiting, attempt locking, Arabic-Indic digit handling, and the reading-column auth layout (`auth/sign_in.html`, `auth/code.html`, `context/choose.html`).
- `014`: isolated per-school subdomain cookies (`https://{slug}.manbitna.com`).
- `064`: public website at `manbitna.com` (`/`, `/fr`, `/en`) with subtle Waha borders (`#DDD3C2` light, `#3E3730` dark).
- `static/icons.svg`: `#i-school` icon reused for the «الدخول إلى مدرستي» button.
- Android and iPhone apps: email-only sign-in (`SignInFlow.kt`, `SignInView.swift`) that already resolves memberships after code verification.

## Why the six-digit code comes before school lookup

Looking up schools from an unverified email reveals whether an address exists and which school a family's children attend (`001 FR-008`, constitution data protection rules). Sending the six-digit code first keeps the answer identical for registered and unregistered emails. Once verified, the server issues a single-use, 60-second handoff token bound to the chosen school so the visitor lands on `https://{slug}.manbitna.com` already signed in, with no session cookie written on `manbitna.com`.

## Design choices

- Full-screen `/connect` routes need no modal JavaScript, work natively without JS, respect the CSP cleanly, and reuse the exact `auth/` reading column.
- `#i-school` icon directly names the action ("enter my school") without adding decorative arrows.
- Removing «جرّب منبتنا» from the header eliminates visual duplication above the fold and gives returning members a single clear header action.
- Waha tokens and subtle `line-strong` borders (`#DDD3C2` light, `#3E3730` dark) match the approved `064` website.
- Android and iPhone need no new screens because both apps already ask only for an email address and code.
- Action buttons stay on one row (or span full width when alone), never stacked vertically.

## Open product questions

1. Mobile header (`390 px`): keep the compact «مدرستي» button (with `#i-school`) directly visible in the top bar, or place it only inside the `☰` menu? **Recommended:** keep it visible in the top bar (and inside `☰`) so returning parents and teachers do not have to search for it.
2. Single school with multiple roles (for example teacher and guardian at Nour): land on `https://nour.manbitna.com/choose` after setting Nour's cookie, or pick the role on `manbitna.com/connect/schools`? **Recommended:** land on `https://nour.manbitna.com/choose` so school-internal role lists stay inside the school's own host and palette.
3. Platform operator with no school memberships: hand off to `/ops/` or show the no-active-role message? **Recommended:** keep operator sign-in on `/sign-in` directly and do not mention `/ops/` on the public `/connect` flow.

## To put in the 065 spec

- Full-screen routes on `manbitna.com` only: `GET/POST /connect`, `GET/POST /connect/code`, `GET /connect/schools`, `GET /connect/handoff` (with school-host rejection `404` and demo-build exclusion).
- Single-use 60-second handoff token bound to the target school slug, with replay, expiry, and cross-school rejection tests (token issued for school A must fail on school B).
- Per-IP rate limiting and identical responses for registered and unregistered emails (zero-enumeration test).
- Header update on `064` vitrine template: remove header «جرّب منبتنا» CTA, add outlined «الدخول إلى مدرستي» with `#i-school` icon, add inline icon trigger in footer member banner.
- Arabic, French, and English Fluent keys reusing existing `sign-in-*` and `choose-*` copy where exact matches exist.
- No new demo seed tables, push notification events, MCP parity items, or Android/iPhone screens.
