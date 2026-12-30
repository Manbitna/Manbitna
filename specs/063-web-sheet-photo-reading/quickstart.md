# Quickstart & Validation Guide: Web Sheet Photo Reading (063)

## Automated checks (no database required)

1. **Layout parity check** (verifies `static/data/layout_v1.json` matches contract, Android, iOS, and `attendance.html` CSS):
   ```sh
   cargo test -p app --lib paper::print::tests::layout_v1_contract_matches_assets_and_print_template
   ```
2. **Translations export and catalog tests**:
   ```sh
   cargo run -p i18n-export
   cargo test -p i18n
   ```
3. **OMR engine parity across all 19 synthetic fixtures + models + privacy static checks**:
   ```sh
   node tests/sheet-reading/web_reader_test.mjs
   ```
   Expected: all 19 fixtures (`manifest.json`, `memo_manifest.json`, `extras_manifest.json`) pass, `rescanMerge` / `canSend` / `PileQueue` assertions pass, and zero forbidden storage/upload APIs appear in the reader scripts.
4. **Cross-platform agreement (SC-007)** when `swiftc` is available:
   ```sh
   python3 tools/sheet-trial/run_trial.py --dir tests/fixtures/sheet-reading --allow-synthetic --dump-json /tmp/ios_clear.json
   node tests/sheet-reading/web_reader_test.mjs --compare /tmp/ios_clear.json
   ```
   Expected: >= 99.5% agreement on clear circles.
5. **Compressed JS budget check (FR-025, SC-010)**:
   - Measure gzip level-6 sizes of `static/js/scan.js` (`<= 6 KB`), `static/js/sheet-entry.js` (`<= 3 KB`), `static/js/vendor/qr-decode.js` (`<= 60 KB`), and page script totals (`<= 30 KB`). When Playwright + esbuild are available in CI, run `npx playwright test tests/e2e/budget.spec.ts`.

## Automated checks (database required)

Set `DATABASE_URL_OWNER` and `MANBITNA_REQUIRE_DB=1`:
```sh
cargo test -p app --test paper
cargo test -p access-tests --test access -- entrance_scan::
```
Checks covered:
- `POST /s/sidr/director/office/sheets/resolve` with `include_entry`, foreign-school 404, non-office teacher 404, admin on behaviour slip 404.
- `GET /s/sidr/director/office/sheets/{id}/entry`, `POST .../check-in.json`, `POST .../attendance` (`from_photo=true`), `PUT .../save` (`from_photo=true`).
- Existing HTML form `POST .../enter` with `from_photo=1` persists provenance on `registers`, `paper_sheet_events`, `progress_*`, and `audit_events`.
- `/s/sidr/director/office/scan` sets `data-skip-replay` and `data-sheet-resolve`; a gatekeeper/teacher without `ManagePaper` receives no sheet attributes and gets the same `invalid` outcome on a sheet code as on an unknown code.
- Works on a second fixture school (`nour`) with its own config and codes.

## Browser verification (Playwright / manual)

- Open `/s/{slug}/director/office/scan` in Arabic RTL on desktop and mobile widths (plus installed school web app host when enabled):
  - Verify live camera button and photo/image picker appear with no sheet mode selector and one short hint.
  - Verify `qr-decode.js`, `sheet-reader.js`, and `sheet-review.js` are NOT requested on initial page load.
  - Supply `tests/fixtures/sheet-reading/attendance_clean.png`, `attendance_double.png`, `attendance_underlined.png`, `attendance_folded.png`, `attendance_mostly_doubtful.png`, `frame_too_dark.png`, `frame_blurry.png`, `frame_two_sheets.png`, `recitation_clean.png`, `start_clean.png`, `exercises_clean.png`, `term_clean.png`, and `availability_clean.png`.
  - Confirm doubtful rows open first with circle crops, reason label opens 3-row zoom `<dialog>` closable with Escape, clear rows start collapsed in absent/late/excused/present order, uncrossed `taken` blocks send, handwriting crops sit beside empty inputs, and network tab shows zero image uploads.
  - Verify `localStorage`, `sessionStorage`, `IndexedDB`, and Cache Storage contain zero sheet images or unconfirmed readings after saving, dropping, and reloading.
  - Verify light and dark modes, keyboard tab order, visible focus outlines, and >= 44px tap targets.
- Real-school rollout remains gated on the 060 FR-027 trial of >= 100 real teacher-filled sheets outside the repository.
