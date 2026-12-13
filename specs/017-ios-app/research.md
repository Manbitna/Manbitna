# Research: 017 Native iPhone app

Decisions for the plan. Each one keeps the iPhone app as close as possible to the Android app
(`android/`), reuses the server unchanged where it can, and adds no third-party runtime dependency
unless the alternative is clearly worse.

## R1. Language, UI and minimum system

**Decision**: Swift 6 language mode, SwiftUI with the Observation framework (`@Observable`),
`NavigationStack`, Swift concurrency. Minimum **iOS 17**. Xcode 16 or later.

**Rationale**: founder decision (Swift and SwiftUI, constitution 1.7.1). iOS 17 is the first
release with Observation, `performAccessibilityAudit()` in UI tests and String Catalogs at full
strength; it runs on the iPhone XS/XR (2018, A12) and every later model, which covers the
second-hand iPhones common in Algeria. iPhone 8/X owners keep the installed web app (spec edge
case).

**Alternatives considered**:
- **iOS 16**: adds the iPhone 8/X but needs `ObservableObject` everywhere and loses the UI-test
  accessibility audit. Can be revisited if the founding school reports such phones.
- **UIKit**: more code for the same screens; SwiftUI matches Compose's declarative model, which
  makes porting Android screens mechanical.

## R2. Project layout and build files

**Decision**: `ios/` at the repository root next to `android/`:

- `ios/Manbitna.xcodeproj` committed, using Xcode 16 **synchronized folders**, so adding a Swift
  file never edits the project file (no merge conflicts between sessions).
- One app target `Manbitna`, one unit-test target, one UI-test target.
- One local Swift package `ios/ManbitnaAPI` holding the generated API client (R3).
- Build settings in `ios/Config/*.xcconfig` (`Debug`, `Release`, `Demo`), never in the project file.

**Alternatives considered**: XcodeGen or Tuist (a generator to install and keep in step for one
app target); a pure Swift package (cannot produce an app with entitlements).

## R3. API client from the OpenAPI contracts

**Decision**: Apple's `swift-openapi-generator` as a SwiftPM build plugin in `ios/ManbitnaAPI`,
with `swift-openapi-runtime` and `swift-openapi-urlsession` (the URLSession transport). One
module per contract file: `specs/{001,002,003,004,005,010}-*/contracts/openapi.yaml`, copied by a
script (`ios/ManbitnaAPI/sync-contracts.sh`, checked in CI) because SwiftPM plugins only read
files inside the target. Generated code is not committed.

Where the Android app hand-writes a client (`android/app/.../api/AttendanceApi.kt`,
`SchedulingApi.kt`, `SchoolClients.kt`) because a contract lagged the server, the iPhone work
**fixes the contract first** (constitution: contract-first), then generates. A contract test target
(R16) calls the local devserver with the demo data so a contract that disagrees with the server
fails in CI.

**Rationale**: first-party, async/await and `Sendable` output, no generated code to review or
commit; the runtime is two small packages. Constitution: "both clients are generated from it".

**Alternatives considered**:
- **OpenAPI Generator `swift6`** (same tool and version as Android, 7.12.0): one tool for both
  clients, but the Swift 6 generator is marked beta in that line and commits a large generated tree.
- **Hand-written client**: contradicts the constitution and doubles the drift Android already has.

## R4. Sign-in session and secure storage

**Decision**: the same opaque bearer token as Android (001 JSON API, `Authorization: Bearer`). Stored
in the **Keychain** with `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` (not in backups, not
moved to a new phone, readable by background tasks after the first unlock). Keychain items survive
an app deletion, so on the first launch after an install (no marker in `UserDefaults`) the app
deletes any leftover Keychain items before reading them.

Two different events, as on Android (`auth/OfflineIdentity.kt`, `attendance/sync/OfflineHousekeeping.kt`):

- **Session no longer valid** (`401`, expiry): the token is removed, but pending register work is
  kept under its owner (account, school, membership, role) in a "needs sign-in" state. When the
  **same account** signs in again and the school confirms the membership, the work resumes with the
  new token. Another account never sees it.
- **Explicit sign-out or sign out everywhere**: the token, cached rosters and context, and the
  device registrations (R7) are removed. Unsent marks follow 004 R4: never purged silently; the
  sign-out confirmation names the unsent registers and offers to send them first or discard them.

The offline owner key is the account identifier, not the session digest (the session digest only
scopes navigation and drafts, R14).

**Alternatives considered**: `UserDefaults` or a file (not encrypted at rest with a hardware key);
`kSecAttrAccessibleWhenUnlocked` (blocks background sending while the phone is locked).

## R5. Offline registers on the phone

**Decision**: one JSON file per register, `Codable`, under
`Application Support/offline/<account>/<school>/<membership>/<register>.json`, file protection
`completeUntilFirstUserAuthentication`, directory marked `isExcludedFromBackup`. The file holds the
roster as last fetched, the current marks, the sealed batches and the open batch of the **004 R3
sync protocol** (client `batch_id` UUIDv7, `op_id` per mark, optional `submit`), unchanged.

**Why files despite 004 R4**: 004 R4 rejected files on Android because a crash between "mark" and
"queue" could lose a tap. Here a tap and its queue entry live in the **same file**, rewritten whole
with `Data.write(options: .atomic)` (write to a temporary file, then rename), so each tap is one
atomic write; there is no second store to get out of step with. Writes for one register are
serialized by one actor.

Retention follows 004 R4, with two separate clocks (data model):

- **Roster** (names): usable for 72 hours after the register's date; deleted then, at explicit
  sign-out and when the membership ends.
- **Unsent work** (marks and batches): never purged silently. After its roster is gone it is kept
  without names; older than 72 hours, or under a membership that ended, the screen asks the teacher
  to send or discard it (`RegisterViewModel.kt`, 004 R4).

A small cached **verified context** (account, school, membership, role, permissions, school
branding, digits and dates, verified time) is stored beside it, with the same eligibility rule as
Android's `VerifiedIdentity` (usable for 72 hours after the school last confirmed it, never granting
anything the school refused). It is what lets the app open a usable home and registers without a
connection (R18).

**Prefetch** (004 R4): when the app opens and from the background refresh task (R6), fetch
`GET /registers/mine` for today to the day after the next two teaching days, and each register view.

**Rationale**: a register is at most a few kilobytes; one file per register needs no schema
migrations, and "delete everything for this account" is one directory removal.

**Alternatives considered**: SwiftData (schema migrations and a heavier runtime for tiny data);
SQLite through GRDB (a dependency) or the raw C API (much more code for the same result). If a
later feature needs queries across registers, move to SQLite then.

## R6. Sending saved marks in the background

**Decision**: send pending batches (1) when the app becomes active, (2) when `NWPathMonitor` reports
a usable path while the app runs, (3) from a `BGAppRefreshTask` the system schedules
opportunistically (it also runs the prefetch, R5). The indicator states match 004/015: saved on this phone, sending, received with
the school's time. As with Safari on iPhone (004 quickstart V15), a register may stay "saved on this
phone" until the app is opened; the copy says so.

**Alternatives considered**: background `URLSession` upload tasks (need request bodies as files and
a delegate dance; the batches are tiny and the protocol already retries safely); silent pushes to
wake the app (best-effort, throttled, and needs a server trigger for no gain).

## R7. Notifications: direct to Apple's push service from the Worker

**Decision**: add an **`apns`** device kind and send directly from the Worker to APNs with
token-based authentication (ES256 JWT signed with the Workers Web Crypto API, the same primitive
`crates/worker/src/push.js` already uses for VAPID). Settings: `INBOX_APNS_TEAM_ID`,
`INBOX_APNS_KEY_ID`, `INBOX_APNS_PRIVATE_KEY` (secret), `INBOX_APNS_TOPIC` (bundle id),
`INBOX_APNS_HOST` (sandbox for staging, production for production). The JWT is cached for 50
minutes (Apple accepts 20–60). The alert carries the existing `PushAlert` title (school name) and
generic prompt and a custom `path` key; never personal data (005 FR-010). `410 Unregistered` and
`400 BadDeviceToken` map to `DESTINATION_EXPIRED`, which already revokes the registration.
`403 ExpiredProviderToken` or `InvalidProviderToken` drops the cached JWT and retries once with a new
one before counting as a failure. `429` and `5xx` use the existing dispatch retry with lease and
backoff; an alert that is late by more than its `ttl_seconds` is dropped, as for FCM.

**Registration renewal**: the server keeps a registration for 30 days and each new registration
revokes the session's previous one (`crates/db/src/inbox/dispatch.rs`). The app registers again on an
authenticated launch when its last successful registration is more than a day old, when the APNs
token changed, or after a failed attempt. The demo
build registers kind `demo` and never reaches APNs (constitution; `crates/app/tests/demo_mailbox.rs`).

**HTTP/2 check**: APNs accepts only HTTP/2. Deployed Workers reach it (Cloudflare's proxy speaks
HTTP/2 to the origin; cloudflare/workerd#4841), but local `workerd` cannot. The first task is a
staging spike that sends one alert to a development iPhone; local runs use the demo kind.

**Ceiling**: one APNs host per environment means a TestFlight build pointed at staging gets
production tokens that the sandbox host rejects. Acceptable while distribution is out of scope; the
distribution spec stores the environment per registration if it needs that.

**Permission timing**: the app asks for notification permission when the person first opens the
inbox or turns notifications on in its settings, never at first launch (FR-016); a refusal shows the
015 FR-040 explanation and a link to the system settings.

**Alternatives considered**: Firebase Cloud Messaging relaying to APNs (reuses the FCM adapter but
adds the Firebase iOS SDK, a Google dependency and several megabytes to the app); a third-party
push service (cost and another vendor).

## R8. School links open the app (universal links)

**Decision**: serve `/.well-known/apple-app-site-association` from
`crates/app/src/web/well_known.rs`, next to `assetlinks.json`, on every host the Worker answers
(apex, staging and each school host from 014). School hosts currently refuse any path outside a
short public list (`crates/app/src/school_host.rs`); the exact AASA path is added to that list,
nothing else under `/.well-known/`. Apple's documentation asks each subdomain to serve its own file,
so serving it on school hosts as well as the apex covers the wildcard entitlement whichever host
Apple fetches. App IDs come from a setting `IOS_APP_IDS`
(`TEAMID.com.manbitna.app`, plus `.demo`); unset, the route returns no apps, as `assetlinks.json`
does. Paths: `/i/*` (invitations) and `/inbox/open/*` (inbox alerts), the same set as Android's App
Links. Entitlement: `applinks:manbitna.com`, `applinks:staging.manbitna.com`,
`applinks:*.manbitna.com`. An unknown path received by the app opens Safari.

**Note**: Android's manifest lists only the apex and staging hosts, not school hosts (014). That is
an Android gap to record in 015/014, not a change made here.

## R9. Shared look: tokens, fonts and icons

**Decision**: extend `tools/tokens` with `gen_swift.rs` (beside `gen_kotlin.rs`) that writes
`ios/Manbitna/UI/Theme/Tokens.swift` from `design/catalog.json` and `design/tokens.json`: palettes,
Waha and Daftar styles, light and dark, spacing, radii, motion and type scale. Fonts are the same
TTF files Android ships (`noto_kufi_arabic.ttf`, `plex_arabic_400.ttf`, `plex_arabic_600.ttf`),
copied by the generator and registered in `Info.plist`; `tokens verify` checks they are
byte-identical. Icons: `gen_icons.rs` also writes an asset catalog (`Icons.xcassets`) of SVG
image sets with vector data preserved and `language-direction` set for the mirrored icons.
`tools/tokens/src/parity.rs` learns a third directory, `ios/Manbitna/UI/Components/`, so every
numbered component in `specs/009-design-system/contracts/components.md` must exist on all three
clients.

## R10. Translations and the effective language

**Decision**: `tools/i18n-export` gains an iOS target that writes one String Catalog,
`ios/Manbitna/Resources/Localizable.xcstrings`, from `locales/{ar,fr,en}.ftl` with the same lint
(the subset Android can express is also what a String Catalog can express). Placeholders become
`%N$@`, `$count` becomes `%N$lld` with plural variations; `$gender` selects become suffixed keys as
on Android. `--check` covers both outputs.

The person's effective language (015 FR-037) is applied in-app, not from the phone settings: text is
looked up in that language's compiled `.lproj` bundle, and the SwiftUI environment receives its
`locale` and `layoutDirection`. UIKit-backed chrome (navigation bar, the edge back swipe, sheets)
follows `semanticContentAttribute` set on the window when the language changes; a UI test asserts
that the back swipe and the navigation bar are mirrored in Arabic.

**Alternatives considered**: `Localizable.strings` plus `.stringsdict` (two formats for one job);
following the phone language (contradicts 015 FR-037).

## R11. Digits, dates, names and search

**Decision**: port `android/.../ui/SchoolDigits.kt` and `SchoolDates.kt` to Swift and test them
against the same cases. Mixed-direction values are wrapped in Unicode isolates exactly where the
Android components do. Arabic-tolerant search stays on the server (constitution I); the app sends
the query as typed.

## R12. Roster import on the phone

**Decision**: port `android/.../imports/CsvReader.kt` and `XlsxReader.kt` to Swift with no
dependency: a small ZIP reader over the central directory using Apple's `Compression` framework for
deflate, and Foundation's `XMLParser` for the sheet and shared strings. A parity unit test reads the
same fixtures as `android/app/src/test/.../imports/CanonicalRowsParityTest.kt` and
`tests/e2e/students/import-parser.spec.ts` and expects identical canonical rows. Files are chosen
with SwiftUI's `fileImporter` (CSV, XLSX).

**Alternatives considered**: ZIPFoundation or CoreXLSX (dependencies for about 200 lines of code).

## R13. Calls, receipts and other phone features

- **Calls**: open `tel:` through `openURL`; when the app becomes active again the outcome sheet
  asks for the explicit outcome (one contact attempt, 015 FR-028), like `MbCallSheet`.
- **Receipts**: feature 006 is not built. When it is, the iPhone shows the server's HTML receipt in
  a `WKWebView`, prints with its print formatter and shares a PDF made with `createPDF`. No receipt
  is drawn natively, so the number and content stay exactly as issued (constitution V).
- **Files and photos**: only the import picker; no camera, contacts, location or tracking, so the
  privacy manifest (`PrivacyInfo.xcprivacy`) declares only the required-reason APIs actually used
  (`UserDefaults`, file timestamps).

## R14. Navigation, roles and state restoration

**Decision**: port `android/.../home/SchoolNavigation.kt` as is: a `SchoolPage` enum, a
`SchoolRoute` with identifier-only arguments, and `SchoolAccess.allows(page)`, driving a
`NavigationStack` path. The stack is saved with `SceneStorage` under the same scope (session digest,
school, membership, role) and restored only if it passes the same validation; otherwise Home.
`SceneStorage` gives no persistence guarantee, so losing it only costs the position, never data.

Drafts, as on Android: form drafts live per entry in memory (`ScopedEntryDrafts`) and survive
navigation, not the end of the process; **notice drafts** are the one durable draft, ported from
`inbox/DraftRecovery.kt` (encrypted, scoped to session and membership, expires after 24 hours, 005);
register marks are durable on their own (R5). A UI test terminates the app with a dirty notice draft
and a pending register and checks both come back. Record-level checks stay on the server.

## R15. Demo build

**Decision**: a `Demo` build configuration and scheme: bundle id `com.manbitna.app.demo`, its own
icon badge, API base URL from `Demo.xcconfig`, device kind `demo`, and the demo entrance, role
change, mailbox and start-over screens ported from `android/.../demo/`. Like Android's `INBOX_DEMO`,
the flag is a compile-time constant, so a demo binary cannot contain the real push path.

## R16. Tests

- **Unit tests** (Swift Testing): navigation access table (same cases as Android), offline store
  and sync engine (sealed batches, retries, roster and unsent clocks, needs-sign-in resume, explicit sign-out, two accounts), digits and
  dates, CSV/XLSX parity, string catalog lookups.
- **Contract tests**: the generated clients call a local devserver (`MANBITNA_PORT`, demo data) for
  every operation the app uses; a schema mismatch fails.
- **UI tests** (XCUITest) on the demo devserver: register online and offline (airplane mode is
  simulated by stopping the server), guardian notice and acknowledgement, role change, demo mailbox.
  Each main screen runs `performAccessibilityAudit()` (labels, contrast, Dynamic Type clipping,
  touch targets) and an RTL order check (first element is rightmost) in Arabic.
- **Server**: Rust tests for the `apns` kind (registration validation, tenant isolation, demo
  never sends), the AASA route, and the APNs adapter's error mapping.
- **Device checks** (quickstart): real push, universal links, VoiceOver, background sending and
  launch time on the reference iPhone.

Pixel snapshot tests are skipped: the accessibility audit and RTL checks cover what the constitution
requires; add `swift-snapshot-testing` if visual drift between Android and iPhone becomes a problem.

## R17. CI

**Decision**: a new `ios` job on GitHub-hosted `macos-15` (the repository is public, so macOS
minutes are free): check generated tokens, strings and contracts are fresh; `xcodebuild test` for
unit and UI tests on an iPhone simulator against the devserver built in the same job; build the
`Demo` configuration; fail if the unsigned Release `.app` exceeds 15 MB (a conservative stand-in
for the download size, which App Store thinning only reduces). Signing and uploading are out of
scope until the distribution spec. Pull requests and pushes run the app checks for changes to iOS,
contracts or iOS CI setup; server changes also run the contract tests. A failed change comparison
runs all iOS checks.

## R18. Reference device and performance

**Decision**: reference iPhone = the oldest model supported by iOS 17 (iPhone XR/XS class, A12).
Launch path reads the cached home and session from disk and renders before any network call, as
Android does. "Usable" means the role home's primary action (for a teacher, today's first register) is hittable.
Measured on that device by a UI test that times launch to that element, ten cold launches with the
cached verified context (R5), median ≤ 2 s; `XCTApplicationLaunchMetric` alone stops at the first
frame and is recorded only as a secondary number.

## R19. Accounts, keys and infrastructure

**Decision**: the Apple Developer Program membership (constitution 1.7.0) gives the team ID, the
APNs authentication key (`.p8`), the App IDs with Push Notifications and Associated Domains, and
development provisioning. These are console steps: add a runbook "Apple developer account" to
`infra/README.md` (“Things no provider can manage”). The APNs settings and `IOS_APP_IDS` are
declared as code (constitution: GitHub Actions variables and secrets belong to OpenTofu): GitHub
environment variables (`INBOX_APNS_TEAM_ID`, `INBOX_APNS_KEY_ID`, `INBOX_APNS_TOPIC`,
`INBOX_APNS_HOST`, `IOS_APP_IDS`) and one environment secret (`INBOX_APNS_PRIVATE_KEY`, its value
supplied to OpenTofu from a CI secret, like `email_api_key`) in `infra/envs/{staging,production}/main.tf`
through `infra/modules/github`. They are listed in the "School inbox delivery" table of
`infra/README.md` and passed to the Worker by the `wrangler secret bulk` step of
`.github/workflows/deploy.yml` (which already forwards every `INBOX_*` value). The FCM values are
still set by hand today; moving them into OpenTofu belongs to 005, not here. `IOS_APP_IDS` is not an
`INBOX_*` value, so the same step forwards it explicitly as a GitHub environment variable (it is
public, not a secret). The demo deployment receives neither. Nothing is created by hand beyond the
runbook. Note: `ANDROID_APP_CERT_SHA256` is read by the Worker but not forwarded by `deploy.yml`
today; that gap belongs to 001/005 and is recorded, not fixed, here.
