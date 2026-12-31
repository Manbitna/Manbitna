# Feature Specification: Public website (`manbitna.com`)

**Feature Branch**: `064-public-website`

**Created**: 2026-12-31

**Status**: Approved design, specified for planning (2026-12-31)

**Input**: User description: "Design and build the public Manbitna website at manbitna.com from the founder-approved Waha 2 mockup in design/mockups/064-waha-v2/, preserving the approved design, copy, interactions, previews, SEO metadata and responsive behaviour across Arabic, French and English, light and dark themes, while excluding mockup review controls."

**Approved screens**: [Waha 2 mockup](../../design/mockups/064-waha-v2/index.html),
[desktop preview](../../design/mockups/064-waha-v2/waha-2.png),
[handoff notes](../../design/mockups/064-waha-v2/HANDOFF.md) and
[review notes](../../design/mockups/064-waha-v2/NOTES.md) (founder, round 3, 2026-12-31).

**Depends on**: [009](../009-design-system/spec.md) and [012](../012-school-styles-redesign/spec.md)
(Manbitna mark, Waha typography, light and dark themes, eight school colour palettes),
[010](../010-demo-school/spec.md) (public demo school at `https://demo.manbitna.com`),
[014](../014-school-subdomains/spec.md) (school sign-in and workspaces at `https://{slug}.manbitna.com`),
[035](../035-privacy-policy-page/spec.md) (public privacy policy at `/privacy`).

## Scope

The public homepage and language routes of `manbitna.com` (`/`, `/fr`, `/en`), built faithfully from the
approved Waha 2 view in `design/mockups/064-waha-v2/index.html`:

- Public visitors opening `manbitna.com` directly or from a search engine read what Manbitna does for an
  independent Islamic school, inspect real fictional-school screens across daily operations, Qur'an
  memorisation, family and staff conversations, phone roles, paper-friendly onboarding and school colour
  palettes, and either enter the public demo school or email the project to open a school.
- School workspaces on `https://{slug}.manbitna.com` and the demo entrance on `https://demo.manbitna.com`
  keep their existing root behaviour unchanged.
- Mockup-only review controls (`Original` / `Waha 2` / `Compare` toolbar, simulated `Phone` button,
  `Prompt` link, side-by-side comparison pane and original variant) are excluded from production.
- Authenticated school screens remain unchanged. The layout refinements approved in Waha 2 rounds 1 to 3
  (single-row filters with Print and blank date labels on the Today and Fees previews, and single-row
  conversation filter tabs) apply strictly to the public website's preview frames, both inline and enlarged.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Understand Manbitna and try the demo school (Priority: P1)

A school director hears about Manbitna or finds `manbitna.com` in search results. Opening the address
shows the Arabic homepage without a login prompt. From the first screen the director sees the school
overview paired with a parent's Qur'an memorisation map, understands that Manbitna is free charitable
software, and clicks straight through to the demo school or emails the team to open a school.

**Why this priority**: Until now `manbitna.com/` redirected visitors to `/sign-in`, blocking prospective
schools and search engines from seeing what Manbitna is or reaching the demo.

**Independent Test**: In a signed-out browser, open `/`, `/fr` and `/en` on the main site. Confirm each
loads its full localized page with the right reading direction, search metadata, hero showcase, direct demo
link and onboarding email link, while a school subdomain root still leads to school sign-in or home.

**Acceptance Scenarios**:

1. **Given** a signed-out visitor opening `/` on `manbitna.com`, **When** the page loads, **Then** it
   displays the approved Waha 2 Arabic homepage right to left (`lang="ar"`, `dir="rtl"`), with the Sidr
   green highlighted phrase in the heading, the director dashboard paired with the parent's iPhone
   memorisation map on desktop (and the iPhone memorisation map alone below the hero actions on narrow
   phones), and goes directly to «يوم في منبتنا» with no checkmark strip in between.
2. **Given** the hero or the closing call-to-action section, **When** the visitor activates the primary
   action («جرّب منبتنا» / «Essayer Manbitna» / «Try Manbitna»), **Then** the browser navigates directly to
   `https://demo.manbitna.com` with no intermediate dialog.
3. **Given** the hero, the «لماذا منبتنا؟» section, the closing section or the footer, **When** the visitor
   activates the onboarding contact action, **Then** it opens an email to `contact@manbitna.com`, and mail
   sent to `contact@manbitna.com` forwards to the project mailbox.
4. **Given** a visitor or search crawler requesting `/fr` or `/en` on `manbitna.com`, **When** the page
   loads, **Then** it renders in French or English left to right (`dir="ltr"`) with localized title,
   description, canonical URL, `hreflang` alternates (`ar`, `fr`, `en`, `x-default`) and structured
   application metadata.
5. **Given** a school subdomain `https://{slug}.manbitna.com/` or the demo host `https://demo.manbitna.com/`,
   **When** a visitor opens `/`, **Then** the school host still leads to sign-in, role choice or role home
   (feature 014) and the demo host still opens the demo entrance (feature 010). Requests to `/fr` or `/en`
   on a school subdomain return not found.

---

### User Story 2 - Inspect real school workflows across desktop, phone and paper (Priority: P1)

Before contacting anyone, a director wants to check whether Manbitna covers daily absences and cover,
Qur'an memorisation and revision, parent conversations, phone use for every role, teachers who still work
on paper, and the school's own name and colours.

**Why this priority**: Directors adopt school software only when they can verify real screens for their
own workflows, including paper-first teachers and family communication rules.

**Independent Test**: On `/`, switch every tab in «يوم في منبتنا», «متابعة حفظ القرآن والمراجعة بين المعلّم
والوليّ» and «التواصل مع الأولياء وبين فريق المدرسة», enlarge each desktop preview and both paper-onboarding
images, switch all five roles and both phone platforms (`iPhone` and `Android`), and switch all eight
school colour palettes. Repeat in dark theme.

**Acceptance Scenarios**:

1. **Given** «يوم في منبتنا», **When** the visitor selects each of the four tabs (Director Home, Today and
   cover, Classroom attendance, Tuition and fees) by click or Left/Right/Home/End arrow keys, **Then** the
   browser frame and caption update to that screen, keyboard focus stays on the active tab without jumping
   the scroll position, and the Today and Tuition previews display search, applicable `من` and `إلى` date
   buttons (label and calendar icon only, with no placeholder dates), narrowed filter dropdowns and the
   Print button on a single row.
2. **Given** the Qur'an progress section, **When** the visitor switches among the 30-Juz memorisation map,
   monthly summary, repetition map and teacher recitation sheet, **Then** the desktop browser preview and
   caption update without repeating a second side-by-side phone frame in that section.
3. **Given** the conversations section, **When** the visitor switches among Groups and polls, Private
   messages, Questions on an official notice and Parent pickup requests, **Then** the preview updates beside
   the section copy, and the conversation list previews show all four filter segments («الكل», «الخاصة»,
   «المجموعات», «النقاشات») on one line.
4. **Given** «منبتنا على هاتفك», **When** the visitor picks any of the five roles (Director, Parent,
   Teacher, Office staff, Finance) and switches between `iPhone` and `Android`, **Then** a single realistic
   hardware frame (`iPhone` with Dynamic Island or `Android` with punch-hole camera, status bar matched to
   the screen header, and caption) displays that role's screen on the chosen phone.
5. **Given** «ابدأ بما تستعمله مدرستك اليوم», **When** the visitor reads the section, **Then** it lists the
   three steps (Excel import with duplicate check, printed weekly attendance sheet for paper teachers,
   photographing the completed sheet and reviewing entries before confirming) beside the tilted printed
   weekly sheet and phone camera review preview, with no file upload or live camera capture on the page.
6. **Given** «منبتنا باسم مدرستك وهويّتها», **When** the visitor selects any of the eight curated palettes
   (Sidr, Nour, Zaytoun, Rumman, Bahr, Layl, Teen, Khuzama), **Then** the school screen preview and example
   school subdomain address update to that palette.
7. **Given** any desktop browser preview or either paper-onboarding image, **When** the visitor activates
   it, **Then** an enlarged modal view opens with the same single-row filter layout, scrolled to the top,
   and closes via its close button, backdrop click or `Escape`.

---

### User Story 3 - Read plain answers, switch theme or language, and find member guidance (Priority: P2)

A parent, teacher or director visiting on a phone or laptop switches between light and dark themes, switches
languages, reads why the project is free, checks common questions, opens the privacy policy, or finds how an
existing school member signs in.

**Why this priority**: Existing school members who type `manbitna.com` by habit need clear guidance to open
their school's subdomain or phone app, and prospective directors need honest answers on cost and privacy.

**Independent Test**: At `320px`, `390px`, `768px`, `1024px` and `1440px` widths, toggle the mobile menu
where shown, switch light and dark themes, switch between Arabic, French and English, open and close each
FAQ item, follow the `/privacy` link, and verify zero horizontal overflow and zero mockup review chrome.

**Acceptance Scenarios**:

1. **Given** the top bar, **When** the visitor toggles the theme button, **Then** the page and all product
   screen captures switch cleanly between light and dark themes (including dark-mode preview filter bars),
   and the chosen theme persists across `/`, `/fr` and `/en` on that device.
2. **Given** a viewport of `1100px` or narrower, **When** the visitor activates the menu button (`☰`),
   **Then** the navigation links expand with `aria-expanded="true"` and collapse again when a section link
   or the menu button is activated.
3. **Given** «لماذا منبتنا؟» and «أسئلة شائعة», **When** the visitor reads the page, **Then** the funding
   explanation states plainly that Manbitna is a charitable project whose running costs are covered by the
   people running it (with no founder names, customer counts or testimonials), all three FAQ items start
   collapsed and toggle independently, and both the FAQ and footer guide existing school members to their
   school's own link (such as `nour.manbitna.com`) or mobile app.
4. **Given** the footer, **When** the visitor clicks the privacy policy link, **Then** `/privacy` opens in
   the active page language without requiring sign-in.

### Edge Cases

- **Narrow phones (`320px` and `390px`)**: At `<= 600px`, the hero hides the desktop browser frame and
  centers the iPhone memorisation map below the stacked action buttons; segmented tab bars arrange into a
  two-column grid; at `<= 370px`, the wordmark next to the book mark hides so the language switch, theme
  toggle and menu button fit on `320px` screens with `0px` horizontal overflow.
- **JavaScript unavailable or slow connection**: All copy, headings, active default screenshots, FAQ
  `<details>` disclosures, language links (`/`, `/fr`, `/en`), demo links, `mailto:` links and `/privacy`
  link are server-rendered HTML and work before or without script execution.
- **Trailing slash on language paths**: Opening `/fr/` or `/en/` redirects permanently to `/fr` or `/en` so
  relative links and canonical URLs stay consistent.
- **Strict security policy**: The page loads zero external fonts, scripts or trackers, and triggers zero
  Content-Security-Policy violations.
- **Demo screenshots**: None of the fictional-school screenshots displayed on the public website shows the
  `.demo-strip` banner that belongs only to the interactive demo environment.

## Requirements *(mandatory)*

### Functional Requirements

**Routing, languages and search metadata**

- **FR-001**: On the main public host (`manbitna.com`, and local non-demo development when not on a school
  subdomain), `GET /` MUST serve the Arabic public website (`200 OK`, `lang="ar"`, `dir="rtl"`), `GET /fr`
  MUST serve the French translation (`lang="fr"`, `dir="ltr"`), and `GET /en` MUST serve the English
  translation (`lang="en"`, `dir="ltr"`), without requiring authentication or a database query. `GET /fr/`
  and `GET /en/` MUST redirect permanently to `/fr` and `/en`.
- **FR-002**: Root and path routing on school subdomains (`https://{slug}.manbitna.com/`, feature 014) and
  in the demo build (`https://demo.manbitna.com/`, feature 010) MUST keep their existing behaviour. `/fr`
  and `/en` MUST NOT be served on school subdomains.
- **FR-003**: Every user-facing string on `/`, `/fr` and `/en` (titles, descriptions, navigation, headings,
  body copy, tab labels, captions, image alt text, onboarding steps, palette names, FAQ items, footer links
  and accessible control labels) MUST come from the project's translation catalog (`locales/{ar,fr,en}.ftl`)
  with zero hard-coded UI prose in templates or scripts.
- **FR-004**: Each language route MUST emit a localized `<title>` and `<meta name="description">`, a
  self-referencing `<link rel="canonical">`, `<link rel="alternate" hreflang="...">` links for `ar`, `fr`,
  `en` and `x-default` (`/`), Open Graph summary tags, and a localized `SoftwareApplication` structured
  data block (`price: "0"`, `priceCurrency: "DZD"`, `inLanguage: ["ar", "fr", "en"]`). It MUST NOT carry
  `noindex`.

**Approved Waha 2 visual design, page sequence and exclusions**

- **FR-005**: Production MUST preserve the founder-approved Waha 2 design, typography, spacing, copy and
  section sequence from `design/mockups/064-waha-v2/index.html`:
  1. Sticky/top header with uncoloured Manbitna book mark (`#121417` in light, `#F2EDE4` in dark) and
     wordmark, six section links («يوم المدرسة», «الحفظ والتقدّم», «التواصل», «تطبيق الهاتف», «كيف نبدأ؟»,
     «الأسئلة»), language switcher (`ع`, `FR`, `EN`), light/dark theme button, and primary demo button on
     wide screens (collapsing links into the `☰` menu button at `<= 1100px`). All secondary buttons,
     segmented tabs, language switches, palette cards, FAQ signs and preview filter controls use subtle
     Waha `line-strong` borders (`#DDD3C2` in light, `#3E3730` in dark) from `DESIGN.md` rather than dark
     or black borders.
  2. Hero with Sidr green emphasis on the closing phrase of the main heading, plain lead paragraph, primary
     demo link (`https://demo.manbitna.com`), secondary onboarding email link (`mailto:contact@manbitna.com`),
     no-account fictional-data note, and showcase pairing the `nour.manbitna.com` director dashboard with
     an overlapping iPhone Qur'an memorisation map (phone-only map on `<= 600px`).
  3. Immediate transition from the hero to «يوم في منبتنا» with no intermediate checkmark strip and no
     numbered section kickers.
  4. «يوم في منبتنا» with four interactive tabs (Director Home, Today and cover, Classroom attendance,
     Tuition and fees), desktop browser frame, enlarge button and caption.
  5. Qur'an progress section with four interactive tabs (30-Juz memorisation map, Monthly summary and home
     note, Repetition map, Teacher recitation sheet) in a single desktop browser stage without a duplicate
     side-by-side phone frame.
  6. Conversations section in a two-column split (copy and four tabs beside the desktop browser stage:
     Groups and polls, Private messages, Notice discussion, Parent pickup requests).
  7. «منبتنا على هاتفك» in a two-column split with five role tabs (Director, Parent, Teacher, Office staff,
     Finance), an `iPhone` / `Android` platform toggle, and one realistic phone hardware silhouette shown at
     a time.
  8. «ابدأ بما تستعمله مدرستك اليوم» (`#start`) with the three numbered onboarding steps beside the tilted
     weekly paper attendance sheet (`sheet.png`, from feature 061) and overlapping phone camera reading
     preview (`scan.png`, from feature 060), both enlargeable.
  9. «منبتنا باسم مدرستك وهويّتها» with all eight curated school colour palettes updating the school screen
     preview and `https://{slug}.manbitna.com` address bar.
  10. «لماذا منبتنا؟» with the anonymous charitable-funding explanation, inline `contact@manbitna.com` link
      and 2x2 four-commitments ledger (Completely free, Separate school data with revocable support notice,
      Immutable history with dated corrections, Works on weak connections and offline registers).
  11. «أسئلة شائعة» with three collapsed-by-default `<details>` items (free charity model, phone app for all
      school roles, and where members sign in, omitting the duplicate Excel/paper FAQ item removed in Waha 2).
  12. Closing dark-ink call-to-action card repeating the demo and `contact@manbitna.com` actions, followed
      by the footer with existing-member sign-in guidance, tagline, demo link, `/privacy` link,
      `contact@manbitna.com` and `privacy@manbitna.com`.
- **FR-006**: Production MUST exclude all mockup review controls and comparison artefacts: the dark top
  review bar (`Original`, `Waha 2`, `Compare`, `Phone`, `Prompt`), side-by-side `#panes` comparison layout,
  original Waha v1 variant, and review query parameters (`?view=`, `?phone=`).
- **FR-007**: All screenshots on the public website MUST use fictional data only, MUST omit the `.demo-strip`
  top bar in both light and dark themes, and MUST apply the approved Waha 2 preview overlays (`previewLayout`)
  on Today (`desk-director-today`), Tuition (`desk-finance-tuition`) and Conversations (`desk-comms-group`,
  `desk-comms-dm`, `desk-comms-disc`) both inline and inside the enlarged zoom dialog:
  - Today and Tuition place search, applicable `من` and `إلى` date buttons (showing only the Arabic label
    and calendar icon with no date placeholder), narrowed filter dropdowns and Print on one row, lifting the
    table seamlessly underneath.
  - Conversations displays all four filter segments («الكل», «الخاصة», «المجموعات», «النقاشات») on one line.
  - Authenticated school pages remain unchanged.

**Interactions, accessibility, budgets and infrastructure**

- **FR-008**: Tab bars MUST implement accessible `tablist` / `tab` semantics with `aria-selected`, roving
  `tabindex`, Left/Right (reversed in RTL), `Home` and `End` keyboard navigation, and MUST keep focus and
  viewport scroll stability on the active control after switching. Platform and palette switches MUST update
  `aria-pressed`.
- **FR-009**: Desktop browser previews and the two paper-onboarding visuals MUST be keyboard-focusable
  buttons with descriptive localized `aria-label`s that open `<dialog>` zoom previews, reset scroll to the
  top, and close on close-button activation, backdrop click or `Escape`.
- **FR-010**: The light/dark theme toggle MUST switch both page tokens and `-light.webp` / `-dark.webp`
  product captures (plus dark preview filter overlays), default to light when no preference is stored (or
  follow an explicit stored display choice), and store no tracking cookies or personal data.
- **FR-011**: The layout MUST render with `0px` horizontal document overflow across `320px`, `390px`,
  `768px`, `1024px` and `1440px` viewports in Arabic, French and English and in both light and dark themes,
  with interactive controls meeting the `44px` minimum touch target on mobile.
- **FR-012**: The page MUST satisfy the repository's strict Content-Security-Policy (self-hosted fonts, CSS,
  images and script, per-response nonce on inline JSON-LD/speculation scripts, zero inline `style` or event
  attributes) and keep its total compressed JavaScript well under the `30 KB` constitutional budget.
- **FR-013**: Email sent to `contact@manbitna.com` MUST be declared in OpenTofu (`infra/`) as a Cloudflare
  Email Routing rule forwarding to the configured founder mailbox alongside `privacy@manbitna.com`.

### Constitution Boundaries *(mandatory)*

- **Access and tenant isolation (Principles II & III)**: `/`, `/fr` and `/en` on `manbitna.com` are public,
  read-only marketing routes that open no database connection, read no school record, and accept no user
  input or file upload. Tenant isolation on `https://{slug}.manbitna.com` and authenticated routes is
  untouched.
- **Personal data (Data Protection and Privacy)**: Collects, logs and stores zero personal data. No contact
  form is hosted; enquiries use `mailto:contact@manbitna.com`. If a display-theme preference is saved on
  the visitor's device, it holds only `"light"` or `"dark"` and is already covered by Privacy Policy v6
  section 11 (display-choice storage, never used for tracking).
- **Mobile push notifications (Principle VII)**: None. Public website visits produce no school event and
  warrant no push or email notification.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In automated and browser checks, signed-out requests to `/`, `/fr` and `/en` on the main host
  return `200 OK` with complete localized content, valid canonical/`hreflang`/JSON-LD metadata, and `0`
  Content-Security-Policy or console errors.
- **SC-002**: Across all five target widths (`320px`, `390px`, `768px`, `1024px`, `1440px`), both themes
  (light and dark) and all three languages (`ar`, `fr`, `en`), horizontal overflow measures `0px` and every
  visible `<img>` loads with non-zero dimensions and zero `.demo-strip` elements.
- **SC-003**: A visitor using only a keyboard or pointer can operate every tab group (4 Day, 4 Progress,
  4 Comms, 5 Mobile roles, 2 Platforms, 8 Palettes), the theme toggle, the mobile menu, all 3 FAQ items,
  and the image zoom modal (opening and dismissing with `Escape`), while focus remains on the switched
  control.
- **SC-004**: Total compressed JavaScript shipped on `/`, `/fr` and `/en` stays at or below `5 KB` gzipped
  (within the `30 KB` constitutional ceiling), and server handling requires `0` database round trips.
- **SC-005**: Existing school subdomain root redirects (`https://{slug}.manbitna.com/` -> `/sign-in` or
  `/choose`), demo root entrance (`https://demo.manbitna.com/`), and `/privacy` links continue to pass all
  existing and new automated tests.

## Assumptions

- Funding copy remains anonymous («يتكفّل القائمون عليه بتكاليف التشغيل») as directed in `NOTES.md` until
  the team chooses to publish a named sponsor or endowment.
- `contact@manbitna.com` forwards by default to the same verified founder destination configured for
  `privacy@manbitna.com` in OpenTofu unless overridden by a dedicated `contact_forward_to` variable.
- Native mobile store download badges remain out of scope on the public website until both public store
  listings are live; visitors explore immediately via `https://demo.manbitna.com`.
