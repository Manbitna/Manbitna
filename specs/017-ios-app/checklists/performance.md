# Performance

## iPhone (017 FR-042, T080, T102)

Measured 2026-12-12 with `ios/ManbitnaUITests/LaunchTests.swift`, Debug build of the `Manbitna-Demo` scheme, on the
iPhone SE (3rd generation) simulator (iOS 26.4, the smallest and slowest screen of the supported set), against a local
demo devserver. Five runs each. A simulator on a laptop is not a phone: these are upper-bound-ish for CPU (Debug, no
optimisation) and say nothing about the radio.

| What | Result | Budget | Verdict |
|---|---|---|---|
| Cold launch, first frame presented and responsive (`XCTApplicationLaunchMetric`) | 1.36 s average (1.33 to 1.38 s, 1.1 % deviation) | under 2 s | pass |
| Cold launch until the director's home answers a tap (terminate, launch, menu button hittable; includes the test's own polling) | 4.41 s average (4.39 to 4.43 s) | under 5 s | pass, near the budget |
| Student directory scroll, hitch ratio | not measured | none dropped frames | open |

Why scrolling is open: `XCTOSSignpostMetric.scrollingAndDecelerationMetric` and `XCTHitchMetric` return no values on
the simulator (the test passes and prints nothing). `testStudentDirectoryScrolls` is in place; run it on a phone:

```bash
MANBITNA_TEST_API_URL=http://<mac>:<port> ios/scripts/xcb.sh test -only-testing:ManbitnaUITests/LaunchTests \
  -destination 'platform=iOS,name=<phone>'
```

What is in place for smooth lists: `LazyVStack` in every long list (follow-up, search, inventory, registers, drawer,
directories); rows draw from already-loaded values; no work on the main thread beyond drawing.

Network behaviour: the office home asks the school once per 300 s while it is on screen, and again when the app becomes
active; search waits 300 ms after the last key and ignores the answer of an older query; a directory print fetches one
document of at most 100 rows.

## Android (022 FR-017)

Measured 2026-12-12 on the Android emulator (Pixel 8 profile, API 34, arm64, debuggable demo build), fictional demo school.
An emulator on a laptop is faster than a mid-range phone and a debuggable build is slower than release, so these are
a smoke measure, not a device benchmark; the device run stays open (below).

| Measure | Result | Budget | Notes |
|---|---|---|---|
| Cold start to first frame (`am start -W`, TotalTime, 10 runs, demo build) | median 638 ms, range 620 to 708 ms | 2 000 ms | Role picker as the first screen; emulator |
| Download size, release APK (minified, unsigned) | 3.8 MB | 15 MB | `:app:assembleRelease` |
| Demo APK (not shipped) | 16.4 MB | n/a | Debuggable, no shrinking |
| Scroll jank, tuition list, 12 flings up and down on the emulator (`dumpsys gfxinfo`, 496 frames) | 3 runs of about 500 frames: janky 3.2%, 1.4%, 1.6%; p50 17 to 19 ms, p90 20 to 26 ms, p99 27 to 57 ms (first run includes loading the pages) | under 5% janky | Emulator with software GPU; a device run stays open |
| Request budget of the office home | 1 call (`/home/summary`), refreshed every 300 s while the screen is resumed | 50 subrequests per request | Server side; the app adds no polling elsewhere |

Lists page by cursor (50 rows, `LazyColumn` with stable keys), so a long list never composes all rows.

Open: scroll jank (frame time) on a physical mid-range device, and cold start of the release build on a device. Neither
could be measured here; the number to beat is 2 s and 0 janky frames in a 3 s fling of the tuition list.


## Reduce Motion

Every file that starts an animation or a moving transition reads `accessibilityReduceMotion`; `ReduceMotionTests` fails when a new one does not. Not walked on a device.

Scroll hitches: the simulator returns no hitch values (`XCTHitchMetric`, signpost metrics), so no scroll number is recorded; the `LaunchTests` scroll test stays for a phone.
