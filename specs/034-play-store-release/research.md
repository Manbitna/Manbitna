# Research: Google Play release of the Android app

## R1. Where the signing values come from

- **Decision**: four inputs, each read first as a Gradle property, then as an environment variable:
  `manbitnaUploadStoreFile` / `MANBITNA_UPLOAD_STORE_FILE`, `manbitnaUploadStorePassword` /
  `MANBITNA_UPLOAD_STORE_PASSWORD`, `manbitnaUploadKeyAlias` / `MANBITNA_UPLOAD_KEY_ALIAS`,
  `manbitnaUploadKeyPassword` / `MANBITNA_UPLOAD_KEY_PASSWORD`. Locally the founder puts them in
  `~/.gradle/gradle.properties` (outside the repository). In CI they come from secrets.
- **Rationale**: same pattern as `manbitnaFirebase*` and `manbitnaSentryDsn` already in
  `build.gradle.kts`. Gradle properties in the user home are never committed.
- **Alternatives**: `keystore.properties` in the project (one `.gitignore` slip from a leak);
  Gradle `--project-prop` only (passwords end up in shell history).

## R2. Missing or partial signing values

- **Decision**: all four present → the release build type uses the upload signing config. None
  present → no signing config, so `bundleRelease` gives an unsigned bundle (AGP never signs the
  release type with the debug key unless told to). Some but not all present → configuration fails
  with a message listing the missing names.
- **Rationale**: FR-002. An unsigned local bundle is still useful to test R8; a half-set config is
  always a mistake.
- **Alternatives**: always fail without values (blocks every developer's `bundleRelease` and the
  existing minified-build checks).

## R3. Version number

- **Decision**: `versionCode` from property `manbitnaVersionCode`, default `1`; `versionName` from
  `manbitnaVersionName`, default `0.1.0`. The workflow passes `1000 + github.run_number` and the
  version name typed when the job is started. The build prints both.
- **Rationale**: the run number only increases (FR-003); the offset leaves room for bundles uploaded
  by hand before the workflow exists. Default 1 keeps local builds unchanged.
- **Alternatives**: git commit count (changes with history rewrites, and this checkout may have no
  git); a date-based code (works, but harder to read next to the run).

## R4. Release workflow

- **Decision**: new `.github/workflows/android-release.yml`, trigger `workflow_dispatch` with an
  input `version_name`, job on the `production` environment (so it can read `SENTRY_DSN_ANDROID`
  and the upload secrets, and the environment's protection rules apply). Steps: checkout, JDK,
  setup-gradle, decode `ANDROID_UPLOAD_KEYSTORE_B64` into `$RUNNER_TEMP`, run
  `./gradlew :app:bundleRelease` with the values as environment variables, upload
  `app-release.aab` as an artifact kept 30 days, delete the keystore in an `always()` step.
- **Rationale**: FR-005, FR-006. Secrets passed as env vars are masked in logs by Actions.
- **Alternatives**: building in `deploy.yml` on every push (not asked for; uploads would pile up);
  uploading to Play with `supply` (out of scope).

## R5. Firebase values in the release job

- **Decision**: pass the four public `manbitnaFirebase*` values from production-environment
  variables when set; leave them empty otherwise (the app already handles empty values).
- **Rationale**: keeps the release bundle the same as a product build (FR-008) without making
  Firebase a blocker for the first internal test upload.

## R6. How screenshots are made

- **Finding**: Paparazzi scales saved snapshots so the long side is 1000 px (the existing
  `register_sidr_waha_light` golden is 461 × 1000), unless the rule is built with
  `useDeviceResolution = true`. A spike with that flag on a 1080 × 1920, 420 dpi device saved a
  1080 × 1920 PNG with sharp Arabic and Latin text (2026-12-19).
- **Decision**: a Paparazzi test, `StoreShotsTest`, with `useDeviceResolution = true` and a device of
  1080 × 1920 pixels at 420 dpi (411 × 731 dp). Each snapshot draws `StoreFrame`: the brand ink
  background, the caption at the top (brand typeface, white, two lines at most) and the app screen
  below it, laid out at phone size (393 × 851 dp) under a `LocalDensity` override so it is drawn
  at final pixel size (no bitmap scaling), and cut at the bottom edge. One test per screen and
  locale (`ar`, `fr`, `en`), so Compose picks the locale's strings and direction. The goldens are
  the store screenshots; `syncStoreListing` copies them into the listing folder.
- **Rationale**: no image tool to write, no custom snapshot handler. The goldens go through the
  existing `verifyPaparazziDebug` in CI, so a screen change that is not re-recorded fails CI.
  Rendering is deterministic for the same inputs (FR-015).
- **Alternatives**: a custom `SnapshotHandler` (receives the already-scaled image, and the test
  source set cannot see `java.awt` at compile time); composing frames in the `brand` Rust tool
  (a second renderer with its own font and RTL handling); Robolectric `captureToImage` (not needed
  once the flag works).

## R7. Caption source

- **Decision**: six keys per language in `locales/*.ftl`: `store-shot-guardian-home`,
  `store-shot-register`, `store-shot-scan`, `store-shot-school`, `store-shot-office-home`,
  `store-shot-tuition`. `i18n-export` turns them into Android strings like every other key. Add
  `store-shot-` to the prefix list of `i18n-export`'s test that every key exists in all three
  languages.
- **Rationale**: FR-013 and the constitution's no hard-coded strings rule. A missing key fails at
  compile time (missing `R.string`), and a missing translation fails the `i18n-export` test
  (FR-016).
- **Note**: the iPhone string catalog also receives the keys. They are unused there; that is
  harmless and keeps one export.

## R8. Caption that does not fit

- **Decision**: `StoreFrame` draws the caption with `maxLines = 2` and fails the test from
  `onTextLayout` when `hasVisualOverflow` is true, naming the key and locale.
- **Rationale**: FR-016 and the edge case "never shrink or cut a caption".

## R9. Which screens

- **Decision**: guardian home (`WahaScreensTest`), attendance register (`WahaScreensTest`), QR
  scan accepted at the entrance (`ScanScreensTest`, with a fictional student card drawn in the camera area), the School tab (`SchoolHubScreen`, 033),
  office home (`OfficeHomeScreensTest`), tuition account (`FinanceInventoryScreensTest`). Light
  appearance, `sidr` palette, Waha style, default font scale. Where a fixture is private to its
  test class, move it to a shared fixture file in the same test source set.
- **Rationale**: these screens already exist with fictional data and approved designs (012, 028).
  The notice review was tried first and left out: it is mostly empty space at phone height.

## R10. Listing folder layout

- **Decision**: fastlane `supply` layout under `android/fastlane/metadata/android/`, locales
  `ar`, `fr-FR`, `en-US`: `title.txt`, `short_description.txt`, `full_description.txt`,
  `images/icon.png`, `images/featureGraphic.png`, `images/phoneScreenshots/<n>_<id>.png`.
- **Rationale**: Play Console's locale codes; the founder uploads by hand today, and a later
  `supply` step can read the same folder unchanged.
- **Alternatives**: a folder under `brand/export/` (mixes store text with brand assets).

## R11. Keeping the listing folder fresh

- **Decision**: Gradle task `syncStoreListing` writes the `store_*` goldens and the 009 feature
  graphic into the listing folder flattened to opaque RGB (Google Play takes screenshots and the
  feature graphic only without alpha; Paparazzi and the 009 export write ARGB), and copies the 009
  icon as is. `verifyStoreListing` computes the same bytes and fails on any difference; CI runs it
  next to `verifyPaparazziDebug`. `StoreListingTest` (JVM) checks what needs no image decoding:
  text present, within 30 / 80 / 4000 code points and without emoji, icon byte-equal to 009,
  4–8 screenshots of 1080 × 1920 in the same order in every locale, PNG colour type without alpha.
- **Rationale**: FR-009, FR-017, FR-018, SC-004. The unit test source set compiles against
  `android.jar` and cannot see `java.awt`, so decoding lives in the build script. The listing
  folders are declared as test inputs so a stale folder never hits the build cache.

## R12. Target API level

- **Decision**: not changed here. The runbook tells the founder to check Google Play's target API
  rule before the first upload and, if needed, raise `targetSdk` in a separate change with its own
  test pass (spec Assumptions).
- **Update, 2026-12-22**: Google Play refused build 1004 because it targeted API 35 and the rule now
  asks for 36. `compileSdk` and `targetSdk` are 36, which needs Android Gradle plugin 8.9.1 or later.
  CameraX moved from 1.3.4 to 1.4.2 in the same change: the 64-bit builds of its
  `libimage_processing_util_jni.so` were aligned to 4 KB, and Google Play asks for 16 KB.
  Unit and screenshot tests still run on the API 35 framework, because Paparazzi 1.3.5 crashes on the
  API 36 one and Paparazzi 2 is still in alpha. Android SDK Platform 35 must stay installed for them.
