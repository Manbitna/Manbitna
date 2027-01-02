# 068 · Validation guide

## Review the design today

From the repository root, serve the fictional prototype locally.

```sh
python3 -m http.server 8765 --bind 127.0.0.1
```

Open [the desk](http://127.0.0.1:8765/design/mockups/068-tuition/index.html#choose), follow the [walkthrough](../../design/mockups/068-tuition/NOTES.md) and reset between examples. Check both roles. The two phone frames are browser previews. A simulated reminder, approval or close proves only the screen flow.

## Validate the implementation when available

Use a disposable local PostgreSQL instance with database creation rights. Set `DATABASE_URL_OWNER` for that instance only. Use a Rust toolchain compatible with the workspace, Node, Chromium, Android SDK, JDK and Xcode with a booted iPhone simulator. Install browser dependencies from the repository root with `npm ci` and `npx playwright install chromium`. Use `docker compose up --build` for the separate demo at port 8787. Stop it before running product tests, which start their own server.

Run only affected checks. These commands target the existing suites to extend. Add the new scenario cases below to those suites before accepting a slice.

```sh
: "${DATABASE_URL_OWNER:?Set a disposable PostgreSQL owner connection}"
export MANBITNA_REQUIRE_DB=1
cargo test -p domain money
cargo test -p app --test tuition_us1 --test tuition_us2 --test tuition_us3 --test tuition_us4 --test tuition_us5
cargo test -p app --test tuition_api --test tuition_receipts --test mcp --test inbox
cargo test -p app --features demo --test demo_mailbox
cargo test -p access-tests --test access -- tuition:: tuition_ledger:: tuition_receipts:: tuition_budget::
cargo test -p access-tests --test access -- notification_center:: notification_content:: notifications::
cargo test -p access-tests --test access -- request_context:: demo_functions:: demo_template::
cargo run -p i18n-export && cargo test -p i18n
cargo run -p tokens -- parity
cargo run -p tokens -- budget
npx playwright test tests/e2e/tuition/
sh ios/ManbitnaAPI/sync-contracts.sh --check
android/gradlew -p android :app:testDebugUnitTest --tests '*TuitionScreensTest' --tests '*FinanceInventoryScreensTest'
xcodebuild test -project ios/Manbitna.xcodeproj -scheme Manbitna -destination 'platform=iOS Simulator,id=BOOTED_SIMULATOR_UDID' -only-testing:ManbitnaTests/TuitionTests -only-testing:ManbitnaTests/TuitionReloadTests
```

Replace `BOOTED_SIMULATOR_UDID` with the ID from `xcrun simctl list devices booted`. Run `android/gradlew -p android :app:verifyPaparazziDebug` for the payment, statement and reversal snapshots after updating them. Ensure filtered test runs actually execute cases. Skipped database tests provide no evidence.

## Exercise both fictional schools

Use the [spec scenarios](spec.md), [transaction invariants](data-model.md), [client contract](contracts/surfaces.md) and [delivery rules](contracts/reminders.md). Seed one school with the three-child payer and five paper pupils, another with matching names, different digits and timezone, plus a separate co-payer and charge-only guardian. Use a controlled school clock and captured delivery adapters.

1. **Billing.** Preview two overlapping groups. Change a payer before commit and require a refreshed preview. Race two valid batches. Confirm one monthly charge per eligible pupil, no assignment by name, and a visible exception for missing payers. Try an opening balance, valid instalments and a split one minor unit short.
2. **Collection.** Enter 1,725 DA against 3,000. Verify 1,275 left, no sibling change and exact final slider stop. Add two siblings in sequence and remove one. Commit 3,000 + 2,500 in a fresh case. Drop the response and repeat the same ID. Expect one payment, two numbers, one audit effect and one logical payment event. Change the body with the same ID and expect conflict. Fail PDF rendering, then retry printing without another payment.
3. **Approvals and credit.** Compare a combined 1,500 to 1,800 under a 1,500 limit. Verify the second request stores no cash. Pay one line while pending, then try approving it twice. Confirm stale refusal. Apply 500 and refund 700 from 1,500. Expect 300 left. Race two 1,000 refunds against a fresh 1,500. Only one can post. Exercise release, partial remainder, reversal of a refund and a transfer replacement. Compare live, legacy and printed balances.
4. **Reminders.** Run each selected date twice. Eight pupils give five paper slips and one shared payer occurrence. Disable both optional channels and verify the inbox. Verify the existing payment event defaults stay unchanged. Test a new opt-out, two payers, an unverified address, midnight expiry, late posting, opt-out after enqueue, payment before dispatch, paused schedule, quota exhaustion and a failed email after successful push. No repeat of a successful channel. The demo mailbox receives all simulated outbound traffic.
5. **Paper.** Cancel print, confirm only three of five, then reprint one. Verify two pending and an audit trail. Change a balance and link an account between preview and print. Expect refresh. Check 4,500 due after discount less 1,000 covered leaves 3,500. Inspect cut lines, fonts and folding on monochrome A4.
6. **History.** Verify 38,000 + 20,000 − 1,000 − 2,000 = 55,000 DA. Filter by method, range, class and selection. Check that the signed reversal is correct if its source lies outside the range. With 007 available, race close and payment, then apply a director-approved 500 correction to a 90,000 closed month. Original output remains 90,000. A failed close publishes nothing.
7. **Security and parity.** Try every read, count, document, approval, assistant action and deep link as another school, an unrelated guardian, another sibling's payer, expired cover and a revoked member. Include a read-only operator session. Expect no leakage or writes. Verify audit attribution and no teacher-pay changes. Check Arabic keyboard focus, large text, drawer overflow, screen reader labels, 360 px layouts, both digit styles and both native clients.
8. **Operational evidence.** Record SC-001–007 with observed timings, DB statements, Worker CPU/subrequests, bundle sizes, list paging, dispatch lag, retry counts and exact balances. Compare a pre-068 database upgrade to a fresh school. Rehearse pause and rollback. Record Arabic school review and physical prints before release. Never attach real pupil records.
