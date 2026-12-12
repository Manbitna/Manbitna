# Performance (022 FR-017)

Measured 2026-12-12 on the Android emulator (Pixel 8 profile, API 34, arm64, debuggable demo build), fictional demo school.
An emulator on a laptop is faster than a mid-range phone and a debuggable build is slower than release, so these are
a smoke measure, not a device benchmark; the device run stays open (below).

| Measure | Result | Budget | Notes |
|---|---|---|---|
| Cold start to first frame (`am start -W`, TotalTime, 3 runs, demo build) | 675, 693, 708 ms | 2 000 ms | Signed-out, role picker as the first screen |
| Download size, release APK (minified, unsigned) | 3.8 MB | 15 MB | `:app:assembleRelease` |
| Demo APK (not shipped) | 16.4 MB | n/a | Debuggable, no shrinking |
| Scroll jank, tuition list, 12 flings up and down on the emulator (`dumpsys gfxinfo`, 496 frames) | 9 janky frames (1.8%), frame time p50 17 ms, p90 23 ms, p99 29 ms | under 5% janky | Emulator with software GPU; a device run stays open |
| Request budget of the office home | 1 call (`/home/summary`), refreshed every 300 s while the screen is resumed | 50 subrequests per request | Server side; the app adds no polling elsewhere |

Lists page by cursor (50 rows, `LazyColumn` with stable keys), so a long list never composes all rows.

Open: scroll jank (frame time) on a physical mid-range device, and cold start of the release build on a device. Neither
could be measured here; the number to beat is 2 s and 0 janky frames in a 3 s fling of the tuition list.
