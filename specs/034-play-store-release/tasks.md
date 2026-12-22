# Tasks: Google Play release of the Android app

**Input**: design documents in `specs/034-play-store-release/`
**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/)

**Tests**: included where the spec asks for a check (FR-002, FR-016, FR-018, SC-004).

## Phase 1: Setup

- [x] T001 Create the listing folders `android/fastlane/metadata/android/{ar,fr-FR,en-US}/images/phoneScreenshots/` (with a `.gitkeep` until filled) per [contracts/store-listing.md](contracts/store-listing.md#folder)

## Phase 2: Foundational (gate for US2 and US3)

- [x] T002 Spike the full-size capture (research R6 gate): a throwaway Paparazzi test on a 1080 × 1920, 420 dpi `DeviceConfig` with `useDeviceResolution = true` saved a 1080 × 1920 golden; spike removed. Finding recorded in `research.md` R6.
- [x] T003 Quality gate on the same spike: Arabic and Latin text sharp at 100 % zoom. `StoreFrame` draws the app screen under a `LocalDensity` override instead of a `graphicsLayer` scale.

## Phase 3: User Story 1 - Signed bundle ready for Google Play (P1) MVP

**Goal**: one command or one manual job gives an upload-signed bundle with an increasing version number.
**Independent test**: [quickstart.md](quickstart.md) sections 1–4.

- [x] T004 [US1] Add the upload signing config to `android/app/build.gradle.kts`: read `data-model.md` Signing inputs (all four `manbitnaUpload*` properties, falling back to the `MANBITNA_UPLOAD_*` environment variables); all set → `signingConfigs.create("upload")` used by `release`; none set → no signing config (unsigned bundle); some set → `GradleException("Upload signing is incomplete; missing: …")` listing names only (FR-001, FR-002, R1, R2)
- [x] T005 [US1] In `android/app/build.gradle.kts` read `data-model.md` Version inputs (`manbitnaVersionCode` positive integer, default 1; `manbitnaVersionName`, default `0.1.0`), and print `Manbitna release: versionCode=… versionName=… signed=yes|no` when a release task is in the graph (FR-003, FR-004, R3)
- [x] T006 [US1] Check the `demo` build type keeps the debug signing config and is not touched by the upload config in `android/app/build.gradle.kts` (FR-007)
- [x] T007 [US1] Create `.github/workflows/android-release.yml` per [contracts/release-build.md](contracts/release-build.md#release-job-githubworkflowsandroid-releaseyml): `workflow_dispatch` with `version_name`, `production` environment, missing-secret check before Gradle, keystore decoded into `$RUNNER_TEMP`, `bundleRelease` with `-PmanbitnaVersionCode=$((1000 + run_number))`, Firebase variables and `SENTRY_DSN_ANDROID`, artifact upload (30 days), keystore removed in an `if: always()` step; no `echo` of any secret (FR-005, FR-006, FR-008, R4, R5)
- [x] T008 [US1] Run quickstart sections 1 and 2 locally: unsigned bundle builds with `signed=no`; a partial value fails with the names

## Phase 4: User Story 2 - Play listing in Arabic, French and English (P2)

**Goal**: icon, feature graphic, listing text and six framed 1080 × 1920 screenshots per language.
**Independent test**: [quickstart.md](quickstart.md) section 5; `StoreListingTest` green.

- [x] T009 [P] [US2] Add the six caption keys `store-shot-guardian-home`, `-register`, `-scan`, `-notice`, `-office-home`, `-tuition` (data-model.md Screenshot.id, Screenshot.caption key) to `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`, short enough for two lines; then run `cargo run -p i18n-export` to regenerate the Android and iPhone string files (FR-013, R7)
- [x] T010 [P] [US2] Add `store-shot-` to the prefix list of the every-language key test in `tools/i18n-export/src/main.rs` (FR-016, R7)
- [x] T011 [US2] Write `android/app/src/test/java/com/manbitna/app/store/StoreFrame.kt`: ink background, caption from `stringResource(R.string.store_shot_*)` at most 2 lines failing on `hasVisualOverflow` with key and locale, app screen at 393 × 851 dp under the caption, 24 dp side margins, 28 dp rounded top corners, cut by the bottom edge, per [contracts/store-listing.md](contracts/store-listing.md#screenshot-frame-1080--1920-px-411--731-dp-at-420-dpi) (FR-011, R8)
- [x] T012 [US2] Write the store fixtures in `android/app/src/test/java/com/manbitna/app/store/StoreData.kt`, one fictional set per listing language (Arabic as in the 012/028 reference screens, French and English in Latin script) instead of moving the private fixtures, so the French and English screenshots show no Arabic data and the existing goldens are untouched (FR-014, R9)
- [x] T013 [US2] Write `android/app/src/test/java/com/manbitna/app/store/StoreShotsTest.kt`: 1080 × 1920, 420 dpi device, `useDeviceResolution = true`, one test per screen × locale (`ar`, `fr`, `en`), light, `sidr`, Waha, default font scale, snapshot names per `data-model.md` Screenshot.golden (FR-010, FR-012, FR-015, R6)
- [x] T014 [US2] Record the 18 screenshots (notice review replaced by the School tab, a fictional student card drawn in the scanner, captions shortened where the two-line check failed) and inspect each at 100 %: right-to-left Arabic, left-to-right French and English, same order everywhere, no clipped caption, no real data, sharp text (SC-006)
- [x] T015 [P] [US2] Write the listing text in `android/fastlane/metadata/android/{ar,fr-FR,en-US}/{title,short_description,full_description}.txt` within `data-model.md` Listing.title, Listing.short description, Listing.full description limits; only functions the app has today; no emoji, school, person or figure (FR-017, FR-019)
- [x] T016 [US2] Add Gradle task `syncStoreListing` in `android/app/build.gradle.kts` copying the `store_*` goldens to `data-model.md` Screenshot.output and `brand/export/play/icon-512.png` and `feature-1024x500.png` to each locale's `images/icon.png` and `images/featureGraphic.png` (data-model.md Listing.icon, Listing.feature graphic) and run it (FR-009, R11)
- [x] T017 [US2] Write `android/app/src/test/java/com/manbitna/app/store/StoreListingTest.kt`: every locale has the three texts within limits (code points, no emoji), icon and feature graphic byte-equal to 009 sources, 4–8 screenshots of 1080 × 1920 with the same names in every locale (FR-018, SC-004)

## Phase 5: User Story 3 - Regenerate after a screen change (P3)

**Goal**: one command set rebuilds all artwork; stale artwork fails CI.
**Independent test**: [quickstart.md](quickstart.md) sections 5 and 6.

- [x] T018 [US3] Run the record commands twice and confirm no file changes (FR-015); remove one French caption and confirm `cargo test -p i18n-export` names it, then restore (FR-016)
- [x] T019 [US3] Confirm the CI unit-test step in `.github/workflows/ci.yml` runs `com.manbitna.app.store.*` in verify mode; add the test filter to the existing Android step if it does not

## Phase 6: Polish

- [x] T020 Add "Google Play release (feature 034)" to `infra/README.md` section 5: create the upload key with `keytool` (founder runs it), keep it outside the repository, set `~/.gradle/gradle.properties`, set the four GitHub `production` secrets with `gh secret set` (recorded exception, plan Complexity Tracking), enrol in Play App Signing, start the job, upload to internal testing, record the Play signing SHA-256 in `ANDROID_APP_CERT_SHA256`, check the target API rule, and list the prerequisites (privacy policy, account deletion, App content forms) (FR-020)
- [x] T021 Update `specs/README.md` row 034 status and `specs/034-play-store-release/checklists/requirements.md` notes
- [x] T022 (store tests, `verifyStoreListing`, unsigned and throwaway-signed `bundleRelease` and `i18n-export` green; the full `verifyPaparazziDebug` has 11 failures that predate 034: goldens of 2026-12-18 against Navigation, OfficeHome, FamilyHomeScreens and ComposeNoticeScreen edits of 2026-12-19, left for their owner) Run `./gradlew :app:testDebugUnitTest :app:verifyPaparazziDebug :app:bundleRelease` and `cargo test -p i18n-export`; scan the diff for secrets (SC-003)
- [x] T023 Raise `compileSdk` and `targetSdk` to 36 and update CameraX so its native libraries support 16 KB pages, after Google Play refused build 1004 (spec Assumptions, SC-002, research R12)

## Dependencies

- T001 → T015, T016. T002 → T003 → T011 → T013 → T014.
- US1 (T004–T008) is independent of US2 and US3.
- T009 → T011. T012 → T013. T013, T015, T016 → T017.
- US3 depends on US2. Polish last.

## Parallel examples

- US1 and the US2 text work run side by side: T004–T007 with T009, T010, T015.
- Within US2: T009, T010, T015 in parallel; T012 alongside T011.

## Implementation strategy

MVP is US1: a signed bundle can go to the internal testing track without any listing art. US2 then fills the listing; US3 only proves and wires regeneration.
