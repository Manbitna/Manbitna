# Web Routes Contract: Connect to Your School (065)

All routes are compiled only when `demo` feature is disabled (`#[cfg(not(feature = "demo"))]`). Demo builds return `404` for every route below.

## Apex Host (`manbitna.com`)

Every `/connect*` response below MUST set `Cache-Control: no-store` and MUST NOT set any `Set-Cookie` header.

| Method & Path | Host Allowed | Request Parameters | Response | Notes |
|---------------|--------------|--------------------|----------|-------|
| `GET /connect` | Apex only (`404` on school host) | Query: optional `lang` (`ar`/`fr`/`en`), optional `email` | `200 OK` HTML (`connect/email.html`) | Language resolution: `lang` query -> `Accept-Language` -> Arabic. Back link targets `/`, `/fr`, or `/en`. |
| `POST /connect` | Apex only (`404` on school host) | Form: `email`, optional `lang`, optional `resend=1` | Valid: `303 /connect/code?email=...&lang=...` (plus `&resent=<ts>` when resending); Invalid email: `422` (`connect/email.html`); Rate limited: `429` | Per-IP rate limiter (`code_limiter`). Store-reviewer excluded from code issuance. Identical response for registered, unregistered, disabled, and reviewer emails. |
| `GET /connect/code` | Apex only (`404` on school host) | Query: `email`, optional `lang`, optional `resent` | With valid `email`: `200 OK` (`connect/code.html`); Missing/invalid `email`: `303 /connect` | Constant non-enumerating intro copy. |
| `POST /connect/code` | Apex only (`404` on school host) | Form: `email`, `code`, optional `lang` | Bad format: `422`; Wrong/consumed: `400`; Expired/locked: `410`; Empty: `200` (`connect/empty.html`); Single school: `200` (`connect/handoff.html`); Multiple schools: `200` (`connect/schools.html`) | Arabic-Indic digits accepted. On single-school handoff, overrides CSP `form-action` to `'self' https://{slug}.{zone}`. |
| `GET /connect/schools` | Apex only (`404` on school host) | Query: optional `lang` | `303 /connect` (preserving `lang`) | Never caches or reveals prior school selection. |
| `GET /connect/handoff` | Apex only (`404` on school host) | Query: optional `lang` | `303 /connect` (preserving `lang`) | Never accepts tickets in query strings. |
| `POST /connect/handoff` | Apex only (`404` on school host) | Form: `grant`, `school`, optional `lang` | Valid: `200 OK` (`connect/handoff.html`, CSP `form-action 'self' https://{slug}.{zone}`); Invalid/expired/replayed/unauthorized: `410 Gone` (`connect/expired.html`) | Consumes single-use grant atomically, mints 60-second school-bound ticket. `grant` is redacted in `invalid_log`. |

## School Subdomain Host (`https://{slug}.manbitna.com`)

| Method & Path | Host Allowed | Request Parameters | Response | Notes |
|---------------|--------------|--------------------|----------|-------|
| `GET /connect/enter` | School host (or single-host dev); `404` on apex when `school_hosts == true` | None | `303 /sign-in` | Safe fallback if a user reloads or opens `/connect/enter` directly. |
| `POST /connect/enter` | School host (or single-host dev); `404` on apex when `school_hosts == true` | Form: `ticket` | Valid: `303` to `/{role}/` (single role) or `/choose` (multiple roles in that school) with `Set-Cookie: __Host-mb_session=...; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=...`; Invalid/expired/replayed/cross-school: `403 Forbidden` (no cookie); Bad `Sec-Fetch-Site`: `403 Forbidden` | Exempt from `is_same_origin` only when `is_same_site` is true (mirroring `053`'s `/support/enter`). `ticket` is redacted in `invalid_log`. |

## Public Website Entry Points (`064` update)

| Location | Desktop (`> 1100 px`) | Phone (`<= 1100 px`, tested at `390 px`) | Target URL |
|----------|-----------------------|------------------------------------------|------------|
| Header end | Outlined `.v-btn.v-btn--secondary.v-header-connect` with school icon + `vitrine-cta-connect` (replaces removed `.v-header-cta` demo button) | Compact `.v-header-connect-short` with school icon + `vitrine-cta-connect-short` beside `☰` | `/connect`, `/connect?lang=fr`, `/connect?lang=en` |
| Mobile drawer (`.v-nav`) | Hidden (nav links inline) | `.v-nav-connect` with school icon + `vitrine-cta-connect` | Same |
| Footer member banner | Inline `.v-footer-connect` link with school icon + `vitrine-cta-connect` | Same (wraps cleanly) | Same |
