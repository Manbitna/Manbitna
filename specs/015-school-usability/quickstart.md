# Acceptance walkthrough

Use the native devserver against a throwaway PostgreSQL 17 database and its fictional schools;
use a distinct `MANBITNA_PORT` per run. Use the demo separately for its seven personas.

1. **Register:** open a writable school register, mark one pupil offline, immediately submit
   with pupils missing, reconnect and reload. Complete the rest and submit. Check the original
   pupil in the school's record, not just the phone. Repeat a lost response and a second-device
   submission. Reopen a submitted roster and compare counts. Correct one named pupil with reason.
2. **Android:** use the teacher, guardian, student and office entries from Home, not direct links.
   In airplane mode restart an eligible teacher register, then return online. Change account,
   membership and school; check isolation and expired cover. Try Back, rotation, keyboard and
   the largest font/display settings. Record whether each result is a unit/render or device check.
3. **Families/office:** run the Friday closure and Saturday programme; switch between compound
   sibling names, read a notice from home and explicitly acknowledge once. Verify staff contact
   outcomes count once, restrictions remain in force, and absence confirmation updates its screen.
4. **Layouts/account:** exercise every implicated office tab at 390/768/1280 px and keyboard
   skip; read overlapping lessons at 600/1024 px too. Try 200% font, RTL and LTR. Retry a failed
   contact save and a resend code. Archive a fictional campus only after a reason. Verify grant-only
   operator list paging and the standalone demo receipt on a narrow phone.
5. Run targeted Rust and Playwright suites, DB and Android regression checks, token verification/
   budgets and Fluent export parity. Retain the distinction between local results, CI and
   pilot-staff/hardware observations.

## Web register upgrade from v1

- Before rollout, ask teachers to reconnect in their usual browser profile and school address,
  verify the marks on the school's register from a fresh signed-in page, and report any
  discrepancy to the office. Do not rely on the v1 local display as proof of delivery.
- For each previously used origin, close older register tabs and open My Registers online.
  The new worker deletes only the obsolete `registers-v1` private HTML cache and updates the
  `/s/` worker in place so the same push registration survives. Visit the needed registers
  online once to refresh eligible offline copies. Do not clear browser/site data, unregister
  the old scope, or move data between the apex and school addresses to force an upgrade.
- The legacy `marks` and `batches` stores do not prove account or membership ownership. They
  stay quarantined in the same browser; no mark, name, or batch is used by v2. The generic
  notice reports only that data from the earlier version exists, not that any mark is still
  unsent. The new server also rejects unbound JSON writes from a v1 tab that remains open.
  If a browser tab holds the old database open, close that tab and use **Try again** while
  keeping the current register open.
- If marks are missing, have the teacher and office reconcile against the school register and
  an independently verified source such as the paper register. Enter verified missing marks
  through the authorized draft or append-only correction flow. Do not inspect, export, or
  resend unowned records, even if a pupil or register ID matches. If there is no independent
  evidence, treat them as unrecoverable through the app and escalate to the office. Leave the
  quarantined records untouched pending the school's retention decision.

## Linux WebKit register check

Use the official Playwright image matching `package-lock.json`. Start a fresh native product
fixture on port `19493`, reachable as `host.docker.internal`, with its fictional dev mailer.
In the container, mount the checkout at `/repo` and a writable results directory at `/results`.
Use a test certificate for `localhost` and trust its CA in the container and Node; do not set
`ignoreHTTPSErrors`. From `/repo`, set `DATABASE_URL_OWNER=fixture` (a gate for the browser suite,
not a DB address), `MANBITNA_E2E_TLS_CERT` and `MANBITNA_E2E_TLS_KEY`, then run:

```sh
node tests/fixtures/attendance/https-register-link.cjs
```

The fixture cuts the register's transport for the cache navigation check. Playwright's
`setOffline(true)` in Linux WebKit also blocks a minimal service worker from answering a
navigation from CacheStorage. The transport cut exercises the real worker without that
emulation limitation. The test still checks the controlled page, cached HTML, sign-out refusal
and same-account recovery. Two other worker scenarios use Chromium-only worker APIs. This is
Linux WebKit coverage, not a physical iPhone test.

## Android register store upgrade from v1

- Before rollout, ask teachers who took registers offline on the earlier app to reconnect, open
  those registers online and compare them with the school's register; report any difference to
  the office. The earlier app's own display is not proof of delivery.
- The upgrade copies every version 1 mark row and sealed batch, byte for byte, into a quarantine
  on the phone and drops the cached rosters (pupil names). Version 1 rows name no account, school
  or membership, so nothing in the quarantine is shown, merged into a register, matched to a
  pupil or sent, for any account. The teacher and office see one generic notice that register
  data from the previous version exists; it does not say that any mark is unsent.
- If marks are missing, the teacher and office reconcile against the school register and an
  independently verified source such as the paper register, then enter the verified marks through
  the authorized register (draft) or append-only correction flow. Do not inspect, export or
  resend quarantined records (no device backup, `adb` or file extraction), even if a pupil or
  register ID seems to match. Without independent evidence, treat them as unrecoverable through
  the app and escalate to the office.
- Clearing the app's data or uninstalling it deletes the quarantine; do it only after the school's
  retention decision. Signing out, a demo reset and the 72-hour roster limit never touch it.
