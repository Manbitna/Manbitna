# Feature Specification: Connect to Your School

**Feature Branch**: `connect-to-school`

**Created**: 2026-12-31

**Status**: Draft

**Input**: Founder-approved Round 2 mockup (`design/mockups/065-connect-to-school/`) adding a "Sign in to school" entry point on `manbitna.com` that lets returning members reach their school subdomain(s) by email and six-digit code without storing any session cookie on `manbitna.com`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Connect to a Single School by Email (Priority: P1)

A returning parent, teacher, student, or staff member lands on `manbitna.com` (in Arabic, French, or English), clicks the "Sign in to school" button, enters their email address, and verifies the six-digit code sent to their inbox (Arabic-Indic or Western digits accepted). Because their account belongs to exactly one active school, they are handed off directly to that school's own address (`https://{slug}.manbitna.com`) already signed in, with no session cookie saved on `manbitna.com`.

**Why this priority**: Most returning members belong to a single school and need a simple, direct path from the public website into their school workspace without memorizing their school subdomain.

**Independent Test**: Open `manbitna.com`, follow the header or footer connect link, enter a single-school member's email, confirm the six-digit code, and verify the browser lands signed in on that school's address with no session cookie set on `manbitna.com`.

**Acceptance Scenarios**:

1. **Given** a returning member with one active school membership and one role visits `manbitna.com`, **When** they click "Sign in to school", submit their email, and enter the valid six-digit code, **Then** the system sends them through a single-use 60-second handoff to that school's address signed in to their role home, and stores no session cookie on `manbitna.com`.
2. **Given** a returning member with one active school and multiple roles in that school, **When** they enter the valid six-digit code, **Then** the system hands them off to that school's address with their session established so they pick their role inside the school's own address and palette.
3. **Given** a visitor types Arabic-Indic digits (such as `٤٨٢١٥٩`) into the code field, **When** they submit the form, **Then** the system accepts the code identically to Western digits.
4. **Given** a visitor enters a malformed email address or fewer than six digits, **When** they submit the form, **Then** the page returns an inline validation message in the current language without sending a code or revealing account details.
5. **Given** the handoff page is shown and JavaScript is disabled or slow, **When** the visitor clicks the fallback "Open school now" button within 60 seconds, **Then** the handoff still completes and signs them into their school.

---

### User Story 2 - Choose Among Multiple Schools (Priority: P1)

A returning member who belongs to two or more active schools (for example a teacher at one school and a parent at another) verifies their six-digit code on `manbitna.com/connect/code`, then sees a full-screen school chooser listing each school with its name, palette badge, role(s) and person name, and school address. Choosing a school triggers a single-use 60-second handoff into that school's subdomain already signed in.

**Why this priority**: Staff who are also parents at another independent school are a core multi-tenant user case and must never be dropped into the wrong school or shown cross-school data inside a school session.

**Independent Test**: Verify a six-digit code for an account with active memberships in two fixture schools, confirm the chooser lists both schools with separate roles and addresses, select one school, and verify the session is created only on the chosen school's address.

**Acceptance Scenarios**:

1. **Given** a member with active memberships in School A and School B verifies a valid six-digit code, **When** the school chooser renders, **Then** it shows both schools with their name, curated palette badge, role and person name, and school address, with no session cookie written on `manbitna.com`.
2. **Given** the member selects School B on the chooser, **When** the handoff completes, **Then** they land signed in on School B's address and hold no session on `manbitna.com` or School A.
3. **Given** a member has already used or waited past the expiry of a school-choice grant, **When** they submit a school selection, **Then** the system refuses the expired choice with a clear message and a link to start again at `/connect`.

---

### User Story 3 - Privacy, Zero-Enumeration, and Tenant Boundaries (Priority: P2)

The public connect flow never reveals whether an email address is registered or which schools a family belongs to before a valid six-digit code is verified. All handoff credentials are single-use, short-lived, and strictly bound to their target school. The flow obeys host boundaries and is absent from demo builds.

**Why this priority**: Revealing school membership from an unverified email exposes children's attendance at a specific school, and any weak handoff token risks cross-school session leakage.

**Independent Test**: Submit an unknown email, a disabled account email, a store reviewer email, and a known member email; verify identical responses and redirects. Attempt to replay an expired or used ticket, swap a School A ticket onto School B's host, open `/connect` on a school host, and request `/connect` on a demo build.

**Acceptance Scenarios**:

1. **Given** an unregistered email, a disabled account email, a store reviewer email, or an active member email, **When** submitted on the email step, **Then** all receive the exact same redirect to the code step and identical intro wording stating that a code was sent if the address is registered.
2. **Given** a visitor submits five incorrect codes, **When** the fifth wrong attempt is processed, **Then** the code locks and further submissions require requesting a new code after the resend cooldown.
3. **Given** too many code requests arrive from one client address or for one email address, **When** another request is submitted, **Then** the request is rate-limited without revealing whether the email exists.
4. **Given** a single-use handoff ticket minted for School A, **When** presented to School B's entry endpoint, **Then** it is refused with no session created.
5. **Given** a handoff ticket has already been redeemed or is older than 60 seconds, **When** presented again, **Then** it is refused with no session created.
6. **Given** a verified account has no active school membership (all memberships ended, invited-only, or operator-only), **When** the code is confirmed, **Then** the visitor sees the "No active role" message with their email and a button to try a different address, with no session created and no mention of internal operator tools.
7. **Given** a visitor requests `/connect`, `/connect/code`, `/connect/schools`, or `/connect/handoff` on a school subdomain, **When** the request arrives, **Then** the server responds with not found (`404`).
8. **Given** a visitor posts a handoff ticket to the entry endpoint on the apex domain `manbitna.com` while school subdomains are active, **When** the request arrives, **Then** the server responds with not found (`404`) and sets no cookie.
9. **Given** a demo build (`demo.manbitna.com`), **When** any `/connect` route is requested, **Then** it is not served (`404`).

---

### User Story 4 - Public Website Entry Points (Priority: P2)

On `manbitna.com` (`/`, `/fr`, `/en`), returning members find one clear "Sign in to school" entry point with the school icon at the end of the desktop header, a compact "My school" button with the school icon beside the menu button on phones (plus the full label inside the opened menu), and an inline link with the school icon in the footer member banner. The repeated "Try Manbitna" button is removed from the top header so it appears once in the hero (and in the closing call to action).

**Why this priority**: Matches founder Round 1 and Round 2 design approvals, removes duplicate primary buttons above the fold, and keeps the returning-member action visible on desktop and phones without crowding the header.

**Independent Test**: Render `/`, `/fr`, and `/en` at desktop (`1440 px`) and phone (`390 px`) widths in light and dark themes; verify the header contains the school-icon connect link (not the repeated demo CTA), the mobile drawer contains the full connect link, and the footer member banner links to `/connect` in the active language.

**Acceptance Scenarios**:

1. **Given** a visitor views `manbitna.com`, `/fr`, or `/en` on desktop, **When** the header renders, **Then** the outlined "Sign in to school" link with the school icon sits alone at the end of the header after the language and theme controls, and the repeated header "Try Manbitna" button is absent.
2. **Given** a visitor views the site at `390 px` phone width, **When** the header renders, **Then** the compact "My school" button with the school icon remains visible beside the menu button without horizontal overflow, and opening the menu shows the full "Sign in to school" link.
3. **Given** a visitor scrolls to the footer, **When** the member banner renders, **Then** it displays the short prompt followed by an inline "Sign in to school" link with the school icon pointing to `/connect` in the active page language (`/connect`, `/connect?lang=fr`, or `/connect?lang=en`).
4. **Given** a visitor clicks any connect link from `/fr` or `/en`, **When** the connect page opens, **Then** it renders in that language (LTR) with a back link returning to `/fr` or `/en`, and from `/` it renders in Arabic (RTL) with a back link returning to `/`.

---

### Edge Cases

- What if a visitor navigates directly to `/connect/schools` or `/connect/handoff` with a GET request (bookmark, refresh, or back button)? The system redirects back to `/connect` preserving the chosen language, without exposing any prior selection.
- What if a visitor refreshes `/connect/code` without an `email` query parameter? The system redirects to `/connect`.
- What if a visitor's sole remaining membership ends in the brief window between code verification and ticket redemption? Redemption returns no row and refuses entry (`403`) with no session cookie set.
- What if a visitor belongs to a school that is closed? Closed schools are excluded from `account_memberships` and never appear on the chooser or receive tickets.
- What if a visitor's `Origin` / `Sec-Fetch-Site` is from an unrelated external site posting to `/connect/enter`? The request is rejected (`403`) with no session created.
- What if a visitor switches language on `/connect` between Arabic, French, and English? The page updates direction (`rtl` / `ltr`), copy, and the back-to-home destination (`/`, `/fr`, `/en`).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The public website on `manbitna.com` (`/`, `/fr`, `/en`) MUST provide a "Sign in to school" link with the shipped school icon in the desktop header (removing the repeated header "Try Manbitna" button), a compact "My school" button with the school icon beside the mobile menu button plus the full link inside the opened menu, and an inline link with the school icon in the footer member banner.
- **FR-002**: Connect links MUST preserve the visitor's active language from `/`, `/fr`, and `/en` (`/connect`, `/connect?lang=fr`, `/connect?lang=en`), falling back to `Accept-Language` and then Arabic.
- **FR-003**: The connect flow MUST be rendered as dedicated full-screen pages (not a modal or bottom sheet) with a quiet top bar containing a back link to the public home page in the active language and an uncoloured Manbitna mark.
- **FR-004**: Step 1 (`/connect`) MUST accept an email address, validate its format, enforce per-IP rate limiting, exclude store-reviewer accounts from web code issuance, request a sign-in code when eligible, and return the exact same redirect to `/connect/code` for registered, unregistered, disabled, and reviewer addresses.
- **FR-005**: Step 2 (`/connect/code`) MUST display constant non-enumerating instructions, a six-box left-to-right numeric input accepting both Western and Arabic-Indic digits, single-row resend and confirm actions, and the existing attempt-count, expiry, and 5-attempt lock messages.
- **FR-006**: The system MUST NOT reveal any school name, host, or membership before a valid six-digit code is verified.
- **FR-007**: When the verified account has zero active non-support school memberships, the system MUST display the "No active role" state showing the email address and a button to change email, creating no handoff record, no session, and no cookie, and making no reference to platform operator tools.
- **FR-008**: When the verified account has active non-support memberships in exactly one school, the system MUST issue a single-use, 60-second school-bound handoff ticket and present the full-screen handoff page that auto-submits via POST to that school's entry endpoint (with a manual fallback button when scripts do not run).
- **FR-009**: When the verified account has active non-support memberships in two or more schools, the system MUST issue a single-use, 5-minute school-choice grant and render the full-screen school chooser listing each active school with its name, curated palette badge, role(s) and person name, and school host.
- **FR-010**: Selecting a school on the chooser MUST consume the single-use grant, verify the account still holds an active membership in the chosen school, mint a single-use 60-second handoff ticket bound to that school, and present the handoff page to that school's entry endpoint. An expired, replayed, or unauthorized grant MUST show an expired notice with a link back to `/connect`.
- **FR-011**: The handoff ticket MUST be transmitted in a POST body (never in a URL query string), accepted only from a same-site request (or same-origin when single-host), and redacted from all diagnostic logs.
- **FR-012**: No session cookie or tracking cookie MAY ever be written on `manbitna.com` by any `/connect` route. The session cookie MUST be written only by the target school subdomain's entry endpoint after atomic single-use ticket redemption.
- **FR-013**: Redemption MUST atomically mark the ticket used and reject any ticket that is missing, already used, expired past 60 seconds, bound to a different school host, or whose account no longer has an active non-support membership in that school.
- **FR-014**: After successful redemption on a school host, the member MUST be redirected to their role home when they have one active role in that school, or to `/choose` on that school host when they have multiple active roles in that school.
- **FR-015**: School subdomains MUST reject `/connect`, `/connect/code`, `/connect/schools`, and `/connect/handoff` with not found (`404`). While school subdomains are active, the apex domain MUST reject `/connect/enter` with not found (`404`).
- **FR-016**: Demo builds MUST exclude all `/connect` routes (`404`).
- **FR-017**: Every connect response containing user input, email, code, grant, ticket, or school list MUST carry `Cache-Control: no-store`.
- **FR-018**: All user-facing copy MUST live in the Fluent catalogs (`locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`) with Arabic RTL as default, proper bidi isolation around emails and school hosts, and subtle Waha palette borders matching feature `064`.
- **FR-019**: All connect screens MUST remain usable with JavaScript disabled, enforce zero inline styles or inline event handlers, and keep action buttons on one row (or full width when solo) with at least `44 px` touch targets (`48 px` primary buttons, `72 px` school rows).

### Mobile Push Assessment (Constitution VII)

This feature sends no new notifications and creates no school-level events; it reuses the existing transactional sign-in code email from feature `001`. No mobile push notifications are warranted.

### Mobile Apps Parity Note

The Android and iPhone apps already authenticate by email address and six-digit code only, then resolve memberships directly without needing a website subdomain chooser. No new mobile screens are required for this feature.

### Key Entities *(include if feature involves data)*

- **ConnectHandoff**: Short-lived, single-use credential stored only by its cryptographic hash, tying a verified account to either a pending school selection (5 minutes, no target school yet) or a school-bound entry handoff (60 seconds, bound to one school). Consumed atomically on first use and purged once stale.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A returning member with one school reaches their school workspace from `manbitna.com` in three steps (email, six-digit code, automatic handoff) with zero manual URL typing and zero session cookies written on `manbitna.com`.
- **SC-002**: A returning member with two or more schools reaches their chosen school in four steps (email, six-digit code, pick school, automatic handoff) without ever exposing other schools to the destination host.
- **SC-003**: 100% of unverified email submissions return identical responses across registered, unregistered, disabled, and store-reviewer addresses.
- **SC-004**: 100% of expired, replayed, and cross-school handoff tickets are rejected with no session created.
- **SC-005**: The `manbitna.com` header renders zero duplicate "Try Manbitna" buttons, shows zero horizontal overflow at `390 px` and `1440 px` in Arabic, French, and English, and keeps all interactive controls at or above `44 px` tall.
- **SC-006**: Every step works end to end in Arabic RTL, French LTR, and English LTR, in both light and dark themes, and with JavaScript disabled.

## Assumptions

1. **Mobile header entry point**: The compact "My school" button with the school icon stays visible beside the menu button at `390 px` phone width, and the full "Sign in to school" label also appears inside the opened menu.
2. **Single school with multiple roles**: After redeeming the ticket on that school's subdomain, the member lands on `https://{slug}.manbitna.com/choose` so school-internal role lists remain inside that school's own host and palette.
3. **Platform-operator-only accounts**: Accounts with no active school memberships see the standard "No active role" empty state on `/connect`. Platform operators continue signing in directly on `/sign-in`; `/ops/` is never mentioned on the public connect flow.
4. **No new personal data**: Only the email address already collected by `001` sign-in and hashed opaque tokens are handled. No IP address, email, or raw token is stored in the new handoff table.
5. **No demo seed changes**: Demo builds exclude `/connect`, so no demo school tables or seed data change.
6. **Direct reuse of existing code limits**: Code validity (10 minutes), resend cooldown (60 seconds), max attempts (5), per-email rate limit (3 per 15 minutes), and per-IP rate limiter are reused unchanged from feature `001`.
