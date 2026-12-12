# Performance (017 FR-042, T080, T102)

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
