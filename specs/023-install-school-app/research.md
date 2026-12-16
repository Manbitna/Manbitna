# 023 research decisions

## Launch identity

Use the school origin and a stable root for identity, start and scope. The existing
`static/manifest.webmanifest` already uses that triple. Keeping it allows a school
installation to retain its identity when its label changes in browsers using manifest IDs.
A shared apex launcher would add a school choice. A desktop wrapper adds a distribution
and update channel without improving the return journey.
See [manifest identity](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Manifest/Reference/id)
and [scope](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Manifest/Reference/scope).

## Routing and disclosure

`crates/app/src/lib.rs` and `tools/deploy/render-wrangler.sh` put static assets first.
Keep the generator's global manifest. Give school pages a different path with no static
collision. Select links using the existing request-scoped school host in
`crates/app/src/school_host.rs`. A palette or a path alone is insufficient because
legacy main-site pages can have both. The existing public school lookup supplies name,
palette and current logo. Never forward the full email identity or require a cookie for
manifest fetches. Keep the existing service worker for registers and push untouched.

## Artwork

`crates/domain/src/logo.rs` accepts PNG, SVG and WebP of any shape up to 512 KiB. To use
all of them without rasterising on the Worker, `/school-icon.svg` embeds the logo as a data
URL centred on a square and the browser rasterises it. When a logo exists the manifest lists
only that entry, because browsers prefer an exact-size Manbitna tile over an `any` icon.
Without a logo, PNG alternatives per palette are generated at build time with the renderer in
`tools/brand/src/lib.rs`. Safari's touch icon cannot be SVG, so it uses the logo only when it
is already a square 512 px PNG. A later icon change can require
[user confirmation](https://support.google.com/chrome/answer/9658361?hl=en).
See [Chromium install criteria](https://web.dev/articles/install-criteria).

## Prompts and sessions

Capture [beforeinstallprompt](https://web.dev/articles/customize-install) when available.
It can arrive late or never. Only invoke it once per captured event and from a user
gesture. Always provide menu help. See [Edge installation](https://support.microsoft.com/en-us/edge/install-manage-or-uninstall-apps-in-microsoft-edge)
and [Chrome installation](https://support.google.com/chrome/answer/9658361?hl=en).
Use [Safari Add to Dock](https://support.apple.com/en-us/104996) from macOS 14.
[WebKit describes an initial cookie copy](https://webkit.org/blog/14787/webkit-features-in-safari-17-2/).
Subsequent Safari and installed sessions can diverge. Explain signing out of each open
context on shared desks. Do not copy tokens or promise a fresh login or a retained one.
A simulated prompt proves only the controls. Verify installation, icon selection,
toolbar and relaunch on actual computers.

## Localized store badges · FR-014

The six files in `static/store/` are vendor SVGs retrieved on 2026-12-12. Preserve
their artwork, including the border. The existing member language selects the
image and its accessible name. The preview includes a separate coming-soon message.
Neither platform makes an external request to render the card.

- Use the preferred black badge from [Apple Marketing Tools](https://developer.apple.com/app-store/marketing/guidelines/).
  The files use the [Arabic](https://toolbox.marketingtools.apple.com/api/v2/badges/download-on-the-app-store/black/ar-ar),
  [French](https://toolbox.marketingtools.apple.com/api/v2/badges/download-on-the-app-store/black/fr-fr)
  and [English](https://toolbox.marketingtools.apple.com/api/v2/badges/download-on-the-app-store/black/en-us)
  artwork.
- Use the digital full-colour SVGs from the [Google Play badge library](https://partnermarketinghub.withgoogle.com/brands/google-play/google-play/lockups-icons-badges/?folder=65627).
  The GetItOnGP files use arsa, frfr and enus respectively.

Verify the listings and badge usage with each store before public release.
Apple, the Apple logo and App Store are marks of Apple Inc. Google Play and the
Google Play logo are trademarks of Google LLC.
