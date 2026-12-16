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

**Scale/Scope**: 23 requirements, screens M01–M10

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

Each slice is one pull request, Android and iPhone together, parity check green.

| Slice | Content | Requirements |
| --- | --- | --- |
| S0 | Server late-scan rule, alert leeway, web label, contracts | 012, 013 |
| S1 | Bar and المزيد, Home, Today, outstanding work, week, dated session identity and states | 001–006, 022 |
| S2 | Register, camera, entrance and class scanner, recent list | 007–013 |
| S3 | Inbox layout, composer, recipient picker, review | 014–017 |
| S4 | Groups, pupils, profile, programmes, fees | 018–021 |
| S5 | M11 evidence, size check, Arabic review, demo and README status | 023, SC-001–005 |

S0 and S1 are independent. S2 needs both. S3 and S4 need S1.

## Risks

- A bar replacing the office drawer can drop a destination: a test per platform asserts every authorised drawer entry is reachable from المزيد.
- A payload field found missing during a slice widens that slice into the server (research R1).
- APK size with CameraX: measured in S2 against 15 MB.
- Real cameras and staff trials cannot be run by the agent.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
| --- | --- | --- |
| CameraX and ML Kit on Android | Continuous scanning, camera choice and preview inside our screen (FR-010) | Google's scan sheet offers none of them |
