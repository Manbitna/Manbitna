# School installation validation

Baseline at 5454f74 uses one generic manifest and Apple touch icon. The 014 router
directs signed-out visitors to sign-in and active members to home or the role chooser.
The automated harness uses the fictional Sidr and Nour schools on separate origins
with a disposable database. See [the validation guide](../quickstart.md).

## Automated evidence · 2026-12-12

- The brand check and 14 inventory tests passed on Linux. All eight palettes have
  192 and 512 px PNG tiles. The generic manifest and touch icon are unchanged.
  The token generator rebuilt only the component bundle. All 13 i18n tests passed.
- Windows with disposable PostgreSQL 17 and required database checks passed the
  21 targeted access tests, including host and request context, substitute expiry,
  ended links, payer separation and tuition visibility. Tests use fictional data.
- The school router checks cover unauthenticated GET and HEAD, an incorrect Host,
  wrong and closed schools, an attempted write, changed artwork, missing icons,
  home and account discovery, role loss, expired sessions and local sign-out.
  For suspended schools the test compares access with the ordinary web route.
  The 24 sign-in and school-route tests, 7 navigation tests, 22 HTTP tests, 10 design
  tests and 2 icon unit tests passed. Four existing database tests reported delayed
  database cleanup on Windows. The disposable cluster was stopped and removed.
- Playwright ran the rendered Askama fragment with the actual scripts and styles
  on localhost in headless Windows Chrome, Edge and a phone profile. All 17 applicable
  checks passed. Seven skipped cases belong to the opposite device type. Prompt and
  standalone events were simulated. Reviewed the Arabic disclosure with mixed-script
  branding. This is separate from school staff acceptance.
- The installation script measured 1,249 bytes gzip. The largest tested home script
  set measured 25,411 bytes including htmx, below 30 KiB. Measurements use the LF
  source shipped by the Linux build. The tokens budget passed on an LF export of
  the staged Git tree. On a CRLF checkout the unchanged attendance script exceeded
  its own limit by 21 compressed bytes.

## Physical tests

| Computer | Browser | Install and retry | Quit and return | Two schools |
| --- | --- | --- | --- | --- |
| Windows | Edge | Pending | Pending | Pending |
| Windows | Chrome | Pending | Pending | Pending |
| macOS | Edge | Pending | Pending | Pending |
| macOS | Chrome | Pending | Pending | Pending |
| macOS 14+ | Safari | Pending | Pending | Pending |

Record browser and OS versions, times and anonymous results only. The physical checks
require two authorised HTTPS fixture school hosts. Do not use real school data.

## Release evidence outstanding

- Verify shared-computer sign-out, print and save, offline attendance and push on installed systems.
- Measure deployed Worker CPU, database trips, subrequests and slow-mobile startup.
- Obtain Arabic-speaking school staff review and run the five-person next-day trial.
