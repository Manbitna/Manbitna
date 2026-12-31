# Research: Public website (`064-public-website`)

## R1. Host-aware routing on `/`, `/fr` and `/en`

- **Decision**: In `crates/app/src/web/vitrine.rs` (merged into `web::routes()` when `not(feature = "demo")`), handle `GET /`, `GET /fr`, `GET /en`, `GET /fr/` and `GET /en/`:
  - On `GET /`: check `parts.extensions.get::<SchoolHost>()`. When `Some(_)`, preserve feature 014's exact root redirect (`303 See Other` with `Cache-Control: no-store` to `/choose` when a local session cookie is present, else `/sign-in`). When `None` (apex `manbitna.com` and non-school local `devserver`), render the Arabic public website (`200 OK`, `lang="ar"`, `dir="rtl"`).
  - On `GET /fr` and `GET /en`: render the French (`lang="fr"`, `dir="ltr"`) and English (`lang="en"`, `dir="ltr"`) public website (`200 OK`). On school subdomains, `school_host::route` already rejects any path outside its `public_or_account` allowlist with `404 Not Found`, so `/fr` and `/en` never answer on `https://{slug}.manbitna.com`.
  - On `GET /fr/` and `GET /en/`: return `308 Permanent Redirect` to `/fr` and `/en`.
  - In `#[cfg(feature = "demo")]` (`demo.manbitna.com`), `demo::routes()` continues to own `/` unchanged.
  - Keep `/sign-in` itself operational on the main host so `/ops` platform operators and existing localhost Playwright suites continue to sign in without change, while the public website displays zero login forms or `/sign-in` links and directs school members to their school subdomain or mobile app.
- **Rationale**: Satisfies FR-001 and FR-002 with zero database queries on public hits, zero impact on school subdomains or demo builds, and zero regression on operator sign-in or localhost test harnesses.
- **Alternatives considered**:
  - Redirecting `/` to `/ar`: rejected because the approved mockup canonicalizes Arabic at `https://manbitna.com/` (`x-default` and `ar` both point to `/`).
  - Blocking `/sign-in` on apex `manbitna.com`: rejected because platform operators sign in on `manbitna.com/ops` via `/sign-in` (`crates/app/src/web/ops.rs`) and non-subdomain local Playwright suites authenticate through `http://localhost:8787/sign-in`.

## R2. Server-rendered Askama + Fluent catalog + progressive JS island

- **Decision**: Put every user-facing string (SEO title, meta description, JSON-LD description, skip link, nav items, hero copy, section headings, tab labels, captions, image alt text, onboarding steps, palette names, commitments ledger, FAQ questions and answers, closing card, footer guidance, and button `aria-label`s) into `locales/{ar,fr,en}.ftl` under the `vitrine-*` prefix. Render the full active language page server-side in `crates/app/templates/pages/vitrine.html`, including all tab panels (inactive panels carry `hidden` and `<img loading="lazy">`) and pre-rendered `.preview-layout` filter bars. Pair it with a tiny plain-JavaScript controller `static/js/vitrine.js` (~2 KB gzipped) for tab switching, arrow-key roving `tabindex`, `iPhone` / `Android` platform toggling, 8-palette preview toggling, light/dark theme toggling (`localStorage` key `mb_vitrine_theme` holding only `"light"` or `"dark"`), mobile menu disclosure, and `<dialog id="zoom">` image enlargement.
- **Rationale**:
  - Satisfies Constitution Principle I (zero hard-coded UI strings; single Fluent source of truth checked by `cargo run -p i18n-export` and `cargo test -p i18n`).
  - Rendering language routes as real server HTML links (`/`, `/fr`, `/en`) avoids shipping a 65 KB multi-language JS dictionary to browsers, keeps JS ~2 KB gzipped (far under the 30 KB limit), gives search engines complete indexable HTML per language, and works even before or without JS execution.
  - Keeping tab panels in the server-rendered DOM lets `vitrine.js` toggle `hidden` and `aria-selected` in place without destroying button elements, naturally preserving focus and scroll position.
- **Alternatives considered**:
  - Shipping the mockup's client-side `renderVitrineHTML()` JS renderer: rejected because it embeds hard-coded strings in JS (violating Principle I), renders an empty `<div id="panes">` without JS (harming SEO and noscript resilience), and ships ~18 KB of redundant string templates.

## R3. Strict Content-Security-Policy compliance

- **Decision**: Serve the public website under `http::secure`'s standard CSP (`default-src 'self'; script-src 'self' 'nonce-{nonce}'; style-src 'self' 'nonce-{nonce}'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'`):
  - Drop the mockup's external Google Fonts `<link>` (`Figtree` and `JetBrains Mono` from `fonts.googleapis.com`, which were only loaded for the excluded review toolbar and Flat Document comparison). Waha 2 uses self-hosted `Noto Kufi Arabic` and `IBM Plex Sans Arabic` from `/fonts/*.woff2` plus system UI/monospace fallbacks.
  - Replace all four inline `style` usages from the mockup (`device-browser` top spacer width, `.v-pal-swatch` palette colors, footer mark size, and `.preview-layout` `--capture` background URLs) with static CSS classes and `[data-palette]` / `[data-screen]` rules in `static/css/vitrine.css`.
  - Attach `nonce="{{ nonce }}"` to the inline `<script type="application/ld+json">` block and use zero inline `on*` event attributes.
- **Rationale**: Passes `tests/e2e/security/headers.spec.ts` and browser `securitypolicyviolation` checks without weakening any CSP directive, and makes zero third-party network requests.
- **Alternatives considered**:
  - Relaxing `style-src` or `font-src` for public routes: rejected because every response in `crates/app` shares one strict security policy enforced by `headers.spec.ts`.

## R4. Faithful preservation of Waha 2 layout and `previewLayout` overlays

- **Decision**: Render `crates/app/templates/pages/vitrine.html` as a standalone HTML document loading `/css/vitrine.css` and `/js/vitrine.js` (without `/css/base.css`, `/css/components.css` or `/js/htmx.min.js`). Build `/css/vitrine.css` directly from the approved `design/mockups/064-waha-v2/vitrine.css` + `waha.css` Waha 2 rules, removing only mockup-harness selectors (`.review`, `.label`, `#panes`, `.compare`, `body { height: 100dvh; display: grid; ... }`, and unused `document` direction tokens). Preserve `.preview-layout` (`fees`, `today`, and `conversation-filters`) verbatim in server-rendered markup so both inline desktop frames and `<dialog id="zoom">` clones render the founder-approved single-row filters, blank `من` / `إلى` date chips with calendar icons, Print button, and four-tab conversation bar in both light and dark themes. Copy the 58 used `-light.webp` / `-dark.webp` screen captures plus `sheet.png` and `scan.png` into `static/vitrine/` so Cloudflare Workers Static Assets serves them from edge cache without increasing WASM bundle size.
- **Rationale**: Guarantees pixel-faithful reproduction of `design/mockups/064-waha-v2/index.html` (`?view=new`) without signed-in app CSS reset interference or Worker memory overhead.
- **Alternatives considered**:
  - Extending `templates/layouts/base.html`: rejected because `base.css` and `components.css` apply global element rules and load `htmx.min.js`, risking subtle spacing/typography drift from the approved Waha 2 mockup.

## R5. `contact@manbitna.com` forwarding in OpenTofu

- **Decision**: Extend `infra/modules/cloudflare/email_routing.tf`, `infra/modules/cloudflare/variables.tf`, `infra/envs/production/{variables.tf,main.tf}`, `.github/workflows/infra.yml` and `infra/README.md` with a `cloudflare_email_routing_rule.contact` rule for `contact@${var.zone_name}`:
  - Add optional variable `contact_forward_to` (default `""`, sensitive).
  - Resolve destination mailbox as `coalesce(nullif(var.contact_forward_to, ""), var.privacy_forward_to)`. When `contact_forward_to` is distinct and non-empty, create `cloudflare_email_routing_address.contact`; otherwise reuse `cloudflare_email_routing_address.founder`.
- **Rationale**: Complies with Constitution IaC rules ("Every cloud resource and setting MUST be declared as code with OpenTofu") and ensures `mailto:contact@manbitna.com` works immediately in production using the already-configured `PRIVACY_FORWARD_TO` secret while allowing a dedicated address later.
- **Alternatives considered**:
  - Requiring a mandatory new CI secret before `contact@manbitna.com` forwards anywhere: rejected because falling back to `privacy_forward_to` prevents dropped onboarding emails if `CONTACT_FORWARD_TO` is unset.
