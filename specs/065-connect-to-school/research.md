# Research: Connect to Your School (065)

All technical unknowns are resolved by inspecting the existing repository patterns (`001` email OTP, `014` school subdomains, `032` diagnostic logging, `053` cross-host operator entry tickets, `064` public website).

## Decision 1: Full-Screen Pages Extending `layouts/base.html`

- **Decision**: Render `/connect`, `/connect/code`, `/connect/schools`, `/connect/handoff`, empty, and expired states as dedicated full-screen Askama pages extending `layouts/base.html` (`tokens.css`, `base.css`, `components.css`, `forms.js`).
- **Rationale**: Matches founder Round 1/2 feedback (full-screen flow, not a modal or bottom sheet), requires zero modal JS, works cleanly with JavaScript disabled, satisfies CSP without inline styles or handlers, and reuses the shipped six-box OTP input (`inputs::code_input`), Arabic-Indic digit handling (`forms.js` + `normalise_code`), `[data-pal="..."]` school badges, and `.switch-list`/`.switch-row` list components.
- **Alternatives considered**:
  - Modal dialog inside `vitrine.html`: rejected by founder in Round 1.
  - Duplicating `vitrine.css` styles for `/connect`: rejected because `layouts/base.html` already shares the warm Waha tokens, subtle `--mb-line-strong` borders, font preloads, and icon sprite (`#i-school`).

## Decision 2: Owner-Only `public.connect_handoffs` Table for Zero-Cookie Apex Flow

- **Decision**: Store both single-use credentials in one owner-only table `public.connect_handoffs`, storing only the 32-byte `SHA-256` hash:
  - **School-choice grant** (`school_id IS NULL`, 5-minute TTL): returned to multi-school accounts after valid OTP verification so `/connect/schools` lets them pick a school with zero cookies on `manbitna.com`.
  - **School-entry ticket** (`school_id IS NOT NULL`, 60-second TTL): minted directly for single-school accounts or exchanged from a grant for multi-school accounts, bound to the target school.
- **Rationale**: Mirrors feature `053`'s `public.operator_entry_tickets` (`migrations/0110_operator_access.sql` + `migrations/0112_operator_access_functions.sql`). Direct table access is denied to `manbitna_app` (RLS enabled, no grants). Every read/write runs through three `SECURITY DEFINER` SQL functions (`REVOKE ALL FROM PUBLIC`, `GRANT EXECUTE TO manbitna_app`). Zero `auth_sessions` rows and zero cookies are ever created on `manbitna.com`.
- **Alternatives considered**:
  - Apex session cookie cleared after redirect: violates the requirement to store no session cookie on `manbitna.com` and widens attack surface.
  - Stateless HMAC-signed token in memory: cannot enforce atomic single-use redemption across Cloudflare Workers isolates or revoke on ended membership.

## Decision 3: Auto-Submitting Cross-Host `POST /connect/enter` with `Sec-Fetch-Site: same-site`

- **Decision**: Deliver the 60-second ticket from `manbitna.com` to `https://{slug}.manbitna.com/connect/enter` using an auto-submitting POST form with a manual fallback button (`connect/handoff.html`), reusing `053`'s `ops/enter.html` + `POST /support/enter` pattern:
  - Per-response CSP overrides `form-action 'self'` to `form-action 'self' https://{slug}.manbitna.com` on the handoff page only.
  - `crates/app/src/http.rs` `secure()` allows `path == "/connect/enter" && is_same_site(request.headers())` alongside `/support/enter`.
  - `crates/app/src/invalid_log.rs` redacts form fields named `ticket` and `grant`.
- **Rationale**: Constitution Observability exports request URLs (including query strings) to Grafana Cloud. Putting the ticket in a POST body keeps it out of URLs, server access logs, browser history, `Referer` headers, and Grafana exports. Same-site check blocks third-party cross-site POST CSRF while allowing `manbitna.com` -> `{slug}.manbitna.com`.
- **Alternatives considered**:
  - `GET /connect/enter?t=...` redirect: exposes the bearer ticket in URLs, browser history, and Grafana exports.

## Decision 4: Host and Build Boundaries

- **Decision**:
  - Add `"/connect/enter"` to `public_or_account` in `crates/app/src/school_host.rs` (leaving `/connect`, `/connect/code`, `/connect/schools`, `/connect/handoff` blocked with `404` on school subdomains).
  - Inside `POST /connect/enter` and `GET /connect/enter`, return `404` when `school_hosts` is enabled and no `SchoolHost` is present (apex `manbitna.com` never redeems a ticket or sets a session cookie).
  - Gate `connect::routes()` with `#[cfg(not(feature = "demo"))]` so demo builds (`demo.manbitna.com`) return `404` for all `/connect*` routes.
- **Rationale**: Guarantees strict separation between the public apex site, tenant subdomains, and the demo build.
- **Alternatives considered**:
  - Redirecting `/connect` on a school host to `/sign-in`: unnecessarily leaks route structure on school subdomains; `school_host::route` returns `404` for all non-school routes like `/fr` and `/en` (`064`).

## Decision 5: Inline `#i-school` SVG in `vitrine.html`

- **Decision**: Render the `#i-school` icon paths (`static/icons.svg:48`) inline inside `vitrine.html` for the header, mobile drawer, compact phone button, and footer member trigger. Inside `connect/*.html` (which extends `layouts/base.html` and embeds `layout.sprite()`), use `<svg class="icon"><use href="#i-school"/></svg>`.
- **Rationale**: `vitrine.html` is a standalone marketing template that intentionally omits the full product icon sprite to keep payload lean.
- **Alternatives considered**:
  - Inlining the entire icon sprite into `vitrine.html`: adds unnecessary weight to the public landing page for one icon.

## Decision 6: Subtle Palette Borders & Logical CSS Only

- **Decision**: Add minimal connect layout rules to `static/css/components/pages.css` (using logical properties and `--mb-*` tokens) and regenerate `static/css/components.css` via `cargo run -p tokens`. Add header/drawer/footer connect link styles to `static/css/vitrine.css` using logical properties and `--v-*` tokens only (no hex/rgb literals), keeping `stylelint` clean.
- **Rationale**: Matches existing repo build and stylelint conventions. If `cargo run -p tokens -- check` exceeds the 35 KB gzip Product CSS budget, move connect-only rules into `static/css/connect.css`.
