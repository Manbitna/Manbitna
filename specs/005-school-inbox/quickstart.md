# Quickstart and validation: 005 School Inbox

Follow the [001 quickstart](../001-school-workspace-access/quickstart.md) for PostgreSQL and
sign-in, the [004 quickstart](../004-attendance-and-cover/quickstart.md) for event producers and
the [010 quickstart](../010-demo-school/quickstart.md) for demo setup. The commands and
scenarios here are implementation acceptance. They use fictional accounts, schools and
devices. Use separate disposable databases for product and demo tests.

## Implementation prerequisites

Feature 005 reserves product migrations 0050–0059 and demo migrations D002–D004. Land
and apply the pending lower-numbered 004 migrations before applying 0050 to a shared
database. The migrator rejects a lower-numbered migration introduced after 0050.

004 provides the Events queue and schema. Its event-producing operations, audience resolver,
contact-attempt service and offline register dispatcher still gate their 005 integrations.
Native demo entry and persona switching depend on [010 T022](../010-demo-school/tasks.md).

## Implementation progress

The web and JSON API cover draft recovery, exact-snapshot publication, scoped lists and
child filters, separate open and acknowledgement receipts, recipient status, reminders,
private replies and first contact, office handover and audited review, corrections,
archive, student enquiry age bands, and role-scoped alert preferences and links.

Published notices, significant corrections and reminders create recoverable delivery
work. The demo Worker and devserver use the demo mailbox for push and fallback email.
The browser demo retains simulated push preferences as a visitor switches personas in
the same copy, so a teacher or office persona can send to a recipient persona. Expiry,
explicit sign-out, opt-out and reset still invalidate the simulated destination.
Product destinations remain bound to the opted-in session. Demo delivery jobs and the
retry sweep enter active visitor copies only, keeping the seed template intact.

Android uses generated models from the inbox contract. The native screens cover drafting
with encrypted 24-hour recovery, audience preview, publication, received notices, receipts,
private threads, office handover and review, history, corrections, reminders and duty and
student age settings. Invitation acceptance selects the invited membership and loads its
brand. Signed-in notification links resolve to the addressed membership.

The Android demo APK omits the Firebase SDK and messaging service. It sends a simulated device
registration to the demo server when a demo session opts in. Both outbound transports use the
demo mailbox. Use the browser demo for persona selection and mailbox inspection until 010
ships the native demo entrance.

The 004 projector is built (T053, T054). The Worker's events consumer and the devserver turn each
`{school_id, outbox_ids}` message into attendance notices with the audience resolved at delivery,
then hand the intents to the inbox fan-out. **Cutover**, per environment: once deployed, events
that are still unprocessed are projected like new ones. Their alert is skipped by the 23-hour
window of `dispatch_scope.sql` when they are older, and the notice stays in the inbox. Rows that
were already swept six times are never re-enqueued and stay as history. Enable the staging and
production Events subscription once the lower-numbered migrations are applied there. Staging delivery, low-end device timings, data-handling
approval and Arabic-speaking school-user approval for inbox, error, push and email copy remain
release gates. The [task checklist](tasks.md) records completion by task.

### Local delivery and budget results

- The demo publish journey generated one entry per logical push and email dispatch.
  Duplicate jobs, another copy, and a reset were exercised using fictional data.
- The product and demo Chromium checks covered
  draft recovery in Arabic, sign-in resume, reminders, distinct acknowledgements, notice
  history, both mailbox channels, office review and student enquiries. Additional desktop
  and phone checks passed for Arabic keyboard order, mixed-direction text and the root
  service worker's inbox push module.
- The 41- and 500-recipient database checks produced 2 and 20 fan-out pages, respectively.
  The local preview-plus-publish samples were approximately 12 ms and 21 ms of wall time
  including PostgreSQL. Fan-out took approximately 26 ms and 267 ms in total. Individual
  fan-out pages handle up to 25 destinations. Dispatch messages carry at most three IDs.
- The adapters passed the Web Push encryption test vector, provider response tests, and
  product and demo WebAssembly checks. Local tests use fictional providers and devices.
  Hosted Worker CPU, provider quotas and live delivery still require staging measurements.
- The four inbox JavaScript files total about 3.2 KB compressed individually with gzip.
  Android contract and local state tests passed, and the Arabic notice and App Link
  instrumentation compiled. The minified unsigned product APK was 2.8 MB and the
  debug-signed demo APK was 13.8 MB locally. Low-end device and signed store download
  measurements are pending.

## Start

```bash
cargo run -p migrate -- up
cargo run -p seed -- fixtures --with-attendance
cargo run -p devserver
```

Load the 002/003 group fixtures and 004 attendance sample. The 005 access test fixture
extends them with a dual-role teacher/guardian, a guardian with two linked pupils, a
guardian eligible for email fallback and a student in each of two groups. Use fixture
Sidr and Nour to vary branding, timezone, digit style and pin date. The 005 tests use
a deterministic clock and transport fakes. Generate fresh 004 events after the bridge
is installed, since the current local stub marks its own events processed.

For demo, run `docker compose up --build` as documented in 010 and open two browser
profiles. The seeded mailbox is empty in a new copy. The fictional recipient fixtures
contain draft, correction history, active and archived notices, enquiries, student
eligibility, simulated push and opt-in email examples. The visitor can switch roles
and opt in or out without external credentials.

## Automated checks after implementation

```bash
export MANBITNA_REQUIRE_DB=1
cargo test -p domain inbox
cargo test -p access-tests --test inbox_access --test inbox_budget --test inbox_followup \
  --test inbox_office --test inbox_publish --test inbox_receive --test inbox_students \
  --test inbox_threads --test inbox_history --test demo_template --test demo_copy -- --test-threads=1
cargo test -p app --test inbox --test jobs
cargo test -p app --features demo --test demo_mailbox
MANBITNA_TEST_DEMO=1 cargo test -p access-tests --test demo_template
node --test crates/worker/tests/inbox_push.test.mjs
npx playwright test tests/e2e/inbox/ --project desktop --project phone --workers 1
MANBITNA_E2E_DEMO=1 MANBITNA_PORT=8857 npx playwright test \
  tests/e2e/demo/inbox-mailbox.spec.ts tests/e2e/demo/inbox-stories.spec.ts
cd android
./gradlew :api:testDebugUnitTest :app:testDebugUnitTest --tests 'com.manbitna.app.inbox.*' \
  :app:compileDebugAndroidTestKotlin :app:assembleRelease :app:assembleDemo
```

With a device attached, run `./gradlew :app:connectedDebugAndroidTest` from `android/`.
Use an SDK build pointed at the applicable server. Supply the Firebase public client
configuration described in the [infrastructure runbook](../../infra/README.md#school-inbox-delivery)
for live device tests. Exercise permission refusal, both verified App Links hosts, school
switching for a dual-role account, and the full school-role journeys on the pilot device.
The hosted app store download measurement uses a signed distribution build.

## Acceptance checks

| ID | Exercise | Expected |
|---|---|---|
| V01 | As the teacher, save and reopen the same draft after closing the app mid-edit on an intermittent connection. Preview and publish to two owned groups with a guardian in both. | Recover the pending edit under the same signed-in session only. School and class labels, correct unique count, one notice with both labels and the named teacher. The timetable is unchanged. |
| V02 | After preview, change one recipient while keeping the count constant, then publish. | Revision/digest conflict prompts a fresh preview. No publication or alert intent was made. A retry of a successful publish yields the same notice. |
| V03 | As a guardian, receive a generic push, open via sign-in, inspect sender status, acknowledge twice and reply. Repeat with push off. | Link opens the correct role. Open and acknowledgement are separate; one acknowledgement is recorded. No thread or contact data is visible to an unrelated guardian; the inbox retains the notice with push off. |
| V04 | Select each child, end one link, retry old notice/alert URLs and attempt access with a sibling's payer role, an expired substitute and a second-school user. | Child filter includes saved notice paths and school-wide items. Only still-current paths contribute data, labels and counts. Ended and cross-scope reads or writes disclose nothing. |
| V05 | Publish each of the office audience modes. Include a dual-role recipient and school-local pin date across midnight in Sidr and Nour. | Staff, teacher and family contexts receive only addressed copies; separate roles get separate deliveries. Pin expires after its local date, without hiding the notice. |
| V06 | Acknowledge six of ten receipts and request a reminder. Repeat with one more acknowledgement before the queue runs. Repeat with alerts disabled. Use an urgent notice to make a permitted call, change the registered number and replay the command. | Only the four still outstanding receive the first reminder, and only three in the race. Inbox reminders appear on the existing notice even with alerts disabled. Unauthorized callers cannot resolve the number. The default administrator sees status, and a permitted designated director can call. The call is logged separately. A replay after a number change requires a new authorized attempt. |
| V07 | Start an office enquiry, assign it, change assignee, resolve, then reply as guardian. Try an unassigned staff read and perform a director review with a reason. Repeat for teacher first contact and a reply to an office notice. | New assignee gets access, prior assignee loses it, a reply reopens. Review writes visible actor, time and reason before access and grants no further participation. |
| V08 | Publish minor and significant corrections, including a significant correction with fresh acknowledgement. Retry a request using an old sequence. Archive. | Audience and versions remain stable; only fresh acknowledgement advances the epoch. Old ack and correction race leaves consistent audit history. Archive hides from active lists while scoped history remains available. |
| V09 | Sign in as eligible students in two groups and exercise a disabled/enabled age band. Try an enquiry with the student's own record and with another student's ID. | Only the addressed student can read or acknowledge. A permitted self-enquiry reaches office staff, and a notice reply reaches its designated staff. Other-student IDs never grant access. Policy is checked again after changing the age band. |
| V10 | In product tests opt out of all push devices, enable fallback, and send a notice, reminder and significant correction. Repeat with a revoked address/role, push enabled or email off. | Only verified opted-in current roles with no available push get generic email. Provider retries reuse the dispatch key and quota protection preserves sign-in codes. |
| V11 | In demo profile A publish to two fictional recipients whose preferences exercise push and email, replay the jobs and open the mailbox. Open profile B and reset A. | Exactly one expected push row and one expected email row for those logical dispatches, no external calls or credentials, no cross-copy rows, and a reset starts with an empty mailbox. |
| V12 | Exercise every 004 event kind, pause/retry the consumer, change reach or `receives_attendance` before dispatch and test one fresh correction to present. Feed an event outside the alert window. | One authorized projected item and at most one logical alert per event/recipient. No old flag, expired role, stale event or duplicate job creates an alert. Queue failure leaves recoverable work. |
| V13 | Complete V01, V03 and the office flows on a low-end Android phone over a slow connection. Review all visible text on web and Android as an Arabic-speaking school user. | Two-group publish in <2 min, push-to-reply in <1 min. RTL, bidi, focus order and school identity check out. |
| V14 | Run 41-recipient and synthetic 500-recipient publishes with a cold/warm Worker, queue recovery, and a sustained burst. | Each invocation stays under 10 ms CPU and 50 subrequests, common requests target 5 ms/5 DB trips, page JS ≤30 KB compressed, usable web/app home ≤2 s and Android download <15 MB. Confirm estimated daily operations and provider quota fit the repo's free tiers. |

Before staging transport tests, configure outbound bindings through OpenTofu and CI and
use test credentials and consenting fictional destinations. Run Chromium Web Push, an
installed iPhone web app and Android FCM sign-in/role-switch tests on real test devices.
Record deployment cutover, both-school results, copy review, measured budgets and approval
for personal data handling before any pilot data is imported.
