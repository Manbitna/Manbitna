# Contract: store listing folder and screenshot frame

## Folder

```text
android/fastlane/metadata/android/
├── ar/      (default listing language)
├── fr-FR/
└── en-US/
    ├── title.txt
    ├── short_description.txt
    ├── full_description.txt
    └── images/
        ├── icon.png
        ├── featureGraphic.png
        └── phoneScreenshots/
            ├── 1_guardian-home.png
            ├── 2_register.png
            ├── 3_scan.png
            ├── 4_school.png
            ├── 5_office-home.png
            └── 6_tuition.png
```

Limits and sources: [data-model.md](../data-model.md#listing-per-locale-ar-fr-fr-en-us). Text files are UTF-8, no
trailing blank line, no emoji, no real school, person or figure.

## Regeneration

```bash
cd android
./gradlew :app:recordPaparazziDebug --tests 'com.manbitna.app.store.StoreShotsTest'
./gradlew :app:syncStoreListing
```

`StoreListingTest` fails when the folder is incomplete or out of limits, `verifyPaparazziDebug` when a screenshot golden is stale, and `./gradlew :app:verifyStoreListing` (run in CI) when the listing images are not what `syncStoreListing` would write. Screenshots and the feature graphic are flattened to opaque RGB; the icon is copied as is.

## Screenshot frame (1080 × 1920 px, 411 × 731 dp at 420 dpi)

| Part | Rule |
|---|---|
| Background | Brand ink (009 palette), full bleed |
| Caption | Top band, start-aligned to the locale's direction, brand typeface, weight 600, white, at most 2 lines, never scaled below the theme's title size; overflow fails the test |
| Screen | The app screen rendered at 393 × 851 dp in light appearance, `sidr` palette, Waha style, default font scale, scaled to fit the width below the caption with a 24 dp side margin, rounded 28 dp top corners, cut by the bottom edge of the frame (expected, not a defect) |
| Locale | The snapshot locale sets strings and layout direction for the caption and the screen |
| Data | Only the fictional fixtures of the test source set |
