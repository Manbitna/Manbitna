# Android notification validation (in progress)

- Domain policy: `cargo test -p domain notifications:: --offline` passed (2 tests).
- Translation catalogs: `cargo test -p i18n --offline` passed (13 tests).
- Database: `notifications::` passed against PostgreSQL 17 with `MANBITNA_REQUIRE_DB=1`, including cross-member and cross-school isolation, disabled optional notice, mandatory notice and no email fallback. Preference is changed after fan-out and before dispatch.
- API: `notification_categories_are_scoped_and_mandatory_categories_cannot_be_disabled` passed against PostgreSQL 17.
- Delivery: `delivery_retries_the_same_dispatch_then_skips_a_reminder_acknowledged_after_fanout` passed against PostgreSQL 17 with a fictional FCM transport. `publishing_a_notice_drives_both_demo_channels_through_the_queue` passed in demo mode.
- Existing provider adapter: `node --test crates/worker/tests/inbox_push.test.mjs` passed (10 tests, including FCM mocked responses).
- Android: `:api:compileDebugKotlin` and `:app:compileDemoKotlin` passed. `InboxFlowTest#notificationCategoryChoiceIsSavedAndMandatoryHasNoSwitch` passed on the pixel8 Android 15 emulator; API is mocked in this screen test.
- OpenTofu module: `tofu validate` passed for `infra/modules/firebase`; module is integrated into the staging root and configured for a dedicated project, but has not been applied. A mock-provider test, offline credential-bootstrap tests and a read-only local Google plan passed (18 additions, no changes or deletions); the CI plan and real Google apply remain pending.

Not yet verified: real Firebase registration or push, staging queue cutover, signed Android app links, delivery of suggestions, progress, conversations and private messages, user/Arabic review, production performance and retention decisions. Settings currently omit categories whose delivery pipeline is not implemented. iPhone-specific implementation and checks are deferred.
