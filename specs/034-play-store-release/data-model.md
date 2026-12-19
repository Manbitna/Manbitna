# Data model: Google Play release of the Android app

No database change. The "entities" are build inputs and files.

## Signing inputs

| Name | Gradle property | Environment variable | Rule |
|---|---|---|---|
| Keystore file | `manbitnaUploadStoreFile` | `MANBITNA_UPLOAD_STORE_FILE` | Absolute path to an existing file outside the repository |
| Keystore password | `manbitnaUploadStorePassword` | `MANBITNA_UPLOAD_STORE_PASSWORD` | Never printed |
| Key alias | `manbitnaUploadKeyAlias` | `MANBITNA_UPLOAD_KEY_ALIAS` | Never printed |
| Key password | `manbitnaUploadKeyPassword` | `MANBITNA_UPLOAD_KEY_PASSWORD` | Never printed |

States: **none set** → unsigned release bundle; **all set** → signed with the upload key;
**some set** → configuration error naming the missing ones. No state signs with the debug key.

## Version inputs

| Name | Gradle property | Default | Rule |
|---|---|---|---|
| Version code | `manbitnaVersionCode` | `1` | Positive integer; CI: `1000 + run number` |
| Version name | `manbitnaVersionName` | `0.1.0` | Printed with the version code |

## Listing (per locale: `ar`, `fr-FR`, `en-US`)

| Field | File | Limit |
|---|---|---|
| App name | `title.txt` | 1–30 code points |
| Short description | `short_description.txt` | 1–80 code points |
| Full description | `full_description.txt` | 1–4000 code points |
| Icon | `images/icon.png` | Same bytes as `brand/export/play/icon-512.png` |
| Feature graphic | `images/featureGraphic.png` | `brand/export/play/feature-1024x500.png` flattened to opaque RGB (Google Play refuses alpha) |
| Screenshots | `images/phoneScreenshots/<n>_<id>.png` | 4–8 files, 1080 × 1920, opaque RGB, same order in every locale |

## Screenshot

| Field | Values |
|---|---|
| `n` | 1–6, order of the listing |
| `id` | `guardian-home`, `register`, `scan`, `school`, `office-home`, `tuition` |
| Caption key | `store-shot-<id>` in `locales/*.ftl` |
| Locale | `ar` (RTL), `fr`, `en` (LTR) |
| Golden | `com.manbitna.app.store_StoreShotsTest_<method>_store_<n>_<id>_<locale>.png` in `android/app/src/test/snapshots/images/` (full size, `useDeviceResolution`) |
| Output | Copied by `syncStoreListing` to `android/fastlane/metadata/android/<listing locale>/images/phoneScreenshots/<n>_<id>.png` |
