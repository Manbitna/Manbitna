# Implementation Plan: 017 Native iPhone app

**Feature** `017-ios-app` · **Date** 2026-12-05 · [Specification](spec.md)

## Summary

Build a native iPhone app in Swift and SwiftUI that does everything the Android app does, for
every school role, against the same JSON API. The server changes are small: an `apns` device
kind, an APNs sender in the Worker next to FCM and Web Push, and the Apple universal-links file next
to `assetlinks.json`. The shared generators (`tools/tokens`, `tools/i18n-export`) gain Swift
outputs so the look and the strings keep one source. The app ports Android's navigation and access
table, offline register store (same 004 sync protocol), call sheet, roster import and demo build.
Store distribution is a later spec.

## Technical Context

| Area | Decision |
|---|---|
| Language and platform | Swift 6 language mode, SwiftUI, Observation, Swift concurrency; iOS 17+, iPhone only; Xcode 16+ ([R1](research.md#r1-language-ui-and-minimum-system)) |
| Project | `ios/Manbitna.xcodeproj` with synchronized folders, xcconfig files, one local package `ios/ManbitnaAPI` ([R2](research.md#r2-project-layout-and-build-files)) |
| Dependencies | `swift-openapi-generator` (build plugin), `swift-openapi-runtime`, `swift-openapi-urlsession`; nothing else ([R3](research.md#r3-api-client-from-the-openapi-contracts)) |
| Storage on the phone | Keychain for the session; per-owner files for the verified context and each offline register (one atomic write per tap); encrypted notice draft; `SceneStorage` for navigation; `UserDefaults` for preferences ([R4](research.md#r4-sign-in-session-and-secure-storage), [R5](research.md#r5-offline-registers-on-the-phone), [data model](data-model.md)) |
| Server | Existing Rust Worker and Neon database. One migration widening a CHECK; `valid_apns_token`; APNs sender in `crates/worker/src/push.js`; AASA route ([contract](contracts/push-and-links.md)) |
| Contracts | 005 OpenAPI gains the `apns` registration variant; 005 delivery gains APNs; [parity matrix](contracts/parity.md) |
| Testing | Swift Testing unit tests, contract tests and XCUITest journeys against the demo devserver, `performAccessibilityAudit()`, Rust tests for the server changes, device checks ([R16](research.md#r16-tests), [quickstart](quickstart.md)) |
| CI | New `ios` job on `macos-15` (public repository, free minutes) ([R17](research.md#r17-ci)) |
| Budget and scale | Usable home ≤ 2 s on the reference iPhone (iPhone XR/XS class); download < 15 MB; no change to Worker request budgets: device registration and push fan-out are the existing 005 paths with one more transport |
| Scope | 6 screens outside a school and 32 `SchoolPage` groups ([parity](contracts/parity.md)); the Android app is about 144 Kotlin files and 31.6k lines |

## Constitution Check

Constitution 1.7.1. Pre-design and post-design results are the same.

| Principle or gate | Result |
|---|---|
| I. Arabic and RTL | Pass. Strings come from the one Fluent catalog through `Localizable.xcstrings`; effective language applied in-app with RTL layout, mirrored navigation and back swipe; school digits and dates ported from Android; bidi isolation in components. UI tests assert RTL order; Arabic-speaking review before release. |
| II. Tenant isolation | Pass. No new table or SQL function. On the phone offline work is keyed by account, school, membership and role, and navigation and drafts by session as well; another account never reads them. Access tests cover `apns` registrations across schools. |
| III. Verified relationships | Pass. The ported `SchoolAccess` table only hides navigation; every read is re-checked by the server, including content opened from a notification or a link. Negative journeys: other school, unrelated child, sibling under another payer, expired cover, ended membership, second account on the same phone. |
| IV. History | Pass. No record is edited; registers and corrections use the existing append-only APIs. |
| V. Money | Pass. No ledger change. Receipts arrive with 006 (spec FR-023) and are shown from the server's HTML, never redrawn. |
| VI. School configuration | Pass. Palette, style, digits, dates, language and branding come from the school at run time; both fixture schools in UI tests. |
| VII. Phone-first | Pass. This feature extends phone-first to iPhone; offline registers, one-handed register, inbox works with notifications off. |
| VIII. Simplicity | Pass with justified additions (Complexity Tracking). No local database engine, no Firebase, no snapshot library, no project generator. |
| Data protection | Pass. No new personal-data field; the APNs token is a routing credential like the FCM token, covered by 001/005's pending data-handling decision. Lock-screen alerts carry no personal data. Keychain and files excluded from backups. Privacy manifest declares only the APIs used. |
| Demo and mailbox | Pass. The demo build registers `demo` devices only; a demo server refuses `apns`; `demo_mailbox.rs` still finds no real sender. No new school data, so no demo template rows. |
| Technology constraints | Pass. Swift and SwiftUI per 1.7.1; client generated from OpenAPI; one translation catalog; usable home ≤ 2 s and < 15 MB; Apple membership is the accepted cost. |
| Infrastructure as code | Pass. The APNs settings and `IOS_APP_IDS` are declared as GitHub environment variables and secrets in OpenTofu (`infra/envs/{staging,production}/main.tf` through `infra/modules/github`), secret values supplied from CI, and passed to the Worker by `deploy.yml`. Apple console steps get a runbook in `infra/README.md`. |

## Project Structure

```text
specs/017-ios-app/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── parity.md
│   └── push-and-links.md
├── checklists/requirements.md
└── tasks.md              # /speckit-tasks
```

```text
ios/
├── Manbitna.xcodeproj
├── Config/                     # Debug, Release, Demo .xcconfig (API base URL, bundle id, flags)
├── Manbitna/
│   ├── App/                    # entry point, scene, universal links, push delegate, background task
│   ├── Auth/                   # sign-in, Keychain session, offline identity
│   ├── Context/                # school and role chooser, offline screens
│   ├── Navigation/             # SchoolPage, SchoolRoute, SchoolAccess, stack restoration
│   ├── Home/ Inbox/ Students/ Guardians/ Imports/ Staff/ Groups/ Timetable/ Calendar/
│   │   Changes/ Absence/ Cover/ Attendance/ Followup/ Family/ Admin/ Account/ Demo/
│   ├── Offline/                # register files, sync engine (004 R3)
│   ├── UI/
│   │   ├── Theme/Tokens.swift  # generated by tools/tokens
│   │   ├── Components/         # 009 component inventory
│   │   └── SchoolDigits.swift, SchoolDates.swift
│   ├── Resources/              # Localizable.xcstrings (generated), fonts, Icons.xcassets (generated)
│   └── Manbitna.entitlements, Info.plist, PrivacyInfo.xcprivacy
├── ManbitnaTests/              # unit and contract tests
├── ManbitnaUITests/            # journeys, accessibility audit, RTL
└── ManbitnaAPI/                # Swift package: generated clients per contract + sync-contracts.sh
```

| Area | Paths |
|---|---|
| Server | `migrations/` (CHECK widening), `crates/app/src/inbox/delivery.rs`, `crates/app/src/api/inbox.rs`, `crates/worker/src/push.rs`, `crates/worker/src/push.js`, `crates/worker/src/runtime.rs`, `crates/app/src/web/well_known.rs`, `crates/app/src/school_host.rs` (AASA path on school hosts), `crates/devserver/src/main.rs` (`IOS_APP_IDS`), `tests/access/` |
| Contracts | `specs/005-school-inbox/contracts/openapi.yaml`, `specs/005-school-inbox/contracts/delivery.md`, and any 001–004/010 contract found to lag the server |
| Generators | `tools/tokens/src/gen_swift.rs`, `gen_icons.rs`, `parity.rs`, `check.rs`; `tools/i18n-export/src/main.rs` |
| Infrastructure | `infra/envs/staging/main.tf`, `infra/envs/production/main.tf` and their `variables.tf` (`INBOX_APNS_*`, `IOS_APP_IDS`), `.github/workflows/infra.yml` (secret inputs) |
| Delivery | `.github/workflows/ci.yml` (`ios` job), `.github/workflows/deploy.yml` (`INBOX_APNS_*` already forwarded by the `INBOX_` filter; `IOS_APP_IDS` forwarded explicitly; not in the demo job), `infra/README.md` (Apple runbook, inbox delivery table) |

**Structure decision**: a top-level `ios/` beside `android/`, one app target, generated code kept out
of git (API) or regenerated and checked (tokens, strings), as Android does.

## Delivery phases

- **Phase 0**: [research.md](research.md). **Phase 1**: [data model](data-model.md),
  [contracts](contracts/), [quickstart](quickstart.md).
- **Milestone M1, foundations and the teacher (US1)**: Apple runbook and membership; generators
  (Swift tokens, fonts, icons, String Catalog); Xcode project and CI job (demo and both fixture
  schools); API package and contract tests; sign-in, context, navigation port, Home; offline
  register and sync; accessibility audit and RTL check on the register; demo build entrance so UI
  tests have data. The full US5 pass across every screen comes in M3.
- **Milestone M2, families and notifications (US2, US4)**: server `apns` kind, APNs sender and the
  staging spike (first task of M2, it gates the rest of push); universal links; inbox, notices,
  acknowledgement, enquiries, family attendance and week; demo mailbox and start over.
- **Milestone M3, office and administration (US3)**: the remaining parity rows: people, settings,
  grants, support, audit, students, guardians, import (CSV/XLSX port), staff, groups, timetables,
  calendar, changes, absences, cover, follow-up and calls.
- **Release gates**: device checks D1–D8, size and launch measurements, Arabic review, SC-002 with
  founding-school teachers on fictional data. Distribution waits for its own spec.

Each milestone is demonstrable alone in the demo build. Migration numbers are assigned to the build
session per [session rules](../../docs/SESSIONS.md).

## Complexity Tracking

| Addition | Why needed | Simpler option considered |
|---|---|---|
| Swift OpenAPI generator and two runtime packages | Constitution: clients generated from the OpenAPI contracts. | Hand-written client (forbidden, drifts); OpenAPI Generator `swift6` (beta, commits a large generated tree). |
| APNs transport in the Worker and the `apns` kind | Native iPhone notifications (FR-016). Reuses the push port, dispatch, retry and expiry handling; JWT signing uses Web Crypto already used for VAPID. | FCM relay needs the Firebase iOS SDK and adds megabytes; web push cannot reach a native app. |
| Apple universal-links file | Invitation and inbox links must open the app (FR-009). Same pattern and setting style as `assetlinks.json`. | Custom URL scheme: not verified, hijackable, and mail clients do not link it. |
| Swift outputs in `tools/tokens` and `tools/i18n-export` | One source for colours, type, icons and strings across three clients (FR-024, FR-027). | Hand-maintained Swift copies drift on the first change. |
| macOS CI job | Build, unit and size checks for iPhone app, contract and CI setup changes; contract tests also run for server changes, on pull requests and pushes. | Local-only testing lets regressions in shared contracts and generators reach `main`. |

No constitution exception is needed. The APNs HTTP/2 spike, Apple membership, data-handling approval
for APNs tokens, and device measurements are release gates in the quickstart.

CI also skips Android jobs for unrelated changes and skips server, database, demo, style and browser jobs for mobile-only or documentation-only changes. Cross-platform token and parity checks continue to run on every change. Unknown paths run server checks.
