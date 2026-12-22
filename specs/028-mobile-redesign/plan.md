# Implementation Plan: Mobile school office redesign

**Branch**: `028-mobile-redesign` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

## Summary

Rebuild the Arabic office journeys on Android and iPhone to the [screen contract](screens.md): a five-destination bar, dated session screens, entrance and in-class card scanning, explicit announcement audiences, and clearer pupil, programme and fee pages. The server already provides the data. Its one change lets staff keep scanning a selected register after class for as long as they may mark it by hand, on the web too, with no arrival alert beyond 30 minutes.

## Technical Context

**Language/Version**: Rust (Workers), Kotlin with Jetpack Compose (minSdk 26), Swift with SwiftUI (iOS 17)

**Primary Dependencies**: existing; Android adds CameraX and Play services ML Kit barcode scanning and drops the code scanner

**Storage**: Postgres, unchanged; existing offline register store and server drafts

**Testing**: `cargo test`, the access suite, Gradle and XCTest, `tokens parity`

**Target Platform**: Android and iPhone; one rule change reaches the web office

**Performance Goals**: apps usable within 2 s on a low-end phone; requests within 10 ms CPU

**Constraints**: downloads under 15 MB; scans need a connection; no camera footage kept

**Scale/Scope**: 24 requirements, screens M01–M10

## Design and navigation reference

The goal is a better experience, so the [prototype](../../design/mockups/028-mobile-redesign/index.html) is what gets built (FR-024). Existing screens are rebuilt to it; their view models, services and offline stores are kept. [screens.md](screens.md) says the same in words, and the spec wins on behaviour.

**Navigation**, as the prototype does it:

- Bottom bar, right to left: الرئيسية، الجدول، المسح (filled), الرسائل، المزيد. Tapping one resets the stack.
- The bar stays on every page except the dated register, which shows its own progress footer.
- Pushed pages show رجوع and return to the same tab, filter and scroll position.
- One trailing header action per page: the user on Home, خيارات on messages, إدارة on a pupil.
- Short tasks open as bottom sheets: composer, review, absentees today, planning warnings, pupil timetable and attendance, pupil management, programme form, message reader.

**Shared components** built first, once per platform: page header, bottom bar, hero card with lattice, list card and row (icon tile, two lines, tag, chevron), section title with action, time heading with rule, seven-day strip, segmented tabs, search field, status tag, four-choice mark row, sticky footer, bottom sheet, camera frame.

**Type and colour**: Noto Kufi Arabic headings and IBM Plex Sans Arabic text, already the Waha style. Colours come from the school's palette and style tokens (constitution VI). With Sidr and Waha they are close to the prototype; its background is slightly cooler and its corners differ by a few units. Geometry follows the prototype.

**Done means seen**: each slice captures both apps screen by screen next to the prototype and records differences in `validation.md`.

## Constitution Check

| Principle | Status |
| --- | --- |
| I Arabic first | Pass. Strings through resources, RTL checked per slice, Arabic copy review before done |
| II One tenant | Pass. No new read path; other-school negative tests kept |
| III Access | Pass. Rights re-checked on each scan; late scan limited to those who can already mark by hand, grant-only operators excluded |
| IV History | Pass. No rewrite; marks and attempts recorded as today |
| V Money | Pass. Display only |
| VI Per school | Pass. Week order, digits, currency and palette from settings. The 30-minute leeway is a constant |
| VII Phone first | Pass |
| VIII Simplicity | One dependency change, justified below |

Re-checked after design: unchanged. Scanning uses the existing demo pupils and cards; arrival alerts already go to the demo mailbox.

## Project Structure

```text
crates/domain/src/attendance/check_in.rs     # late-scan decision and tests
crates/db/src/{registers,check_in}.rs        # use it, gate the alert
crates/app/src/web/{office,teacher}/         # late label on the scan control
locales/                                     # late-scan strings
android/app/src/main/java/com/manbitna/app/  # home, schedule, attendance, checkin, …
ios/Manbitna/{Home,Pages}/
specs/004-attendance-and-cover/contracts/openapi.yaml   # descriptions only
```

**Structure Decision**: existing layout; no new module or crate.

## Delivery slices

All slices land in the one pull request that holds the spec (#56), as separate commits, Android and iPhone together, parity check green at each push.

| Slice | Content | Requirements |
| --- | --- | --- |
| S0 | Server late-scan rule, alert leeway, web label, contracts | 012, 013 |
| S1 | Shared components, bar and المزيد, Home, Today, outstanding work, week, dated session identity and states | 001–006, 022, 024 |
| S2 | Register, camera, entrance and class scanner, recent list | 007–013 |
| S3 | Inbox layout, composer, recipient picker, review | 014–017 |
| S4 | Groups, pupils, profile, programmes, fees | 018–021 |
| S5 | M11 evidence, size check, Arabic review, demo and README status | 023, SC-001–005 |

S0 and S1 are independent. S2 needs both. S3 and S4 need S1.

### Pull behaviour and kept screens (FR-035 to FR-037)

One mechanism per app, no new dependency, no API or database change:

- A store owned by the signed-in school shell holds each screen's model or loaded value by route, so it outlives Back and tab switches and dies with the sign-in, school, membership or role.
- A load runs when its key, a pull, or the data revision changes. The revision rises after any successful non-GET request from the API client.
- Android puts pull to refresh in the shell frame; iPhone attaches it where the load is declared.
- The hero stretches by drawing its green into the overscrolled space.

## Risks

- A bar replacing the office drawer can drop a destination: a test per platform asserts every authorised drawer entry is reachable from المزيد.
- A payload field found missing during a slice widens that slice into the server (research R1).
- APK size with CameraX: measured in S2 against 15 MB.
- Real cameras and staff trials cannot be run by the agent.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| CameraX and ML Kit on Android | Continuous scanning, camera choice and preview inside our screen (FR-010) | Google's scan sheet offers none of them |
