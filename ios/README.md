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
