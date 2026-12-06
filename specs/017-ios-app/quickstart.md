# Quickstart: validating 017 Native iPhone app

Fictional data only. Each check names the requirement it proves. Commands are run from the
repository root on a Mac with Xcode 16 or later.

## Prerequisites

- Xcode 16+, an iOS 17+ simulator, the Rust toolchain and the local database (`docs/SESSIONS.md`).
- For device checks: an Apple Developer Program team, a development iPhone on the reference model
  (research R18), and staging configured with the APNs values (`infra/README.md`, "School inbox
  delivery").

## 1. Generated sources are fresh

```sh
cargo run -q -p tokens -- build && cargo run -q -p tokens -- verify   # Tokens.swift, fonts, icons, component parity (C01–C02)
cargo run -q -p i18n-export -- --check                                 # strings.xml and Localizable.xcstrings (C03)
ios/ManbitnaAPI/sync-contracts.sh --check                              # contracts copied into the API package
```

Expected: no diff, exit 0.

## 2. Unit and contract tests

```sh
# Database once per session: docs/SESSIONS.md ("A database for tests"), then:
export DATABASE_URL_OWNER=postgres://postgres@localhost:54329/postgres MANBITNA_REQUIRE_DB=1
MANBITNA_DEMO=1 MANBITNA_PORT=8797 cargo run -q -p devserver --features demo &
until curl -sf http://localhost:8797/ >/dev/null; do sleep 1; done          # wait until it serves
xcodebuild test -project ios/Manbitna.xcodeproj -scheme Manbitna-Demo -configuration Demo \
  -destination 'platform=iOS Simulator,name=iPhone 16' MANBITNA_PORT=8797
```

Expected: navigation access cases match Android (parity contract), offline store and sync engine
cases pass (FR-013–FR-015), digits/dates, CSV/XLSX parity (FR-022), contract tests reach every
operation the app uses with no schema error.

## 3. UI journeys on the simulator (demo devserver)

| # | Journey | Expected | Proves |
|---|---|---|---|
| V1 | Sign in as the demo teacher, open today's register, mark all, send | Confirmation time, read-only, counts match | US1-1, US1-2 |
| V2 | Stop the devserver, mark a second register, send, kill the app, restart the devserver, relaunch; the test repeats 20 times | "Saved on this phone" survives every time; then sent once, counts match; zero lost or duplicated marks over 20 runs | US1-3, US1-4, SC-003 |
| V2b | Expire the session while a register is pending, sign in again as the same teacher | Work shown as "needs sign-in", then sent once; a different teacher signing in sees nothing | FR-014, FR-015, research R4 |
| V2c | Kill the app with a dirty notice draft and a pending register | Both restored on relaunch | spec edge case, research R14 |
| V3 | Sign out with a pending register; sign in as another demo teacher | No trace of the first teacher's pupils or marks | US1-5, FR-010 |
| V4 | Office publishes a notice; guardian opens it, then acknowledges | Opened and acknowledged recorded separately | US2-3, FR-020 |
| V5 | Guardian of two children switches child | Only that child's attendance and week; child shown on each screen | US2-4 |
| V6 | Director: invite, change role, cover decision, audit, palette change | Each reachable by navigation; palette applies without update | US3-1, US3-2, edge case |
| V7 | Office calls an absent pupil's guardian (simulator logs the `tel:` URL), chooses an outcome | One contact attempt | US3-3, FR-021 |
| V8 | Import the shared CSV and XLSX fixtures | Same rows as web and Android | US3-4, FR-022 |
| V9 | Demo entrance, change role three times, send a notice, open the mailbox, start over | Message in the mailbox; nothing sent | US4, FR-029, FR-030, SC-008 |
| V10 | V1, V4 and sign-in in Arabic at the largest text size, in dark mode, then in French | Accessibility audit passes; RTL order in Arabic, LTR in French | US5, FR-024–FR-028 |

## 4. Server checks

```sh
cargo test -p app -- inbox_ apns well_known school_host
cargo test -p access-tests -- inbox_devices
cargo test -p app --features demo --test demo_mailbox
```

Expected: `apns` registrations validate and are tenant-scoped; a demo server refuses `apns`; the
AASA route returns no apps when `IOS_APP_IDS` is unset and the listed apps otherwise, on the apex
and on a school host, while other `/.well-known/` paths stay refused on school hosts; APNs response
handling in `push.js` (success, expired destination, provider-token refresh, retry) matches
[push-and-links.md](contracts/push-and-links.md) against a stubbed APNs endpoint.

## 5. Device checks (development iPhone, staging)

| # | Check | Expected | Proves |
|---|---|---|---|
| D1 | APNs spike: staging sends one notice to the iPhone | Notification arrives; lock screen shows school name and generic prompt only | R7, FR-018 |
| D1b | Staging sends 40 notices over a day to 2 reachable iPhones with notifications allowed; record the time each is **shown on the phone** (not APNs acceptance) | ≥ 95% shown within 1 minute; 100% in the inbox | SC-005 |
| D2 | Tap the notification while signed into another school | Explicit switch, then the notice; access re-checked | FR-017, edge case |
| D3 | Open an invitation and an inbox link from Mail on the apex and a school host | Opens in the app, right school; invitation not consumed by opening | FR-009 |
| D4 | Refuse notifications, then open the inbox | Explanation and link to system settings; notices still in the inbox | FR-019 |
| D5 | Airplane mode register, restart the phone, unlock, reconnect, wait | Marks survive the restart; sent by the background task or at next opening; never twice | FR-014, R6, SC-003 |
| D6 | VoiceOver: sign in, take a register, open the guardian home and switch child | Every control labelled; each pupil and new mark announced; selected child announced | US5-3, SC-006 |
| D7 | Ten cold launches on the reference iPhone, signed in as a teacher with a cached context, timed until today's first register is hittable | Median ≤ 2 s (`XCTApplicationLaunchMetric` recorded alongside) | FR-031, SC-007 |
| D8 | Delete and reinstall the app | Signed out; no previous school data | FR-007, R4 |

## 6. Size

The CI `ios` job fails when the unsigned Release `.app` exceeds 15 MB (FR-032, SC-007). Record the
measured size in `checklists/performance.md`.

## 7. Before release

Arabic-speaking school users review the iPhone wording and first-use journeys (SC-006). The founding
school's teachers complete SC-002 on their own iPhones with fictional data.
