# Validation notes

## Android APK size (T025)

CameraX (`camera-camera2`, `camera-lifecycle`, `camera-view` 1.3.4) and the unbundled ML Kit barcode model of Play services (`play-services-mlkit-barcode-scanning` 18.3.1) replace `play-services-code-scanner`. The model is downloaded by Play services, not packed in the APK.

| Build | Before | After | Change |
| --- | --- | --- | --- |
| `assembleDemo` (`app-demo.apk`) | 17,658,917 bytes | 17,872,675 bytes | +213,758 bytes (+1.2%) |

Measured on the same machine, same commit apart from the scanner change. Release builds (minified) were not measured.

## Not established by the Android build

- A physical camera, the permission dialog on a real device and the first-run model download of Play services were not tried. The screens and the decision table are covered by view-model tests and snapshots with the camera slot empty.
