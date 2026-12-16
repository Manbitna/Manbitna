# School installation contract

## Browser discovery

On a validated school host, link exactly one manifest at `/school.webmanifest` and
the Apple touch icon at `/school-touch.png` in the base layout. All other contexts
retain the generic links. Neither new path may exist in the static asset directory.

Both are read-only GET/HEAD routes with the same status and headers for HEAD and no
HEAD body. Require the 014 SchoolHost public lookup, independently of login. Accept
no caller-supplied school, key, role or return path. Unknown, closed and non-school
origins get 404. Reject writes. Apply existing security headers and `Cache-Control: no-store` on dynamic responses. Never set a session, enable cross-origin reads or
cache a school response in a service worker.

| Resource | Valid school response |
| --- | --- |
| `/school.webmanifest` | 200, `application/manifest+json`, UTF-8. Only the members below. |
| `/school-touch.png` | 302 to the logo if it is a square 512 px PNG, else the palette 512 px asset. No arbitrary redirect destination. |
| `/school-icon.svg` | 200, `image/svg+xml`: the current logo centred on a white 512 px square. 404 without one. Locked-down CSP. Takes no input; the `v` query only changes the URL when the logo does. |

| Manifest member | Value |
| --- | --- |
| `id`, `start_url`, `scope` | `/` each, as defined by [SchoolInstall.origin](../data-model.md#schoolinstall) |
| `name`, `short_name` | SchoolInstall.name |
| `lang`, `dir`, `display` | `ar`, `rtl`, `standalone` |
| `theme_color`, `background_color` | Catalog school main colour and light surface, expressed as CSS hex colours |
| `icons` | With an eligible logo, only `/school-icon.svg?v={key}` (`image/svg+xml`, sizes `any`, purpose `any`). Without one, same-origin `/brand/install/{palette}-{size}.png` for 192 and 512 px, each `image/png` with accurate square sizes. |

Follow the [logo eligibility rules](../data-model.md#schoolinstall). On a missing or
unreadable image use the fallback. Preserve 001's restrictions for the logo itself.
An unknown host must never fall back to another school's identity.

## Member controls

- Offer a non-blocking suggestion on the first eligible role home and a persistent help action on the
  school account page. Show the school name in isolation. Keep mobile, generic and
  standalone views free of desktop promotion. Keep help out of printed output.
- Place a sidebar link to `/account#school-install` before the person card. Focus
  the available action or open and focus the instructions there. Never launch
  confirmation on navigation. Dismissing the introduction does not hide this link.
- In school-host invitations add a translated sentence about setup after activation
  to both bodies, without another URL. Keep generic, demo and code emails unchanged.
- A user gesture consumes an available install event. Otherwise show manual steps.
  Include browser-specific paths for Chrome (Install page as app), Edge (Apps menu)
  and Safari (Add to Dock). Provide a browser selector when detection is uncertain.
  Describe finding the app on Start, taskbar, desktop or Dock as appropriate.
- Use translated controls, logical focus order and visible focus. On closing guidance,
  restore focus to the opener or a stable home control if the opener disappeared.
  Explain what to do when blocked and how to sign out in the app and browser.
- Allow cancellation and retry according to [InstallVisit](../data-model.md#installvisit).
  Never manufacture confirmation or prevent ordinary navigation.
- Preserve explicit same-school list, home, role and sign-out controls. Avoid blind
  history navigation. External web destinations use a separate context with opener
  isolation where possible. Retain the browser's origin indicators on scope exits.
  A launch from a closed app and a link into an already running app are distinct cases.

## Companion native offers

On Android phones link only to Google Play for the existing Manbitna package.
On iPhone link only to the configured Apple listing. Hide both offers on other
devices, in installed windows, in print and on generic surfaces. Suppress the
referrer and opener. Keep invitations and protected routes out of store URLs.
The store opens only by user action. Sign-in stays in the existing native flow.
Before publication the matching control is disabled, labelled coming soon and has
no destination. Keep the web usable and allow a fresh introduction on publication.
Use the official localized badge for both states. Keep the preview message separate
from the image. Only the matching phone badge should load. Published links retain
their accessible names, fixed destinations and referrer isolation.
