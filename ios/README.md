# Manbitna iPhone app (feature 017)

Swift 6, SwiftUI, iOS 17+, iPhone only. Spec, plan and tasks: `specs/017-ios-app/`.

```sh
ios/ManbitnaAPI/sync-contracts.sh          # copy specs/*/contracts/openapi.yaml into the API package
ios/scripts/xcb.sh test                    # build and run unit + UI tests on the simulator
SCHEME=Manbitna-Demo ios/scripts/xcb.sh build
```

Always build through `ios/scripts/xcb.sh`: it clears a shell's `CC`/`CXX`/`LDFLAGS`, works around
a global `safe.bareRepository=explicit`, and trusts the OpenAPI build plugin. Parallel builds
need their own `DD=/tmp/mb-dd-<name>`.

- `Manbitna/` app sources (Xcode synchronized folder: new files need no project edit)
- `ManbitnaTests/` unit and contract tests (Swift Testing)
- `ManbitnaUITests/` journeys, accessibility audit, RTL checks (XCTest)
- `ManbitnaAPI/` generated clients, one module per feature contract
- `Config/*.xcconfig` build settings (Debug, Release, Demo); never edit settings in the project file

The app icon (`Resources/Assets.xcassets/AppIcon`) is `brand/export/icon-512.png` scaled to 1024; generate a
1024 icon without alpha from `tools/brand` before any store submission (distribution spec).

## Try it on your iPhone

`ios/scripts/phone.sh <TEAM_ID>` (free Apple ID personal team is enough) writes a git-ignored
`Config/Local.xcconfig` and starts the demo server on the Wi-Fi; then run the `Manbitna-Demo` scheme on
the iPhone from Xcode. `ios/scripts/phone.sh <TEAM_ID> production` points the `Manbitna` scheme at
https://manbitna.com instead (bundle id `com.manbitna.app.personal`). Push notifications and universal links need the paid membership.

## Adding or finishing a school page

- Pages are routed by area: `Home/SchoolPageRouter.swift` asks each `PageArea` in `Pages/<Area>/<Area>Pages.swift`
  for a page; an area returns `nil` for a page it does not build yet, and the shell shows `PendingPageView`.
  Areas still empty: `Pages/OfficeAttendance` (T069, T070), `Pages/Admin` (T061), `Pages/Demo` (T073).
- Port the Android screen named in `specs/017-ios-app/contracts/parity.md`: same blocks, order, rules and Fluent
  ids (`R.string.a_b` → `l10n.t("a-b")`), built with the `Mb*` components and the generated client
  (`context.app.api.<module>`, `API.run`). The server decides access; `SchoolAccess` only hides navigation.
- New pages need no project edit (synchronized folders). Run `ios/scripts/lint.sh` and
  `cargo run -q -p tokens -- parity` (pages and components must match Android).
- Contract first: if a generated type lacks a field the server sends, fix `specs/*/contracts/openapi.yaml`,
  run `ManbitnaAPI/sync-contracts.sh`, never hand-write a client.
- Parallel sessions: give each its own `DD=/tmp/mb-dd-<name>` and its own simulator
  (`xcrun simctl create`, boot headless, delete after), and its own devserver port.
