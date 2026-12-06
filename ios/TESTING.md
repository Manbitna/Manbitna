# Testing the iPhone app against a devserver (feature 017)

Contract tests, the fixtures pass and the UI tests talk to a real devserver (research R16). Fictional
data only; the devserver makes its own throwaway database on every start.

## Start a devserver

Needs a throwaway PostgreSQL server (`docs/SESSIONS.md`, "A database for tests"). On macOS with
Homebrew:

```sh
B=$(brew --prefix postgresql@17 2>/dev/null || brew --prefix postgresql@15)/bin
$B/initdb -D target/pg -A trust -U postgres
$B/pg_ctl -D target/pg -o "-p 54329 -h 127.0.0.1" -w start
```

```sh
url=$(ios/scripts/devserver.sh demo 8797)        # demo school (010); prints http://localhost:8797/api/v1
url=$(ios/scripts/devserver.sh fixtures 8798)    # the fixture schools Sidr and Nour (003 timetable, 004 attendance)
ios/scripts/devserver.sh stop 8797
```

`DATABASE_URL_OWNER` defaults to `postgres://postgres@localhost:54329/postgres`. Use
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS` as for any cargo build.

## Run

```sh
# Demo: unit tests and the demo contract tests (Demo test plan, the default)
MANBITNA_TEST_API_URL=$url ios/scripts/xcb.sh test -only-testing:ManbitnaTests

# Fixtures: people of both schools sign in by one-time code read from /dev/outbox (Fixtures test plan)
MANBITNA_TEST_API_URL=$url ios/scripts/xcb.sh test -testPlan Fixtures -only-testing:ManbitnaTests/ContractFixturesTests
```

Without `MANBITNA_TEST_API_URL` the contract suites are skipped, so a plain `ios/scripts/xcb.sh test`
passes. The test plans (`Demo.xctestplan`, `Fixtures.xctestplan`, referenced by both schemes) pass the
variable through and set `MANBITNA_TEST_MODE` (`demo` or `fixtures`). A test plan cannot select a Swift
Testing suite by name (it selects nothing and passes), so select it with `-only-testing`.

Run the app tests without `CODE_SIGNING_ALLOWED=NO`: unsigned, the simulator Keychain refuses the app
(`-34018`) and the session store tests fail.

## What the harness gives a test

- `ManbitnaTests/Contract/ContractHarness.swift`: `ContractHarness.shared.demo(.teacher)` signs in a
  demo persona (`/demo/enter`, one visitor copy per persona, entered one after the other);
  `.fixture(.yusuf)` signs in a fixture person by email code. Both return an `API` carrying a static
  bearer token. `read("operation") { … }` records a mismatch with the operation and the field.
- `ManbitnaUITests/Support/`: `ManbitnaUITestCase` and `AppLaunch` (below), `FixturePerson` and
  `DevOutbox` (the sign-in code of a fixture person, for typing it on the sign-in screen).

## UI test launch hooks

`AppLaunch.makeApp()` sets these launch environment values; the app reads them in debug and demo builds.

| Variable | Meaning |
|---|---|
| `MANBITNA_API_URL` | API base, read by `API.configuredBaseURL` (already implemented). |
| `MANBITNA_UI_LANGUAGE` | `ar`, `fr` or `en`: the effective language before any person or school preference is known. The app never follows `-AppleLanguages` (research R10), so this hook is how a test picks the language. Read by `AppModel.launchLanguageOverride`. |
| `MANBITNA_UI_REVOKE_SESSION` | `1`: at launch, before the app asks the school who the person is, the app signs its own stored session out on the school (001 `POST /auth/sign-out` with that token, outside the app's own client) and keeps the token. The next request is answered `401`, so the app goes through its real expired-session path with its offline work still on disk (V2b). Set by `AppLaunch(revokeSession: true)`; the connection must be `.server`. Implemented in `App/UITestHooks.swift`, debug and demo builds only. |

V2b is therefore: sign in, relaunch with `.none`, mark a register, relaunch with `AppLaunch(connection: .server,
revokeSession: true)`; the register shows "needs sign-in" and signing in again as the same teacher sends it once.

Largest text is the launch argument pair `-UIPreferredContentSizeCategoryName
UICTContentSizeCategoryAccessibilityXXXL` (`AppLaunch.largestText`). Dark mode is
`XCUIDevice.shared.appearance` (`AppLaunch.dark`, `setDarkMode`), reset after each test.
`performAccessibilityAudit()` records each issue as a test failure; `assertRightToLeft(_:)` and
`assertLeftToRight(_:)` compare the centres of consecutive elements.

## Simulating "no connection"

A running app cannot be cut off from the devserver (there is no control channel to it, and the
simulator has no airplane-mode switch for tests). `relaunch(AppLaunch(connection: .none))` restarts the
app with `MANBITNA_API_URL` pointing at a closed port, which the app reads as offline; relaunching with
`.server` is the return of the connection. Trade-off: in-memory state is lost at each switch, so what
must survive (the Keychain session, a pending register, drafts) has to survive on disk, which is the
claim the offline journeys test. It cannot show a connection dropping in the middle of a request: the
sync engine's unit tests cover retries and timeouts, and device check D5 covers airplane mode.
