# Android notification validation (in progress)

## Staging wiring audit

- Android staging previously received a real FCM notification for a school notice, as reported by the owner. This change adds no new real delivery observations.
- Notice publication, corrections and reminders, plus the 004 absence, cover, register reminder, attendance release and arrival projections, feed the inbox queue and the non-demo provider adapter. These paths are wired in code; actual staging delivery and each event's complete behavior remain unverified.
- Migration 0084 feeds conversation posts, private enquiry/reply/assignment, suggestions and teacher-authored progress into the existing inbox delivery pipeline. Android and iPhone expose the four category switches and resolve feature destinations through the authorized link endpoint.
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

## Local checks for the remaining categories

- Android demo compilation and the debug notification route test passed.
- iPhone simulator build and all nine InboxModelsTests passed.
- Native page and component parity passed. The two copies of the 005 OpenAPI contract match.
- All eleven Worker provider adapter tests passed with simulated responses.
- Seven notification access checks, five conversation regressions, the database function grant check,
  eight demo-template checks and seven demo mailbox tests passed against local PostgreSQL 15.
  The suggestion mailbox test verified the payload, replay protection, copy isolation and
  authenticated navigation.

## Staging device matrix

Deploy the change with the deploy workflow targeting staging and install the matching Android
build with staging Firebase configuration. For a debug build, set manbitnaApiUrl to the staging
API and pass manbitnaFirebaseAppId, manbitnaFirebaseApiKey, manbitnaFirebaseProjectId and
manbitnaFirebaseSenderId using the staging environment values from the Firebase runbook. Use
fictional staging memberships with registered Android destinations. Ordinary events are picked up by the existing ten-minute sweep. For grouped events,
allow the 15-minute window to close and then allow the next sweep.

| Trigger | Recipient and tap destination |
| --- | --- |
| New group post | A current member other than the sender opens the room |
| Notice discussion post | An opted-in recipient opens the discussion, and an eligible recipient who has only read it gets no alert |
| New enquiry, reply and reassignment | The current assignee or office handover recipient opens the thread or handover list, the family opens the reply thread, and the new assignee opens the transferred thread |
| Two submissions in one window | A director receives one alert and opens the suggestions queue |
| Decision and corrected decision | The eligible author opens their suggestions list after each decision tested in sequence |
| Two qualifying progress saves for one pupil in one window | The verified guardian receives one alert and opens that pupil’s progress page |

For every row, verify a system notification, the generic lock-screen payload, and the destination
after tapping. Disable the corresponding category for the recipient and repeat with a fresh source
event or window. Record the absence of a push and confirm the record remains readable in the app.
Repeat with a revoked relationship or reassigned recipient before dispatch or tap. Record observed
deliveries separately from provider acceptance. The iPhone APNs credentials and physical-device
verification are still pending. Production queue and CPU measurements, Arabic review and retention
remain rollout gates.
