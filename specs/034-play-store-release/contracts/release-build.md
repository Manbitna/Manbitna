# Contract: release build and release job

## Local build

```bash
./gradlew :app:bundleRelease -PmanbitnaVersionCode=<n> -PmanbitnaVersionName=<x.y.z>
```

- Output: `android/app/build/outputs/bundle/release/app-release.aab`.
- The build prints one line `Manbitna release: versionCode=<n> versionName=<x.y.z> signed=<yes|no>`.
- Signing inputs and their states: [data-model.md](../data-model.md#signing-inputs).
- Partial signing inputs fail with: `Upload signing is incomplete; missing: <names>` (names only, never values).
- The `demo` build type has no signing config other than debug and is not part of `bundleRelease`.

## Release job (`.github/workflows/android-release.yml`)

| Item | Value |
|---|---|
| Trigger | `workflow_dispatch` only, from `main`, input `bump` (patch, minor or major); the version name follows the last `android-v*` tag ([043](../../043-mobile-semver-releases/spec.md)) |
| Environment | `production` |
| Secrets read | `ANDROID_UPLOAD_KEYSTORE_B64`, `ANDROID_UPLOAD_STORE_PASSWORD`, `ANDROID_UPLOAD_KEY_ALIAS`, `ANDROID_UPLOAD_KEY_PASSWORD`, `SENTRY_DSN_ANDROID` |
| Secret read (optional) | `SENTRY_AUTH_TOKEN` (R8 mapping upload, 032 FR-020) |
| Variables read | `ANDROID_FIREBASE_APP_ID`, `ANDROID_FIREBASE_API_KEY`, `ANDROID_FIREBASE_PROJECT_ID`, `ANDROID_FIREBASE_SENDER_ID` |
| Version code | `1000 + github.run_number` |
| Artifact | `manbitna-<version_name>-<version_code>.aab`, retention 30 days |
| Tag | `android-v<version_name>` and its release page, after the bundle is built (043 FR-004) |
| Clean-up | keystore file in `$RUNNER_TEMP` deleted in an `if: always()` step |
| Never | uploads to Google Play, echoes a secret, runs on push or pull request |

The job fails when any of the four upload secrets or the four Firebase variables is missing, before Gradle runs,
naming what is missing (the variables: [037](../../037-mobile-push-notifications/spec.md) FR-026). Local builds
still accept them empty.
