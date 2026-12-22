# Quickstart: validate 034

## 1. Unsigned bundle (no values set)

```bash
cd android && ./gradlew :app:bundleRelease
```

Expect `signed=no` in the output and an `app-release.aab`. Check it is not debug-signed:
`jarsigner -verify build/outputs/bundle/release/app-release.aab` reports it as unsigned.

## 2. Partial values fail

```bash
./gradlew :app:bundleRelease -PmanbitnaUploadKeyAlias=x
```

Expect the build to stop with `Upload signing is incomplete; missing:` followed by the three other names.

## 3. Signed bundle (founder's machine)

With the four values in `~/.gradle/gradle.properties` (runbook in `infra/README.md`):

```bash
./gradlew :app:bundleRelease -PmanbitnaVersionCode=2 -PmanbitnaVersionName=0.1.0
jarsigner -verify -verbose -certs app/build/outputs/bundle/release/app-release.aab | grep -i "CN="
```

Expect `signed=yes` and the upload certificate's name, not `Android Debug`.

## 4. Release job

Start **Android release** from the Actions tab with `bump` chosen (043). Expect a downloadable
`.aab` artifact, a version code of 1000 + the run number, and no secret value in the log.
Upload it to the internal testing track; Play accepts it (SC-002).

## 5. Store listing

```bash
./gradlew :app:recordPaparazziDebug --tests 'com.manbitna.app.store.StoreShotsTest'
./gradlew :app:syncStoreListing
./gradlew :app:verifyPaparazziDebug
```

Open `android/fastlane/metadata/android/ar/images/phoneScreenshots/`: six 1080 × 1920 images, Arabic
captions on the right, screens right to left. The `fr-FR` and `en-US` folders show the same screens
in the same order, left to right. Running the two commands again changes no file.

## 6. Missing caption

Remove `store-shot-scan` from `locales/fr.ftl` and run `cargo test -p i18n-export`: the test fails
naming the key. Restore it.
