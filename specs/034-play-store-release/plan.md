# Implementation Plan: Google Play release of the Android app

**Branch**: `034-play-store-release` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/034-play-store-release/spec.md`

## Summary

Add an upload signing config to the Android release build that reads its four values from Gradle
properties or environment variables, signs only when all four are present, fails when some are
missing, and never falls back to the debug key. Make `versionCode` and `versionName` settable from
the command line, with CI passing an offset run number. Add a manual GitHub Actions workflow that
builds the signed bundle from production-environment secrets and keeps it as a run artifact.

Store screenshots are drawn by a new Paparazzi test class: each framed screenshot (brand
background, caption, scaled app screen) in Compose at 1080 × 1920, in Arabic, French and English,
from the same fixtures the existing visual tests use. Paparazzi caps saved snapshots at 1000 px
unless `useDeviceResolution` is set; the store test sets it, so its goldens are the full-size store
screenshots (research R6, proven by a spike). Captions are new `store-shot-*` keys in
`locales/*.ftl`, exported to Android strings by the existing `i18n-export`. A Gradle copy task lays
the 009 icon and feature graphic next to the screenshots and listing text in fastlane's
`metadata/android` layout, and a JVM test fails when that folder is stale or a text is over its
limit. No new dependency.

## Technical Context

**Language/Version**: Kotlin 2.x and Gradle Kotlin DSL (Android app), YAML (GitHub Actions), Fluent (`locales/*.ftl`)

**Primary Dependencies**: Android Gradle Plugin (signing configs, `bundleRelease`), Paparazzi 1.3.5 (already used), Jetpack Compose (already used), `i18n-export` (existing tool). No new library.

**Storage**: Files in the repository: `android/fastlane/metadata/android/<locale>/` for the listing; the upload keystore stays outside the repository.

**Testing**: Paparazzi `verifyPaparazziDebug` (already in CI, covers `StoreShotsTest`), a JVM unit test for the listing folder, the `i18n-export` key parity test, a Gradle check for the signing rules.

**Target Platform**: Google Play (Android 8.0+, `minSdk 26`), GitHub-hosted Ubuntu runner for the release job.

**Project Type**: Mobile app plus CI workflow and store metadata.

**Performance Goals**: Local signed bundle in under 10 minutes from a clean checkout (SC-001). The screenshot tests add about 18 snapshots to the existing Paparazzi run.

**Constraints**: No secret in the repository, logs or artifacts other than the signed bundle (FR-006). Fictional data only (constitution, Data Protection). Arabic first and RTL (Principle I). The workflow runs only when started by hand.

**Scale/Scope**: 3 languages × 6 screenshots, 3 × 3 listing texts, 1 Gradle file, 1 workflow, 1 test class, 1 copy task, runbook section.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle or rule | How this plan meets it | Result |
|---|---|---|
| I. Arabic first, RTL | Arabic is the default listing language (`ar` listed first, Play default language Arabic). Screenshots are composed in Compose with the snapshot locale, so Arabic lays out right to left. Captions come from `locales/*.ftl` with Arabic as the source. | Pass |
| No hard-coded user-facing strings | Captions are `store-shot-*` Fluent keys. Listing text lives in per-language files, one per locale, never in code. | Pass |
| II. One school, one tenant | No school data is read or combined. Screenshots use the demo school fixtures. | Pass |
| III–V (access, history, money) | Not touched. | N/A |
| VI. Configured per school | The app stays one app for all schools; no school is named in the listing (FR-019). | Pass |
| VII. Phone first | Phone screenshots only, from the phone screens of 028. | Pass |
| VIII. Pilot-first simplicity | Reuses Paparazzi, the existing fixtures, `i18n-export` and AGP signing. No new tool, crate or dependency. Fastlane is not installed; only its folder layout is used so a later `supply` upload needs no move. | Pass |
| Data protection: fictional data, no secrets | Fixtures are fictional. Keystore and passwords come from the founder's machine or GitHub environment secrets. The workflow writes the keystore to the runner's temp folder and deletes it. | Pass |
| Infrastructure as code | GitHub secrets for the upload key are set by the founder with `gh secret set`, not through OpenTofu, so the keystore never enters the encrypted state. This is recorded as an exception in `infra/README.md`, as the README allows. | Pass with recorded exception |
| Android and iPhone parity (017 FR-003) | No app screen is added or changed. `tokens parity` is unaffected. | Pass |
| Demo data rule | No new school data. | N/A |
| Free tiers, 10 ms CPU | No server change. | N/A |

**Post-design re-check**: unchanged after Phase 1. The one exception (secrets set by hand) is justified in Complexity Tracking.

## Project Structure

### Documentation (this feature)

```text
specs/034-play-store-release/
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── release-build.md # Signing inputs, version inputs, failure rules, workflow
│   └── store-listing.md # Folder layout, file names, sizes, limits, screenshot frame
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
android/
├── app/build.gradle.kts                         # upload signingConfig, version inputs, syncStoreListing task
├── app/src/test/java/com/manbitna/app/store/
│   ├── StoreShotsTest.kt                        # Paparazzi: framed screenshots × ar/fr/en
│   ├── StoreFrame.kt                            # the frame composable (background, caption, scaled screen)
│   └── StoreListingTest.kt                      # listing folder is fresh, sizes and text limits hold
├── app/src/test/java/com/manbitna/app/…Fixtures # existing fixtures, made shared where a test kept them private
└── fastlane/metadata/android/
    ├── ar/  fr-FR/  en-US/                      # title.txt, short_description.txt, full_description.txt
    │   └── images/ icon.png featureGraphic.png phoneScreenshots/1_….png …
locales/ar.ftl fr.ftl en.ftl                     # store-shot-* caption keys
tools/i18n-export/src/main.rs                    # add `store-shot-` to the all-languages key test
.github/workflows/android-release.yml            # workflow_dispatch: signed bundleRelease, artifact
infra/README.md                                  # Play release runbook, secrets exception
```

**Structure Decision**: everything stays in the existing Android project and its test source set.
The screenshot "tool" of FR-010 is the Paparazzi test class plus the `syncStoreListing`
Gradle task (commands in [contracts/store-listing.md](contracts/store-listing.md#regeneration)).

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Upload key secrets set by hand with `gh secret set` instead of OpenTofu | The keystore is a binary secret the founder creates locally; through OpenTofu it would be copied into the state file and the plan logs of `infra.yml`. | Managing it in `infra/modules/github` would put the only copy of the upload key outside the founder's control and widen who can read it. |
