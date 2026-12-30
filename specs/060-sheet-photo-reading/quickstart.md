# Quickstart validation: Read a sheet from a photo

Use these steps to validate Slice 1 (and Slice 2 once built). All repository fixtures and demo data are
fictional. Real teacher sheets for `FR-027` stay outside the repository.

## Prerequisites

- Postgres test database running with `DATABASE_URL_OWNER` and `MANBITNA_REQUIRE_DB=1`.
- Android SDK / Gradle and Xcode available for mobile unit tests.
- Demo school seeded locally (`cargo run -p seed -- demo`).

## 1. Backend, migration, and access tests

```sh
cargo test -p domain paper
cargo test -p access-tests --test access -- paper:: request_context:: demo_functions:: demo_template::
cargo test -p app --test paper
cargo test -p app --features demo --test demo
```

Expected:
- `migrations/0143_sheet_photo_reading.sql` applies cleanly.
- `from_photo = true` is rejected when `sheet_id IS NULL`, rejected before submission, and frozen after
  submission (`app.registers_guard()`).
- `POST /paper/sheets/resolve` returns `layout`, `page`, `pages`, replacement metadata, `form` (director only
  for `behaviour_slip`), and `entry` when `include_entry: true` in <= 3 DB round trips.
- Negative checks pass: foreign-school code → 404; teacher/guardian/student/finance → 404; administrator
  scanning a behaviour slip → 404; guardian sees no `sheet_id`, `sheet_number`, or `from_photo`.
- Web register page shows `ورقة {number} · قُرئت من صورة وأكّدتها {name}` for the demo photo-read register.

## 2. Translations and cross-platform parity

```sh
cargo run -p i18n-export
cargo test -p i18n
cargo run -p tokens -- parity
```

Expected: all new `paper-photo-*` keys exist in `ar`, `fr`, and `en`, and parity passes for Android and iPhone.

## 3. Shared synthetic fixture and cross-platform agreement (`SC-001`, `SC-003`, `SC-007`)

```sh
# Android
./android/gradlew -p android :app:testDebugUnitTest --tests "com.manbitna.app.reading.SheetReaderTest"

# iPhone
xcodebuild test -project ios/Manbitna.xcodeproj -scheme Manbitna \
  -destination 'platform=iOS Simulator,name=iPhone 16' \
  -only-testing:ManbitnaTests/SheetReaderTests
```

Expected:
- Clean filled sheets, rotated/upside-down/tilted sheets, faint marks, double marks, underlined double marks,
  folded/occluded rows, dark/blurry frames, two sheets in view, and multi-page sheets all match their ground
  truth JSON in `tests/fixtures/sheet-reading/`.
- Android and iOS output the same clear answer on >= 99.5% of circles (`SC-007`).

## 4. Privacy check (`SC-006`)

Run the Android and iOS reader lifecycle tests verifying that after saving, dropping, switching sheets, or
backgrounding:
- no PNG/JPEG/RAW file was created in the app's cache or files directory;
- `SheetReading` and `PileQueue` are cleared;
- Sentry event payloads contain no image bytes, crops, or pupil marks.

## 5. Manual end-to-end walkthrough on the demo school (Android and iPhone)

1. Sign in as director or administrator, open «المسح» from the bottom bar. Confirm idle screen shows only
   the camera and one line (`FR-002`).
2. Scan a student card: confirm arrival records as fast as before (`SC-009`).
3. Print an attendance sheet from «المتابعة الورقية», fill one column with one absence, one faint mark, and
   one double mark with an underline.
4. Hold the sheet in view at an angle: confirm its name appears as soon as the QR is seen, corner dots appear
   without lining up, progress shows, and the result overlay counts absent/present/doubtful.
5. Open review: verify doubtful rows appear open first with circle crops, tapping the reason opens the 3-row
   zoom strip, the underlined double mark proposes the underlined option yet still blocks send until tapped,
   and clear rows appear collapsed (absent before present).
6. Settle doubtful rows, go to 061 review, confirm the last-row checkbox, and send. Confirm the office web
   register page shows `قُرئت من صورة وأكّدتها {name}` and the guardian sees only the teacher's name.
7. Test error states: dark room (`p_doubt`/light hint), folded rows (`p_fold` + re-scan preserving settled
   answers), replaced sheet (`p_replaced`), newer layout (`p_layout`), handwritten slip (`p_slip`), refused
   camera permission (`p_nocam`).
8. Open «استلام الأوراق», show two sheets in full view and one code-only sheet, confirm the pile queue lists
   what each needs, confirm one sheet, and verify closing the app discards unconfirmed readings (`FR-022`).
9. Sign in as a teacher without `ManagePaper`, scan an attendance sheet: confirm nothing about the sheet is
   revealed (`FR-023`).

## 6. Post-Slice-1 `FR-027` real-sheet trial (before real-school rollout)

Run the standalone reader harness locally against a private directory **outside the repository** containing
>= 100 real teacher-filled sheets (different pens, cheap printers, folds, photocopies, approved under Law
18-07). Record:
- clear-answer accuracy (`SC-001` target >= 99%);
- doubtful rate in ordinary classroom light (`SC-003` target <= 5%);
- latency on oldest supported Android and iPhone models (`SC-005` target <= 3 s);
- Android/iOS agreement (`SC-007` target >= 99.5%);
- usefulness of the 25% cutoff (`FR-016`).

Update thresholds in `contracts/omr-algorithm.md` and amend `spec.md` if measurements differ before enabling
photo reading for a real school.
