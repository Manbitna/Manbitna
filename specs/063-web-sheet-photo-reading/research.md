# Research: Web Sheet Photo Reading (063)

## Decision 1: Pure JavaScript zero-dependency OMR engine, lazy-loaded
- **Decision**: Implement `static/js/sheet-reader.js` as a plain ES2022 module (IIFE exposing `window.MBSheetReader`, plus optional CommonJS export for Node fixture tests) mirroring `specs/060-sheet-photo-reading/contracts/omr-algorithm.md` and `ios/Manbitna/Pages/Reading/SheetReader.swift`. Load it only after the user presses "start camera" or selects an image file.
- **Rationale**: Constitution bans front-end frameworks, JS build steps, and large initial bundles (30 KB gzip per page). Existing `tools/deploy/build-static.sh` already minifies `static/js/*.js` with esbuild. Zero third-party CV/ML dependencies keeps license, bundle size, and offline-memory guarantees clean. Node can execute the exact production JS against all 19 PNG fixtures in `tests/fixtures/sheet-reading/` without spinning up a browser.
- **Alternatives considered**:
  - Compiling Rust OMR to standalone WASM: adds a separate WASM build/deploy artifact, larger compressed download (~60-120 KB), and extra CSP/MIME plumbing. Rejected as unnecessary complexity when pure JS matches 060 algorithms in ~5-7 KB gzip.
  - Third-party CV (OpenCV.js): violates the 30 KB budget and 060 zero-CV-bundle contract.

## Decision 2: QR corner extraction via BarcodeDetector with jsQR location shim
- **Decision**: When `BarcodeDetector` is available and returns 4 `cornerPoints`, use it directly without loading `qr-decode.js`. Otherwise (or when still-image detection returns no QR or missing corners), lazy-load `static/js/vendor/qr-decode.js` and call a new one-line shim `window.MBQrDecodeWithLocation(img)` returning `{ data, corners }` from jsQR's existing `r.location`.
- **Rationale**: `static/js/vendor/qr-decode.js` already ships jsQR 1.4.0, which computes `topLeftCorner`, `topRightCorner`, `bottomRightCorner`, and `bottomLeftCorner`. Adding `MBQrDecodeWithLocation` avoids adding any new dependency and adds under 50 bytes gzipped to the lazy decoder (well under the 60 KB limit in `tests/e2e/budget.spec.ts`).
- **Alternatives considered**:
  - Adding a second QR decoder library: violates simplicity and budget constraints.
  - Estimating QR position from finder heuristics: brittle on tilted/rotated sheets.

## Decision 3: Serve `layout_v1.json` verbatim from `static/data/layout_v1.json`
- **Decision**: Copy `specs/060-sheet-photo-reading/contracts/layout_v1.json` verbatim to `static/data/layout_v1.json`, fetch it lazily with `credentials: 'omit'` when reading begins (held in tab memory only), and extend `crates/app/src/paper/print.rs` test `layout_v1_contract_matches_assets_and_print_template` to assert byte-for-byte parity with the contract, Android, and iOS copies.
- **Rationale**: One source of truth across Android, iOS, and web. Workers Static Assets serves `static/` directly on both the main origin and installed school subdomains (023) without hitting the Worker or leaking tenant context.
- **Alternatives considered**:
  - Embedding layout JSON in every HTML page: wastes bytes on every page load for users who never scan a sheet.

## Decision 4: Cookie-authenticated `Surface::Web` JSON routes sharing 060 handlers
- **Decision**: Keep `Surface::Api` (`/api/v1/m/{membershipId}/...`) strictly bearer-token authenticated. Add thin `Surface::Web` routes under `/s/{slug}/{role}/office/sheets` (`POST /resolve`, `GET /{id}/entry`, `POST /check-in.json`, `POST /{id}/attendance`, `PUT /{id}/save`) calling shared `pub(crate)` helpers in `crate::api::paper` and enforcing `open_not_found()` (404 for unauthorized, foreign, altered, or director-only slip codes). Update `crates/app/src/paper/web.rs`, `memorise.rs`, and `extras.rs` to accept hidden `from_photo=1` on existing HTML form posts.
- **Rationale**: Audit of `crates/app/src/auth.rs` confirmed `Surface::Api` rejects cookie auth and zero web JS calls `/api/v1/`. Sharing the exact payload builders and domain save functions prevents rule drift and preserves CSRF `is_same_origin` checks.
- **Alternatives considered**:
  - Accepting session cookies on `/api/v1/`: weakens the API/web auth boundary and introduces CSRF risk on bearer endpoints.

## Decision 5: In-memory `<canvas>` crops and zero persistent storage
- **Decision**: Return grayscale pixel arrays (`Uint8Array`) for `circleCrop` (`40x40`), `rowContextCrop`, and `handwritingCrop`, render them onto `<canvas>` elements (`putImageData`), and clear every full frame, warped buffer, and canvas (`width = height = 0`) on save, drop, rescan, `pagehide`, and `beforeunload`. Add `{% block browser_telemetry_options %} data-skip-replay{% endblock %}` on `/office/scan`, `/office/sheets/{id}`, and `/office/sheets/check-in`.
- **Rationale**: Canvas rendering works under the strict CSP (`default-src 'self'; img-src 'self' data:`) without generating base64 strings or `blob:` URLs that risk leaking into logs, DOM attributes, or memory. Skipping Sentry replay prevents any accidental DOM/media capture on reading screens (FR-022, SC-006).
- **Alternatives considered**:
  - `URL.createObjectURL` or `toDataURL`: requires lifecycle revocation discipline and could appear in DOM attributes if serialized.
  - Storing readings in `sessionStorage` to survive navigation to `/office/sheets/{id}`: explicitly forbidden by FR-022 and FR-023.

## Decision 6: Inline review on `/office/scan` and in-place reading on entry screens
- **Decision**: Keep `/office/scan` review inline so crops never leave tab memory during navigation. On `/office/sheets/{id}` (`sheet.html`, `memorise.html`, `extras.html`), load `sheet-entry.js` (tiny loader, <= 3 KB gzip) that fetches `GET /{id}/entry` and lazy-loads `sheet-reader.js` + `sheet-review.js` when the user clicks "Read from photo or image". Populated values write straight into the real 061 form inputs with hidden `from_photo=1`, and submit through the existing 061 review and save flow. On `/office/sheets/check-in`, hold the `PileQueue` strictly in tab memory and confirm each sheet independently via `POST /{id}/attendance` or `PUT /{id}/save` with `from_photo: true`.
- **Rationale**: Preserves crops purely in memory (FR-022, FR-023), keeps initial JS tiny (FR-025), and keeps 061 manual entry working identically when JS is absent or the user skips scanning.
- **Alternatives considered**:
  - Separate read-only preview route redirecting back to entry: loses in-memory crops across page loads.

## Decision 7: Still-image decoding with EXIF orientation and dimension cap
- **Decision**: For `<input type="file" accept="image/*">`, allow JPEG, PNG, and WebP (reject PDF, video, SVG, GIF, and corrupt files with a plain Arabic message without uploading). Decode via `createImageBitmap(file, { imageOrientation: 'from-image' })` when supported, falling back to `Image`. Downscale images exceeding `2400 px` on the long edge onto a temporary canvas to bound memory on low-end phones while preserving crisp 5 mm corner marks and QR modules. Convert to 8-bit luma (`0.299*R + 0.587*G + 0.114*B`), close the bitmap, and immediately zero the temporary canvas after reading.
- **Rationale**: Covers mobile Safari autofocus issues (takes a full-resolution still photo via system camera) and desktop flatbed scans exported as images (FR-002, SC-005).
- **Alternatives considered**:
  - Parsing raw EXIF bytes in JS: unnecessary now that `imageOrientation: 'from-image'` is standard across modern browsers.

## Decision 8: Styling in `static/css/scan.css`
- **Decision**: Place all sheet-reading, doubtful-first review, zoom dialog, handwriting crop, and pile queue styles in `static/css/scan.css`, using only `--mb-*` tokens and logical CSS properties (`inline`, `block`, `start`, `end`), and link `/css/scan.css` from `office/scan.html`, `paper/sheet.html`, `paper/memorise.html`, `paper/extras.html`, and `paper/check_in.html`.
- **Rationale**: Zero bytes added to the budgeted `PRODUCT_CSS` bundle (`tokens.css` + `base.css` + `components.css` + `print.css`, 35 KB gzip cap). Honours `DESIGN.md` Waha theme, dark mode, all eight school palettes, and RTL layout automatically.
