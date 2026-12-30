# On-device OMR algorithm contract (layout v1)

Android (Kotlin) and iPhone (Swift) MUST implement the same pipeline with these exact parameters so both
platforms agree on at least 99.5% of circles (SC-007). No third-party CV or ML bundle is used.

## 1. Input

- Full camera frame 8-bit luma plane `Y` (from `YUV_420_888` plane 0 on Android, `CVPixelBuffer` plane 0 on
  iOS), kept in memory only.
- Decoded QR payload and its 4 corner points in the same image coordinate space.
- Loaded `layout_v1.json` for the sheet's `kind` and `layout`.
- Short-circuit rule: if the QR payload starts with `mbc1:`, return immediately to 020 student-card check-in
  without running steps 2–9 (SC-009).

## 2. Quality and steadiness gates

Compute on the central 60% crop of the luma plane:
1. **Brightness**: mean `Y`. If `< 55`, return `TooDark` (FR-007).
2. **Sharpness**: downsample the central crop to 320 px on its long edge and compute the variance of the
   discrete 3×3 Laplacian `[0,1,0; 1,-4,1; 0,1,0]`. If `< 80.0`, return `Blurry` (FR-007).
3. **Steadiness**: after detecting the 4 corner-mark centroids on a 640 px grid, require 2 consecutive frames
   where `maxCornerDelta < 4.0 px`. On devices taking longer than 400 ms per analysis frame, accept a single
   sharp frame (`Blurry` gate passed) as steady.

## 3. Corner-mark detection and quad selection

1. Downsample the luma frame with bilinear scaling so the longest edge is `640 px`.
2. Compute an integral image and run Bradley-Roth adaptive thresholding:
   - `window = max(15, (width / 16) | 1)` (odd integer)
   - `t = 0.15` (pixel is black if `val * area < sum * (1 - t)`)
3. Run 4-connected component labeling on black pixels. Keep blobs matching:
   - `area` between `20` and `4000` pixels (scaled to 640 px frame)
   - `solidity = area / (bboxW * bboxH) >= 0.65`
   - `aspect = bboxW / bboxH` in `[0.65, 1.50]`
4. Search candidate 4-tuples of centroids forming a convex quadrilateral whose side-length ratio matches A4
   within tolerance (`[1.15, 1.75]` for long/short pair accounting for perspective tilt) and encloses the QR
   center.
   - If `>= 2` disjoint valid A4 quads are found in view: return `TwoSheetsInView` (edge case).
   - If `0` valid quads are found: return `MissingCorners` (FR-006, FR-007).

## 4. Orientation

Compute the Euclidean distance from the QR bounding-box center to each of the 4 quad corners.
- Under `direction = "rtl"` (`layout_v1.json` `qr_corner_rtl = "top_left"`), the corner closest to the QR
  center is the canonical **top-left** corner `(7.5, 7.5) mm`.
- Order the remaining three corners clockwise around the quad centroid: top-right, bottom-right, bottom-left.
- Under `direction = "ltr"`, the closest corner maps to top-right.

## 5. Homography warp

Solve the 8×8 linear Direct Linear Transform (Gaussian elimination with partial pivoting) mapping the 4
detected corner-mark centers (in full-resolution luma coordinates) to the canonical corner-mark centers at
`4 px/mm`:
- Portrait (`attendance`): `(30, 30)`, `(810, 30)`, `(810, 1158)`, `(30, 1158)` on an `840 × 1188` grid.
- Landscape (`recitation`, `start`): `(30, 30)`, `(1158, 30)`, `(1158, 810)`, `(30, 810)` on an `1188 × 840`
  grid.

Bilinearly sample the luma plane into the canonical buffer.

## 6. Row-level fold and occlusion check (FR-017)

Before classifying a row's circles, verify the row is visible and flat:
- Sample the top and bottom horizontal border lines of the row across the day/answer columns.
- Sample the local background contrast around the row's printed circles.
- If `>= 50%` of the expected horizontal border samples are missing or local luma standard deviation collapses
  across a sharp shadow/fold edge (`contrast < 18` over `>= 40%` of the row width), mark every answer in that
  row `Unread` with `doubtReason = Unread`.
- When re-scanning a partially unread sheet, merge only `Unread` rows and preserve all previously settled
  answers (`Reading.rescanMerge`).

## 7. Circle classification

For each circle at canonical center `(cx, cy)` with radius `r = (circle_diameter_mm / 2) * 4`:
1. Inner disc sample: pixels within distance `<= 0.72 * r` (excludes the printed ring border).
2. Local background `bg`: 80th percentile luma of pixels in the annulus `1.25 * r <= d <= 1.60 * r`.
3. Dark pixel test: `Y < bg - max(28, 0.18 * bg)`.
4. `fill = darkCount / totalInnerPixels`:
   - `fill < 0.06` → `Empty`
   - `fill >= 0.18` → `Marked`
   - `0.06 <= fill < 0.18` → `Faint`

## 8. Horizontal underline detection (FR-013)

When a single-choice group has 2 or more `Marked` circles, inspect the strip beneath each marked circle:
- Region: `y in [cy + 1.05 * r, cy + 1.55 * r]`, `x in [cx - 0.80 * r, cx + 0.80 * r]`, excluding pixels
  within `1 px` of the cell's bottom border.
- Dark pixel test uses the same local `bg` threshold as step 7.
- Compute the longest contiguous horizontal run of columns containing at least 1 dark pixel.
- If `longestRun >= 0.65 * (2 * r)`, set `underlined = true`.

## 9. Group decision rules

For each single-choice group (attendance row/day, recitation grade word, start learning unit):
- `0 Marked`, `0 Faint` → `Clear` with value `present` (attendance) or empty/unanswered (other sheets).
- `1 Marked`, `0 Faint` → `Clear` with that option.
- `0 Marked`, `>= 1 Faint` → `Doubtful`, `doubtReason = Faint`, `proposedValue = null`.
- `1 Marked`, `>= 1 Faint` → `Doubtful`, `doubtReason = Faint`, `proposedValue = null`.
- `>= 2 Marked` and **exactly one** has `underlined = true` → `Doubtful`, `doubtReason = MultipleUnderlined`,
  `proposedValue = underlinedOption` (still requires human confirmation per FR-013).
- `>= 2 Marked` otherwise → `Doubtful`, `doubtReason = Multiple`, `proposedValue = null`.
- Row flagged by step 6 → `Unread`, `doubtReason = Unread`, `proposedValue = null`.

For the attendance last-row "taken" circle per session column:
- `Marked` → `takenProposed = true` (`Clear`).
- `Empty` or `Faint` → `takenProposed = false` (sheet cannot send that day until confirmed on review,
  061 FR-019).

For the >25% cutoff (FR-016):
- Count `doubtfulOrUnread` across active (non-sent, non-cancelled, printed) answers on the page.
- If `doubtfulOrUnread * 4 > totalAnswers`, set `exceedsDoubtCutoff = true` and show `p_doubt` instead of
  asking row by row.

## 10. Crop extraction and buffer release (FR-021, FR-022)

1. Extract small in-memory crops from the warped canonical image (or color RGB copy for user comfort):
   - `circleCrop`: `40 × 40 px` centered on each circle in a doubtful/clear option row.
   - `rowContextCrop`: full answer area for the row plus 1 row above and 1 row below (for `p_zoom`).
   - `handwritingCrop` (Slice 2/3): exact cell box padded by `1 mm` for fields marked `"kind": "handwriting"`.
2. Immediately release the full camera frame and warped canonical buffer before returning `PageReading`.
