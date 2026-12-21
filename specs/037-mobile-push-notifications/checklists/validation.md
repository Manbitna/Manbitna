# Android notification validation (in progress)

## Staging wiring audit

- Android Firebase staging infrastructure was applied and the emulator registered a device. No real push delivery has been verified yet.
- Notice publication, corrections and reminders, plus the 004 absence, cover, register reminder, attendance release and arrival projections, feed the inbox queue and the non-demo provider adapter. These paths are wired in code; actual staging delivery and each event's complete behavior remain unverified.
- Conversation group posts create outbox rows, but the conversation outbox sweep is not called by the worker and its push branch writes only to the demo mailbox. It does not send staging or production pushes.
- Private enquiry/reply/assignment, suggestions and student progress do not yet have their specified push producers. They must not be presented as supported delivery categories until implemented and tested.
- A separate demo sender is deliberately used for existing inbox alerts and email to keep fictional data from real providers. Production inbox alerts use the provider adapter; production email uses Resend when configured. Having a CI secret does not prove provider delivery.
- Staging has FCM sender configuration; it has no APNs team ID, key ID or private-key secret. iPhone permission and preference UI can be tested, but real iPhone push cannot yet be delivered in staging.

- Domain policy: `cargo test -p domain notifications:: --offline` passed (2 tests).
- Translation catalogs: `cargo test -p i18n --offline` passed (13 tests).
- Database: `notifications::` passed against PostgreSQL 17 with `MANBITNA_REQUIRE_DB=1`, including cross-member and cross-school isolation, disabled optional notice, mandatory notice and no email fallback. Preference is changed after fan-out and before dispatch.
- API: `notification_categories_are_scoped_and_mandatory_categories_cannot_be_disabled` passed against PostgreSQL 17.
- Delivery: `delivery_retries_the_same_dispatch_then_skips_a_reminder_acknowledged_after_fanout` passed against PostgreSQL 17 with a fictional FCM transport. `publishing_a_notice_drives_both_demo_channels_through_the_queue` passed in demo mode.
- Existing provider adapter: `node --test crates/worker/tests/inbox_push.test.mjs` passed (10 tests, including FCM mocked responses).
- Android: `:api:compileDebugKotlin` and `:app:compileDemoKotlin` passed. `InboxFlowTest#notificationCategoryChoiceIsSavedAndMandatoryHasNoSwitch` passed on the pixel8 Android 15 emulator; API is mocked in this screen test.
- OpenTofu module: `tofu validate` and the mock-provider test passed; the dedicated staging project and Android app were provisioned through CI.

Not yet verified: real Firebase push delivery, staging queue cutover, signed Android app links, delivery of suggestions, progress, conversations and private messages, user/Arabic review, production performance and retention decisions. Settings currently omit categories whose delivery pipeline is not implemented. Real APNs delivery remains unconfigured and unverified.
