# Web Route & Asset Contract: Public website (`064-public-website`)

No JSON/mobile OpenAPI endpoint is added or changed. Feature 064 exposes public HTML routes and static assets on the main web surface only.

## 1. HTTP Routes

| Method & Path | Host Scope | Status & Headers | Behaviour |
|---|---|---|---|
| `GET /` | Apex `manbitna.com` (and local non-demo `devserver` with no `SchoolHost`) | `200 OK`, `Content-Type: text/html; charset=utf-8`, standard `http::secure` CSP & security headers | Renders Arabic Waha 2 public website (`<html lang="ar" dir="rtl">`). Zero DB queries. |
| `GET /` | School subdomain `https://{slug}.manbitna.com` (`SchoolHost` present) | `303 See Other`, `Cache-Control: no-store`, `Location: /choose` or `/sign-in` | Unchanged feature 014 behaviour. |
| `GET /` | Demo build (`#[cfg(feature = "demo")]`, `demo.manbitna.com`) | `200 OK` (demo entrance) | Unchanged feature 010 behaviour. |
| `GET /fr` | Apex `manbitna.com` (and local non-demo `devserver`) | `200 OK`, `Content-Type: text/html; charset=utf-8`, standard CSP & security headers | Renders French Waha 2 public website (`<html lang="fr" dir="ltr">`). Zero DB queries. |
| `GET /en` | Apex `manbitna.com` (and local non-demo `devserver`) | `200 OK`, `Content-Type: text/html; charset=utf-8`, standard CSP & security headers | Renders English Waha 2 public website (`<html lang="en" dir="ltr">`). Zero DB queries. |
| `GET /fr/`, `GET /en/` | Apex `manbitna.com` (and local non-demo `devserver`) | `308 Permanent Redirect`, `Location: /fr` or `/en` | Canonical path normalisation. |
| `GET /fr`, `GET /en` | School subdomain `https://{slug}.manbitna.com` | `404 Not Found` | Refused by `school_host::route` allowlist. |

`HEAD` on each `GET` route returns the identical status and headers with an empty body (handled automatically by Axum `get(...)`).

## 2. Document Head & SEO Contract (`GET /`, `/fr`, `/en`)

Each 200 HTML response MUST include:

1. `<html lang="{ar|fr|en}" dir="{rtl|ltr}">`
2. Localized `<title>` and `<meta name="description" content="...">` from `locales/{ar,fr,en}.ftl`
3. `<link rel="canonical" href="{origin_base}{/|/fr|/en}">`
4. `<link rel="alternate" hreflang="ar" href="{origin_base}/">`
5. `<link rel="alternate" hreflang="fr" href="{origin_base}/fr">`
6. `<link rel="alternate" hreflang="en" href="{origin_base}/en">`
7. `<link rel="alternate" hreflang="x-default" href="{origin_base}/">`
8. Open Graph tags (`og:type="website"`, `og:title`, `og:description`, `og:url`, `og:site_name`)
9. `<script type="application/ld+json" nonce="{request_nonce}">` containing valid `SoftwareApplication` schema (`applicationCategory: "EducationalApplication"`, `operatingSystem: "Web, Android, iOS"`, `inLanguage: ["ar", "fr", "en"]`, `offers.price: "0"`, `offers.priceCurrency: "DZD"`)
10. Zero `<meta name="robots" content="noindex">` tags
11. Zero external stylesheet, font, image or script origins (`default-src 'self'` satisfied)

## 3. Static Assets (`static/`)

- `/css/vitrine-art.css` and `/css/vitrine.css`: Waha 2 public colour tokens (`vitrine-art.css`) and logical-property stylesheet (`vitrine.css`: self-hosted `/fonts/*.woff2`, layout, hardware frames, `.preview-layout` single-row filter overlays, responsive `@container vitrine` rules, `#zoom` dialog).
- `/js/vitrine.js`: Progressive client controller (`<= 5 KB` gzipped after `build-static.sh` minification; zero user-facing string literals).
- `/vitrine/sheet.png` and `/vitrine/scan.png`: Approved paper-onboarding illustrations (061 weekly sheet page 2 and 060 phone sheet-reading screen).
- `/vitrine/screens/{name}-{light|dark}.webp`: 58 `@2x` fictional-school product screenshots with zero `.demo-strip` banner.

## 4. Infrastructure Contract (`infra/`)

- `cloudflare_email_routing_rule.contact` in `infra/modules/cloudflare/email_routing.tf`: literal `to` matcher on `contact@${var.zone_name}` forwarding to `coalesce(nullif(var.contact_forward_to, ""), var.privacy_forward_to)` whenever `manage_zone` is true and a destination address is configured.
